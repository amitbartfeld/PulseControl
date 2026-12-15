use crate::hardware::{self, Control, Status};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub prepare: bool,
    pub samples: u32,
    pub average_minutes: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            prepare: false,
            samples: 0,
            average_minutes: 0.0,
        }
    }
}
impl Settings {
    pub fn load(p: &PathBuf) -> Self {
        let Ok(raw) = fs::read_to_string(p) else {
            return Self::default();
        };
        let v: Vec<_> = raw.trim().split('\t').collect();
        if v.len() != 4 {
            return Self::default();
        }
        let average = v[3].parse::<f64>().unwrap_or(0.0);
        Self {
            enabled: v[0] == "1",
            prepare: v[1] == "1",
            samples: v[2].parse().unwrap_or(0),
            average_minutes: if average.is_finite() {
                average.clamp(0.0, 10080.0)
            } else {
                0.0
            },
        }
    }
    pub fn save(&self, p: &PathBuf) -> Result<(), String> {
        if let Some(d) = p.parent() {
            fs::create_dir_all(d).map_err(|e| e.to_string())?
        }
        fs::write(
            p,
            format!(
                "{}\t{}\t{}\t{}",
                self.enabled as u8, self.prepare as u8, self.samples, self.average_minutes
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
        let can = |id: &str, val: &str| {
            controls
                .iter()
                .any(|c| c.id == id && c.options.iter().any(|v| v == val))
        };
        if status.ac == Some(false) {
            insight.reason = "On battery: favor efficiency".into();
            if can("power", "quiet") {
                out.insert("power".into(), "quiet".into());
            } else if can("thermal", "low-power") {
                out.insert("thermal".into(), "low-power".into());
            } else if can("thermal", "quiet") {
                out.insert("thermal".into(), "quiet".into());
            }
        } else if status.ac == Some(true) {
            let mode = if self.high { "performance" } else { "balanced" };
            if can("power", mode) {
                out.insert("power".into(), mode.into());
            } else if can("thermal", "balanced") {
                out.insert("thermal".into(), "balanced".into());
            }
            insight.reason = if self.high {
                "Sustained CPU load on AC: performance"
            } else {
                "Connected to AC: balanced"
            }
            .into();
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
                    insight
                        .reason
                        .push_str(" · preparing for typical unplug time");
                } else if can("limit", "100") {
                    out.insert("limit".into(), "100".into());
                    insight
                        .reason
                        .push_str(" · preparing for typical unplug time");
                }
            } else if minutes.is_some_and(|m| m >= 15) && status.battery.is_some_and(|n| n >= 50) {
                if can("charge", "conservation") {
                    out.insert("charge".into(), "conservation".into());
                    insight
                        .reason
                        .push_str(" · protecting battery during extended AC use");
                } else if can("limit", "80") {
                    out.insert("limit".into(), "80".into());
                    insight.reason.push_str(" · battery limit 80%");
                }
            }
        } else {
            insight.reason = "Waiting for power-source telemetry".into()
        }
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
