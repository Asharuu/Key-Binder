use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;

use windows_sys::Win32::Foundation::{BOOL, CloseHandle, HANDLE, HWND, LPARAM, MAX_PATH};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::ProcessStatus::GetModuleBaseNameW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SW_SHOWNORMAL, WM_APP,
};

use crate::models::WindowInfo;

pub const WM_APP_HOOK_STATUS: u32 = WM_APP + 1;
pub const WM_APP_KEYBIND_TRIGGERED: u32 = WM_APP + 2;
pub const WM_APP_SEQ_PROGRESS: u32 = WM_APP + 3;

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn get_exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn get_foreground_window_info() -> WindowInfo {
    // SAFETY: GetForegroundWindow is a standard Win32 user32 call with no preconditions.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return WindowInfo {
            handle: 0,
            process_name: String::new(),
            title: String::new(),
        };
    }
    read_window_info(hwnd)
}

pub fn get_open_windows(exclude_current_process: bool) -> Vec<WindowInfo> {
    struct EnumCtx {
        exclude_pid: u32,
        results: Vec<WindowInfo>,
        seen: HashSet<String>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is a valid pointer to EnumCtx passed by get_open_windows.
        let ctx = unsafe { &mut *(lparam as *mut EnumCtx) };
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            if GetWindowTextLengthW(hwnd) <= 0 {
                return 1;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if ctx.exclude_pid != 0 && pid == ctx.exclude_pid {
                return 1;
            }
        }

        let info = read_window_info(hwnd);
        if !info.title.is_empty() {
            let key = info.display_label().to_lowercase();
            if ctx.seen.insert(key) {
                ctx.results.push(info);
            }
        }
        1
    }

    let exclude_pid = if exclude_current_process {
        // SAFETY: GetCurrentProcessId has no preconditions.
        unsafe { GetCurrentProcessId() }
    } else {
        0
    };

    let mut ctx = EnumCtx {
        exclude_pid,
        results: Vec::new(),
        seen: HashSet::new(),
    };

    // SAFETY: enum_proc only accesses ctx during the synchronous EnumWindows call.
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
    }

    ctx.results.sort_by(|a, b| {
        a.display_label()
            .to_lowercase()
            .cmp(&b.display_label().to_lowercase())
    });
    ctx.results
}

fn read_window_info(hwnd: HWND) -> WindowInfo {
    // SAFETY: Win32 window title & process query calls on a valid HWND.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        let title = if len > 0 {
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if copied > 0 {
                String::from_utf16_lossy(&buf[..copied as usize])
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process_name = if pid != 0 {
            read_process_name(pid)
        } else {
            String::new()
        };

        WindowInfo {
            handle: hwnd as isize,
            process_name,
            title,
        }
    }
}

fn read_process_name(pid: u32) -> String {
    // SAFETY: OpenProcess / GetModuleBaseNameW / CloseHandle handle errors cleanly.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return String::new();
        }
        let mut buf = [0u16; MAX_PATH as usize];
        let len = GetModuleBaseNameW(handle, ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32);
        CloseHandle(handle);
        if len == 0 {
            return String::new();
        }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        name.strip_suffix(".exe")
            .or_else(|| name.strip_suffix(".EXE"))
            .unwrap_or(&name)
            .to_string()
    }
}

pub fn is_running_as_admin() -> bool {
    // SAFETY: Standard Win32 token elevation check on current process.
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

pub fn restart_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = to_wide("runas");
    let file = to_wide(&exe.to_string_lossy());
    // SAFETY: ShellExecuteW with valid null-terminated wide strings.
    let res = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    (res as isize) > 32
}
