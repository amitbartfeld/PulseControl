use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AwakeMode {
    #[default]
    Off,
    SystemOnly,
    KeepDisplayOn,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AwakeStatus {
    pub mode: AwakeMode,
    pub deadline: Option<u64>,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryInfo {
    pub total_mb: u64,
    pub used_mb: u64,
    pub available_mb: u64,
    pub percent: u8,
}

#[derive(Clone, Debug)]
pub struct TrimResult {
    pub trimmed_processes: usize,
    pub freed_mb: i64,
    pub available_after_mb: u64,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    BatteryReport,
    FlushDns,
    RestartExplorer,
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn format_awake_label(mode: AwakeMode, deadline: Option<u64>, now: u64) -> String {
    match mode {
        AwakeMode::Off => "Inactive".into(),
        AwakeMode::SystemOnly | AwakeMode::KeepDisplayOn => {
            let kind = if mode == AwakeMode::KeepDisplayOn {
                "Display & system awake"
            } else {
                "System awake (display may dim)"
            };
            match deadline {
                Some(dl) => {
                    let mins = dl.saturating_sub(now).div_ceil(60);
                    if mins == 0 {
                        format!("{kind} · expiring")
                    } else if mins >= 60 {
                        format!("{kind} · {}h {:02}m left", mins / 60, mins % 60)
                    } else {
                        format!("{kind} · {mins}m left")
                    }
                }
                None => format!("{kind} · indefinite"),
            }
        }
    }
}

pub fn compute_memory_info(total_bytes: u64, avail_bytes: u64) -> MemoryInfo {
    let mb = 1024 * 1024;
    let total_mb = total_bytes / mb;
    let available_mb = (avail_bytes / mb).min(total_mb);
    let used_mb = total_mb.saturating_sub(available_mb);
    let percent = if total_mb == 0 {
        0
    } else {
        ((used_mb * 100) / total_mb).min(100) as u8
    };
    MemoryInfo {
        total_mb,
        used_mb,
        available_mb,
        percent,
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };

    const ES_SYSTEM_REQUIRED: u32 = 0x00000001;
    const ES_DISPLAY_REQUIRED: u32 = 0x00000002;
    const ES_CONTINUOUS: u32 = 0x80000000;

    const HKEY_CURRENT_USER: isize = 0x80000001u32 as i32 as isize;
    const KEY_READ: u32 = 0x20019;
    const KEY_ALL_ACCESS: u32 = 0xF003F;
    const REG_DWORD: u32 = 4;
    const GAME_BAR_KEY: &str = r"Software\Microsoft\GameBar";

    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(es_flags: u32) -> u32;
        fn GlobalMemoryStatusEx(buf: *mut MemoryStatusEx) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn SetProcessWorkingSetSizeEx(
            h: *mut c_void,
            min_size: usize,
            max_size: usize,
            flags: u32,
        ) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hkey: isize,
            subkey: *const u16,
            options: u32,
            sam: u32,
            result: *mut isize,
        ) -> i32;
        fn RegCreateKeyExW(
            hkey: isize,
            subkey: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            sam: u32,
            sa: *mut c_void,
            result: *mut isize,
            disp: *mut u32,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: isize,
            name: *const u16,
            reserved: *mut u32,
            typ: *mut u32,
            data: *mut u8,
            size: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: isize,
            name: *const u16,
            reserved: u32,
            typ: u32,
            data: *const u8,
            size: u32,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            verb: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub struct AwakeController {
        mode: AwakeMode,
        deadline: Option<u64>,
    }

    impl AwakeController {
        pub fn new() -> Self {
            Self {
                mode: AwakeMode::Off,
                deadline: None,
            }
        }

        pub fn set(&mut self, mode: AwakeMode, duration_mins: Option<u64>) {
            self.mode = mode;
            self.deadline = if mode == AwakeMode::Off {
                None
            } else {
                duration_mins.map(|m| now_secs() + m.max(1) * 60)
            };
            self.apply_os_state();
        }

        pub fn tick(&mut self) -> bool {
            if self.mode != AwakeMode::Off {
                if let Some(dl) = self.deadline {
                    if now_secs() >= dl {
                        self.set(AwakeMode::Off, None);
                        return true;
                    }
                }
            }
            false
        }

        pub fn status(&self) -> AwakeStatus {
            AwakeStatus {
                mode: self.mode,
                deadline: self.deadline,
                label: format_awake_label(self.mode, self.deadline, now_secs()),
            }
        }

        fn apply_os_state(&self) {
            let flags = match self.mode {
                AwakeMode::Off => ES_CONTINUOUS,
                AwakeMode::SystemOnly => ES_CONTINUOUS | ES_SYSTEM_REQUIRED,
                AwakeMode::KeepDisplayOn => {
                    ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
                }
            };
            unsafe {
                SetThreadExecutionState(flags);
            }
        }
    }

    impl Drop for AwakeController {
        fn drop(&mut self) {
            if self.mode != AwakeMode::Off {
                unsafe {
                    SetThreadExecutionState(ES_CONTINUOUS);
                }
            }
        }
    }

    pub fn memory_info() -> MemoryInfo {
        unsafe {
            let mut m: MemoryStatusEx = std::mem::zeroed();
            m.dw_length = std::mem::size_of::<MemoryStatusEx>() as u32;
            if GlobalMemoryStatusEx(&mut m) == 0 {
                return MemoryInfo::default();
            }
            compute_memory_info(m.ull_total_phys, m.ull_avail_phys)
        }
    }

    pub fn trim_memory() -> Result<TrimResult, String> {
        let before = memory_info();
        let current_pid = std::process::id();
        let mut trimmed = 0usize;
        for (pid, _, _) in crate::ecoguard::snapshot_processes() {
            if pid <= 4 || pid == current_pid {
                continue;
            }
            unsafe {
                let h = OpenProcess(0x1100, 0, pid);
                if !h.is_null() {
                    if SetProcessWorkingSetSizeEx(h, usize::MAX, usize::MAX, 0) != 0 {
                        trimmed += 1;
                    }
                    CloseHandle(h);
                }
            }
        }
        let after = memory_info();
        let freed_mb = after.available_mb as i64 - before.available_mb as i64;
        let msg = if freed_mb > 0 {
            format!(
                "Trimmed {trimmed} processes · freed ~{freed_mb} MB ({} MB available)",
                after.available_mb
            )
        } else {
            format!(
                "Trimmed {trimmed} processes ({} MB available)",
                after.available_mb
            )
        };
        Ok(TrimResult {
            trimmed_processes: trimmed,
            freed_mb,
            available_after_mb: after.available_mb,
            message: msg,
        })
    }

    pub fn game_mode() -> Option<bool> {
        let mut h = 0isize;
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide(GAME_BAR_KEY).as_ptr(),
                0,
                KEY_READ,
                &mut h,
            )
        };
        if rc != 0 {
            return Some(true);
        }
        let mut val = 1u32;
        let mut size = 4u32;
        let mut typ = 0u32;
        let rc2 = unsafe {
            RegQueryValueExW(
                h,
                wide("AutoGameModeEnabled").as_ptr(),
                null_mut(),
                &mut typ,
                (&mut val as *mut u32).cast::<u8>(),
                &mut size,
            )
        };
        unsafe {
            RegCloseKey(h);
        }
        if rc2 == 0 && typ == REG_DWORD {
            Some(val != 0)
        } else {
            Some(true)
        }
    }

    pub fn set_game_mode(enabled: bool) -> Result<(), String> {
        let mut h = 0isize;
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(GAME_BAR_KEY).as_ptr(),
                0,
                null_mut(),
                0,
                KEY_ALL_ACCESS,
                null_mut(),
                &mut h,
                null_mut(),
            )
        };
        if rc != 0 {
            return Err(format!("Could not open GameBar registry key ({rc})"));
        }
        let val: u32 = if enabled { 1 } else { 0 };
        let rc2 = unsafe {
            RegSetValueExW(
                h,
                wide("AutoGameModeEnabled").as_ptr(),
                0,
                REG_DWORD,
                (&val as *const u32).cast::<u8>(),
                4,
            )
        };
        unsafe {
            RegCloseKey(h);
        }
        if rc2 == 0 {
            Ok(())
        } else {
            Err(format!("Failed to update Game Mode ({rc2})"))
        }
    }

    pub fn run_quick_action(action: QuickAction) -> Result<String, String> {
        match action {
            QuickAction::BatteryReport => {
                let dir = crate::prefs::directory();
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let report = dir.join("battery-report.html");
                let report_str = report.to_string_lossy().to_string();
                crate::hardware::cmd("powercfg.exe", &["/batteryreport", "/output", &report_str])?;
                let r = unsafe {
                    ShellExecuteW(
                        0,
                        wide("open").as_ptr(),
                        wide(&report_str).as_ptr(),
                        null(),
                        null(),
                        1,
                    )
                };
                if r <= 32 {
                    Ok(format!("Battery report saved to {report_str}"))
                } else {
                    Ok(format!("Battery report opened ({report_str})"))
                }
            }
            QuickAction::FlushDns => {
                crate::hardware::cmd("ipconfig.exe", &["/flushdns"])?;
                Ok("Windows DNS resolver cache flushed.".into())
            }
            QuickAction::RestartExplorer => {
                let _ = crate::hardware::cmd("taskkill.exe", &["/f", "/im", "explorer.exe"]);
                std::thread::sleep(std::time::Duration::from_millis(500));
                let r = unsafe {
                    ShellExecuteW(0, null(), wide("explorer.exe").as_ptr(), null(), null(), 1)
                };
                if r > 32 {
                    Ok("Windows Explorer restarted.".into())
                } else {
                    Err("Failed to launch explorer.exe".into())
                }
            }
        }
    }

    #[cfg(test)]
    mod win_tests {
        use super::*;
        #[test]
        fn memory_status_struct_size() {
            assert_eq!(std::mem::size_of::<MemoryStatusEx>(), 64);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::process::{Child, Command, Stdio};

    pub struct AwakeController {
        mode: AwakeMode,
        deadline: Option<u64>,
        child: Option<Child>,
    }

    impl AwakeController {
        pub fn new() -> Self {
            Self {
                mode: AwakeMode::Off,
                deadline: None,
                child: None,
            }
        }

        fn stop_inhibitor(&mut self) {
            if let Some(mut c) = self.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }

        pub fn set(&mut self, mode: AwakeMode, duration_mins: Option<u64>) {
            self.stop_inhibitor();
            self.mode = mode;
            self.deadline = if mode == AwakeMode::Off {
                None
            } else {
                duration_mins.map(|m| now_secs() + m.max(1) * 60)
            };
            if mode != AwakeMode::Off {
                if let Ok(child) = Command::new("systemd-inhibit")
                    .args([
                        "--what=idle:sleep",
                        "--who=PulseControl",
                        "--why=PulseControl Keep Awake",
                        "sleep",
                        "infinity",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    self.child = Some(child);
                }
            }
        }

        pub fn tick(&mut self) -> bool {
            if self.mode != AwakeMode::Off {
                if let Some(dl) = self.deadline {
                    if now_secs() >= dl {
                        self.set(AwakeMode::Off, None);
                        return true;
                    }
                }
            }
            false
        }

        pub fn status(&self) -> AwakeStatus {
            AwakeStatus {
                mode: self.mode,
                deadline: self.deadline,
                label: format_awake_label(self.mode, self.deadline, now_secs()),
            }
        }
    }

    impl Drop for AwakeController {
        fn drop(&mut self) {
            self.stop_inhibitor();
        }
    }

    pub fn memory_info() -> MemoryInfo {
        let Ok(raw) = std::fs::read_to_string("/proc/meminfo") else {
            return MemoryInfo::default();
        };
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            }
        }
        compute_memory_info(total_kb * 1024, avail_kb * 1024)
    }

    pub fn trim_memory() -> Result<TrimResult, String> {
        let info = memory_info();
        Ok(TrimResult {
            trimmed_processes: 0,
            freed_mb: 0,
            available_after_mb: info.available_mb,
            message: format!(
                "Linux reclaims kernel page cache automatically ({} MB available).",
                info.available_mb
            ),
        })
    }

    pub fn game_mode() -> Option<bool> {
        None
    }

    pub fn set_game_mode(_enabled: bool) -> Result<(), String> {
        Err("Game Mode toggle is Windows-only.".into())
    }

    pub fn run_quick_action(action: QuickAction) -> Result<String, String> {
        match action {
            QuickAction::BatteryReport => {
                let dir = crate::prefs::directory();
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let report = dir.join("battery-report.txt");
                let tel = crate::hardware::battery_telemetry();
                let st = crate::hardware::status();
                let content = format!(
                    "PulseControl Battery Report\nModel: {}\nAC Connected: {:?}\nBattery %: {:?}\nDesign Capacity: {:?} mWh\nFull Charge Capacity: {:?} mWh\nHealth: {:?}%\nCycle Count: {:?}\nVoltage: {:?} mV\nRate: {:?} mW\n",
                    st.model,
                    st.ac,
                    st.battery,
                    tel.design_mwh,
                    tel.full_mwh,
                    tel.health_pct,
                    tel.cycle_count,
                    tel.voltage_mv,
                    tel.rate_mw
                );
                std::fs::write(&report, content).map_err(|e| e.to_string())?;
                let _ = Command::new("xdg-open").arg(&report).spawn();
                Ok(format!("Battery report saved to {}", report.display()))
            }
            QuickAction::FlushDns => {
                crate::hardware::cmd("resolvectl", &["flush-caches"])?;
                Ok("Flushed systemd-resolved DNS cache.".into())
            }
            QuickAction::RestartExplorer => Err("Restart Explorer is Windows-only.".into()),
        }
    }
}

pub use platform::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_label_formatting() {
        assert_eq!(format_awake_label(AwakeMode::Off, None, 1000), "Inactive");
        assert_eq!(
            format_awake_label(AwakeMode::KeepDisplayOn, None, 1000),
            "Display & system awake · indefinite"
        );
        assert_eq!(
            format_awake_label(AwakeMode::SystemOnly, Some(1000 + 4500), 1000),
            "System awake (display may dim) · 1h 15m left"
        );
        assert_eq!(
            format_awake_label(AwakeMode::KeepDisplayOn, Some(1000 + 900), 1000),
            "Display & system awake · 15m left"
        );
    }

    #[test]
    fn memory_calculation() {
        let m = compute_memory_info(16 * 1024 * 1024 * 1024, 4 * 1024 * 1024 * 1024);
        assert_eq!(m.total_mb, 16384);
        assert_eq!(m.available_mb, 4096);
        assert_eq!(m.used_mb, 12288);
        assert_eq!(m.percent, 75);
    }
}
