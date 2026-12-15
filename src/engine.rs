use crate::{
    boost::{self, Boost},
    hardware::{self, Control, Status},
    rules::{self, Rule},
    smart::{self, Insight, Model, Settings},
};
use std::{
    collections::BTreeMap,
    env, fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
#[derive(Clone)]
pub struct Snapshot {
    pub controls: Vec<Control>,
    pub rules: Vec<Rule>,
    pub status: Status,
    pub logs: Vec<String>,
    pub diagnostics: Vec<String>,
    pub paused: bool,
    pub busy: bool,
    pub smart: Settings,
    pub insight: Insight,
    pub hold: String,
    pub boost: String,
}
impl Snapshot {
    pub fn initial() -> Self {
        Self {
            controls: vec![],
            rules: vec![],
            status: Status {
                ac: None,
                battery: None,
                model: "Detecting device".into(),
            },
            logs: vec![],
            diagnostics: vec![],
            paused: false,
            busy: true,
            smart: Settings::default(),
            insight: Insight::default(),
            hold: String::new(),
            boost: String::new(),
        }
    }
}
#[derive(Debug)]
pub enum Command {
    Set(String, String),
    Profile(String),
    Scan,
    Diagnostics,
    Rules(Vec<Rule>),
    Pause(bool),
    Smart(bool, bool),
    ResumeSmart,
    PauseSmart(u64),
    ChargeBoost(u64),
    EndBoost,
    ResetLearning,
    Shutdown,
}
fn config() -> PathBuf {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
    } else {
        env::var_os("XDG_CONFIG_HOME").or_else(|| {
            env::var_os("HOME").map(|p| PathBuf::from(p).join(".config").into_os_string())
        })
    };
    base.map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("PulseControl")
        .join("rules.tsv")
}
fn log(s: &mut Snapshot, msg: String) {
    if s.logs.len() >= 100 {
        s.logs.remove(0);
    }
    s.logs.push(msg)
}
fn apply(s: &mut Snapshot, id: &str, v: &str) -> bool {
    let Some(c) = s.controls.iter().find(|c| c.id == id) else {
        log(s, format!("{id}: not available"));
        return false;
    };
    if !c.options.iter().any(|x| x == v) {
        log(s, format!("{id}: unsupported option {v}"));
        return false;
    }
    let label = c.label;
    match hardware::set(id, v) {
        Ok(()) => {
            if let Some(c) = s.controls.iter_mut().find(|c| c.id == id) {
                c.value = v.into()
            }
            log(s, format!("Applied {label}: {v}"));
            true
        }
        Err(e) => {
            log(s, format!("{label}: {e}"));
            false
        }
    }
}
fn profile(s: &mut Snapshot, mode: &str) {
    let mut count = 0;
    for id in ["power", "thermal"] {
        let option = s.controls.iter().find(|c| c.id == id).and_then(|c| {
            let alternatives = match mode {
                "quiet" => ["quiet", "low-power", "cool"],
                "balanced" => ["balanced", "balance", "balanced-performance"],
                "performance" => ["performance", "high-performance", "balanced-performance"],
                _ => ["", "", ""],
            };
            alternatives
                .iter()
                .find(|v| c.options.iter().any(|x| x == **v))
                .map(|x| x.to_string())
        });
        if let Some(v) = option {
            apply(s, id, &v);
            count += 1
        }
    }
    if count == 0 {
        log(s, "No compatible power or thermal profile detected".into())
    }
}
fn save_rules(rules: &[Rule]) -> Result<(), String> {
    let path = config();
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?
    }
    let text = rules.iter().map(Rule::line).collect::<Vec<_>>().join("\n");
    fs::write(path, text).map_err(|e| e.to_string())
}
fn publish(s: &Snapshot, tx: &Sender<Snapshot>, ctx: &eframe::egui::Context) {
    let _ = tx.send(s.clone());
    ctx.request_repaint();
}
pub fn start(ctx: eframe::egui::Context) -> (Sender<Command>, Receiver<Snapshot>) {
    let (tx, rx) = mpsc::channel();
    let (out, updates) = mpsc::channel();
    thread::spawn(move || {
        let mut s = Snapshot::initial();
        s.rules = rules::load(&config());
        let smart_file = config().with_file_name("smart.tsv");
        s.smart = Settings::load(&smart_file);
        let mut model = Model::default();
        let mut prev_cpu = hardware::cpu_times();
        let mut hold: Option<Instant> = None;
        let boost_file = config().with_file_name("boost.tsv");
        let mut charging = Boost::load(&boost_file);
        let mut restoration_attempted = false;
        s.status = hardware::status();
        publish(&s, &out, &ctx);
        s.controls = hardware::controls();
        s.boost = charging.as_ref().map(Boost::label).unwrap_or_default();
        s.busy = false;
        let count = s.controls.len();
        log(&mut s, format!("Detected {count} hardware controls"));
        publish(&s, &out, &ctx);
        let mut active = BTreeMap::new();
        let mut last = Instant::now() - Duration::from_secs(20);
        loop {
            let rules_active = !s.paused && s.rules.iter().any(|r| r.enabled);
            let tick = if rules_active {
                Duration::from_secs(5)
            } else if s.smart.enabled {
                Duration::from_secs(15)
            } else {
                Duration::from_secs(20)
            };
            let wait = tick.saturating_sub(last.elapsed());
            match rx.recv_timeout(wait) {
                Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(cmd) => {
                    s.busy = true;
                    publish(&s, &out, &ctx);
                    match cmd {
                        Command::Set(id, v) => {
                            if apply(&mut s, &id, &v)
                                && charging.as_ref().is_some_and(|b| b.id == id)
                            {
                                charging = None;
                                let _ = fs::remove_file(&boost_file);
                                active.clear();
                            }
                            hold = Some(Instant::now() + Duration::from_secs(3600));
                        }
                        Command::Profile(mode) => {
                            profile(&mut s, &mode);
                            hold = Some(Instant::now() + Duration::from_secs(3600));
                        }
                        Command::Scan => {
                            s.controls = hardware::controls();
                            restoration_attempted = false;
                            let count = s.controls.len();
                            log(&mut s, format!("Rescan complete ({count} available)"));
                        }
                        Command::Diagnostics => {
                            s.diagnostics = hardware::diagnostics();
                            log(&mut s, "Diagnostic scan completed".into());
                        }
                        Command::Rules(new) => match save_rules(&new) {
                            Ok(()) => {
                                s.rules = new;
                                active.clear();
                                log(&mut s, "Automation saved".into());
                            }
                            Err(e) => log(&mut s, format!("Could not save rules: {e}")),
                        },
                        Command::Pause(p) => {
                            s.paused = p;
                            active.clear();
                            log(
                                &mut s,
                                if p {
                                    "Automation paused"
                                } else {
                                    "Automation resumed"
                                }
                                .into(),
                            );
                        }
                        Command::Smart(enabled, prepare) => {
                            s.smart.enabled = enabled;
                            s.smart.prepare = prepare;
                            if let Err(e) = s.smart.save(&smart_file) {
                                log(&mut s, e)
                            }
                            active.clear();
                        }
                        Command::PauseSmart(minutes) => {
                            hold = Some(
                                Instant::now() + Duration::from_secs(minutes.clamp(5, 240) * 60),
                            );
                            active.clear();
                        }
                        Command::ChargeBoost(hours) => {
                            if charging.is_some() {
                                log(&mut s, "End the existing charging window first".into());
                            } else if let Some(b) = Boost::new(&s.controls, hours) {
                                if let Err(e) = b.save(&boost_file) {
                                    log(&mut s, e)
                                } else if apply(&mut s, &b.id, &b.value) {
                                    charging = Some(b);
                                    restoration_attempted = false;
                                    active.clear();
                                } else {
                                    let _ = fs::remove_file(&boost_file);
                                }
                            } else {
                                log(&mut s, "A supported charge limit was not detected".into());
                            }
                        }
                        Command::EndBoost => {
                            if let Some(b) = charging.clone() {
                                if apply(&mut s, &b.id, &b.previous) {
                                    charging = None;
                                    let _ = fs::remove_file(&boost_file);
                                    active.clear();
                                } else {
                                    restoration_attempted = true;
                                }
                            }
                        }
                        Command::ResumeSmart => {
                            hold = None;
                            active.clear();
                        }
                        Command::ResetLearning => {
                            s.smart.samples = 0;
                            s.smart.average_minutes = 0.0;
                            model = Model::default();
                            if let Err(e) = s.smart.save(&smart_file) {
                                log(&mut s, e)
                            }
                        }
                        Command::Shutdown => break,
                    }
                    s.hold = smart::hold_label(hold);
                    s.boost = charging.as_ref().map(Boost::label).unwrap_or_default();
                    s.busy = false;
                    s.status = hardware::status();
                    publish(&s, &out, &ctx);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if last.elapsed() >= tick {
                last = Instant::now();
                s.status = hardware::status();
                let now_cpu = hardware::cpu_times();
                let sampled_cpu = now_cpu.zip(prev_cpu).and_then(|((i, t), (pi, pt))| {
                    let d = t.saturating_sub(pt);
                    if d == 0 {
                        None
                    } else {
                        Some((100 - (100 * i.saturating_sub(pi) / d).min(100)) as u8)
                    }
                });
                prev_cpu = now_cpu;
                if let Some(b) = charging.clone() {
                    if boost::now() >= b.deadline && !restoration_attempted {
                        restoration_attempted = true;
                        if apply(&mut s, &b.id, &b.previous) {
                            charging = None;
                            let _ = fs::remove_file(&boost_file);
                            active.clear();
                        }
                    }
                }
                s.boost = charging.as_ref().map(Boost::label).unwrap_or_default();
                let (smart_actions, insight, learned) = if s.smart.enabled {
                    model.update(&mut s.smart, &s.status, &s.controls)
                } else {
                    (
                        BTreeMap::new(),
                        Insight {
                            reason: "Smart Mode is disabled".into(),
                            cpu: sampled_cpu,
                            ..Insight::default()
                        },
                        false,
                    )
                };
                s.insight = insight;
                s.hold = smart::hold_label(hold);
                if learned {
                    if let Err(e) = s.smart.save(&smart_file) {
                        log(&mut s, e)
                    }
                }
                if !s.paused {
                    let procs =
                        if s.rules.iter().any(|r| {
                            r.enabled && matches!(r.trigger.as_str(), "process" | "absent")
                        }) {
                            hardware::processes()
                        } else {
                            vec![]
                        };
                    let mut wanted = rules::desired(&s.rules, &s.status, &procs);
                    if s.hold.is_empty() {
                        for (k, v) in smart_actions {
                            wanted.entry(k).or_insert(v);
                        }
                    }
                    if let Some(b) = charging.as_ref() {
                        if boost::now() < b.deadline {
                            wanted.insert(b.id.clone(), b.value.clone());
                        } else {
                            wanted.remove(&b.id);
                        }
                    }
                    for (id, v) in &wanted {
                        if active.get(id) != Some(v) {
                            if s.controls.iter().any(|c| c.id == id && c.value == *v) {
                                continue;
                            }
                            apply(&mut s, id, v);
                        }
                    }
                    active = wanted;
                }
                publish(&s, &out, &ctx);
            }
        }
    });
    (tx, updates)
}
