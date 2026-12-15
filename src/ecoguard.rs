use std::{fs, path::Path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtectedApp {
    pub name: String,
    pub executables: Vec<String>,
    pub package_pattern: String,
    pub include_webview2: bool,
    pub priority: String,
    pub live_guard: bool,
    pub permanent_policy: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AppGuardStatus {
    pub name: String,
    pub running_count: usize,
    pub webview2_count: usize,
    pub ifeo_active: bool,
    pub uwp_bg_active: bool,
    pub webview2_flags_active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WhatsAppStatus {
    pub installed_pfns: Vec<String>,
    pub running_count: usize,
    pub webview2_count: usize,
    pub live_guard_enabled: bool,
    pub ifeo_active: bool,
    pub webview2_flags_active: bool,
    pub uwp_bg_active: bool,
    pub is_protected_fully: bool,
    pub platform_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningAppInfo {
    pub exe: String,
    pub count: usize,
}

pub const WEBVIEW2_FLAGS: &[&str] = &[
    "--disable-features=UseEcoQoSForBackgroundProcess,CalculateNativeWinOcclusion",
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding",
];

pub fn whatsapp_app() -> ProtectedApp {
    ProtectedApp {
        name: "WhatsApp Desktop".into(),
        executables: vec!["whatsapp.exe".into(), "whatsapp.root.exe".into()],
        package_pattern: "WhatsApp".into(),
        include_webview2: true,
        priority: "normal".into(),
        live_guard: true,
        permanent_policy: true,
    }
}

pub fn presets() -> Vec<ProtectedApp> {
    vec![
        ProtectedApp {
            name: "Discord".into(),
            executables: vec!["discord.exe".into()],
            package_pattern: String::new(),
            include_webview2: false,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Microsoft Teams".into(),
            executables: vec!["ms-teams.exe".into(), "teams.exe".into()],
            package_pattern: "MSTeams".into(),
            include_webview2: true,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Slack".into(),
            executables: vec!["slack.exe".into()],
            package_pattern: String::new(),
            include_webview2: false,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Telegram".into(),
            executables: vec!["telegram.exe".into()],
            package_pattern: String::new(),
            include_webview2: false,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Spotify".into(),
            executables: vec!["spotify.exe".into()],
            package_pattern: "Spotify".into(),
            include_webview2: false,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Google Chrome".into(),
            executables: vec!["chrome.exe".into()],
            package_pattern: String::new(),
            include_webview2: false,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Microsoft Edge".into(),
            executables: vec!["msedge.exe".into()],
            package_pattern: String::new(),
            include_webview2: true,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
        ProtectedApp {
            name: "Brave".into(),
            executables: vec!["brave.exe".into()],
            package_pattern: String::new(),
            include_webview2: false,
            priority: "normal".into(),
            live_guard: true,
            permanent_policy: false,
        },
    ]
}

pub fn normalize_exe(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.chars().any(|c| {
            matches!(
                c,
                '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\t' | '\r' | '\n'
            )
        })
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    #[cfg(windows)]
    {
        if lower.contains('.') {
            Some(lower)
        } else {
            Some(format!("{lower}.exe"))
        }
    }
    #[cfg(not(windows))]
    {
        Some(lower)
    }
}

pub fn normalize_exe_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in raw.split([',', ';']) {
        if let Some(norm) = normalize_exe(part) {
            if !out.contains(&norm) {
                out.push(norm);
            }
        }
    }
    out
}

pub fn priority_dword(priority: &str) -> u32 {
    match priority {
        "above_normal" => 6,
        "high" => 3,
        _ => 2,
    }
}

pub fn merge_webview2_flags(existing: &str) -> String {
    let mut tokens: Vec<String> = existing
        .split_whitespace()
        .filter(|t| {
            *t != "--disable-features=UseEcoQoSForBackgroundProcess" && !WEBVIEW2_FLAGS.contains(t)
        })
        .map(ToString::to_string)
        .collect();
    for flag in WEBVIEW2_FLAGS {
        tokens.push((*flag).to_string());
    }
    tokens.join(" ")
}

pub fn strip_webview2_flags(existing: &str) -> String {
    existing
        .split_whitespace()
        .filter(|t| {
            *t != "--disable-features=UseEcoQoSForBackgroundProcess" && !WEBVIEW2_FLAGS.contains(t)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn has_all_webview2_flags(existing: &str) -> bool {
    let tokens: Vec<&str> = existing.split_whitespace().collect();
    WEBVIEW2_FLAGS.iter().all(|flag| tokens.contains(flag))
}

pub fn parse_pfn_from_full_name(full_name: &str) -> Option<String> {
    let trimmed = full_name.trim();
    let first = trimmed.find('_')?;
    let last = trimmed.rfind('_')?;
    if last <= first {
        return None;
    }
    let name = &trimmed[..first];
    let publisher = &trimmed[last + 1..];
    if name.is_empty() || publisher.is_empty() {
        return None;
    }
    Some(format!("{name}_{publisher}"))
}

fn clean_field(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ").trim().to_string()
}

impl ProtectedApp {
    pub fn line(&self) -> String {
        let name = clean_field(&self.name);
        let exes = self.executables.join(",");
        let pat = clean_field(&self.package_pattern);
        let prio = match self.priority.as_str() {
            "above_normal" | "high" => self.priority.as_str(),
            _ => "normal",
        };
        format!(
            "{name}\t{exes}\t{pat}\t{}\t{prio}\t{}\t{}",
            self.include_webview2 as u8, self.live_guard as u8, self.permanent_policy as u8
        )
    }

    pub fn parse(line: &str) -> Option<Self> {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() != 7 {
            return None;
        }
        let name = p[0].trim();
        let executables = normalize_exe_list(p[1]);
        if name.is_empty() || executables.is_empty() {
            return None;
        }
        let priority = match p[4].trim() {
            "above_normal" => "above_normal",
            "high" => "high",
            _ => "normal",
        }
        .to_string();
        Some(Self {
            name: name.to_string(),
            executables,
            package_pattern: p[2].trim().to_string(),
            include_webview2: p[3].trim() == "1",
            priority,
            live_guard: p[5].trim() == "1",
            permanent_policy: p[6].trim() == "1",
        })
    }
}

pub fn load(path: &Path) -> Vec<ProtectedApp> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(ProtectedApp::parse)
        .collect()
}

pub fn save(path: &Path, apps: &[ProtectedApp]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = apps
        .iter()
        .map(ProtectedApp::line)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(path, text).map_err(|e| e.to_string())
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        collections::{BTreeMap, HashSet, VecDeque},
        ffi::c_void,
        ptr::{null, null_mut},
    };

    const HKEY_CURRENT_USER: isize = 0x80000001u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x80000002u32 as i32 as isize;
    const KEY_READ: u32 = 0x20019;
    const KEY_WRITE: u32 = 0x20006;
    const KEY_ALL_ACCESS: u32 = 0xF003F;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_DWORD: u32 = 4;

    const IFEO_BASE: &str =
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
    const MACHINE_ENV_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
    const BG_ACCESS_BASE: &str =
        r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications";
    const APPMODEL_SYSTEM_DATA: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
    const APPMODEL_PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

    const SYSTEM_PROCESS_IGNORE: &[&str] = &[
        "",
        "system",
        "[system process]",
        "registry",
        "memory compression",
        "secure system",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "services.exe",
        "lsass.exe",
        "svchost.exe",
        "fontdrvhost.exe",
        "dwm.exe",
        "conhost.exe",
        "sihost.exe",
        "taskhostw.exe",
        "dllhost.exe",
        "runtimebroker.exe",
        "searchhost.exe",
        "ctfmon.exe",
        "audiodg.exe",
    ];

    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    #[repr(C)]
    struct ProcessEntry32W {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[repr(C)]
    struct ShellExecuteInfoW {
        cb_size: u32,
        f_mask: u32,
        hwnd: isize,
        lp_verb: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show: i32,
        h_inst_app: isize,
        lp_id_list: *mut c_void,
        lp_class: *const u16,
        hkey_class: isize,
        dw_hot_key: u32,
        h_monitor: isize,
        h_process: *mut c_void,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn SetProcessInformation(
            h: *mut c_void,
            class: i32,
            info: *const ProcessPowerThrottlingState,
            size: u32,
        ) -> i32;
        fn GetPriorityClass(h: *mut c_void) -> u32;
        fn SetPriorityClass(h: *mut c_void, priority_class: u32) -> i32;
        fn TerminateProcess(h: *mut c_void, exit_code: u32) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(h: *mut c_void, p: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h: *mut c_void, p: *mut ProcessEntry32W) -> i32;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn GetExitCodeProcess(h: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        fn GetTokenInformation(
            token: *mut c_void,
            class: u32,
            info: *mut u32,
            len: u32,
            ret_len: *mut u32,
        ) -> i32;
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
        fn RegDeleteValueW(hkey: isize, name: *const u16) -> i32;
        fn RegDeleteKeyW(hkey: isize, subkey: *const u16) -> i32;
        fn RegEnumKeyExW(
            hkey: isize,
            index: u32,
            name: *mut u16,
            len: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_len: *mut u32,
            last_write: *mut c_void,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> i32;
        fn ShellExecuteW(
            hwnd: isize,
            verb: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token = null_mut();
            if OpenProcessToken(GetCurrentProcess(), 0x0008, &mut token) == 0 {
                return false;
            }
            let mut elevated: u32 = 0;
            let mut ret: u32 = 0;
            let ok = GetTokenInformation(token, 20, &mut elevated, 4, &mut ret);
            CloseHandle(token);
            ok != 0 && elevated != 0
        }
    }

    fn reg_open(root: isize, subkey: &str, sam: u32) -> Option<isize> {
        let mut h = 0isize;
        let rc = unsafe { RegOpenKeyExW(root, wide(subkey).as_ptr(), 0, sam, &mut h) };
        if rc == 0 {
            Some(h)
        } else {
            None
        }
    }

    fn reg_create(root: isize, subkey: &str) -> Result<isize, String> {
        let mut h = 0isize;
        let rc = unsafe {
            RegCreateKeyExW(
                root,
                wide(subkey).as_ptr(),
                0,
                null_mut(),
                0,
                KEY_ALL_ACCESS,
                null_mut(),
                &mut h,
                null_mut(),
            )
        };
        if rc == 0 {
            Ok(h)
        } else {
            Err(format!("Registry error {rc} creating {subkey}"))
        }
    }

    fn reg_read_dword(root: isize, subkey: &str, name: &str) -> Option<u32> {
        let h = reg_open(root, subkey, KEY_READ)?;
        let mut val: u32 = 0;
        let mut size: u32 = 4;
        let mut typ: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                h,
                wide(name).as_ptr(),
                null_mut(),
                &mut typ,
                (&mut val as *mut u32).cast::<u8>(),
                &mut size,
            )
        };
        unsafe {
            RegCloseKey(h);
        }
        if rc == 0 && typ == REG_DWORD {
            Some(val)
        } else {
            None
        }
    }

    fn reg_write_dword(h: isize, name: &str, value: u32) -> Result<(), String> {
        let rc = unsafe {
            RegSetValueExW(
                h,
                wide(name).as_ptr(),
                0,
                REG_DWORD,
                (&value as *const u32).cast::<u8>(),
                4,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("Registry error {rc} writing {name}"))
        }
    }

    fn reg_read_string(root: isize, subkey: &str, name: &str) -> Option<String> {
        let h = reg_open(root, subkey, KEY_READ)?;
        let mut size: u32 = 0;
        let mut typ: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                h,
                wide(name).as_ptr(),
                null_mut(),
                &mut typ,
                null_mut(),
                &mut size,
            )
        };
        if rc != 0 || size == 0 || (typ != REG_SZ && typ != REG_EXPAND_SZ) {
            unsafe {
                RegCloseKey(h);
            }
            return None;
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        let mut actual = size;
        let rc2 = unsafe {
            RegQueryValueExW(
                h,
                wide(name).as_ptr(),
                null_mut(),
                &mut typ,
                buf.as_mut_ptr().cast::<u8>(),
                &mut actual,
            )
        };
        unsafe {
            RegCloseKey(h);
        }
        if rc2 != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    fn reg_write_string(h: isize, name: &str, value: &str) -> Result<(), String> {
        let w = wide(value);
        let bytes = (w.len() * 2) as u32;
        let rc = unsafe {
            RegSetValueExW(
                h,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                w.as_ptr().cast::<u8>(),
                bytes,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("Registry error {rc} writing {name}"))
        }
    }

    fn reg_enum_subkeys(root: isize, subkey: &str) -> Vec<String> {
        let Some(h) = reg_open(root, subkey, KEY_READ) else {
            return vec![];
        };
        let mut out = Vec::new();
        let mut idx = 0u32;
        loop {
            let mut buf = [0u16; 260];
            let mut len = buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h,
                    idx,
                    buf.as_mut_ptr(),
                    &mut len,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            if rc != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
            idx += 1;
        }
        unsafe {
            RegCloseKey(h);
        }
        out
    }

    pub fn snapshot_processes() -> Vec<(u32, u32, String)> {
        unsafe {
            let h = CreateToolhelp32Snapshot(2, 0);
            if h as isize == -1 {
                return vec![];
            }
            let mut e: ProcessEntry32W = std::mem::zeroed();
            e.size = std::mem::size_of::<ProcessEntry32W>() as u32;
            let mut out = Vec::new();
            let mut ok = Process32FirstW(h, &mut e);
            while ok != 0 {
                let n = e.exe.iter().position(|&x| x == 0).unwrap_or(260);
                let name = String::from_utf16_lossy(&e.exe[..n]).to_ascii_lowercase();
                out.push((e.pid, e.parent, name));
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
            out
        }
    }

    pub fn running_apps() -> Vec<RunningAppInfo> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (_, _, exe) in snapshot_processes() {
            if SYSTEM_PROCESS_IGNORE.contains(&exe.as_str()) {
                continue;
            }
            *counts.entry(exe).or_insert(0) += 1;
        }
        counts
            .into_iter()
            .map(|(exe, count)| RunningAppInfo { exe, count })
            .collect()
    }

    fn priority_win32_flag(priority: &str) -> u32 {
        match priority {
            "above_normal" => 0x00008000,
            "high" => 0x00000080,
            _ => 0x00000020,
        }
    }

    fn clear_pid(pid: u32, desired_priority: Option<&str>) -> bool {
        unsafe {
            let h = OpenProcess(0x1200, 0, pid);
            if h.is_null() {
                return false;
            }
            let state = ProcessPowerThrottlingState {
                version: 1,
                control_mask: 1,
                state_mask: 0,
            };
            let ok = SetProcessInformation(
                h,
                4,
                &state,
                std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
            ) != 0;
            if let Some(prio) = desired_priority {
                let current = GetPriorityClass(h);
                match prio {
                    "above_normal" | "high" => {
                        let target = priority_win32_flag(prio);
                        if current != target {
                            SetPriorityClass(h, target);
                        }
                    }
                    _ => {
                        if current == 0x40 || current == 0x4000 {
                            SetPriorityClass(h, 0x20);
                        }
                    }
                }
            }
            CloseHandle(h);
            ok
        }
    }

    fn collect_descendant_webview2(
        roots: &[u32],
        children: &BTreeMap<u32, Vec<u32>>,
        exe_by_pid: &BTreeMap<u32, &str>,
    ) -> Vec<u32> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        for &r in roots {
            if seen.insert(r) {
                queue.push_back(r);
            }
        }
        while let Some(pid) = queue.pop_front() {
            if let Some(kids) = children.get(&pid) {
                for &kid in kids {
                    if seen.insert(kid) {
                        if exe_by_pid.get(&kid) == Some(&"msedgewebview2.exe") {
                            out.push(kid);
                        }
                        queue.push_back(kid);
                    }
                }
            }
        }
        out
    }

    pub fn clear_live_throttling(apps: &[ProtectedApp]) -> usize {
        if !apps.iter().any(|a| a.live_guard) {
            return 0;
        }
        let procs = snapshot_processes();
        let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut exe_by_pid: BTreeMap<u32, &str> = BTreeMap::new();
        for (pid, parent, exe) in &procs {
            children.entry(*parent).or_default().push(*pid);
            exe_by_pid.insert(*pid, exe.as_str());
        }

        let mut cleared_pids = HashSet::new();
        for app in apps.iter().filter(|a| a.live_guard) {
            let mut matched_roots = Vec::new();
            for (pid, _, exe) in &procs {
                if app.executables.iter().any(|target| target == exe) {
                    matched_roots.push(*pid);
                    if cleared_pids.insert(*pid) {
                        clear_pid(*pid, Some(app.priority.as_str()));
                    }
                }
            }
            if app.include_webview2 && !matched_roots.is_empty() {
                for wv_pid in collect_descendant_webview2(&matched_roots, &children, &exe_by_pid) {
                    if cleared_pids.insert(wv_pid) {
                        clear_pid(wv_pid, Some("normal"));
                    }
                }
            }
        }
        cleared_pids.len()
    }

    fn read_ifeo_active(exes: &[String]) -> bool {
        !exes.is_empty()
            && exes.iter().all(|exe| {
                let path = format!(r"{IFEO_BASE}\{exe}\PerfOptions");
                reg_read_dword(HKEY_LOCAL_MACHINE, &path, "UseEcoQoS") == Some(0)
            })
    }

    fn read_machine_webview2_env() -> String {
        reg_read_string(
            HKEY_LOCAL_MACHINE,
            MACHINE_ENV_KEY,
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        )
        .unwrap_or_default()
    }

    fn find_uwp_pfns(pattern: &str) -> Vec<String> {
        let pat = pattern.trim().to_ascii_lowercase();
        if pat.is_empty() {
            return vec![];
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for sub in reg_enum_subkeys(HKEY_CURRENT_USER, APPMODEL_SYSTEM_DATA) {
            if sub.to_ascii_lowercase().contains(&pat) && seen.insert(sub.to_ascii_lowercase()) {
                out.push(sub);
            }
        }
        for full in reg_enum_subkeys(HKEY_CURRENT_USER, APPMODEL_PACKAGES) {
            if full.to_ascii_lowercase().contains(&pat) {
                if let Some(pfn) = parse_pfn_from_full_name(&full) {
                    if seen.insert(pfn.to_ascii_lowercase()) {
                        out.push(pfn);
                    }
                }
            }
        }
        out
    }

    fn read_uwp_bg_active(pfns: &[String]) -> bool {
        !pfns.is_empty()
            && pfns.iter().all(|pfn| {
                let path = format!(r"{BG_ACCESS_BASE}\{pfn}");
                reg_read_dword(HKEY_CURRENT_USER, &path, "Disabled") == Some(0)
                    && reg_read_dword(HKEY_CURRENT_USER, &path, "IgnoreBatterySaver") == Some(1)
            })
    }

    fn apply_hkcu_uwp_bg(pattern: &str) -> Result<Vec<String>, String> {
        let pfns = find_uwp_pfns(pattern);
        for pfn in &pfns {
            let bg_path = format!(r"{BG_ACCESS_BASE}\{pfn}");
            let h = reg_create(HKEY_CURRENT_USER, &bg_path)?;
            let r1 = reg_write_dword(h, "Disabled", 0);
            let r2 = reg_write_dword(h, "DisabledByUser", 0);
            let r3 = reg_write_dword(h, "IgnoreBatterySaver", 1);
            unsafe {
                RegCloseKey(h);
            }
            r1.and(r2).and(r3)?;

            let psr_path = format!(r"{APPMODEL_SYSTEM_DATA}\{pfn}\PSR");
            if let Some(h_psr) = reg_open(HKEY_CURRENT_USER, &psr_path, KEY_WRITE) {
                let _ = reg_write_dword(h_psr, "BackgroundTaskState", 1);
                unsafe {
                    RegCloseKey(h_psr);
                }
            }
        }
        Ok(pfns)
    }

    fn revert_hkcu_uwp_bg(pattern: &str) -> Result<(), String> {
        for pfn in find_uwp_pfns(pattern) {
            let bg_path = format!(r"{BG_ACCESS_BASE}\{pfn}");
            if let Some(h) = reg_open(HKEY_CURRENT_USER, &bg_path, KEY_WRITE) {
                unsafe {
                    RegDeleteValueW(h, wide("IgnoreBatterySaver").as_ptr());
                    RegCloseKey(h);
                }
            }
        }
        Ok(())
    }

    fn broadcast_env_change() {
        let mut result = 0usize;
        unsafe {
            SendMessageTimeoutW(
                0xffffisize,
                0x001A,
                0,
                wide("Environment").as_ptr() as isize,
                0x0002,
                1000,
                &mut result,
            );
        }
    }

    pub fn apply_machine_policy_direct(
        exes: &[String],
        priority_val: u32,
        set_webview2: bool,
    ) -> Result<(), String> {
        let mut normalized = Vec::new();
        for exe in exes {
            let clean =
                normalize_exe(exe).ok_or_else(|| format!("Invalid executable name: {exe}"))?;
            normalized.push(clean);
        }
        if normalized.is_empty() {
            return Err("No executable specified".into());
        }
        for exe in &normalized {
            let perf_path = format!(r"{IFEO_BASE}\{exe}\PerfOptions");
            let h = reg_create(HKEY_LOCAL_MACHINE, &perf_path)?;
            let r1 = reg_write_dword(h, "UseEcoQoS", 0);
            let r2 = reg_write_dword(h, "CpuPriorityClass", priority_val);
            unsafe {
                RegCloseKey(h);
            }
            r1.and(r2)?;
        }
        if set_webview2 {
            let current = read_machine_webview2_env();
            let merged = merge_webview2_flags(&current);
            let h = reg_create(HKEY_LOCAL_MACHINE, MACHINE_ENV_KEY)?;
            let r = reg_write_string(h, "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", &merged);
            unsafe {
                RegCloseKey(h);
            }
            r?;
            broadcast_env_change();
        }
        Ok(())
    }

    pub fn remove_machine_policy_direct(
        exes: &[String],
        remove_webview2: bool,
    ) -> Result<(), String> {
        for exe in exes {
            let Some(clean) = normalize_exe(exe) else {
                continue;
            };
            let perf_path = format!(r"{IFEO_BASE}\{clean}\PerfOptions");
            if let Some(h) = reg_open(HKEY_LOCAL_MACHINE, &perf_path, KEY_ALL_ACCESS) {
                unsafe {
                    RegDeleteValueW(h, wide("UseEcoQoS").as_ptr());
                    RegDeleteValueW(h, wide("CpuPriorityClass").as_ptr());
                    RegCloseKey(h);
                    RegDeleteKeyW(HKEY_LOCAL_MACHINE, wide(&perf_path).as_ptr());
                }
            }
        }
        if remove_webview2 {
            let current = read_machine_webview2_env();
            let stripped = strip_webview2_flags(&current);
            if let Some(h) = reg_open(HKEY_LOCAL_MACHINE, MACHINE_ENV_KEY, KEY_ALL_ACCESS) {
                let res = if stripped.is_empty() {
                    unsafe {
                        RegDeleteValueW(h, wide("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").as_ptr());
                    }
                    Ok(())
                } else {
                    reg_write_string(h, "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", &stripped)
                };
                unsafe {
                    RegCloseKey(h);
                }
                res?;
                broadcast_env_change();
            }
        }
        Ok(())
    }

    fn run_machine_policy(
        apply: bool,
        exes: &[String],
        priority_val: u32,
        webview2: bool,
    ) -> Result<(), String> {
        if is_elevated() {
            return if apply {
                apply_machine_policy_direct(exes, priority_val, webview2)
            } else {
                remove_machine_policy_direct(exes, webview2)
            };
        }

        let mut clean_exes = Vec::new();
        for e in exes {
            clean_exes.push(normalize_exe(e).ok_or_else(|| format!("Invalid executable: {e}"))?);
        }
        let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
        let verb = wide("runas");
        let file = wide(&exe_path.to_string_lossy());
        let mut params_str = format!(
            "policy {} --exe \"{}\"",
            if apply { "apply" } else { "remove" },
            clean_exes.join(",")
        );
        if apply {
            params_str.push_str(&format!(" --priority {priority_val}"));
        }
        if webview2 {
            params_str.push_str(" --webview2");
        }
        let params = wide(&params_str);

        let mut info: ShellExecuteInfoW = unsafe { std::mem::zeroed() };
        info.cb_size = std::mem::size_of::<ShellExecuteInfoW>() as u32;
        info.f_mask = 0x00000040; // SEE_MASK_NOCLOSEPROCESS
        info.lp_verb = verb.as_ptr();
        info.lp_file = file.as_ptr();
        info.lp_parameters = params.as_ptr();
        info.n_show = 0; // SW_HIDE

        let ok = unsafe { ShellExecuteExW(&mut info) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return if err == 1223 {
                Err("Administrator permission was cancelled".into())
            } else {
                Err(format!(
                    "Failed to request administrator permission (error {err})"
                ))
            };
        }
        if info.h_process.is_null() {
            return Err("Elevated policy helper did not return a process handle".into());
        }
        let wait_rc = unsafe { WaitForSingleObject(info.h_process, 30_000) };
        let mut exit_code = 1u32;
        unsafe {
            GetExitCodeProcess(info.h_process, &mut exit_code);
            CloseHandle(info.h_process);
        }
        if wait_rc != 0 {
            return Err("Timed out waiting for elevated policy helper".into());
        }
        if exit_code != 0 {
            return Err(format!("Policy helper exited with code {exit_code}"));
        }
        Ok(())
    }

    fn restart_whatsapp_processes(pfns: &[String]) -> bool {
        let procs = snapshot_processes();
        let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut exe_by_pid: BTreeMap<u32, &str> = BTreeMap::new();
        let mut roots = Vec::new();
        for (pid, parent, exe) in &procs {
            children.entry(*parent).or_default().push(*pid);
            exe_by_pid.insert(*pid, exe.as_str());
            if exe.starts_with("whatsapp") {
                roots.push(*pid);
            }
        }
        let mut to_kill = roots.clone();
        to_kill.extend(collect_descendant_webview2(&roots, &children, &exe_by_pid));
        for pid in to_kill {
            unsafe {
                let h = OpenProcess(0x0001, 0, pid);
                if !h.is_null() {
                    TerminateProcess(h, 0);
                    CloseHandle(h);
                }
            }
        }
        let _ = crate::hardware::cmd(
            "powershell.exe",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-CimInstance Win32_Process -Filter \"Name = 'msedgewebview2.exe'\" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*WhatsApp*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }",
            ],
        );
        std::thread::sleep(std::time::Duration::from_millis(1200));

        if let Some(pfn) = pfns.first() {
            let target = format!(r"shell:AppsFolder\{pfn}!App");
            let r = unsafe { ShellExecuteW(0, null(), wide(&target).as_ptr(), null(), null(), 1) };
            if r > 32 {
                return true;
            }
        }
        let candidates = [
            std::env::var_os("LOCALAPPDATA")
                .map(|p| std::path::PathBuf::from(p).join(r"WhatsApp\WhatsApp.exe")),
            std::env::var_os("ProgramFiles")
                .map(|p| std::path::PathBuf::from(p).join(r"WhatsApp\WhatsApp.exe")),
            std::env::var_os("ProgramFiles(x86)")
                .map(|p| std::path::PathBuf::from(p).join(r"WhatsApp\WhatsApp.exe")),
        ];
        for path in candidates.into_iter().flatten() {
            if path.is_file() {
                let r = unsafe {
                    ShellExecuteW(
                        0,
                        null(),
                        wide(&path.to_string_lossy()).as_ptr(),
                        null(),
                        null(),
                        1,
                    )
                };
                if r > 32 {
                    return true;
                }
            }
        }
        false
    }

    pub fn apply_permanent_app(
        app: &ProtectedApp,
        restart_whatsapp: bool,
    ) -> Result<String, String> {
        let pfns = if !app.package_pattern.is_empty() {
            apply_hkcu_uwp_bg(&app.package_pattern)?
        } else {
            vec![]
        };
        run_machine_policy(
            true,
            &app.executables,
            priority_dword(&app.priority),
            app.include_webview2,
        )?;
        let cleared = clear_live_throttling(std::slice::from_ref(app));
        if restart_whatsapp && app.package_pattern.eq_ignore_ascii_case("whatsapp") {
            let relaunched = restart_whatsapp_processes(&pfns);
            if relaunched {
                Ok("WhatsApp Efficiency Mode fix applied and WhatsApp restarted.".into())
            } else {
                Ok("WhatsApp Efficiency Mode fix applied. Launch WhatsApp whenever ready.".into())
            }
        } else if cleared > 0 {
            Ok(format!(
                "Permanent EcoQoS policy applied for {} ({cleared} running processes cleared).",
                app.name
            ))
        } else {
            Ok(format!("Permanent EcoQoS policy applied for {}.", app.name))
        }
    }

    pub fn remove_permanent_app(
        app: &ProtectedApp,
        remove_webview2: bool,
    ) -> Result<String, String> {
        run_machine_policy(false, &app.executables, 2, remove_webview2)?;
        if !app.package_pattern.is_empty() {
            revert_hkcu_uwp_bg(&app.package_pattern)?;
        }
        Ok(format!("Removed permanent policy for {}.", app.name))
    }

    pub fn inspect_all(apps: &[ProtectedApp]) -> (WhatsAppStatus, Vec<AppGuardStatus>) {
        let procs = snapshot_processes();
        let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut exe_by_pid: BTreeMap<u32, &str> = BTreeMap::new();
        for (pid, parent, exe) in &procs {
            children.entry(*parent).or_default().push(*pid);
            exe_by_pid.insert(*pid, exe.as_str());
        }

        let wv_env = read_machine_webview2_env();
        let wv_flags_active = has_all_webview2_flags(&wv_env);

        let mut statuses = Vec::with_capacity(apps.len());
        for app in apps {
            let mut roots = Vec::new();
            for (pid, _, exe) in &procs {
                if app.executables.iter().any(|target| target == exe) {
                    roots.push(*pid);
                }
            }
            let wv_count = if app.include_webview2 && !roots.is_empty() {
                collect_descendant_webview2(&roots, &children, &exe_by_pid).len()
            } else {
                0
            };
            let pfns = find_uwp_pfns(&app.package_pattern);
            let uwp_bg_active = read_uwp_bg_active(&pfns);
            statuses.push(AppGuardStatus {
                name: app.name.clone(),
                running_count: roots.len(),
                webview2_count: wv_count,
                ifeo_active: read_ifeo_active(&app.executables),
                uwp_bg_active,
                webview2_flags_active: app.include_webview2 && wv_flags_active,
            });
        }

        let wa = apps
            .iter()
            .find(|a| a.package_pattern.eq_ignore_ascii_case("whatsapp"))
            .cloned()
            .unwrap_or_else(whatsapp_app);
        let wa_pfns = find_uwp_pfns("WhatsApp");
        let mut wa_roots = Vec::new();
        for (pid, _, exe) in &procs {
            if exe.starts_with("whatsapp") {
                wa_roots.push(*pid);
            }
        }
        let wa_wv_count = if !wa_roots.is_empty() {
            collect_descendant_webview2(&wa_roots, &children, &exe_by_pid).len()
        } else {
            0
        };
        let wa_ifeo = read_ifeo_active(&["whatsapp.exe".into(), "whatsapp.root.exe".into()]);
        let wa_uwp = read_uwp_bg_active(&wa_pfns);
        let wa_live = apps
            .iter()
            .find(|a| a.package_pattern.eq_ignore_ascii_case("whatsapp"))
            .is_some_and(|a| a.live_guard);
        let is_protected_fully = wa_ifeo && wv_flags_active && (wa_pfns.is_empty() || wa_uwp);

        let wa_status = WhatsAppStatus {
            installed_pfns: wa_pfns,
            running_count: wa_roots.len(),
            webview2_count: wa_wv_count,
            live_guard_enabled: wa_live && wa.live_guard,
            ifeo_active: wa_ifeo,
            webview2_flags_active: wv_flags_active,
            uwp_bg_active: wa_uwp,
            is_protected_fully,
            platform_note: String::new(),
        };

        (wa_status, statuses)
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::collections::BTreeMap;

    extern "C" {
        fn geteuid() -> u32;
        fn setpriority(which: i32, who: u32, prio: i32) -> i32;
    }

    pub fn is_elevated() -> bool {
        unsafe { geteuid() == 0 }
    }

    fn linux_processes() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir("/proc") else {
            return out;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else {
                continue;
            };
            let Ok(pid) = pid_str.parse::<u32>() else {
                continue;
            };
            if let Ok(comm) = fs::read_to_string(entry.path().join("comm")) {
                let exe = comm.trim().to_ascii_lowercase();
                if !exe.is_empty() {
                    out.push((pid, exe));
                }
            }
        }
        out
    }

    pub fn running_apps() -> Vec<RunningAppInfo> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (_, exe) in linux_processes() {
            *counts.entry(exe).or_insert(0) += 1;
        }
        counts
            .into_iter()
            .map(|(exe, count)| RunningAppInfo { exe, count })
            .collect()
    }

    pub fn clear_live_throttling(apps: &[ProtectedApp]) -> usize {
        if !apps.iter().any(|a| a.live_guard) {
            return 0;
        }
        let procs = linux_processes();
        let mut count = 0;
        for (pid, exe) in procs {
            if let Some(app) = apps.iter().find(|a| {
                a.live_guard
                    && a.executables
                        .iter()
                        .any(|t| t.trim_end_matches(".exe") == exe)
            }) {
                let nice = match app.priority.as_str() {
                    "high" => -5,
                    "above_normal" => -2,
                    _ => 0,
                };
                if unsafe { setpriority(0, pid, nice) } == 0 {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn apply_machine_policy_direct(
        _exes: &[String],
        _priority_val: u32,
        _set_webview2: bool,
    ) -> Result<(), String> {
        Ok(())
    }

    pub fn remove_machine_policy_direct(
        _exes: &[String],
        _remove_webview2: bool,
    ) -> Result<(), String> {
        Ok(())
    }

    pub fn apply_permanent_app(
        app: &ProtectedApp,
        _restart_whatsapp: bool,
    ) -> Result<String, String> {
        let count = clear_live_throttling(std::slice::from_ref(app));
        Ok(format!(
            "Linux scheduling guard active for {} ({count} matching processes updated).",
            app.name
        ))
    }

    pub fn remove_permanent_app(
        app: &ProtectedApp,
        _remove_webview2: bool,
    ) -> Result<String, String> {
        Ok(format!("Removed guard policy for {}.", app.name))
    }

    pub fn inspect_all(apps: &[ProtectedApp]) -> (WhatsAppStatus, Vec<AppGuardStatus>) {
        let procs = linux_processes();
        let statuses = apps
            .iter()
            .map(|app| {
                let running_count = procs
                    .iter()
                    .filter(|(_, exe)| {
                        app.executables
                            .iter()
                            .any(|t| t.trim_end_matches(".exe") == exe)
                    })
                    .count();
                AppGuardStatus {
                    name: app.name.clone(),
                    running_count,
                    webview2_count: 0,
                    ifeo_active: false,
                    uwp_bg_active: false,
                    webview2_flags_active: false,
                }
            })
            .collect();
        let wa_live = apps
            .iter()
            .find(|a| a.package_pattern.eq_ignore_ascii_case("whatsapp"))
            .is_some_and(|a| a.live_guard);
        let wa_status = WhatsAppStatus {
            live_guard_enabled: wa_live,
            platform_note: "Windows Efficiency Mode (EcoQoS) is Windows-specific. On Linux, PulseControl monitors listed apps and maintains process scheduling priority.".into(),
            ..WhatsAppStatus::default()
        };
        (wa_status, statuses)
    }
}

pub use platform::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_exe_cases() {
        #[cfg(windows)]
        {
            assert_eq!(normalize_exe("Discord"), Some("discord.exe".into()));
            assert_eq!(
                normalize_exe("  \"WhatsApp.EXE\"  "),
                Some("whatsapp.exe".into())
            );
        }
        #[cfg(not(windows))]
        {
            assert_eq!(normalize_exe("discord"), Some("discord".into()));
            assert_eq!(
                normalize_exe("  \"WhatsApp.EXE\"  "),
                Some("whatsapp.exe".into())
            );
        }
        assert_eq!(normalize_exe(""), None);
        assert_eq!(normalize_exe(r"C:\bad\app.exe"), None);
        assert_eq!(normalize_exe("../evil.exe"), None);
        assert_eq!(normalize_exe("bad\tapp.exe"), None);
    }

    #[test]
    fn webview2_flag_merge_and_strip() {
        let legacy = "--custom-flag=1 --disable-features=UseEcoQoSForBackgroundProcess --disable-background-timer-throttling";
        let merged = merge_webview2_flags(legacy);
        assert!(has_all_webview2_flags(&merged));
        assert!(merged.contains("--custom-flag=1"));
        assert_eq!(
            merged
                .split_whitespace()
                .filter(|t| *t == "--disable-features=UseEcoQoSForBackgroundProcess")
                .count(),
            0
        );
        assert_eq!(
            merged
                .split_whitespace()
                .filter(|t| *t == "--disable-background-timer-throttling")
                .count(),
            1
        );

        let stripped = strip_webview2_flags(&merged);
        assert_eq!(stripped, "--custom-flag=1");
        assert!(!has_all_webview2_flags(&stripped));
    }

    #[test]
    fn pfn_parsing() {
        assert_eq!(
            parse_pfn_from_full_name("5319275A.WhatsAppDesktop_2.2647.101.0_x64__cv1g1gvanyjgm"),
            Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm".into())
        );
        assert_eq!(parse_pfn_from_full_name("InvalidNoUnderscore"), None);
    }

    #[test]
    fn tsv_roundtrip() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("pulsecontrol_ecoguard_test_{}", std::process::id()));
        let file = dir.join("app_guard.tsv");
        let apps = vec![whatsapp_app(), presets()[0].clone()];
        save(&file, &apps).unwrap();
        let loaded = load(&file);
        assert_eq!(loaded, apps);
        let _ = fs::remove_dir_all(&dir);
    }
}
