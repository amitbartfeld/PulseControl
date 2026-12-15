#[cfg(windows)]
mod native {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(a: usize, manual: i32, initial: i32, name: *const u16) -> usize;
        fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> usize;
        fn SetEvent(h: usize) -> i32;
        fn WaitForMultipleObjects(n: u32, hs: *const usize, all: i32, ms: u32) -> u32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> usize;
        fn ShowWindow(h: usize, cmd: i32) -> i32;
        fn SetForegroundWindow(h: usize) -> i32;
        fn PostMessageW(h: usize, msg: u32, w: usize, l: isize) -> i32;
    }
    pub const EXIT: &str = r"Local\PulseControl.Native.Exit.04";
    pub const SHOW: &str = r"Local\PulseControl.Native.Show.04";
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    pub fn signal(name: &str) -> bool {
        unsafe {
            let h = OpenEventW(2, 0, wide(name).as_ptr());
            if h == 0 {
                return false;
            }
            let ok = SetEvent(h) != 0;
            CloseHandle(h as *mut c_void);
            ok
        }
    }
    pub fn show_window() {
        unsafe {
            let h = FindWindowW(std::ptr::null(), wide("PulseControl").as_ptr());
            if h != 0 {
                ShowWindow(h, 9);
                SetForegroundWindow(h);
                PostMessageW(h, 0, 0, 0);
            }
        }
    }
    pub fn listen(on_show: impl Fn() + Send + 'static, on_exit: impl Fn() + Send + 'static) {
        let handles = unsafe {
            [
                CreateEventW(0, 0, 0, wide(SHOW).as_ptr()),
                CreateEventW(0, 0, 0, wide(EXIT).as_ptr()),
            ]
        };
        if handles.contains(&0) {
            for h in handles {
                if h != 0 {
                    unsafe {
                        CloseHandle(h as *mut c_void);
                    }
                }
            }
            return;
        }
        std::thread::spawn(move || {
            loop {
                let r = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, u32::MAX) };
                match r {
                    0 => on_show(),
                    1 => {
                        on_exit();
                        break;
                    }
                    _ => break,
                }
            }
            for h in handles {
                unsafe {
                    CloseHandle(h as *mut c_void);
                }
            }
        });
    }
}
#[cfg(windows)]
pub use native::*;
