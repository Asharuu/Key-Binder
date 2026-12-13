pub mod key_capture;
pub mod main_window;

use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CreateFontW, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FW_BOLD,
    FW_NORMAL, GetDC, GetDeviceCaps, HFONT, LOGPIXELSX, OUT_DEFAULT_PRECIS, ReleaseDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL,
    CreateWindowExW, GetWindowTextLengthW, GetWindowTextW, HMENU, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MessageBoxW,
    SW_HIDE, SW_SHOW, SendMessageW, SetWindowTextW, ShowWindow, WM_SETFONT,
};

use crate::win32::to_wide;

pub fn get_dpi_scale() -> f32 {
    // SAFETY: GetDC(null) queries the primary screen DPI.
    unsafe {
        let hdc = GetDC(ptr::null_mut());
        if hdc.is_null() {
            return 1.0;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX as i32);
        ReleaseDC(ptr::null_mut(), hdc);
        let factor = dpi as f32 / 96.0;
        if factor < 1.0 { 1.0 } else { factor }
    }
}

pub fn scale(px: i32, dpi: f32) -> i32 {
    (px as f32 * dpi).round() as i32
}

pub fn create_font(name: &str, pt_size: i32, bold: bool, dpi: f32) -> HFONT {
    let height = -((pt_size as f32 * dpi * 96.0 / 72.0).round() as i32);
    let face = to_wide(name);
    // SAFETY: CreateFontW with valid null-terminated face name.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            0,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face.as_ptr(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub fn create_ctrl(
    ex_style: u32,
    class_name: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    parent: HWND,
    id: usize,
    font: HFONT,
) -> HWND {
    let cls = to_wide(class_name);
    let txt = to_wide(text);
    // SAFETY: Standard CreateWindowExW child control creation.
    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let hwnd = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            txt.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            parent,
            id as HMENU,
            hinst,
            ptr::null(),
        );
        if !hwnd.is_null() && !font.is_null() {
            SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1);
        }
        hwnd
    }
}

pub fn set_text(hwnd: HWND, text: &str) {
    if hwnd.is_null() {
        return;
    }
    let w = to_wide(text);
    // SAFETY: SetWindowTextW with valid null-terminated wide string.
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

pub fn get_text(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    // SAFETY: GetWindowTextLengthW / GetWindowTextW on valid HWND.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied > 0 {
            String::from_utf16_lossy(&buf[..copied as usize])
        } else {
            String::new()
        }
    }
}

pub fn set_checked(hwnd: HWND, checked: bool) {
    if hwnd.is_null() {
        return;
    }
    let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
    // SAFETY: Standard BM_SETCHECK message.
    unsafe {
        SendMessageW(hwnd, BM_SETCHECK, state as WPARAM, 0);
    }
}

pub fn is_checked(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    // SAFETY: Standard BM_GETCHECK message.
    unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED }
}

pub fn set_visible(hwnd: HWND, visible: bool) {
    if hwnd.is_null() {
        return;
    }
    // SAFETY: Standard ShowWindow call.
    unsafe {
        ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
    }
}

pub fn set_enabled(hwnd: HWND, enabled: bool) {
    if hwnd.is_null() {
        return;
    }
    // SAFETY: Standard EnableWindow call.
    unsafe {
        EnableWindow(hwnd, if enabled { 1 } else { 0 });
    }
}

pub fn combo_clear(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        SendMessageW(hwnd, CB_RESETCONTENT, 0, 0);
    }
}

pub fn combo_add(hwnd: HWND, text: &str) {
    if hwnd.is_null() {
        return;
    }
    let w = to_wide(text);
    unsafe {
        SendMessageW(hwnd, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
}

pub fn combo_set_sel(hwnd: HWND, index: i32) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        SendMessageW(hwnd, CB_SETCURSEL, index as WPARAM, 0);
    }
}

pub fn combo_get_sel(hwnd: HWND) -> i32 {
    if hwnd.is_null() {
        return -1;
    }
    unsafe { SendMessageW(hwnd, CB_GETCURSEL, 0, 0) as i32 }
}

pub fn msg_info(owner: HWND, title: &str, body: &str) {
    let t = to_wide(title);
    let b = to_wide(body);
    unsafe {
        MessageBoxW(owner, b.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION);
    }
}

pub fn msg_warn(owner: HWND, title: &str, body: &str) {
    let t = to_wide(title);
    let b = to_wide(body);
    unsafe {
        MessageBoxW(owner, b.as_ptr(), t.as_ptr(), MB_OK | MB_ICONWARNING);
    }
}

pub fn msg_error(owner: HWND, title: &str, body: &str) {
    let t = to_wide(title);
    let b = to_wide(body);
    unsafe {
        MessageBoxW(owner, b.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

pub fn msg_confirm(owner: HWND, title: &str, body: &str) -> bool {
    let t = to_wide(title);
    let b = to_wide(body);
    unsafe {
        MessageBoxW(owner, b.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONQUESTION)
            == windows_sys::Win32::UI::WindowsAndMessaging::IDYES
    }
}
