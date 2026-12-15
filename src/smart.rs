use crate::hardware::{self, Control, Status};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
/// Which parts of the system Smart Mode is allowed to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Features {
    /// Master switch. When off, Smart Mode changes nothing.
    pub enabled: bool,
    /// Quiet on battery, Balanced on AC, Performance under sustained AC load.
    pub power: bool,
    /// Conservation mode (or an 80% limit) during long AC sessions.
    pub battery: bool,
    /// Charge to full shortly before the learned unplug time. Needs `battery`.
    pub prepare: bool,
    /// Lowest refresh rate on battery, highest on AC.
    pub display: bool,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub prepare: bool,
    pub power: bool,
    pub battery: bool,
    pub display: bool,
    pub samples: u32,
    pub average_minutes: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            prepare: false,
            power: true,
            battery: true,
            display: false,
            samples: 0,
            average_minutes: 0.0,
        }
    }
}
impl Settings {
    pub fn features(&self) -> Features {
        Features {
            enabled: self.enabled,
            power: self.power,
            battery: self.battery,
            prepare: self.prepare,
            display: self.display,
        }
    }
    pub fn set_features(&mut self, f: Features) {
        self.enabled = f.enabled;
        self.power = f.power;
        self.battery = f.battery;
        self.prepare = f.prepare;
        self.display = f.display;
    }
    /// True when Smart Mode is on and at least one feature may act.
    pub fn any_active(&self) -> bool {
        self.enabled && (self.power || self.battery || self.display)
    }
    pub fn load(p: &PathBuf) -> Self {
        let Ok(raw) = fs::read_to_string(p) else {
            return Self::default();
        };
        let v: Vec<_> = raw.trim().split('\t').collect();
        // 4 fields: legacy (<= 0.6) file without per-feature switches.
        if v.len() != 4 && v.len() != 7 {
            return Self::default();
        }
        let average = v[3].parse::<f64>().unwrap_or(0.0);
        let flag = |i: usize, default: bool| v.get(i).map(|x| *x == "1").unwrap_or(default);
        Self {
            enabled: v[0] == "1",
            prepare: v[1] == "1",
            samples: v[2].parse().unwrap_or(0),
            average_minutes: if average.is_finite() {
                average.clamp(0.0, 10080.0)
            } else {
                0.0
            },
            power: flag(4, true),
            battery: flag(5, true),
            display: flag(6, false),
        }
    }
    pub fn save(&self, p: &PathBuf) -> Result<(), String> {
        if let Some(d) = p.parent() {
            fs::create_dir_all(d).map_err(|e| e.to_string())?
        }
        fs::write(
            p,
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                self.enabled as u8,
                self.prepare as u8,
                self.samples,
                self.average_minutes,
                self.power as u8,
                self.battery as u8,
                self.display as u8
            ),
        )
        .map_err(|e| e.to_string())
    }
}
#[derive(Default)]
pub struct Model {
    last_ac: Option<bool>,
    connected: Option<Instant>,
    complete_session: bool,
    previous_cpu: Option<(u64, u64)>,
    high_ticks: u8,
    low_ticks: u8,
    high: bool,
}
#[derive(Clone, Default)]
pub struct Insight {
    pub reason: String,
    pub cpu: Option<u8>,
    pub connected_minutes: Option<u64>,
}
impl Model {
    pub fn update(
        &mut self,
        settings: &mut Settings,
        status: &Status,
        controls: &[Control],
    ) -> (BTreeMap<String, String>, Insight, bool) {
        let mut learned = false;
        let now = Instant::now();
        if status.ac == Some(true) && self.last_ac != Some(true) {
            self.connected = Some(now);
            self.complete_session = self.last_ac == Some(false)
        } else if status.ac == Some(false) && self.last_ac == Some(true) {
            if self.complete_session {
                if let Some(start) = self.connected {
                    let m = start.elapsed().as_secs_f64() / 60.0;
                    if (15.0..=10080.0).contains(&m) {
                        settings.average_minutes = if settings.samples == 0 {
                            m
                        } else {
                            settings.average_minutes * 0.8 + m * 0.2
                        };
                        settings.samples = settings.samples.saturating_add(1);
                        learned = true;
                    }
                }
            }
            self.connected = None;
            self.complete_session = false;
        }
        if status.ac.is_some() {
            self.last_ac = status.ac
        }
        let mut cpu = None;
        if let Some((idle, total)) = hardware::cpu_times() {
            if let Some((pi, pt)) = self.previous_cpu {
                let d = total.saturating_sub(pt);
                let i = idle.saturating_sub(pi);
                if d > 0 {
                    let load = (100 - (100 * i / d).min(100)) as u8;
                    cpu = Some(load);
                    if load >= 75 {
                        self.high_ticks = self.high_ticks.saturating_add(1);
                        self.low_ticks = 0
                    } else if load <= 35 {
                        self.low_ticks = self.low_ticks.saturating_add(1);
                        self.high_ticks = 0
                    } else {
                        self.high_ticks = 0;
                        self.low_ticks = 0
                    }
                    if self.high_ticks >= 3 {
                        self.high = true
                    }
                    if self.low_ticks >= 3 {
                        self.high = false
                    }
                }
            }
            self.previous_cpu = Some((idle, total));
        }
        let minutes = self.connected.map(|i| i.elapsed().as_secs() / 60);
        let mut insight = Insight {
            reason: "Smart Mode is disabled".into(),
            cpu,
            connected_minutes: minutes,
        };
        let mut out = BTreeMap::new();
        if !settings.enabled {
            return (out, insight, learned);
        }
        if !(settings.power || settings.battery || settings.display) {
            insight.reason = "Smart Mode is on, but every feature is switched off".into();
            return (out, insight, learned);
        }
        let can = |id: &str, val: &str| {
            controls
                .iter()
                .any(|c| c.id == id && c.options.iter().any(|v| v == val))
        };
        let refresh = |highest: bool| {
            controls
                .iter()
                .find(|c| c.id == "refresh_rate")
                .and_then(|c| {
                    let it = c
                        .options
                        .iter()
                        .filter_map(|o| o.parse::<u32>().ok().map(|n| (n, o)));
                    if highest {
                        it.max_by_key(|(n, _)| *n)
                    } else {
                        it.min_by_key(|(n, _)| *n)
                    }
                })
                .map(|(_, o)| o.clone())
        };
        let mut parts: Vec<String> = vec![];
        if status.ac == Some(false) {
            parts.push("On battery".into());
            if settings.power {
                if can("power", "quiet") {
                    out.insert("power".into(), "quiet".into());
                } else if can("thermal", "low-power") {
                    out.insert("thermal".into(), "low-power".into());
                } else if can("thermal", "quiet") {
                    out.insert("thermal".into(), "quiet".into());
                }
                parts.push("quiet profile to stretch runtime".into());
            }
            if settings.display {
                if let Some(hz) = refresh(false) {
                    parts.push(format!("{hz} Hz display"));
                    out.insert("refresh_rate".into(), hz);
                }
            }
        } else if status.ac == Some(true) {
            parts.push("Plugged in".into());
            if settings.power {
                let mode = if self.high { "performance" } else { "balanced" };
                if can("power", mode) {
                    out.insert("power".into(), mode.into());
                } else if can("thermal", "balanced") {
                    out.insert("thermal".into(), "balanced".into());
                }
                parts.push(
                    if self.high {
                        "performance for sustained load"
                    } else {
                        "balanced profile"
                    }
                    .into(),
                );
            }
            if settings.battery {
                let ready = settings.prepare
                    && settings.samples >= 3
                    && settings.average_minutes >= 90.0
                    && minutes.is_some_and(|m| {
                        m as f64 >= settings.average_minutes - 60.0
                            && (m as f64) <= settings.average_minutes + 30.0
                    });
                if ready {
                    if can("charge", "normal") {
                        out.insert("charge".into(), "normal".into());
                        parts.push("charging to full before your usual unplug time".into());
                    } else if can("limit", "100") {
                        out.insert("limit".into(), "100".into());
                        parts.push("charging to full before your usual unplug time".into());
                    }
                } else if minutes.is_some_and(|m| m >= 15)
                    && status.battery.is_some_and(|n| n >= 50)
                {
                    if can("charge", "conservation") {
                        out.insert("charge".into(), "conservation".into());
                        parts.push("holding charge to protect the battery".into());
                    } else if can("limit", "80") {
                        out.insert("limit".into(), "80".into());
                        parts.push("charge limited to 80%".into());
                    }
                }
            }
            if settings.display {
                if let Some(hz) = refresh(true) {
                    parts.push(format!("{hz} Hz display"));
                    out.insert("refresh_rate".into(), hz);
                }
            }
        } else {
            parts.push("Waiting for power-source telemetry".into());
        }
        insight.reason = parts.join(" · ");
        (out, insight, learned)
    }
}
pub fn hold_label(until: Option<Instant>) -> String {
    until
        .and_then(|x| x.checked_duration_since(Instant::now()))
        .filter(|d| *d > Duration::ZERO)
        .map(|d| format!("Manual override · {} min", d.as_secs() / 60 + 1))
        .unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_opt_in() {
        assert!(!Settings::default().enabled);
        assert!(!Settings::default().prepare);
    }
    #[test]
    fn missing_power_no_actions() {
        let (mut m, mut s) = (
            Model::default(),
            Settings {
                enabled: true,
                ..Settings::default()
            },
        );
        let st = Status {
            ac: None,
            battery: None,
            model: "".into(),
        };
        assert!(m.update(&mut s, &st, &[]).0.is_empty())
    }
    #[test]
    fn learns_complete_sessions() {
        let mut m = Model {
            last_ac: Some(true),
            connected: Some(Instant::now() - Duration::from_secs(3600)),
            complete_session: true,
            ..Model::default()
        };
        let mut s = Settings {
            enabled: true,
            ..Settings::default()
        };
        let st = Status {
            ac: Some(false),
            battery: Some(70),
            model: String::new(),
        };
        assert!(m.update(&mut s, &st, &[]).2);
        assert_eq!(s.samples, 1);
        assert!((s.average_minutes - 60.0).abs() < 1.0);
    }
    #[test]
    fn legacy_file_keeps_power_and_battery() {
        let dir = std::env::temp_dir().join(format!("pc_smart_{}", std::process::id()));
        let p = dir.join("smart.tsv");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&p, "1\t1\t5\t120").unwrap();
        let s = Settings::load(&p);
        assert!(s.enabled && s.prepare && s.power && s.battery && !s.display);
        let mut s2 = s.clone();
        s2.battery = false;
        s2.display = true;
        s2.save(&p).unwrap();
        let s3 = Settings::load(&p);
        assert!(!s3.battery && s3.display && s3.power && s3.samples == 5);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn battery_feature_off_leaves_charging_alone() {
        let mut m = Model {
            last_ac: Some(true),
            connected: Some(Instant::now() - Duration::from_secs(1200)),
            ..Model::default()
        };
        let mut s = Settings {
            enabled: true,
            battery: false,
            ..Settings::default()
        };
        let st = Status {
            ac: Some(true),
            battery: Some(70),
            model: String::new(),
        };
        let c = Control {
            id: "charge",
            label: "Charging",
            value: "normal".into(),
            options: vec!["normal".into(), "conservation".into()],
            detail: "",
        };
        assert!(m.update(&mut s, &st, &[c]).0.get("charge").is_none());
    }
    #[test]
    fn display_feature_picks_lowest_on_battery() {
        let mut m = Model::default();
        let mut s = Settings {
            enabled: true,
            power: false,
            display: true,
            ..Settings::default()
        };
        let st = Status {
            ac: Some(false),
            battery: Some(70),
            model: String::new(),
        };
        let c = Control {
            id: "refresh_rate",
            label: "Refresh",
            value: "120".into(),
            options: vec!["120".into(), "60".into(), "90".into()],
            detail: "",
        };
        assert_eq!(
            m.update(&mut s, &st, &[c])
                .0
                .get("refresh_rate")
                .map(String::as_str),
            Some("60")
        );
    }
    #[test]
    fn conservation_only_if_detected() {
        let mut m = Model {
            last_ac: Some(true),
            connected: Some(Instant::now() - Duration::from_secs(1200)),
            ..Model::default()
        };
        let mut s = Settings {
            enabled: true,
            ..Settings::default()
        };
        let st = Status {
            ac: Some(true),
            battery: Some(70),
            model: String::new(),
        };
        let c = Control {
            id: "charge",
            label: "Charging",
            value: "normal".into(),
            options: vec!["normal".into(), "conservation".into()],
            detail: "",
        };
        assert_eq!(
            m.update(&mut s, &st, &[c])
                .0
                .get("charge")
                .map(String::as_str),
            Some("conservation")
        );
    }
}
