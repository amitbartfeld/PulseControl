#[cfg(windows)]
use crate::ecoguard::{AppGuardStatus, ProtectedApp, WhatsAppStatus};
use crate::{
    boost::{self, Boost},
    ecoguard::{self, RunningAppInfo},
    hardware::{self, BatteryTelemetry, Control, Status},
    rules::{self, Rule},
    smart::{self, Features, Insight, Model, Settings},
    tools::{self, AwakeController, AwakeMode, AwakeStatus, MemoryInfo, QuickAction},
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
    pub battery_health: BatteryTelemetry,
    pub memory: MemoryInfo,
    pub cpu_history: Vec<u8>,
    pub ram_history: Vec<u8>,
    pub logs: Vec<String>,
    pub diagnostics: Vec<String>,
    pub paused: bool,
    pub busy: bool,
    pub smart: Settings,
    pub insight: Insight,
    pub hold: String,
    pub boost: String,
    #[cfg(windows)]
    pub protected_apps: Vec<ProtectedApp>,
    #[cfg(windows)]
    pub app_guard_statuses: Vec<AppGuardStatus>,
    #[cfg(windows)]
    pub whatsapp_status: WhatsAppStatus,
    pub running_apps: Vec<RunningAppInfo>,
    pub awake: AwakeStatus,
    pub game_mode: Option<bool>,
    pub is_elevated: bool,
    pub last_notice: Option<(bool, String)>,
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
            battery_health: BatteryTelemetry::default(),
            memory: MemoryInfo::default(),
            cpu_history: vec![],
            ram_history: vec![],
            logs: vec![],
            diagnostics: vec![],
            paused: false,
            busy: true,
            smart: Settings::default(),
            insight: Insight::default(),
            hold: String::new(),
            boost: String::new(),
            #[cfg(windows)]
            protected_apps: vec![],
            #[cfg(windows)]
            app_guard_statuses: vec![],
            #[cfg(windows)]
            whatsapp_status: WhatsAppStatus::default(),
            running_apps: vec![],
            awake: AwakeStatus::default(),
            game_mode: None,
            is_elevated: ecoguard::is_elevated(),
            last_notice: None,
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
    Smart(Features),
    ResumeSmart,
    PauseSmart(u64),
    ChargeBoost(u64),
    EndBoost,
    ResetLearning,
    #[cfg(windows)]
    FixWhatsApp {
        restart: bool,
    },
    #[cfg(windows)]
    RevertWhatsApp,
    #[cfg(windows)]
    AddProtectedApp {
        app: ProtectedApp,
        apply_permanent: bool,
    },
    #[cfg(windows)]
    RemoveProtectedApp {
        name: String,
        remove_policy: bool,
    },
    #[cfg(windows)]
    ToggleAppLiveGuard {
        name: String,
        enabled: bool,
    },
    #[cfg(windows)]
    ApplyAppPermanentPolicy(String),
    #[cfg(windows)]
    RemoveAppPermanentPolicy(String),
    #[cfg(windows)]
    RefreshAppGuard,
    SetAwake(AwakeMode, Option<u64>),
    TrimMemory,
    SetGameMode(bool),
    RunQuickAction(QuickAction),
    ApplyScene(String),
    ClearNotice,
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
    if s.logs.len() >= 120 {
        s.logs.remove(0);
    }
    s.logs.push(msg);
}

fn notice(s: &mut Snapshot, is_err: bool, msg: impl Into<String>) {
    let msg = msg.into();
    log(s, msg.clone());
    s.last_notice = Some((is_err, msg));
}

fn push_sample(history: &mut Vec<u8>, value: u8) {
    if history.len() >= 40 {
        history.remove(0);
    }
    history.push(value);
}

fn apply(s: &mut Snapshot, id: &str, v: &str) -> bool {
    let Some(c) = s.controls.iter().find(|c| c.id == id) else {
        log(s, format!("{id}: not available"));
        return false;
    };
    let valid_range = match id {
        "brightness" => v.parse::<u8>().is_ok_and(|n| (5..=100).contains(&n)),
        "keyboard" => v.parse::<u8>().is_ok_and(|n| n <= 100),
        _ => c.options.iter().any(|x| x == v),
    };
    if !valid_range {
        log(s, format!("{id}: unsupported option {v}"));
        return false;
    }
    let label = c.label;
    match hardware::set(id, v) {
        Ok(()) => {
            if let Some(c) = s.controls.iter_mut().find(|c| c.id == id) {
                c.value = v.into();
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

fn profile(s: &mut Snapshot, mode: &str) -> bool {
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
            if apply(s, id, &v) {
                count += 1;
            }
        }
    }
    if count == 0 {
        log(s, "No compatible power or thermal profile detected".into());
        false
    } else {
        true
    }
}

fn save_rules(rules: &[Rule]) -> Result<(), String> {
    let path = config();
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let text = rules.iter().map(Rule::line).collect::<Vec<_>>().join("\n");
    fs::write(path, text).map_err(|e| e.to_string())
}

fn refresh_guard(s: &mut Snapshot) {
    #[cfg(windows)]
    {
        let (wa, statuses) = ecoguard::inspect_all(&s.protected_apps);
        s.whatsapp_status = wa;
        s.app_guard_statuses = statuses;
    }
    s.running_apps = ecoguard::running_apps();
}

fn publish(s: &Snapshot, tx: &Sender<Snapshot>, ctx: &eframe::egui::Context) {
    let _ = tx.send(s.clone());
    ctx.request_repaint();
}

fn sample_cpu(prev: Option<(u64, u64)>, now: Option<(u64, u64)>) -> Option<u8> {
    now.zip(prev).and_then(|((i, t), (pi, pt))| {
        let d = t.saturating_sub(pt);
        if d == 0 {
            None
        } else {
            Some((100 - (100 * i.saturating_sub(pi) / d).min(100)) as u8)
        }
    })
}

pub fn start(ctx: eframe::egui::Context) -> (Sender<Command>, Receiver<Snapshot>) {
    let (tx, rx) = mpsc::channel();
    let (out, updates) = mpsc::channel();
    thread::spawn(move || {
        let mut s = Snapshot::initial();
        let rules_path = config();
        s.rules = rules::load(&rules_path);
        let smart_file = rules_path.with_file_name("smart.tsv");
        s.smart = Settings::load(&smart_file);
        #[cfg(windows)]
        let guard_file = rules_path.with_file_name("app_guard.tsv");
        #[cfg(windows)]
        {
            s.protected_apps = ecoguard::load(&guard_file);
        }
        let boost_file = rules_path.with_file_name("boost.tsv");
        let mut charging = Boost::load(&boost_file);
        let mut model = Model::default();
        let mut awake_ctrl = AwakeController::new();
        let mut hold: Option<Instant> = None;
        let mut restoration_attempted = false;

        let mut prev_cpu = hardware::cpu_times();
        s.status = hardware::status();
        s.battery_health = hardware::battery_telemetry();
        s.memory = tools::memory_info();
        push_sample(&mut s.ram_history, s.memory.percent);
        s.game_mode = tools::game_mode();
        s.awake = awake_ctrl.status();
        refresh_guard(&mut s);
        publish(&s, &out, &ctx);

        s.controls = hardware::controls();
        let now_cpu = hardware::cpu_times();
        if let Some(c) = sample_cpu(prev_cpu, now_cpu) {
            s.insight.cpu = Some(c);
            push_sample(&mut s.cpu_history, c);
        }
        prev_cpu = now_cpu;
        s.boost = charging.as_ref().map(Boost::label).unwrap_or_default();
        s.busy = false;
        let count = s.controls.len();
        log(&mut s, format!("Detected {count} hardware controls"));
        publish(&s, &out, &ctx);

        let mut active = BTreeMap::new();
        let mut last = Instant::now() - Duration::from_secs(20);
        loop {
            let rules_active = !s.paused && s.rules.iter().any(|r| r.enabled);
            #[cfg(windows)]
            let live_guard_active = s.protected_apps.iter().any(|a| a.live_guard);
            #[cfg(not(windows))]
            let live_guard_active = false;
            let awake_timed = s.awake.deadline.is_some();
            let tick = if rules_active || live_guard_active || awake_timed {
                Duration::from_secs(5)
            } else if s.smart.any_active() {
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
                            if matches!(
                                id.as_str(),
                                "power" | "thermal" | "charge" | "limit" | "refresh_rate"
                            ) {
                                hold = Some(Instant::now() + Duration::from_secs(3600));
                            }
                        }
                        Command::Profile(mode) => {
                            profile(&mut s, &mode);
                            hold = Some(Instant::now() + Duration::from_secs(3600));
                        }
                        Command::Scan => {
                            s.controls = hardware::controls();
                            s.battery_health = hardware::battery_telemetry();
                            s.memory = tools::memory_info();
                            s.game_mode = tools::game_mode();
                            refresh_guard(&mut s);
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
                                notice(&mut s, false, "Automation rules saved.");
                            }
                            Err(e) => notice(&mut s, true, format!("Could not save rules: {e}")),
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
                        Command::Smart(features) => {
                            s.smart.set_features(features);
                            if let Err(e) = s.smart.save(&smart_file) {
                                notice(&mut s, true, e);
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
                                notice(&mut s, true, "End the existing charging window first.");
                            } else if let Some(b) = Boost::new(&s.controls, hours) {
                                if let Err(e) = b.save(&boost_file) {
                                    notice(&mut s, true, e);
                                } else if apply(&mut s, &b.id, &b.value) {
                                    charging = Some(b);
                                    restoration_attempted = false;
                                    active.clear();
                                    notice(
                                        &mut s,
                                        false,
                                        format!("Full charge window started for {hours}h."),
                                    );
                                } else {
                                    let _ = fs::remove_file(&boost_file);
                                }
                            } else {
                                notice(&mut s, true, "A supported charge limit was not detected.");
                            }
                        }
                        Command::EndBoost => {
                            if let Some(b) = charging.clone() {
                                if apply(&mut s, &b.id, &b.previous) {
                                    charging = None;
                                    let _ = fs::remove_file(&boost_file);
                                    active.clear();
                                    notice(&mut s, false, "Charge limit restored.");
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
                                notice(&mut s, true, e);
                            } else {
                                notice(&mut s, false, "Cleared learned charging history.");
                            }
                        }
                        #[cfg(windows)]
                        Command::FixWhatsApp { restart } => {
                            let wa = ecoguard::whatsapp_app();
                            if let Some(existing) = s.protected_apps.iter_mut().find(|a| {
                                a.package_pattern.eq_ignore_ascii_case("whatsapp")
                                    || a.name.eq_ignore_ascii_case("WhatsApp Desktop")
                            }) {
                                *existing = wa.clone();
                            } else {
                                s.protected_apps.insert(0, wa.clone());
                            }
                            let _ = ecoguard::save(&guard_file, &s.protected_apps);
                            match ecoguard::apply_permanent_app(&wa, restart) {
                                Ok(msg) => notice(&mut s, false, msg),
                                Err(e) => {
                                    if let Some(existing) = s.protected_apps.iter_mut().find(|a| {
                                        a.package_pattern.eq_ignore_ascii_case("whatsapp")
                                    }) {
                                        existing.permanent_policy = false;
                                    }
                                    let _ = ecoguard::save(&guard_file, &s.protected_apps);
                                    notice(&mut s, true, e);
                                }
                            }
                            refresh_guard(&mut s);
                        }
                        #[cfg(windows)]
                        Command::RevertWhatsApp => {
                            let wa = ecoguard::whatsapp_app();
                            let other_wv = s.protected_apps.iter().any(|a| {
                                !a.package_pattern.eq_ignore_ascii_case("whatsapp")
                                    && a.include_webview2
                                    && a.permanent_policy
                            });
                            match ecoguard::remove_permanent_app(&wa, !other_wv) {
                                Ok(msg) => {
                                    s.protected_apps.retain(|a| {
                                        !a.package_pattern.eq_ignore_ascii_case("whatsapp")
                                            && !a.name.eq_ignore_ascii_case("WhatsApp Desktop")
                                    });
                                    let _ = ecoguard::save(&guard_file, &s.protected_apps);
                                    notice(&mut s, false, msg);
                                }
                                Err(e) => notice(&mut s, true, e),
                            }
                            refresh_guard(&mut s);
                        }
                        #[cfg(windows)]
                        Command::AddProtectedApp {
                            mut app,
                            apply_permanent,
                        } => {
                            if app.executables.is_empty() {
                                notice(&mut s, true, "Enter at least one valid executable name.");
                            } else {
                                app.permanent_policy = apply_permanent;
                                if let Some(idx) = s
                                    .protected_apps
                                    .iter()
                                    .position(|a| a.name.eq_ignore_ascii_case(&app.name))
                                {
                                    s.protected_apps[idx] = app.clone();
                                } else {
                                    s.protected_apps.push(app.clone());
                                }
                                if let Err(e) = ecoguard::save(&guard_file, &s.protected_apps) {
                                    notice(&mut s, true, e);
                                } else {
                                    if app.live_guard {
                                        ecoguard::clear_live_throttling(std::slice::from_ref(&app));
                                    }
                                    if apply_permanent {
                                        match ecoguard::apply_permanent_app(&app, false) {
                                            Ok(msg) => notice(&mut s, false, msg),
                                            Err(e) => {
                                                if let Some(a) =
                                                    s.protected_apps.iter_mut().find(|a| {
                                                        a.name.eq_ignore_ascii_case(&app.name)
                                                    })
                                                {
                                                    a.permanent_policy = false;
                                                }
                                                let _ =
                                                    ecoguard::save(&guard_file, &s.protected_apps);
                                                notice(&mut s, true, e);
                                            }
                                        }
                                    } else {
                                        notice(
                                            &mut s,
                                            false,
                                            format!(
                                                "Added {} to Efficiency Mode exemptions.",
                                                app.name
                                            ),
                                        );
                                    }
                                }
                                refresh_guard(&mut s);
                            }
                        }
                        #[cfg(windows)]
                        Command::RemoveProtectedApp {
                            name,
                            remove_policy,
                        } => {
                            if let Some(app) = s
                                .protected_apps
                                .iter()
                                .find(|a| a.name.eq_ignore_ascii_case(&name))
                                .cloned()
                            {
                                if remove_policy && app.permanent_policy {
                                    let other_wv = s.protected_apps.iter().any(|a| {
                                        !a.name.eq_ignore_ascii_case(&name)
                                            && a.include_webview2
                                            && a.permanent_policy
                                    });
                                    if let Err(e) = ecoguard::remove_permanent_app(
                                        &app,
                                        app.include_webview2 && !other_wv,
                                    ) {
                                        notice(&mut s, true, e);
                                    }
                                }
                                s.protected_apps
                                    .retain(|a| !a.name.eq_ignore_ascii_case(&name));
                                let _ = ecoguard::save(&guard_file, &s.protected_apps);
                                notice(
                                    &mut s,
                                    false,
                                    format!(
                                        "Removed {} from Efficiency Mode exemptions.",
                                        app.name
                                    ),
                                );
                                refresh_guard(&mut s);
                            }
                        }
                        #[cfg(windows)]
                        Command::ToggleAppLiveGuard { name, enabled } => {
                            if let Some(app) = s
                                .protected_apps
                                .iter_mut()
                                .find(|a| a.name.eq_ignore_ascii_case(&name))
                            {
                                app.live_guard = enabled;
                            }
                            let _ = ecoguard::save(&guard_file, &s.protected_apps);
                            if enabled {
                                ecoguard::clear_live_throttling(&s.protected_apps);
                            }
                            refresh_guard(&mut s);
                        }
                        #[cfg(windows)]
                        Command::ApplyAppPermanentPolicy(name) => {
                            if let Some(app) = s
                                .protected_apps
                                .iter()
                                .find(|a| a.name.eq_ignore_ascii_case(&name))
                                .cloned()
                            {
                                match ecoguard::apply_permanent_app(&app, false) {
                                    Ok(msg) => {
                                        if let Some(a) = s
                                            .protected_apps
                                            .iter_mut()
                                            .find(|a| a.name.eq_ignore_ascii_case(&name))
                                        {
                                            a.permanent_policy = true;
                                        }
                                        let _ = ecoguard::save(&guard_file, &s.protected_apps);
                                        notice(&mut s, false, msg);
                                    }
                                    Err(e) => notice(&mut s, true, e),
                                }
                                refresh_guard(&mut s);
                            }
                        }
                        #[cfg(windows)]
                        Command::RemoveAppPermanentPolicy(name) => {
                            if let Some(app) = s
                                .protected_apps
                                .iter()
                                .find(|a| a.name.eq_ignore_ascii_case(&name))
                                .cloned()
                            {
                                let other_wv = s.protected_apps.iter().any(|a| {
                                    !a.name.eq_ignore_ascii_case(&name)
                                        && a.include_webview2
                                        && a.permanent_policy
                                });
                                match ecoguard::remove_permanent_app(
                                    &app,
                                    app.include_webview2 && !other_wv,
                                ) {
                                    Ok(msg) => {
                                        if let Some(a) = s
                                            .protected_apps
                                            .iter_mut()
                                            .find(|a| a.name.eq_ignore_ascii_case(&name))
                                        {
                                            a.permanent_policy = false;
                                        }
                                        let _ = ecoguard::save(&guard_file, &s.protected_apps);
                                        notice(&mut s, false, msg);
                                    }
                                    Err(e) => notice(&mut s, true, e),
                                }
                                refresh_guard(&mut s);
                            }
                        }
                        #[cfg(windows)]
                        Command::RefreshAppGuard => {
                            refresh_guard(&mut s);
                        }
                        Command::SetAwake(mode, mins) => {
                            awake_ctrl.set(mode, mins);
                            s.awake = awake_ctrl.status();
                            let msg = format!("Keep Awake: {}", s.awake.label);
                            notice(&mut s, false, msg);
                        }
                        Command::TrimMemory => match tools::trim_memory() {
                            Ok(res) => {
                                s.memory = tools::memory_info();
                                push_sample(&mut s.ram_history, s.memory.percent);
                                let msg = if res.trimmed_processes > 0 {
                                    if res.freed_mb > 0 {
                                        format!(
                                            "Trimmed {} processes · freed ~{} MB ({} MB available).",
                                            res.trimmed_processes,
                                            res.freed_mb,
                                            res.available_after_mb
                                        )
                                    } else {
                                        format!(
                                            "Trimmed {} processes ({} MB available).",
                                            res.trimmed_processes, res.available_after_mb
                                        )
                                    }
                                } else {
                                    res.message
                                };
                                notice(&mut s, false, msg);
                            }
                            Err(e) => notice(&mut s, true, e),
                        },
                        Command::SetGameMode(on) => match tools::set_game_mode(on) {
                            Ok(()) => {
                                s.game_mode = Some(on);
                                notice(
                                    &mut s,
                                    false,
                                    format!(
                                        "Windows Game Mode {}.",
                                        if on { "enabled" } else { "disabled" }
                                    ),
                                );
                            }
                            Err(e) => notice(&mut s, true, e),
                        },
                        Command::RunQuickAction(action) => match tools::run_quick_action(action) {
                            Ok(msg) => notice(&mut s, false, msg),
                            Err(e) => notice(&mut s, true, e),
                        },
                        Command::ApplyScene(scene) => {
                            let mut applied = Vec::new();
                            match scene.as_str() {
                                "desk" => {
                                    if profile(&mut s, "balanced") {
                                        applied.push("Balanced");
                                        hold = Some(Instant::now() + Duration::from_secs(3600));
                                    }
                                    if s.controls.iter().any(|c| c.id == "charge") {
                                        if apply(&mut s, "charge", "conservation") {
                                            applied.push("Conservation charge");
                                        }
                                    } else if s.controls.iter().any(|c| c.id == "limit")
                                        && apply(&mut s, "limit", "80")
                                    {
                                        applied.push("80% limit");
                                    }
                                    awake_ctrl.set(AwakeMode::Off, None);
                                    s.awake = awake_ctrl.status();
                                }
                                "battery_saver" => {
                                    if profile(&mut s, "quiet") {
                                        applied.push("Quiet");
                                        hold = Some(Instant::now() + Duration::from_secs(3600));
                                    }
                                    if s.controls.iter().any(|c| c.id == "brightness")
                                        && apply(&mut s, "brightness", "40")
                                    {
                                        applied.push("40% brightness");
                                    }
                                    if let Some(min_hz) = s
                                        .controls
                                        .iter()
                                        .find(|c| c.id == "refresh_rate")
                                        .and_then(|c| c.options.first().cloned())
                                    {
                                        if apply(&mut s, "refresh_rate", &min_hz) {
                                            applied.push("Low refresh rate");
                                        }
                                    }
                                    awake_ctrl.set(AwakeMode::Off, None);
                                    s.awake = awake_ctrl.status();
                                }
                                "presentation" => {
                                    if profile(&mut s, "balanced") {
                                        applied.push("Balanced");
                                        hold = Some(Instant::now() + Duration::from_secs(3600));
                                    }
                                    if s.controls.iter().any(|c| c.id == "brightness")
                                        && apply(&mut s, "brightness", "85")
                                    {
                                        applied.push("85% brightness");
                                    }
                                    awake_ctrl.set(AwakeMode::KeepDisplayOn, Some(120));
                                    s.awake = awake_ctrl.status();
                                    applied.push("Keep Display On (2h)");
                                }
                                "heavy_work" => {
                                    if profile(&mut s, "performance") {
                                        applied.push("Performance");
                                        hold = Some(Instant::now() + Duration::from_secs(3600));
                                    }
                                    if let Some(max_hz) = s
                                        .controls
                                        .iter()
                                        .find(|c| c.id == "refresh_rate")
                                        .and_then(|c| c.options.last().cloned())
                                    {
                                        if apply(&mut s, "refresh_rate", &max_hz) {
                                            applied.push("Max refresh rate");
                                        }
                                    }
                                    #[cfg(windows)]
                                    {
                                        let cleared =
                                            ecoguard::clear_live_throttling(&s.protected_apps);
                                        if cleared > 0 {
                                            applied.push("Efficiency Mode cleared");
                                        }
                                    }
                                }
                                _ => {}
                            }
                            if applied.is_empty() {
                                notice(
                                    &mut s,
                                    false,
                                    "Scene applied (no supported controls changed).",
                                );
                            } else {
                                notice(
                                    &mut s,
                                    false,
                                    format!("Scene applied: {}", applied.join(" · ")),
                                );
                            }
                        }
                        Command::ClearNotice => {
                            s.last_notice = None;
                        }
                        Command::Shutdown => break,
                    }
                    s.hold = smart::hold_label(hold);
                    s.boost = charging.as_ref().map(Boost::label).unwrap_or_default();
                    s.busy = false;
                    s.status = hardware::status();
                    s.battery_health = hardware::battery_telemetry();
                    s.memory = tools::memory_info();
                    publish(&s, &out, &ctx);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if last.elapsed() >= tick {
                last = Instant::now();
                s.status = hardware::status();
                s.battery_health = hardware::battery_telemetry();
                s.memory = tools::memory_info();
                push_sample(&mut s.ram_history, s.memory.percent);

                if awake_ctrl.tick() {
                    log(&mut s, "Keep Awake timer expired".into());
                }
                s.awake = awake_ctrl.status();

                #[cfg(windows)]
                if s.protected_apps.iter().any(|a| a.live_guard) {
                    ecoguard::clear_live_throttling(&s.protected_apps);
                }
                refresh_guard(&mut s);

                let now_cpu = hardware::cpu_times();
                let sampled_cpu = sample_cpu(prev_cpu, now_cpu);
                prev_cpu = now_cpu;
                if let Some(c) = sampled_cpu {
                    push_sample(&mut s.cpu_history, c);
                }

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
                let (smart_actions, mut insight, learned) = if s.smart.enabled {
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
                if insight.cpu.is_none() {
                    insight.cpu = sampled_cpu;
                }
                s.insight = insight;
                s.hold = smart::hold_label(hold);
                if learned {
                    if let Err(e) = s.smart.save(&smart_file) {
                        log(&mut s, e);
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
