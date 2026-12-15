use std::{fs, path::PathBuf};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}
impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
    pub fn stored(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Preferences {
    pub onboarded: bool,
    pub hotkeys: bool,
    pub start_hidden: bool,
    pub theme: ThemeMode,
    pub reduce_motion: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            onboarded: false,
            hotkeys: false,
            start_hidden: true,
            theme: ThemeMode::System,
            reduce_motion: false,
        }
    }
}
pub fn directory() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("PulseControl")
}
impl Preferences {
    pub fn load() -> Self {
        let Ok(s) = fs::read_to_string(directory().join("preferences.tsv")) else {
            return Self::default();
        };
        let v: Vec<_> = s.trim().split('\t').collect();
        if !(3..=5).contains(&v.len()) {
            return Self::default();
        }
        Self {
            onboarded: v[0] == "1",
            hotkeys: v[1] == "1",
            start_hidden: v[2] == "1",
            theme: ThemeMode::parse(v.get(3).copied().unwrap_or("system")),
            reduce_motion: v.get(4) == Some(&"1"),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let d = directory();
        fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        fs::write(
            d.join("preferences.tsv"),
            format!(
                "{}\t{}\t{}\t{}\t{}",
                self.onboarded as u8,
                self.hotkeys as u8,
                self.start_hidden as u8,
                self.theme.stored(),
                self.reduce_motion as u8
            ),
        )
        .map_err(|e| e.to_string())
    }
}
#[cfg(target_os = "linux")]
fn autostart_file() -> PathBuf {
    directory()
        .parent()
        .unwrap_or(&directory())
        .join("autostart")
        .join("pulsecontrol.desktop")
}
#[cfg(target_os = "linux")]
pub fn startup_enabled() -> bool {
    autostart_file().exists()
}
#[cfg(target_os = "linux")]
pub fn set_startup(on: bool) -> Result<(), String> {
    let p = autostart_file();
    if on {
        let exe = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file())
            .map(Ok)
            .unwrap_or_else(std::env::current_exe)
            .map_err(|e| e.to_string())?;
        let path = exe.to_string_lossy();
        if path.contains(['\n', '\r', '%']) {
            return Err("Unsupported executable path".into());
        }
        let escaped = path
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('`', "\\`");
        fs::create_dir_all(p.parent().ok_or("Invalid autostart path")?)
            .map_err(|e| e.to_string())?;
        fs::write(p,format!("[Desktop Entry]\nType=Application\nName=PulseControl\nExec=\"{escaped}\" --background\nTerminal=false\nX-GNOME-Autostart-enabled=true\n")).map_err(|e|e.to_string())
    } else if p.exists() {
        fs::remove_file(p).map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn theme_migration() {
        assert_eq!(ThemeMode::parse("0"), ThemeMode::System);
        assert_eq!(ThemeMode::parse("1"), ThemeMode::System);
        assert_eq!(ThemeMode::parse("dark"), ThemeMode::Dark);
        assert_eq!(ThemeMode::parse("light"), ThemeMode::Light);
        assert_eq!(ThemeMode::parse("system"), ThemeMode::System);
    }
}
