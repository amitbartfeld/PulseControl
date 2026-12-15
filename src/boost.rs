use crate::hardware::Control;
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Debug)]
pub struct Boost {
    pub id: String,
    pub previous: String,
    pub value: String,
    pub deadline: u64,
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Boost {
    pub fn new(controls: &[Control], hours: u64) -> Option<Self> {
        let (c, target) = controls
            .iter()
            .find(|c| c.id == "charge" && c.options.iter().any(|v| v == "normal"))
            .map(|c| (c, "normal"))
            .or_else(|| {
                controls
                    .iter()
                    .find(|c| c.id == "limit" && c.options.iter().any(|v| v == "100"))
                    .map(|c| (c, "100"))
            })?;
        if !c.options.contains(&c.value) {
            return None;
        }
        Some(Self {
            id: c.id.into(),
            previous: c.value.clone(),
            value: target.into(),
            deadline: now() + hours.clamp(1, 4) * 3600,
        })
    }
    pub fn load(p: &Path) -> Option<Self> {
        let s = fs::read_to_string(p).ok()?;
        let v: Vec<_> = s.trim().split('\t').collect();
        if v.len() != 4 || !matches!(v[0], "charge" | "limit") {
            return None;
        }
        let b = Self {
            id: v[0].into(),
            previous: v[1].into(),
            value: v[2].into(),
            deadline: v[3].parse().ok()?,
        };
        if !((b.id == "charge" && b.value == "normal") || (b.id == "limit" && b.value == "100")) {
            return None;
        }
        Some(b)
    }
    pub fn save(&self, p: &Path) -> Result<(), String> {
        if let Some(d) = p.parent() {
            fs::create_dir_all(d).map_err(|e| e.to_string())?
        }
        fs::write(
            p,
            format!(
                "{}\t{}\t{}\t{}",
                self.id, self.previous, self.value, self.deadline
            ),
        )
        .map_err(|e| e.to_string())
    }
    pub fn label(&self) -> String {
        let minutes = self.deadline.saturating_sub(now()).div_ceil(60);
        if minutes == 0 {
            "Charge limit restoration due".into()
        } else {
            format!(
                "Full charge window · {}h {:02}m left",
                minutes / 60,
                minutes % 60
            )
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported() {
        assert!(Boost::new(&[], 2).is_none())
    }
    #[test]
    fn target_and_restore() {
        let c = Control {
            id: "charge",
            label: "Charging",
            value: "conservation".into(),
            options: vec!["conservation".into(), "normal".into()],
            detail: "",
        };
        let b = Boost::new(&[c], 2).unwrap();
        assert_eq!(b.previous, "conservation");
        assert_eq!(b.value, "normal");
        assert!(b.deadline >= now() + 7199);
    }
}
