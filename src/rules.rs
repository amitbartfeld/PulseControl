use crate::hardware::{self, Status};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub enabled: bool,
    pub trigger: String,
    pub argument: String,
    pub control: String,
    pub value: String,
}
impl Rule {
    pub fn parse(s: &str) -> Option<Self> {
        let p: Vec<_> = s.split('\t').collect();
        if p.len() != 5 {
            return None;
        }
        let r = Self {
            enabled: p[0] == "1",
            trigger: p[1].into(),
            argument: p[2].into(),
            control: p[3].into(),
            value: p[4].into(),
        };
        if !matches!(
            r.trigger.as_str(),
            "ac" | "battery" | "below" | "above" | "process" | "absent"
        ) || r.control.is_empty()
            || r.value.is_empty()
        {
            return None;
        }
        if matches!(r.trigger.as_str(), "below" | "above")
            && !r.argument.parse::<u8>().is_ok_and(|n| n <= 100)
        {
            return None;
        }
        if matches!(r.trigger.as_str(), "process" | "absent") && r.argument.is_empty() {
            return None;
        }
        Some(r)
    }
    pub fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}",
            self.enabled as u8, self.trigger, self.argument, self.control, self.value
        )
    }
    pub fn matches(&self, s: &Status, processes: &[String]) -> bool {
        self.enabled
            && match self.trigger.as_str() {
                "ac" => s.ac == Some(true),
                "battery" => s.ac == Some(false),
                "below" => s
                    .battery
                    .zip(self.argument.parse::<u8>().ok())
                    .is_some_and(|(a, b)| a <= b),
                "above" => s
                    .battery
                    .zip(self.argument.parse::<u8>().ok())
                    .is_some_and(|(a, b)| a >= b),
                "process" => processes
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&self.argument)),
                "absent" => {
                    !processes.is_empty()
                        && !processes
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(&self.argument))
                }
                _ => false,
            }
    }
}
pub fn load(path: &std::path::Path) -> Vec<Rule> {
    hardware::read(path)
        .unwrap_or_default()
        .lines()
        .filter_map(Rule::parse)
        .collect()
}
// First matching rule per control wins; apply only when matching rule changes.
pub fn desired(
    rules: &[Rule],
    s: &Status,
    processes: &[String],
) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for r in rules.iter().filter(|r| r.matches(s, processes)) {
        out.entry(r.control.clone())
            .or_insert_with(|| r.value.clone());
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status(ac: Option<bool>, battery: Option<u8>) -> Status {
        Status {
            ac,
            battery,
            model: String::new(),
        }
    }
    #[test]
    fn rules() {
        let a = Rule::parse("1\tbelow\t30\tpower\tquiet").unwrap();
        assert!(a.matches(&status(Some(false), Some(20)), &[]));
        assert!(!a.matches(&status(None, None), &[]));
        assert!(Rule::parse("1\tbelow\t140\tpower\tquiet").is_none());
        let b = Rule::parse("1\tbattery\t\tpower\tbalanced").unwrap();
        assert_eq!(
            desired(&[a, b], &status(Some(false), Some(20)), &[])["power"],
            "quiet"
        );
    }
    #[test]
    fn absent_unknown() {
        let a = Rule::parse("1\tabsent\tgame.exe\tpower\tquiet").unwrap();
        assert!(!a.matches(&status(None, None), &[]));
        assert!(a.matches(&status(None, None), &["other.exe".into()]));
    }
    #[test]
    fn above_threshold() {
        let a = Rule::parse("1\tabove\t80\tpower\tperformance").unwrap();
        assert!(a.matches(&status(Some(true), Some(80)), &[]));
        assert!(a.matches(&status(Some(true), Some(95)), &[]));
        assert!(!a.matches(&status(Some(true), Some(79)), &[]));
        assert!(Rule::parse("1\tabove\t105\tpower\tperformance").is_none());
    }
}
