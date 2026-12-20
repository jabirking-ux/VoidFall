#![allow(non_snake_case, non_camel_case_types)]

#[cfg(windows)]
mod wd {
    use std::ffi::c_void;
    use std::io::{BufRead, BufReader};
    use std::os::windows::io::FromRawHandle;
    use std::ptr;
    use std::time::Duration;

    type HANDLE = *mut c_void;
    type BOOL = i32;
    type DWORD = u32;

    const SYNCHRONIZE: DWORD = 0x0010_0000;
    const GENERIC_READ: DWORD = 0x8000_0000;
    const OPEN_EXISTING: DWORD = 3;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
        fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
        fn CloseHandle(hObject: HANDLE) -> BOOL;
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: DWORD,
            dwShareMode: DWORD,
            lpSecurityAttributes: *const c_void,
            dwCreationDisposition: DWORD,
            dwFlagsAndAttributes: DWORD,
            hTemplateFile: HANDLE,
        ) -> HANDLE;
        fn CreateEventW(
            lpEventAttributes: *const c_void,
            bManualReset: BOOL,
            bInitialState: BOOL,
            lpName: *const u16,
        ) -> HANDLE;
        fn SetEvent(hEvent: HANDLE) -> BOOL;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn run() {
        let mut parent_pid: Option<DWORD> = None;
        let mut exe_to_relaunch: Option<String> = None;
        let args: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < args.len() {
            if args[i] == "--parent-pid" && i + 1 < args.len() {
                parent_pid = args[i + 1].parse::<DWORD>().ok();
                i += 2;
            } else if args[i] == "--exe" && i + 1 < args.len() {
                exe_to_relaunch = Some(args[i + 1].clone());
                i += 2;
            } else {
                i += 1;
            }
        }

        let target_exe = exe_to_relaunch.unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("voidfall.exe")))
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "voidfall.exe".to_string())
        });

        let alive_ev = unsafe {
            let mut ev = CreateEventW(ptr::null(), 1, 1, wide("Global\\MajinSonic.WatchdogAlive").as_ptr());
            if ev.is_null() {
                ev = CreateEventW(ptr::null(), 1, 1, wide("Local\\MajinSonic.WatchdogAlive").as_ptr());
            }
            ev
        };
        if !alive_ev.is_null() {
            let ev_addr = alive_ev as usize;
            std::thread::spawn(move || loop {
                unsafe { SetEvent(ev_addr as HANDLE) };
                std::thread::sleep(Duration::from_millis(500));
            });
        }

        // Connect to \\.\pipe\MajinSonic.Sync
        let mut clean_exit = false;
        let pipe_w = wide("\\\\.\\pipe\\MajinSonic.Sync");
        for _ in 0..20 {
            let h = unsafe {
                CreateFileW(
                    pipe_w.as_ptr(),
                    GENERIC_READ,
                    0,
                    ptr::null(),
                    OPEN_EXISTING,
                    0,
                    ptr::null_mut(),
                )
            };
            if !h.is_null() && (h as isize) != INVALID_HANDLE_VALUE {
                let file = unsafe { std::fs::File::from_raw_handle(h) };
                let mut reader = BufReader::new(file);
                let mut line = String::new();
                while let Ok(n) = reader.read_line(&mut line) {
                    if n == 0 {
                        break;
                    }
                    if line.trim() == "CLEAN_EXIT" {
                        clean_exit = true;
                        break;
                    }
                    line.clear();
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }

        if !clean_exit {
            if let Some(pid) = parent_pid {
                unsafe {
                    let ph = OpenProcess(SYNCHRONIZE, 0, pid);
                    if !ph.is_null() {
                        let _ = WaitForSingleObject(ph, 1000);
                        CloseHandle(ph);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(500));
            let _ = std::process::Command::new(&target_exe).spawn();
        }
    }
}

fn main() {
    #[cfg(windows)]
    wd::run();
}
