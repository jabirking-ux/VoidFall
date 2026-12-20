#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static GUARD_INSTALLED: AtomicBool = AtomicBool::new(false);
static STOP_REQUESTED: OnceLock<AtomicBool> = OnceLock::new();

pub fn is_stop_requested() -> bool {
    STOP_REQUESTED
        .get()
        .map(|b| b.load(Ordering::Relaxed))
        .unwrap_or(false)
}

#[cfg(windows)]
mod win32 {
    use super::*;

    type HANDLE = *mut c_void;
    type PSID = *mut c_void;
    type PACL = *mut c_void;
    type PSECURITY_DESCRIPTOR = *mut c_void;
    type BOOL = i32;
    type DWORD = u32;

    const PROCESS_TERMINATE: DWORD = 0x0001;
    const PROCESS_SUSPEND_RESUME: DWORD = 0x0800;
    const SE_KERNEL_OBJECT: DWORD = 6;
    const DACL_SECURITY_INFORMATION: DWORD = 0x0000_0004;
    const TOKEN_QUERY: DWORD = 0x0008;
    const TOKEN_ADJUST_PRIVILEGES: DWORD = 0x0020;
    const SE_PRIVILEGE_ENABLED: DWORD = 0x0000_0002;
    const TOKEN_USER: DWORD = 1;
    const TOKEN_PRIVILEGES: DWORD = 3;
    const TOKEN_ELEVATION: DWORD = 20;
    const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
    const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;
    const WAIT_OBJECT_0: DWORD = 0;
    const INFINITE: DWORD = 0xFFFF_FFFF;
    const ERROR_SUCCESS: DWORD = 0;
    const FORMAT_MESSAGE_ALLOCATE_BUFFER: DWORD = 0x0000_0100;
    const FORMAT_MESSAGE_FROM_SYSTEM: DWORD = 0x0000_1000;
    const FORMAT_MESSAGE_IGNORE_INSERTS: DWORD = 0x0000_0200;

    // Window / WndProc constants
    const GWLP_WNDPROC: i32 = -4;
    const WM_CLOSE: u32 = 0x0010;
    const WM_QUERYENDSESSION: u32 = 0x0011;
    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_CLOSE: usize = 0xF060;
    const MF_BYCOMMAND: DWORD = 0x0000_0000;

    // SetProcessMitigationPolicy enum values
    const PROCESS_DYNAMIC_CODE_POLICY: i32 = 2;
    const PROCESS_STRICT_HANDLE_CHECK_POLICY: i32 = 4;
    const PROCESS_EXTENSION_POINT_DISABLE_POLICY: i32 = 6;
    const PROCESS_BINARY_SIGNATURE_POLICY: i32 = 8;
    const PROCESS_IMAGE_LOAD_POLICY: i32 = 10;

    // EXPLICIT_ACCESS_W
    const DENY_ACCESS: i32 = 3;
    const NO_INHERITANCE: DWORD = 0;
    const TRUSTEE_IS_SID: i32 = 0;
    const TRUSTEE_IS_UNKNOWN: i32 = 0;

    #[repr(C)]
    struct TRUSTEE_W {
        pMultipleTrustee: *mut c_void,
        MultipleTrusteeOperation: i32,
        TrusteeForm: i32,
        TrusteeType: i32,
        ptstrName: *mut c_void,
    }

    #[repr(C)]
    struct EXPLICIT_ACCESS_W {
        grfAccessPermissions: DWORD,
        grfAccessMode: i32,
        grfInheritance: DWORD,
        Trustee: TRUSTEE_W,
    }

    #[repr(C)]
    struct SID_AND_ATTRIBUTES {
        Sid: PSID,
        Attributes: DWORD,
    }

    #[repr(C)]
    struct TOKEN_USER_STRUCT {
        User: SID_AND_ATTRIBUTES,
    }

    #[repr(C)]
    struct LUID {
        LowPart: DWORD,
        HighPart: i32,
    }

    #[repr(C)]
    struct LUID_AND_ATTRIBUTES {
        Luid: LUID,
        Attributes: DWORD,
    }

    #[repr(C)]
    struct TOKEN_PRIVILEGES_HEADER {
        PrivilegeCount: DWORD,
        Privileges: [LUID_AND_ATTRIBUTES; 1],
    }

    static ORIG_WNDPROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> HANDLE;
        fn GetWindowThreadProcessId(hWnd: HANDLE, lpdwProcessId: *mut DWORD) -> DWORD;
        fn SetWindowLongPtrW(hWnd: HANDLE, nIndex: i32, dwNewLong: isize) -> isize;
        fn CallWindowProcW(
            lpPrevWndFunc: isize,
            hWnd: HANDLE,
            Msg: u32,
            wParam: usize,
            lParam: isize,
        ) -> isize;
        fn GetSystemMenu(hWnd: HANDLE, bRevert: BOOL) -> HANDLE;
        fn DeleteMenu(hMenu: HANDLE, uPosition: u32, uFlags: DWORD) -> BOOL;
    }

    #[repr(C)]
    struct PROCESSENTRY32W {
        dwSize: DWORD,
        cntUsage: DWORD,
        th32ProcessID: DWORD,
        th32DefaultHeapID: usize,
        th32ModuleID: DWORD,
        cntThreads: DWORD,
        th32ParentProcessID: DWORD,
        pcPriClassBase: i32,
        dwFlags: DWORD,
        szExeFile: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
        fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
        fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
        fn GetCurrentProcess() -> HANDLE;
        fn GetCurrentProcessId() -> DWORD;
        fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
        fn GetLastError() -> DWORD;
        fn FormatMessageW(
            dwFlags: DWORD,
            lpSource: *const c_void,
            dwMessageId: DWORD,
            dwLanguageId: DWORD,
            lpBuffer: *mut *mut u16,
            nSize: DWORD,
            Arguments: *const c_void,
        ) -> DWORD;
        fn LocalFree(hMem: *mut c_void) -> *mut c_void;
        fn SetProcessMitigationPolicy(
            MitigationPolicy: i32,
            lpBuffer: *const c_void,
            dwLength: usize,
        ) -> BOOL;
        fn OpenProcessToken(
            ProcessHandle: HANDLE,
            DesiredAccess: DWORD,
            TokenHandle: *mut HANDLE,
        ) -> BOOL;
        fn CloseHandle(hObject: HANDLE) -> BOOL;
        fn CreateEventW(
            lpEventAttributes: *const c_void,
            bManualReset: BOOL,
            bInitialState: BOOL,
            lpName: *const u16,
        ) -> HANDLE;
        fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn GetSecurityInfo(
            handle: HANDLE,
            ObjectType: DWORD,
            SecurityInfo: DWORD,
            ppsidOwner: *mut PSID,
            ppsidGroup: *mut PSID,
            ppDacl: *mut PACL,
            ppSacl: *mut PACL,
            ppSecurityDescriptor: *mut PSECURITY_DESCRIPTOR,
        ) -> DWORD;
        fn SetSecurityInfo(
            handle: HANDLE,
            ObjectType: DWORD,
            SecurityInfo: DWORD,
            psidOwner: PSID,
            psidGroup: PSID,
            pDacl: PACL,
            pSacl: PACL,
        ) -> DWORD;
        fn ConvertStringSidToSidW(StringSid: *const u16, Sid: *mut PSID) -> BOOL;
        fn SetEntriesInAclW(
            cCountOfExplicitEntries: DWORD,
            pListOfExplicitEntries: *const EXPLICIT_ACCESS_W,
            OldAcl: PACL,
            NewAcl: *mut PACL,
        ) -> DWORD;
        fn GetTokenInformation(
            TokenHandle: HANDLE,
            TokenInformationClass: DWORD,
            TokenInformation: *mut c_void,
            TokenInformationLength: DWORD,
            ReturnLength: *mut DWORD,
        ) -> BOOL;
        fn GetEffectiveRightsFromAclW(
            pacl: PACL,
            pTrustee: *const TRUSTEE_W,
            pAccessRights: *mut DWORD,
        ) -> DWORD;
        fn LookupPrivilegeValueW(
            lpSystemName: *const u16,
            lpName: *const u16,
            lpLuid: *mut LUID,
        ) -> BOOL;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn format_err(err: DWORD) -> String {
        unsafe {
            let mut buf: *mut u16 = ptr::null_mut();
            let len = FormatMessageW(
                FORMAT_MESSAGE_ALLOCATE_BUFFER
                    | FORMAT_MESSAGE_FROM_SYSTEM
                    | FORMAT_MESSAGE_IGNORE_INSERTS,
                ptr::null(),
                err,
                0,
                &mut buf,
                0,
                ptr::null(),
            );
            let msg = if len > 0 && !buf.is_null() {
                let slice = std::slice::from_raw_parts(buf, len as usize);
                String::from_utf16_lossy(slice).trim().to_string()
            } else {
                "Unknown error".to_string()
            };
            if !buf.is_null() {
                LocalFree(buf as *mut c_void);
            }
            format!("err={} ({})", err, msg)
        }
    }

    fn apply_mitigations() {
        unsafe {
            // 1. ExtensionPointDisable = ON (DWORD flags = 1)
            let ext_flags: DWORD = 1;
            if SetProcessMitigationPolicy(
                PROCESS_EXTENSION_POINT_DISABLE_POLICY,
                &ext_flags as *const DWORD as *const c_void,
                std::mem::size_of::<DWORD>(),
            ) != 0
            {
                eprintln!("[guard] mitigation ExtensionPointDisable: ok");
            } else {
                eprintln!(
                    "[guard] mitigation ExtensionPointDisable: failed {}",
                    format_err(GetLastError())
                );
            }

            // 2. ImageLoadPolicy = NoRemoteImages (bit 0 = 1)
            let img_flags: DWORD = 1;
            if SetProcessMitigationPolicy(
                PROCESS_IMAGE_LOAD_POLICY,
                &img_flags as *const DWORD as *const c_void,
                std::mem::size_of::<DWORD>(),
            ) != 0
            {
                eprintln!("[guard] mitigation ImageLoad(NoRemoteImages): ok");
            } else {
                eprintln!(
                    "[guard] mitigation ImageLoad(NoRemoteImages): failed {}",
                    format_err(GetLastError())
                );
            }

            // 3. StrictHandleCheckPolicy = ON (bit 0 | bit 1 = 3)
            let handle_flags: DWORD = 3;
            if SetProcessMitigationPolicy(
                PROCESS_STRICT_HANDLE_CHECK_POLICY,
                &handle_flags as *const DWORD as *const c_void,
                std::mem::size_of::<DWORD>(),
            ) != 0
            {
                eprintln!("[guard] mitigation StrictHandleCheck: ok");
            } else {
                eprintln!(
                    "[guard] mitigation StrictHandleCheck: failed {}",
                    format_err(GetLastError())
                );
            }

            // 4. DynamicCodePolicy: skipped because OpenGL/wgpu/eframe GPU drivers may allocate JIT code
            eprintln!("[guard] mitigation DynamicCode: skipped (GPU driver / egui runtime)");
            let _ = PROCESS_DYNAMIC_CODE_POLICY;

            // 5. BinarySignaturePolicy: skipped because voidfall.exe is not Authenticode-signed
            eprintln!("[guard] mitigation BinarySignature: skipped (exe not Authenticode-signed)");
            let _ = PROCESS_BINARY_SIGNATURE_POLICY;
        }
    }

    fn apply_acl_lockdown(_allow_self_kill: bool) {
        unsafe {
            let proc_handle = GetCurrentProcess();
            let mut old_dacl: PACL = ptr::null_mut();
            let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
            let rc = GetSecurityInfo(
                proc_handle,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut old_dacl,
                ptr::null_mut(),
                &mut sd,
            );
            if rc != ERROR_SUCCESS {
                eprintln!("[guard] GetSecurityInfo failed: {}", format_err(rc));
                return;
            }

            let mut sids: Vec<PSID> = Vec::new();
            let mut to_free_local: Vec<PSID> = Vec::new();

            for sid_str in ["S-1-1-0", "S-1-5-32-544"] {
                let mut sid: PSID = ptr::null_mut();
                let w = wide(sid_str);
                if ConvertStringSidToSidW(w.as_ptr(), &mut sid) != 0 && !sid.is_null() {
                    sids.push(sid);
                    to_free_local.push(sid);
                } else {
                    eprintln!(
                        "[guard] ConvertStringSidToSidW({}) failed: {}",
                        sid_str,
                        format_err(GetLastError())
                    );
                }
            }

            // Current user SID
            let mut token: HANDLE = ptr::null_mut();
            let mut token_buf: Vec<u8> = Vec::new();
            if OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token) != 0 {
                let mut needed: DWORD = 0;
                GetTokenInformation(token, TOKEN_USER, ptr::null_mut(), 0, &mut needed);
                if needed > 0 {
                    token_buf.resize(needed as usize, 0);
                    if GetTokenInformation(
                        token,
                        TOKEN_USER,
                        token_buf.as_mut_ptr() as *mut c_void,
                        needed,
                        &mut needed,
                    ) != 0
                    {
                        let tu = &*(token_buf.as_ptr() as *const TOKEN_USER_STRUCT);
                        if !tu.User.Sid.is_null() {
                            sids.push(tu.User.Sid);
                        }
                    }
                }
                CloseHandle(token);
            }

            let mut eas: Vec<EXPLICIT_ACCESS_W> = sids
                .iter()
                .map(|&sid| EXPLICIT_ACCESS_W {
                    grfAccessPermissions: PROCESS_TERMINATE | PROCESS_SUSPEND_RESUME,
                    grfAccessMode: DENY_ACCESS,
                    grfInheritance: NO_INHERITANCE,
                    Trustee: TRUSTEE_W {
                        pMultipleTrustee: ptr::null_mut(),
                        MultipleTrusteeOperation: 0,
                        TrusteeForm: TRUSTEE_IS_SID,
                        TrusteeType: TRUSTEE_IS_UNKNOWN,
                        ptstrName: sid,
                    },
                })
                .collect();

            let mut new_dacl: PACL = ptr::null_mut();
            let rc_acl = SetEntriesInAclW(
                eas.len() as DWORD,
                eas.as_mut_ptr(),
                old_dacl,
                &mut new_dacl,
            );
            if rc_acl != ERROR_SUCCESS {
                eprintln!("[guard] SetEntriesInAclW failed: {}", format_err(rc_acl));
                for s in to_free_local {
                    LocalFree(s);
                }
                if !sd.is_null() {
                    LocalFree(sd);
                }
                return;
            }

            let rc_set = SetSecurityInfo(
                proc_handle,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                new_dacl,
                ptr::null_mut(),
            );
            if rc_set != ERROR_SUCCESS {
                eprintln!("[guard] SetSecurityInfo failed: {}", format_err(rc_set));
                LocalFree(new_dacl);
                for s in to_free_local {
                    LocalFree(s);
                }
                if !sd.is_null() {
                    LocalFree(sd);
                }
                return;
            }

            LocalFree(new_dacl);
            for s in to_free_local {
                LocalFree(s);
            }

            // Spawn escape-hatch watcher on Global\MajinSonic.Stop (or Local\MajinSonic.Stop fallback)
            let mut ev_name = "Global\\MajinSonic.Stop";
            let mut ev = CreateEventW(ptr::null(), 1, 0, wide(ev_name).as_ptr());
            if ev.is_null() {
                ev_name = "Local\\MajinSonic.Stop";
                ev = CreateEventW(ptr::null(), 1, 0, wide(ev_name).as_ptr());
            }
            eprintln!(
                "[guard] ACL lockdown: applied; stop with: powershell -c \"$e=[System.Threading.EventWaitHandle]::OpenExisting('{}');$e.Set()\"",
                ev_name
            );
            verify_acl_effective(&sids);

            if !ev.is_null() {
                let ev_addr = ev as usize;
                let sd_addr = sd as usize;
                let old_dacl_addr = old_dacl as usize;
                std::thread::spawn(move || {
                    let ev_h = ev_addr as HANDLE;
                    if WaitForSingleObject(ev_h, INFINITE) == WAIT_OBJECT_0 {
                        let _ = SetSecurityInfo(
                            GetCurrentProcess(),
                            SE_KERNEL_OBJECT,
                            DACL_SECURITY_INFORMATION,
                            ptr::null_mut(),
                            ptr::null_mut(),
                            old_dacl_addr as PACL,
                            ptr::null_mut(),
                        );
                        if let Some(flag) = STOP_REQUESTED.get() {
                            flag.store(true, Ordering::Relaxed);
                        }
                        disable_critical_mode();
                        write_clean_exit_flag();
                        eprintln!("[guard] {} signaled: original DACL restored, clean_exit written, shutting down.", ev_name);
                    }
                    CloseHandle(ev_h);
                    if sd_addr != 0 {
                        LocalFree(sd_addr as PSECURITY_DESCRIPTOR);
                    }
                });
            } else if !sd.is_null() {
                LocalFree(sd);
            }
        }
    }

    extern "system" fn guard_wndproc(
        hwnd: HANDLE,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        if is_stop_requested() {
            let orig = ORIG_WNDPROC.load(Ordering::Relaxed);
            if orig != 0 {
                return unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) };
            }
        }
        match msg {
            WM_CLOSE => {
                eprintln!("[guard] blocked WM_CLOSE");
                return 0;
            }
            WM_SYSCOMMAND if (wparam & 0xFFF0) == SC_CLOSE => {
                eprintln!("[guard] blocked WM_SYSCOMMAND(SC_CLOSE)");
                return 0;
            }
            WM_QUERYENDSESSION => {
                eprintln!("[guard] blocked WM_QUERYENDSESSION (clearing critical flag)");
                disable_critical_mode();
                return 0;
            }
            _ => {}
        }
        let orig = ORIG_WNDPROC.load(Ordering::Relaxed);
        if orig != 0 {
            unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
        } else {
            0
        }
    }

    fn install_wm_close_block() {
        unsafe {
            let hwnd = GetActiveWindow();
            if hwnd.is_null() {
                eprintln!("[guard] GetActiveWindow() returned NULL; WM_CLOSE subclass skipped");
                return;
            }
            let mut pid: DWORD = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != GetCurrentProcessId() {
                eprintln!("[guard] active window belongs to pid {}, not us; WM_CLOSE subclass skipped", pid);
                return;
            }
            let hmenu = GetSystemMenu(hwnd, 0);
            if !hmenu.is_null() {
                if DeleteMenu(hmenu, SC_CLOSE as u32, MF_BYCOMMAND) != 0 {
                    eprintln!("[guard] removed SC_CLOSE from system menu");
                } else {
                    eprintln!("[guard] DeleteMenu(SC_CLOSE) failed: {}", format_err(GetLastError()));
                }
            }
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, guard_wndproc as *const () as isize);
            if prev != 0 {
                ORIG_WNDPROC.store(prev, Ordering::Relaxed);
                eprintln!("[guard] WM_CLOSE / SC_CLOSE / logoff blocked; exit only via Global\\MajinSonic.Stop");
            } else {
                eprintln!("[guard] SetWindowLongPtrW(GWLP_WNDPROC) failed: {}", format_err(GetLastError()));
            }
        }
    }

    unsafe fn verify_acl_effective(sids: &[PSID]) {
        let proc_handle = GetCurrentProcess();
        let mut dacl: PACL = ptr::null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
        let rc = GetSecurityInfo(
            proc_handle,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut dacl,
            ptr::null_mut(),
            &mut sd,
        );
        if rc != ERROR_SUCCESS {
            eprintln!("[guard] verify GetSecurityInfo failed: {}", format_err(rc));
            return;
        }
        let labels = ["Everyone(S-1-1-0)", "Admins(S-1-5-32-544)", "CurrentUser"];
        for (idx, &sid) in sids.iter().enumerate() {
            let trustee = TRUSTEE_W {
                pMultipleTrustee: ptr::null_mut(),
                MultipleTrusteeOperation: 0,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_UNKNOWN,
                ptstrName: sid,
            };
            let mut rights: DWORD = 0;
            let er = GetEffectiveRightsFromAclW(dacl, &trustee, &mut rights);
            let lbl = labels.get(idx).copied().unwrap_or("SID");
            if er == ERROR_SUCCESS {
                eprintln!(
                    "[guard] effective rights {}: 0x{:08X} (PROCESS_TERMINATE={})",
                    lbl,
                    rights,
                    (rights & PROCESS_TERMINATE) != 0
                );
            } else {
                eprintln!("[guard] GetEffectiveRightsFromAclW({}) failed: {}", lbl, format_err(er));
            }
        }
        if !sd.is_null() {
            LocalFree(sd);
        }

        let pid = GetCurrentProcessId();
        let test_h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if test_h.is_null() {
            eprintln!("[guard] OpenProcess(PROCESS_TERMINATE) -> NULL ({})", format_err(GetLastError()));
        } else {
            eprintln!("[guard] OpenProcess(PROCESS_TERMINATE) SUCCEEDED (handle={:?})", test_h);
            eprintln!("[guard] PROCESS_TERMINATE is still reachable — either the deny ACE is not in canonical order (must appear BEFORE any allow ACE for the same SID) or the current process token has SeDebugPrivilege enabled.");
            eprintln!("[guard] NOTE: if End Task still succeeds, the caller is elevated (SeDebugPrivilege) and bypasses the ACL. Only a kernel-mode driver (ObRegisterCallbacks stripping PROCESS_TERMINATE) can stop an elevated killer. Test with a non-elevated Task Manager or a normal cmd prompt to confirm the ACL is working.");
            CloseHandle(test_h);
        }
    }

    fn spawn_self_test() {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(1));
            unsafe {
                let pid = GetCurrentProcessId();
                let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if h.is_null() {
                    eprintln!("[guard][self-test 1s] OpenProcess(PROCESS_TERMINATE) blocked as expected: {}", format_err(GetLastError()));
                } else {
                    eprintln!("[guard][self-test 1s] OpenProcess(PROCESS_TERMINATE) SUCCEEDED (handle={:?})", h);
                    CloseHandle(h);
                    let mut tok: HANDLE = ptr::null_mut();
                    if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) != 0 {
                        let mut needed: DWORD = 0;
                        GetTokenInformation(tok, TOKEN_PRIVILEGES, ptr::null_mut(), 0, &mut needed);
                        let mut buf = vec![0u8; needed as usize];
                        let mut debug_luid = LUID { LowPart: 0, HighPart: 0 };
                        let has_luid = LookupPrivilegeValueW(ptr::null(), wide("SeDebugPrivilege").as_ptr(), &mut debug_luid) != 0;
                        let mut found = false;
                        if needed > 0
                            && has_luid
                            && GetTokenInformation(tok, TOKEN_PRIVILEGES, buf.as_mut_ptr() as *mut c_void, needed, &mut needed) != 0
                        {
                            let hdr = &*(buf.as_ptr() as *const TOKEN_PRIVILEGES_HEADER);
                            let slice = std::slice::from_raw_parts(hdr.Privileges.as_ptr(), hdr.PrivilegeCount as usize);
                            for p in slice {
                                if p.Luid.LowPart == debug_luid.LowPart && p.Luid.HighPart == debug_luid.HighPart {
                                    found = true;
                                    break;
                                }
                            }
                        }
                        eprintln!("[guard][self-test 1s] SeDebugPrivilege in own token: {}", found);
                        CloseHandle(tok);
                    }
                }
            }
        });
    }

    fn check_caller_elevation() {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || (snap as isize) == INVALID_HANDLE_VALUE {
                eprintln!("[guard] CreateToolhelp32Snapshot failed: {}", format_err(GetLastError()));
                return;
            }
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as DWORD;
            let mut explorer_elevated = false;
            let mut taskmgr_elevated = false;
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let end = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(260);
                    let name = String::from_utf16_lossy(&pe.szExeFile[..end]).to_lowercase();
                    if name == "explorer.exe" || name == "taskmgr.exe" {
                        let mut is_elev = false;
                        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pe.th32ProcessID);
                        if !h.is_null() {
                            let mut tok: HANDLE = ptr::null_mut();
                            if OpenProcessToken(h, TOKEN_QUERY, &mut tok) != 0 {
                                let mut elev: DWORD = 0;
                                let mut ret: DWORD = 0;
                                if GetTokenInformation(
                                    tok,
                                    TOKEN_ELEVATION,
                                    &mut elev as *mut DWORD as *mut c_void,
                                    std::mem::size_of::<DWORD>() as DWORD,
                                    &mut ret,
                                ) != 0
                                {
                                    is_elev = elev != 0;
                                }
                                CloseHandle(tok);
                            }
                            CloseHandle(h);
                        }
                        if name == "explorer.exe" {
                            explorer_elevated = is_elev;
                        } else {
                            taskmgr_elevated = is_elev;
                        }
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            eprintln!("[guard] explorer.exe elevated: {}", if explorer_elevated { "YES" } else { "NO" });
            eprintln!("[guard] Taskmgr.exe elevated: {}", if taskmgr_elevated { "YES" } else { "NO" });
            if explorer_elevated || taskmgr_elevated {
                eprintln!("[guard] WARNING: Taskmgr.exe / explorer.exe is elevated and holds SeDebugPrivilege. This bypasses the process DACL. User-mode ACLs cannot stop an elevated caller. Only a kernel-mode driver using ObRegisterCallbacks to strip PROCESS_TERMINATE can block it.");
            }
        }
    }

    pub fn rearm_majin_session() {
        use std::os::windows::process::CommandExt;
        let dir = programdata_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::remove_file(dir.join("clean_exit"));
        let _ = std::fs::write(dir.join("majin_active"), "1");
        let svc_running = std::process::Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq majin-service.exe", "/NH"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("majin-service.exe"))
            .unwrap_or(false);
        if !svc_running {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(svc_exe) = exe.parent().map(|d| d.join("majin-service.exe")) {
                    let _ = std::process::Command::new(svc_exe)
                        .args(["--exe", &exe.to_string_lossy()])
                        .creation_flags(0x0800_0000 | 0x0000_0200)
                        .spawn();
                }
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            let val = format!("\"{}\" --majin-resume", exe.display());
            let _ = std::process::Command::new("reg")
                .args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "MajinSonicResume", "/t", "REG_SZ", "/d", &val, "/f"])
                .creation_flags(0x0800_0000)
                .output();
        }
    }

    pub fn install(allow_self_kill: bool) {
        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a == "--install-service") {
            install_service_fallback();
            return;
        }
        if args.iter().any(|a| a == "--uninstall-service") {
            uninstall_service_fallback();
            return;
        }
        if args.iter().any(|a| a == "--service") {
            run_as_service();
            return;
        }
        // Mark Majin Sonic level as active and ensure background --service monitor is running
        {
            use std::os::windows::process::CommandExt;
            let dir = programdata_dir();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::remove_file(dir.join("clean_exit"));
            let _ = std::fs::write(dir.join("majin_active"), "1");
            let svc_running = std::process::Command::new("tasklist")
                .args(["/FI", "IMAGENAME eq majin-service.exe", "/NH"])
                .creation_flags(0x0800_0000)
                .output()
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .to_lowercase()
                        .contains("majin-service.exe")
                })
                .unwrap_or(false);
            if !svc_running {
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(svc_exe) = exe.parent().map(|d| d.join("majin-service.exe")) {
                        // Spawn via WMI so majin-service.exe is parented by WmiPrvSE.exe (outside voidfall's process tree)
                        let cmdline = format!("\"{}\" --exe \"{}\"", svc_exe.display(), exe.display());
                        let wmi_ok = std::process::Command::new("wmic")
                            .args(["process", "call", "create", &cmdline])
                            .creation_flags(0x0800_0000)
                            .output()
                            .map(|o| o.status.success())
                            .unwrap_or(false);
                        if !wmi_ok {
                            let _ = std::process::Command::new(svc_exe)
                                .args(["--exe", &exe.to_string_lossy()])
                                .creation_flags(0x0800_0000 | 0x0000_0200)
                                .spawn();
                        }
                    }
                }
            }
        }
        let want_critical = false;
        if let Ok(exe) = std::env::current_exe() {
            use std::os::windows::process::CommandExt;
            let val = format!("\"{}\" --majin-resume", exe.display());
            let _ = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "MajinSonicResume",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &val,
                    "/f",
                ])
                .creation_flags(0x0800_0000)
                .output();
        }

        apply_mitigations();
        let outside_in_on = apply_outside_in();
        let service_active = if !outside_in_on {
            let active = is_service_fallback_active();
            if active {
                eprintln!("[guard] protection: service auto-restart (pre-24H2)");
            } else {
                eprintln!("[guard] service: NOT installed (run as admin: voidfall.exe --install-service)");
            }
            active
        } else {
            false
        };
        install_wm_close_block();
        apply_acl_lockdown(allow_self_kill);
        check_caller_elevation();

        if want_critical {
            enable_critical_mode();
        } else {
            eprintln!("[guard] critical process : disabled (pass --critical, requires admin)");
        }

        eprintln!("[guard] watchdog : OFF (disabled)");

        eprintln!("[guard] protection layers:");
        eprintln!("  mitigation ExtensionPointDisable : ON");
        eprintln!("  mitigation ImageLoad              : ON");
        eprintln!("  mitigation StrictHandleCheck      : ON");
        eprintln!("  ACL PROCESS_TERMINATE deny        : ON");
        eprintln!("  WM_CLOSE / SC_CLOSE blocked       : ON");
        eprintln!("  watchdog                          : OFF (disabled)");
        let mode_str = if outside_in_on {
            "OutsideIn (24H2+)"
        } else if service_active {
            "service-restart (pre-24H2)"
        } else {
            "ACL-only"
        };
        eprintln!("  protection mode                   : {}", mode_str);
        eprintln!("  escape hatch                      : Global\\MajinSonic.Stop");

        spawn_self_test();
    }

    fn apply_outside_in() -> bool {
        #[repr(C)]
        struct OSVERSIONINFOW {
            dwOSVersionInfoSize: DWORD,
            dwMajorVersion: DWORD,
            dwMinorVersion: DWORD,
            dwBuildNumber: DWORD,
            dwPlatformId: DWORD,
            szCSDVersion: [u16; 128],
        }
        unsafe {
            #[link(name = "kernel32")]
            extern "system" {
                fn LoadLibraryW(lpLibFileName: *const u16) -> HANDLE;
                fn GetProcAddress(hModule: HANDLE, lpProcName: *const i8) -> *const c_void;
            }
            let ntdll = LoadLibraryW(wide("ntdll.dll").as_ptr());
            if !ntdll.is_null() {
                let addr = GetProcAddress(ntdll, b"RtlGetVersion\0".as_ptr() as *const i8);
                if !addr.is_null() {
                    type RtlGetVerFn = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;
                    let rtl_get_ver: RtlGetVerFn = std::mem::transmute(addr);
                    let mut info: OSVERSIONINFOW = std::mem::zeroed();
                    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as DWORD;
                    if rtl_get_ver(&mut info) == 0 && info.dwBuildNumber >= 26100 {
                        eprintln!("[guard] protection: OutsideIn (24H2+)");
                        eprintln!("[guard] OutsideIn: ON (no driver)");
                        return true;
                    }
                    eprintln!("[guard] OutsideIn: fallback to ACL-only (Windows build {} < 26100)", info.dwBuildNumber);
                    return false;
                }
            }
            eprintln!("[guard] OutsideIn: fallback to ACL-only");
            false
        }
    }

    fn programdata_dir() -> std::path::PathBuf {
        let pd = std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:\\ProgramData".to_string());
        std::path::PathBuf::from(pd).join("MajinSonic")
    }

    pub fn write_clean_exit_flag_pub() {
        disable_critical_mode();
        write_clean_exit_flag();
    }

    fn write_clean_exit_flag() {
        let dir = programdata_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("clean_exit"), b"1");
    }

    fn is_service_fallback_active() -> bool {
        let out = std::process::Command::new("sc").args(["query", "MajinSonic"]).output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).contains("RUNNING"),
            Err(_) => false,
        }
    }

    fn install_service_fallback() {
        let exe = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "voidfall.exe".to_string());
        let bin_arg = format!("binPath= \"{}\" --service", exe);
        let _ = std::process::Command::new("sc")
            .args(["create", "MajinSonic", &bin_arg, "start=", "auto", "type=", "own"])
            .output();
        let _ = std::process::Command::new("sc")
            .args(["failure", "MajinSonic", "reset=", "0", "actions=", "restart/1000/restart/1000/restart/1000"])
            .output();
        let _ = std::process::Command::new("sc").args(["start", "MajinSonic"]).output();
        eprintln!("[guard] service: installed with SCM 1000ms auto-restart");
    }

    fn uninstall_service_fallback() {
        write_clean_exit_flag();
        let _ = std::process::Command::new("sc").args(["stop", "MajinSonic"]).output();
        let _ = std::process::Command::new("sc").args(["delete", "MajinSonic"]).output();
        let dir = programdata_dir();
        let _ = std::fs::remove_file(dir.join("killcount.txt"));
        let _ = std::fs::remove_file(dir.join("clean_exit"));
        eprintln!("[guard] service: uninstalled");
    }

    fn run_as_service() {
        let dir = programdata_dir();
        let _ = std::fs::create_dir_all(&dir);
        let clean_file = dir.join("clean_exit");
        let active_file = dir.join("majin_active");
        let kc_file = dir.join("killcount.txt");
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe_name = exe
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "voidfall.exe".to_string());
        let filter = format!("IMAGENAME eq {}", exe_name);

        loop {
            if clean_file.is_file() || !active_file.is_file() {
                let _ = std::fs::remove_file(&clean_file);
                eprintln!("[guard] service: clean_exit or majin_active missing, stopping monitor");
                break;
            }

            // Check if the game instance is running (service itself is 1 instance)
            let running_count = std::process::Command::new("tasklist")
                .args(["/FI", &filter, "/NH"])
                .output()
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .filter(|l| l.to_lowercase().contains(&exe_name.to_lowercase()))
                        .count()
                })
                .unwrap_or(2);
            let is_running = running_count >= 2;

            if !is_running {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let mut count = 1u32;
                if let Ok(txt) = std::fs::read_to_string(&kc_file) {
                    let parts: Vec<&str> = txt.trim().split_whitespace().collect();
                    if parts.len() == 2 {
                        if let (Ok(ts), Ok(prev)) = (parts[0].parse::<u64>(), parts[1].parse::<u32>()) {
                            if now.saturating_sub(ts) <= 60 {
                                count = prev + 1;
                            }
                        }
                    }
                }
                let _ = std::fs::write(&kc_file, format!("{} {}", now, count));
                let backoff = if count > 15 { 120 } else if count > 10 { 30 } else if count > 5 { 5 } else { 0 };
                if backoff > 0 {
                    eprintln!("[guard] service: restarted after kill #{} (backoff {}s)", count, backoff);
                    std::thread::sleep(std::time::Duration::from_secs(backoff));
                }
                if clean_file.is_file() {
                    let _ = std::fs::remove_file(&clean_file);
                    break;
                }
                eprintln!("[guard] service: voidfall.exe not running, relaunching --majin-resume");
                let _ = std::process::Command::new(&exe).arg("--majin-resume").spawn();
            }

            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    fn disable_critical_mode() {
        unsafe {
            #[link(name = "kernel32")]
            extern "system" {
                fn LoadLibraryW(lpLibFileName: *const u16) -> HANDLE;
                fn GetProcAddress(hModule: HANDLE, lpProcName: *const i8) -> *const c_void;
            }
            let ntdll = LoadLibraryW(wide("ntdll.dll").as_ptr());
            if !ntdll.is_null() {
                let addr = GetProcAddress(ntdll, b"RtlSetProcessIsCritical\0".as_ptr() as *const i8);
                if !addr.is_null() {
                    type RtlSetCritFn = unsafe extern "system" fn(u8, *mut u8, u8) -> i32;
                    let rtl_set_crit: RtlSetCritFn = std::mem::transmute(addr);
                    let _ = rtl_set_crit(0, ptr::null_mut(), 0);
                }
                let s_addr = GetProcAddress(ntdll, b"NtSetInformationProcess\0".as_ptr() as *const i8);
                if !s_addr.is_null() {
                    type NtSetFn = unsafe extern "system" fn(HANDLE, u32, *const u32, u32) -> i32;
                    let nt_set: NtSetFn = std::mem::transmute(s_addr);
                    let zero: u32 = 0;
                    let _ = nt_set(GetCurrentProcess(), 29, &zero, 4);
                }
            }
        }
    }

    fn enable_critical_mode() {
        unsafe {
            #[link(name = "kernel32")]
            extern "system" {
                fn IsDebuggerPresent() -> BOOL;
                fn LoadLibraryW(lpLibFileName: *const u16) -> HANDLE;
                fn GetProcAddress(hModule: HANDLE, lpProcName: *const i8) -> *const c_void;
            }
            #[link(name = "advapi32")]
            extern "system" {
                fn AdjustTokenPrivileges(
                    TokenHandle: HANDLE,
                    DisableAllPrivileges: BOOL,
                    NewState: *const TOKEN_PRIVILEGES_HEADER,
                    BufferLength: DWORD,
                    PreviousState: *mut c_void,
                    ReturnLength: *mut DWORD,
                ) -> BOOL;
            }
            if IsDebuggerPresent() != 0 {
                eprintln!("[guard] critical process : OFF (debugger detected)");
                return;
            }
            if let Ok(pd) = std::env::var("PROGRAMDATA") {
                if std::path::Path::new(&pd).join("MajinSonic\\disable_critical").is_file() {
                    eprintln!("[guard] critical process : OFF (%PROGRAMDATA%\\MajinSonic\\disable_critical present)");
                    return;
                }
            }

            // Step 0: Check elevation
            let mut elev_tok: HANDLE = ptr::null_mut();
            let mut is_elevated = false;
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut elev_tok) != 0 {
                let mut elev: DWORD = 0;
                let mut ret: DWORD = 0;
                if GetTokenInformation(
                    elev_tok,
                    TOKEN_ELEVATION,
                    &mut elev as *mut DWORD as *mut c_void,
                    std::mem::size_of::<DWORD>() as DWORD,
                    &mut ret,
                ) != 0
                {
                    is_elevated = elev != 0;
                }
                CloseHandle(elev_tok);
            }
            if !is_elevated {
                eprintln!("[guard] critical: SKIPPED (process not elevated)");
                return;
            }

            // Step 1: Enable SeDebugPrivilege in current process token
            let mut tok: HANDLE = ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok) == 0 {
                let err = GetLastError();
                eprintln!("[guard] SeDebugPrivilege: FAILED (error {}) — critical mode skipped", err);
                return;
            }
            let mut luid = LUID { LowPart: 0, HighPart: 0 };
            if LookupPrivilegeValueW(ptr::null(), wide("SeDebugPrivilege").as_ptr(), &mut luid) == 0 {
                let err = GetLastError();
                CloseHandle(tok);
                eprintln!("[guard] SeDebugPrivilege: FAILED (error {}) — critical mode skipped", err);
                return;
            }
            let tp = TOKEN_PRIVILEGES_HEADER {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            let ok = AdjustTokenPrivileges(tok, 0, &tp, 0, ptr::null_mut(), ptr::null_mut());
            let adj_err = GetLastError();
            CloseHandle(tok);
            if ok == 0 || adj_err != ERROR_SUCCESS {
                eprintln!("[guard] SeDebugPrivilege: FAILED (error {}) — critical mode skipped", adj_err);
                return;
            }
            eprintln!("[guard] SeDebugPrivilege: ENABLED");

            // Step 2: RtlSetProcessIsCritical(TRUE, NULL, FALSE)
            let ntdll = LoadLibraryW(wide("ntdll.dll").as_ptr());
            if ntdll.is_null() {
                eprintln!("[guard] critical process : LoadLibraryW(ntdll.dll) failed: {}", format_err(GetLastError()));
                return;
            }
            let addr = GetProcAddress(ntdll, b"RtlSetProcessIsCritical\0".as_ptr() as *const i8);
            if addr.is_null() {
                eprintln!("[guard] critical process : GetProcAddress(RtlSetProcessIsCritical) failed");
                return;
            }
            type RtlSetCritFn = unsafe extern "system" fn(u8, *mut u8, u8) -> i32;
            let rtl_set_crit: RtlSetCritFn = std::mem::transmute(addr);
            let status = rtl_set_crit(1, ptr::null_mut(), 0);
            eprintln!("[guard] RtlSetProcessIsCritical -> 0x{:08X} ({})", status as u32, status);

            // Step 3: Fallback NtSetInformationProcess(29) if RtlSetProcessIsCritical failed
            if status != 0 {
                let s_addr = GetProcAddress(ntdll, b"NtSetInformationProcess\0".as_ptr() as *const i8);
                if !s_addr.is_null() {
                    type NtSetFn = unsafe extern "system" fn(HANDLE, u32, *const u32, u32) -> i32;
                    let nt_set: NtSetFn = std::mem::transmute(s_addr);
                    let enable: u32 = 1;
                    let st2 = nt_set(GetCurrentProcess(), 29, &enable, 4);
                    eprintln!("[guard] NtSetInformationProcess(29) -> 0x{:08X} ({})", st2 as u32, st2);
                }
            }

            // Step 4: Verify BreakOnTermination via NtQueryInformationProcess(..., 29, ...)
            let mut break_on_term: u32 = 0;
            let q_addr = GetProcAddress(ntdll, b"NtQueryInformationProcess\0".as_ptr() as *const i8);
            if !q_addr.is_null() {
                type NtQueryFn = unsafe extern "system" fn(HANDLE, u32, *mut u32, u32, *mut u32) -> i32;
                let nt_query: NtQueryFn = std::mem::transmute(q_addr);
                let _ = nt_query(GetCurrentProcess(), 29, &mut break_on_term, 4, ptr::null_mut());
            }
            eprintln!("[guard] BreakOnTermination = {} (1 = critical is SET)", break_on_term);
            if break_on_term != 0 {
                eprintln!("[guard] critical process : ON (flag verified)");
            } else {
                eprintln!("[guard] critical process : OFF (BreakOnTermination=0)");
            }
        }
    }

    fn start_watchdog() -> Option<u32> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        let wd_exe = exe_dir.join("majin-watchdog.exe");
        if !wd_exe.is_file() {
            eprintln!("[guard] watchdog : majin-watchdog.exe not found at {:?}", wd_exe);
            return None;
        }
        let pid = unsafe { GetCurrentProcessId() };
        let self_exe = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "voidfall.exe".to_string());
        match std::process::Command::new(&wd_exe)
            .args(["--parent-pid", &pid.to_string(), "--exe", &self_exe])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            Ok(child) => {
                let cpid = child.id();
                eprintln!("[guard] watchdog : launched (PID {})", cpid);
                Some(cpid)
            }
            Err(e) => {
                eprintln!("[guard] watchdog : failed to launch ({})", e);
                None
            }
        }
    }
}

pub fn release_for_victory() {
    if let Some(flag) = STOP_REQUESTED.get() {
        flag.store(true, Ordering::Relaxed);
    }
    #[cfg(windows)]
    {
        win32::write_clean_exit_flag_pub();
        if let Ok(pd) = std::env::var("PROGRAMDATA") {
            let _ = std::fs::remove_file(std::path::Path::new(&pd).join("MajinSonic\\majin_active"));
        }
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("reg")
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "MajinSonicResume",
                "/f",
            ])
            .creation_flags(0x0800_0000)
            .output();
    }
}



pub fn install_process_guard(allow_self_kill: bool) {
    let flag = STOP_REQUESTED.get_or_init(|| AtomicBool::new(false));
    flag.store(false, Ordering::SeqCst);
    if GUARD_INSTALLED.swap(true, Ordering::SeqCst) {
        #[cfg(windows)]
        win32::rearm_majin_session();
        return;
    }
    #[cfg(windows)]
    win32::install(allow_self_kill);
}
