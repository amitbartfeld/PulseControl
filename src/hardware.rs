use std::{fs, path::Path, process::Command, thread, time::Duration};
pub type R<T> = Result<T, String>;
pub fn read(p: impl AsRef<Path>) -> R<String> {
    fs::read_to_string(p)
        .map(|s| s.trim().to_owned())
        .map_err(|e| e.to_string())
}
#[cfg(target_os = "linux")]
pub fn write(p: impl AsRef<Path>, v: &str) -> R<()> {
    fs::write(p, v).map_err(|e| e.to_string())
}
#[cfg(target_os = "linux")]
pub fn entries(p: &str) -> Vec<std::path::PathBuf> {
    fs::read_dir(p)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect()
}
pub fn cmd(program: &str, args: &[&str]) -> R<String> {
    let mut c = Command::new(program);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let out = c.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
#[derive(Clone, Debug)]
pub struct Status {
    pub ac: Option<bool>,
    pub battery: Option<u8>,
    pub model: String,
}
#[derive(Clone, Debug)]
pub struct Control {
    pub id: &'static str,
    pub label: &'static str,
    pub value: String,
    pub options: Vec<String>,
    pub detail: &'static str,
}
fn ctrl(
    id: &'static str,
    label: &'static str,
    value: String,
    options: &[&str],
    detail: &'static str,
) -> Control {
    Control {
        id,
        label,
        value,
        options: options.iter().map(|s| s.to_string()).collect(),
        detail,
    }
}
#[cfg(windows)]
mod platform {
    use super::*;
    use std::{ffi::c_void, ptr::null_mut};
    #[repr(C)]
    struct PowerStatus {
        ac: u8,
        flag: u8,
        pct: u8,
        system: u8,
        life: u32,
        full: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Guid {
        a: u32,
        b: u16,
        c: u16,
        d: [u8; 8],
    }
    const BAL: Guid = Guid {
        a: 0,
        b: 0,
        c: 0,
        d: [0; 8],
    };
    const ECO: Guid = Guid {
        a: 0x961cc777,
        b: 0x2547,
        c: 0x4f9d,
        d: [0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b, 0x8a, 0x7a],
    };
    const PERF: Guid = Guid {
        a: 0xded574b5,
        b: 0x45a0,
        c: 0x4f42,
        d: [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38],
    };
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(p: *mut PowerStatus) -> i32;
        fn CreateFileW(
            n: *const u16,
            a: u32,
            s: u32,
            sa: *mut c_void,
            d: u32,
            f: u32,
            t: *mut c_void,
        ) -> *mut c_void;
        fn DeviceIoControl(
            h: *mut c_void,
            c: u32,
            i: *const u32,
            il: u32,
            o: *mut u32,
            ol: u32,
            r: *mut u32,
            x: *mut c_void,
        ) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(n: *const u16, h: usize, f: u32) -> usize;
        fn GetProcAddress(h: usize, n: *const u8) -> usize;
        fn FreeLibrary(h: usize) -> i32;
    }
    fn power_api<T>(name: &[u8], call: impl FnOnce(usize) -> T) -> R<T> {
        let dll: Vec<u16> = "powrprof.dll".encode_utf16().chain([0]).collect();
        unsafe {
            let h = LoadLibraryExW(dll.as_ptr(), 0, 0x800);
            if h == 0 {
                return Err("Power API unavailable".into());
            }
            let p = GetProcAddress(h, name.as_ptr());
            if p == 0 {
                FreeLibrary(h);
                return Err("Power mode API unavailable".into());
            }
            let r = call(p);
            FreeLibrary(h);
            Ok(r)
        }
    }
    fn energy(code: u32, input: u32) -> R<u32> {
        let n: Vec<u16> = r"\\.\EnergyDrv".encode_utf16().chain([0]).collect();
        unsafe {
            let h = CreateFileW(n.as_ptr(), 3, 3, null_mut(), 3, 0x80, null_mut());
            if h as isize == -1 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let (mut out, mut got) = (0, 0);
            let ok = DeviceIoControl(h, code, &input, 4, &mut out, 4, &mut got, null_mut());
            let err = std::io::Error::last_os_error();
            CloseHandle(h);
            if ok == 0 {
                return Err(err.to_string());
            }
            if got != 4 {
                return Err("Unexpected driver reply".into());
            }
            Ok(out)
        }
    }
    const CHARGE: u32 = 0x831020F8;
    const USB: u32 = 0x831020E8;
    fn charge() -> R<String> {
        let x = energy(CHARGE, 0xff)?.swap_bytes();
        if x & (1 << 17) != 0 {
            Ok(if x & (1 << 26) != 0 {
                "rapid"
            } else {
                "normal"
            }
            .into())
        } else if x & (1 << 29) != 0 {
            Ok("conservation".into())
        } else {
            Err("Unrecognized charging state".into())
        }
    }
    fn usb() -> R<String> {
        let x = energy(USB, 2)?.swap_bytes();
        Ok(if x & (1 << 31) == 0 {
            "off"
        } else if x & (1 << 23) != 0 {
            "always"
        } else {
            "sleep"
        }
        .into())
    }
    fn overlay() -> R<String> {
        let mut g = BAL;
        let n = power_api(b"PowerGetActualOverlayScheme\0", |p| unsafe {
            let f: extern "system" fn(*mut Guid) -> u32 = std::mem::transmute(p);
            f(&mut g)
        })?;
        if n != 0 {
            return Err(format!("Power API error {n}"));
        }
        Ok(if g == ECO {
            "quiet"
        } else if g == PERF {
            "performance"
        } else if g == BAL {
            "balanced"
        } else {
            return Err("Unknown power mode".into());
        }
        .into())
    }
    fn ps(s: &str) -> R<String> {
        cmd(
            "powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", s],
        )
    }
    fn game(method: &str, data: Option<u32>) -> R<String> {
        let arg = data
            .map(|n| format!(" -Arguments @{{Data=[uint32]{n}}}"))
            .unwrap_or_default();
        ps(&format!("$ErrorActionPreference='Stop'; $i=Get-CimInstance -Namespace root/wmi -ClassName LENOVO_GAMEZONE_DATA | Select-Object -First 1; if(!$i){{throw 'Interface unavailable'}}; $r=Invoke-CimMethod -InputObject $i -MethodName {method}{arg}; if($r.PSObject.Properties.Name -contains 'Data'){{$r.Data}}"))
    }
    fn thermal() -> R<String> {
        if game("IsSupportSmartFan", None)? != "1" {
            return Err("Smart fan unavailable".into());
        }
        match game("GetSmartFanMode", None)?.as_str() {
            "1" => Ok("quiet".into()),
            "2" => Ok("balanced".into()),
            "3" => Ok("performance".into()),
            _ => Err("Unknown thermal state".into()),
        }
    }
    pub fn status() -> Status {
        let mut p = PowerStatus {
            ac: 255,
            flag: 255,
            pct: 255,
            system: 0,
            life: 0,
            full: 0,
        };
        let ok = unsafe { GetSystemPowerStatus(&mut p) } != 0;
        Status {
            ac: if ok && p.ac <= 1 {
                Some(p.ac == 1)
            } else {
                None
            },
            battery: if ok && p.pct <= 100 {
                Some(p.pct)
            } else {
                None
            },
            model: "Windows · Lenovo capability detection".into(),
        }
    }
    pub fn controls() -> Vec<Control> {
        let mut v = vec![];
        if let Ok(x) = overlay() {
            v.push(ctrl("power","Windows power & intelligent cooling",x,&["quiet","balanced","performance"],"On supported Yoga models this also changes Lenovo intelligent cooling. Not a manual RPM setting."));
        }
        if let Ok(x) = charge() {
            v.push(ctrl(
                "charge",
                "Battery charging",
                x,
                &["normal", "conservation", "rapid"],
                "Conservation uses your firmware-defined charge limit.",
            ));
        }
        if let Ok(x) = usb() {
            v.push(ctrl(
                "usb",
                "Always-on USB",
                x,
                &["off", "sleep", "always"],
                "USB charging while asleep or off, if supported.",
            ));
        }
        if let Ok(x) = thermal() {
            v.push(ctrl(
                "thermal",
                "Lenovo thermal profile",
                x,
                &["quiet", "balanced", "performance"],
                "Firmware-managed fan and power profile.",
            ));
        }
        if let Ok(x)=ps("$ErrorActionPreference='Stop'; (Get-CimInstance -Namespace root/wmi -Class WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness"){if x.parse::<u8>().is_ok(){v.push(ctrl("brightness","Internal display brightness",x,&["10","25","50","75","100"],"Built-in display only."));}}
        v
    }
    fn verify(f: impl Fn() -> R<String>, v: &str) -> R<()> {
        for _ in 0..10 {
            if f().as_deref() == Ok(v) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err("Device did not confirm requested value".into())
    }
    pub fn set(id: &str, v: &str) -> R<()> {
        match id {
            "power" => {
                overlay()?;
                let g = match v {
                    "quiet" => ECO,
                    "balanced" => BAL,
                    "performance" => PERF,
                    _ => return Err("Invalid mode".into()),
                };
                let n = power_api(b"PowerSetActiveOverlayScheme\0", |p| unsafe {
                    let f: extern "system" fn(Guid) -> u32 = std::mem::transmute(p);
                    f(g)
                })?;
                if n != 0 {
                    return Err(format!("Power API error {n}"));
                }
                verify(overlay, v)
            }
            "charge" => {
                let old = charge()?;
                if old == v {
                    return Ok(());
                }
                let codes: &[u32] = match (old.as_str(), v) {
                    ("rapid", "conservation") => &[8, 3],
                    (_, "conservation") => &[3],
                    ("conservation", "normal") => &[5],
                    (_, "normal") => &[8],
                    ("conservation", "rapid") => &[5, 7],
                    (_, "rapid") => &[7],
                    _ => return Err("Invalid charging mode".into()),
                };
                for &c in codes {
                    energy(CHARGE, c)?;
                }
                verify(charge, v)
            }
            "usb" => {
                usb()?;
                let codes: &[u32] = match v {
                    "off" => &[0xb, 0x12],
                    "sleep" => &[0xa, 0x12],
                    "always" => &[0xa, 0x13],
                    _ => return Err("Invalid USB mode".into()),
                };
                for &c in codes {
                    energy(USB, c)?;
                }
                verify(usb, v)
            }
            "thermal" => {
                thermal()?;
                let n = match v {
                    "quiet" => 1,
                    "balanced" => 2,
                    "performance" => 3,
                    _ => return Err("Invalid thermal profile".into()),
                };
                if n == 3 && status().ac != Some(true) {
                    return Err("Performance thermal mode requires AC".into());
                }
                game("SetSmartFanMode", Some(n))?;
                verify(thermal, v)
            }
            "brightness" => {
                let n: u8 = v.parse().map_err(|_| "Invalid brightness")?;
                if n > 100 || n < 5 {
                    return Err("Brightness must be 5–100".into());
                }
                ps(&format!("$ErrorActionPreference='Stop'; $i=Get-CimInstance -Namespace root/wmi -Class WmiMonitorBrightnessMethods | Select-Object -First 1; if(!$i){{throw 'No monitor'}}; Invoke-CimMethod -InputObject $i -MethodName WmiSetBrightness -Arguments @{{Brightness=[byte]{n};Timeout=[uint32]0}} | Out-Null"))?;
                Ok(())
            }
            _ => Err("Unsupported control".into()),
        }
    }
    #[repr(C)]
    struct ProcessEntry {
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
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(h: *mut c_void, p: *mut ProcessEntry) -> i32;
        fn Process32NextW(h: *mut c_void, p: *mut ProcessEntry) -> i32;
    }
    pub fn processes() -> Vec<String> {
        unsafe {
            let h = CreateToolhelp32Snapshot(2, 0);
            if h as isize == -1 {
                return vec![];
            }
            let mut e: ProcessEntry = std::mem::zeroed();
            e.size = std::mem::size_of::<ProcessEntry>() as u32;
            let mut out = vec![];
            let mut ok = Process32FirstW(h, &mut e);
            while ok != 0 {
                let n = e.exe.iter().position(|x| *x == 0).unwrap_or(260);
                out.push(String::from_utf16_lossy(&e.exe[..n]).to_ascii_lowercase());
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
            out
        }
    }
    #[repr(C)]
    struct Ft {
        lo: u32,
        hi: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(i: *mut Ft, k: *mut Ft, u: *mut Ft) -> i32;
    }
    pub fn cpu_times() -> Option<(u64, u64)> {
        unsafe {
            let (mut i, mut k, mut u) = (
                Ft { lo: 0, hi: 0 },
                Ft { lo: 0, hi: 0 },
                Ft { lo: 0, hi: 0 },
            );
            if GetSystemTimes(&mut i, &mut k, &mut u) == 0 {
                return None;
            }
            let n = |f: Ft| ((f.hi as u64) << 32) | f.lo as u64;
            Some((n(i), n(k) + n(u)))
        }
    }
    pub fn diagnostics() -> Vec<String> {
        vec![
            format!("EnergyDrv battery: {:?}", charge()),
            format!("EnergyDrv USB: {:?}", usb()),
            format!("GameZone thermal: {:?}", thermal()),
            format!("Power overlay: {:?}", overlay()),
        ]
    }
}
#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::path::PathBuf;
    fn batteries() -> Vec<PathBuf> {
        entries("/sys/class/power_supply")
            .into_iter()
            .filter(|p| read(p.join("type")).as_deref() == Ok("Battery"))
            .collect()
    }
    fn conservation() -> Option<PathBuf> {
        entries("/sys/bus/platform/devices")
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with("VPC2004:")
            })
            .map(|p| p.join("conservation_mode"))
            .find(|p| p.exists())
    }
    fn threshold() -> Option<PathBuf> {
        batteries()
            .into_iter()
            .map(|p| p.join("charge_control_end_threshold"))
            .find(|p| p.exists())
    }
    fn charge_types() -> Option<PathBuf> {
        batteries()
            .into_iter()
            .map(|p| p.join("charge_types"))
            .find(|p| p.exists())
    }
    fn light(root: &str, kind: &str) -> Option<PathBuf> {
        entries(root).into_iter().find(|p| {
            p.join("brightness").exists()
                && p.join("max_brightness").exists()
                && p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .contains(kind)
        })
    }
    const PROFILE: &str = "/sys/firmware/acpi/platform_profile";
    const CHOICES: &str = "/sys/firmware/acpi/platform_profile_choices";
    pub fn status() -> Status {
        let acs = entries("/sys/class/power_supply")
            .into_iter()
            .filter(|p| {
                matches!(
                    read(p.join("type")).as_deref(),
                    Ok("Mains" | "USB" | "USB_C" | "USB_PD")
                )
            })
            .filter_map(|p| read(p.join("online")).ok())
            .collect::<Vec<_>>();
        Status {
            ac: if acs.is_empty() {
                None
            } else {
                Some(acs.iter().any(|s| s == "1"))
            },
            battery: batteries()
                .first()
                .and_then(|p| read(p.join("capacity")).ok()?.parse().ok()),
            model: read("/sys/class/dmi/id/product_name").unwrap_or_else(|_| "Linux laptop".into()),
        }
    }
    pub fn controls() -> Vec<Control> {
        let mut v = vec![];
        if let (Ok(x), Ok(c)) = (read(PROFILE), read(CHOICES)) {
            let opts = c.split_whitespace().collect::<Vec<_>>();
            v.push(ctrl(
                "thermal",
                "Firmware thermal profile",
                x,
                &opts,
                "Kernel platform profile; firmware manages fans.",
            ));
        }
        if let Some(p) = conservation() {
            if let Ok(x) = read(p) {
                v.push(ctrl(
                    "charge",
                    "Conservation mode",
                    if x == "1" { "conservation" } else { "normal" }.into(),
                    &["normal", "conservation"],
                    "Firmware-defined charge limit.",
                ));
            }
        } else if let Some(p) = charge_types() {
            if let Ok(x) = read(p) {
                let opts = x
                    .split_whitespace()
                    .map(|s| s.trim_matches(&['[', ']'][..]))
                    .collect::<Vec<_>>();
                let active = x
                    .split_whitespace()
                    .find(|s| s.starts_with('['))
                    .unwrap_or("")
                    .trim_matches(&['[', ']'][..]);
                if !active.is_empty() {
                    v.push(ctrl(
                        "charge_type",
                        "Battery charging type",
                        active.into(),
                        &opts,
                        "Kernel-reported charge types.",
                    ));
                }
            }
        }
        if let Some(p) = threshold() {
            if let Ok(x) = read(p) {
                v.push(ctrl(
                    "limit",
                    "Maximum charge percent",
                    x,
                    &["50", "60", "70", "80", "90", "100"],
                    "Kernel-supported threshold. First supported battery.",
                ));
            }
        }
        for (id, label, root, kind) in [
            (
                "brightness",
                "Display brightness",
                "/sys/class/backlight",
                "",
            ),
            (
                "keyboard",
                "Keyboard backlight",
                "/sys/class/leds",
                "kbd_backlight",
            ),
        ] {
            if let Some(p) = light(root, kind) {
                if let (Ok(x), Ok(max)) =
                    (read(p.join("brightness")), read(p.join("max_brightness")))
                {
                    if let (Ok(a), Ok(b)) = (x.parse::<u32>(), max.parse::<u32>()) {
                        if b > 0 {
                            v.push(ctrl(
                                id,
                                label,
                                (a * 100 / b).to_string(),
                                &["0", "10", "25", "50", "75", "100"],
                                "Kernel brightness interface.",
                            ));
                        }
                    }
                }
            }
        }
        v
    }
    fn checked(p: PathBuf, v: &str) -> R<()> {
        write(&p, v)?;
        if read(&p)? != v {
            return Err("Kernel did not confirm requested value".into());
        }
        Ok(())
    }
    pub fn set(id: &str, v: &str) -> R<()> {
        match id {
            "thermal" => {
                if !read(CHOICES)?.split_whitespace().any(|s| s == v) {
                    return Err("Unsupported profile".into());
                }
                checked(PROFILE.into(), v)
            }
            "charge" => {
                let p = conservation().ok_or("Conservation unavailable")?;
                checked(
                    p,
                    match v {
                        "normal" => "0",
                        "conservation" => "1",
                        _ => return Err("Invalid mode".into()),
                    },
                )
            }
            "charge_type" => {
                let p = charge_types().ok_or("Charge types unavailable")?;
                if !read(&p)?
                    .split_whitespace()
                    .any(|s| s.trim_matches(&['[', ']'][..]) == v)
                {
                    return Err("Invalid charge type".into());
                }
                write(&p, v)?;
                if !read(p)?.contains(&format!("[{v}]")) {
                    return Err("Unconfirmed charge type".into());
                }
                Ok(())
            }
            "limit" => {
                let n: u8 = v.parse().map_err(|_| "Invalid limit")?;
                if !(50..=100).contains(&n) {
                    return Err("Limit must be 50–100".into());
                }
                let p = threshold().ok_or("Threshold unavailable")?;
                if let Ok(s) = read(p.with_file_name("charge_control_start_threshold")) {
                    if s.parse::<u8>().unwrap_or(0) >= n {
                        return Err("End threshold must exceed current start threshold".into());
                    }
                }
                checked(p, v)
            }
            "brightness" | "keyboard" => {
                let n: u32 = v.parse().map_err(|_| "Invalid brightness")?;
                if n > 100 || (id == "brightness" && n < 5) {
                    return Err("Invalid brightness".into());
                }
                let p = if id == "brightness" {
                    light("/sys/class/backlight", "")
                } else {
                    light("/sys/class/leds", "kbd_backlight")
                }
                .ok_or("Brightness unavailable")?;
                let m: u32 = read(p.join("max_brightness"))?
                    .parse()
                    .map_err(|_| "Invalid max brightness")?;
                let val = (n * m + 50) / 100;
                checked(
                    p.join("brightness"),
                    &val.max(if id == "brightness" { 1 } else { 0 }).to_string(),
                )
            }
            _ => Err("Unsupported control".into()),
        }
    }
    pub fn cpu_times() -> Option<(u64, u64)> {
        let text = read("/proc/stat").ok()?;
        let nums = text
            .lines()
            .next()?
            .split_whitespace()
            .skip(1)
            .take(8)
            .map(|n| n.parse::<u64>().ok())
            .collect::<Option<Vec<_>>>()?;
        if nums.len() < 4 {
            return None;
        }
        Some((
            nums[3] + nums.get(4).copied().unwrap_or(0),
            nums.iter().sum(),
        ))
    }
    pub fn diagnostics() -> Vec<String> {
        vec![
            format!("Kernel platform profile: {:?}", read(PROFILE)),
            format!("Conservation path: {:?}", conservation()),
            format!("Charge types: {:?}", charge_types()),
            format!("Charge limit path: {:?}", threshold()),
        ]
    }
    pub fn processes() -> Vec<String> {
        entries("/proc")
            .into_iter()
            .filter_map(|p| read(p.join("comm")).ok())
            .map(|s| s.to_ascii_lowercase())
            .collect()
    }
}
pub use platform::*;
