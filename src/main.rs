#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod boost;
mod desktop;
mod engine;
mod hardware;
mod lifecycle;
mod prefs;
mod rules;
mod smart;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(windows)]
    if args.get(1).is_some_and(|a| a == "--quit") {
        std::process::exit(if lifecycle::signal(lifecycle::EXIT) {
            0
        } else {
            1
        });
    }
    if args.len() > 1 && args[1] != "--background" && args[1] != "--wait-restart" {
        #[cfg(windows)]
        unsafe {
            #[link(name = "kernel32")]
            extern "system" {
                fn AttachConsole(pid: u32) -> i32;
            }
            AttachConsole(u32::MAX);
        }
        match args[1].as_str() {
            "probe" => {
                println!("{:?}", hardware::status());
                for c in hardware::controls() {
                    println!("{}: {} [{}]", c.id, c.value, c.options.join(", "));
                }
                for d in hardware::diagnostics() {
                    println!("{d}")
                }
            }
            "set" if args.len() == 4 => {
                if let Err(e) = hardware::set(&args[2], &args[3]) {
                    eprintln!("{e}");
                    std::process::exit(1)
                }
            }
            _ => {
                eprintln!("Usage: pulsecontrol [probe | set CONTROL VALUE]");
                std::process::exit(2)
            }
        }
        return;
    }
    if args.get(1).is_some_and(|a| a == "--wait-restart") {
        std::thread::sleep(std::time::Duration::from_millis(1800));
    }
    let Some(_instance) = single_instance() else {
        return;
    };
    if let Err(e) = desktop::run() {
        eprintln!("PulseControl: {e}")
    }
}

#[cfg(windows)]
struct Instance(usize);
#[cfg(windows)]
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            #[link(name = "kernel32")]
            extern "system" {
                fn CloseHandle(h: *mut std::ffi::c_void) -> i32;
            }
            CloseHandle(self.0 as *mut std::ffi::c_void);
        }
    }
}
#[cfg(windows)]
fn single_instance() -> Option<Instance> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(a: usize, owner: i32, n: *const u16) -> usize;
        fn GetLastError() -> u32;
        fn CloseHandle(h: *mut std::ffi::c_void) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> usize;
        fn ShowWindow(h: usize, cmd: i32) -> i32;
        fn SetForegroundWindow(h: usize) -> i32;
    }
    let n: Vec<u16> = r"Local\PulseControl.Native.02"
        .encode_utf16()
        .chain([0])
        .collect();
    unsafe {
        let h = CreateMutexW(0, 0, n.as_ptr());
        if h == 0 {
            return None;
        }
        if GetLastError() == 183 {
            CloseHandle(h as *mut std::ffi::c_void);
            if lifecycle::signal(lifecycle::SHOW) {
                lifecycle::show_window();
                return None;
            }
            let title: Vec<u16> = "PulseControl".encode_utf16().chain([0]).collect();
            let w = FindWindowW(std::ptr::null(), title.as_ptr());
            if w != 0 {
                ShowWindow(w, 9);
                SetForegroundWindow(w);
            }
            return None;
        }
        Some(Instance(h))
    }
}
#[cfg(target_os = "linux")]
fn single_instance() -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    #[link(name = "c")]
    extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    let folder = base.join("PulseControl");
    std::fs::create_dir_all(&folder).ok()?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(folder.join("instance.lock"))
        .ok()?;
    if unsafe { flock(f.as_raw_fd(), 2 | 4) } != 0 {
        return None;
    }
    Some(f)
}
