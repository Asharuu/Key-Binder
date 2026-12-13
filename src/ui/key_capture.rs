use std::ptr;
use std::sync::Once;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, HBRUSH, HFONT, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, SetFocus, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CS_HREDRAW, CS_VREDRAW, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, IDC_ARROW, LoadCursorW, MSG, RegisterClassW, SW_SHOW,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_KEYDOWN, WM_SYSKEYDOWN,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU,
    WS_VISIBLE,
};

const SS_CENTER: u32 = 0x0001;
const SS_CENTERIMAGE: u32 = 0x0200;

use crate::models::{format_hotkey, format_key_name};
use crate::ui::{
    create_ctrl, create_font, get_dpi_scale, is_checked, scale, set_checked, set_enabled, set_text,
};
use crate::win32::to_wide;

const ID_CHK_CTRL: usize = 301;
const ID_CHK_ALT: usize = 302;
const ID_CHK_SHIFT: usize = 303;
const ID_CHK_WIN: usize = 304;
const ID_BTN_CLEAR: usize = 305;
const ID_BTN_CANCEL: usize = 306;
const ID_BTN_OK: usize = 307;

#[derive(Debug, Clone, Copy)]
pub struct KeyCaptureOptions<'a> {
    pub title: &'a str,
    pub initial_vk: i32,
    pub initial_ctrl: bool,
    pub initial_alt: bool,
    pub initial_shift: bool,
    pub initial_win: bool,
    pub allow_modifiers: bool,
    pub allow_win: bool,
    pub allow_clear: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyCaptureResult {
    pub vk: i32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

struct DialogState {
    vk: i32,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    allow_modifiers: bool,
    allow_win: bool,
    accepted: bool,
    closed: bool,
    lbl_preview: HWND,
    chk_ctrl: HWND,
    chk_alt: HWND,
    chk_shift: HWND,
    chk_win: HWND,
    btn_ok: HWND,
    bg_brush: HBRUSH,
    preview_brush: HBRUSH,
}

impl DialogState {
    fn refresh_preview(&self) {
        if self.vk <= 0 {
            set_text(self.lbl_preview, "(Menunggu tombol...)");
            set_enabled(self.btn_ok, false);
        } else {
            let text = if self.allow_modifiers {
                format_hotkey(self.vk, self.ctrl, self.alt, self.shift, self.win)
            } else {
                format_key_name(self.vk)
            };
            set_text(self.lbl_preview, &text);
            set_enabled(self.btn_ok, true);
        }
    }
}

static REGISTER_ONCE: Once = Once::new();
const CLASS_NAME: &str = "SafeKeyBinder_KeyCaptureDlg";

fn ensure_class_registered() {
    REGISTER_ONCE.call_once(|| {
        let cls = to_wide(CLASS_NAME);
        // SAFETY: Registering a standard Win32 window class once.
        unsafe {
            let hinst = GetModuleHandleW(ptr::null());
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(dlg_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: CreateSolidBrush(rgb(255, 255, 255)),
                lpszMenuName: ptr::null(),
                lpszClassName: cls.as_ptr(),
            };
            RegisterClassW(&wc);
        }
    });
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn is_modifier_only(vk: i32) -> bool {
    matches!(
        vk as u16,
        VK_CONTROL
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_MENU
            | VK_LMENU
            | VK_RMENU
            | VK_SHIFT
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LWIN
            | VK_RWIN
            | 0
    )
}

fn is_key_down_sync(vk: i32) -> bool {
    // SAFETY: GetKeyState is safe for any virtual key code.
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

pub fn show_key_capture_dialog(owner: HWND, opts: KeyCaptureOptions<'_>) -> Option<KeyCaptureResult> {
    ensure_class_registered();

    let dpi = get_dpi_scale();
    let s = |v: i32| scale(v, dpi);

    let allow_win = opts.allow_modifiers && opts.allow_win;
    let dlg_w = s(430);
    let dlg_h = if allow_win {
        s(248)
    } else if opts.allow_modifiers {
        s(215)
    } else {
        s(182)
    };

    let (x, y) = unsafe {
        let mut r = RECT {
            left: 100,
            top: 100,
            right: 900,
            bottom: 700,
        };
        if !owner.is_null() {
            GetWindowRect(owner, &mut r);
        }
        let cx = r.left + (r.right - r.left - dlg_w) / 2;
        let cy = r.top + (r.bottom - r.top - dlg_h) / 2;
        (cx.max(20), cy.max(20))
    };

    let font_body: HFONT = create_font("Segoe UI", 9, false, dpi);
    let font_caption: HFONT = create_font("Segoe UI", 8, false, dpi);
    let font_preview: HFONT = create_font("Consolas", 13, true, dpi);

    let bg_brush = unsafe { CreateSolidBrush(rgb(255, 255, 255)) };
    let preview_brush = unsafe { CreateSolidBrush(rgb(241, 245, 249)) };

    let mut state = Box::new(DialogState {
        vk: opts.initial_vk,
        ctrl: opts.allow_modifiers && opts.initial_ctrl,
        alt: opts.allow_modifiers && opts.initial_alt,
        shift: opts.allow_modifiers && opts.initial_shift,
        win: allow_win && opts.initial_win,
        allow_modifiers: opts.allow_modifiers,
        allow_win,
        accepted: false,
        closed: false,
        lbl_preview: ptr::null_mut(),
        chk_ctrl: ptr::null_mut(),
        chk_alt: ptr::null_mut(),
        chk_shift: ptr::null_mut(),
        chk_win: ptr::null_mut(),
        btn_ok: ptr::null_mut(),
        bg_brush,
        preview_brush,
    });

    let cls = to_wide(CLASS_NAME);
    let title = to_wide(opts.title);

    let hwnd = unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            dlg_w,
            dlg_h,
            owner,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    };

    if hwnd.is_null() {
        unsafe {
            DeleteObject(font_body as _);
            DeleteObject(font_caption as _);
            DeleteObject(font_preview as _);
            DeleteObject(bg_brush as _);
            DeleteObject(preview_brush as _);
        }
        return None;
    }

    let pad = s(16);
    let inner_w = dlg_w - s(46);
    let mut cur_y = s(14);

    create_ctrl(
        0,
        "STATIC",
        "Tekan tombol keyboard yang ingin digunakan sekarang:",
        WS_CHILD | WS_VISIBLE,
        pad,
        cur_y,
        inner_w,
        s(20),
        hwnd,
        0,
        font_body,
    );
    cur_y += s(24);

    state.lbl_preview = create_ctrl(
        0,
        "STATIC",
        "",
        WS_CHILD | WS_VISIBLE | WS_BORDER | SS_CENTER | SS_CENTERIMAGE,
        pad,
        cur_y,
        inner_w,
        s(48),
        hwnd,
        0,
        font_preview,
    );
    cur_y += s(58);

    if opts.allow_modifiers {
        let cb_style = WS_CHILD | WS_VISIBLE | BS_AUTOCHECKBOX as u32;
        let cb_w = s(64);
        let cb_h = s(22);

        state.chk_ctrl = create_ctrl(
            0,
            "BUTTON",
            "Ctrl",
            cb_style,
            pad,
            cur_y,
            cb_w,
            cb_h,
            hwnd,
            ID_CHK_CTRL,
            font_body,
        );
        state.chk_alt = create_ctrl(
            0,
            "BUTTON",
            "Alt",
            cb_style,
            pad + s(74),
            cur_y,
            cb_w,
            cb_h,
            hwnd,
            ID_CHK_ALT,
            font_body,
        );
        state.chk_shift = create_ctrl(
            0,
            "BUTTON",
            "Shift",
            cb_style,
            pad + s(148),
            cur_y,
            cb_w,
            cb_h,
            hwnd,
            ID_CHK_SHIFT,
            font_body,
        );
        set_checked(state.chk_ctrl, state.ctrl);
        set_checked(state.chk_alt, state.alt);
        set_checked(state.chk_shift, state.shift);

        if allow_win {
            state.chk_win = create_ctrl(
                0,
                "BUTTON",
                "Win",
                cb_style,
                pad + s(222),
                cur_y,
                cb_w,
                cb_h,
                hwnd,
                ID_CHK_WIN,
                font_body,
            );
            set_checked(state.chk_win, state.win);
        }
        cur_y += s(28);

        if allow_win {
            create_ctrl(
                0,
                "STATIC",
                "Tip: Untuk Alt+Tab / Win+D, tekan tombol utama (Tab / D) lalu centang Alt / Win.",
                WS_CHILD | WS_VISIBLE,
                pad,
                cur_y,
                inner_w,
                s(30),
                hwnd,
                0,
                font_caption,
            );
            cur_y += s(34);
        }
    }

    let btn_y = cur_y + s(6);
    let btn_h = s(30);
    if opts.allow_clear {
        create_ctrl(
            0,
            "BUTTON",
            "Kosongkan",
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            pad,
            btn_y,
            s(92),
            btn_h,
            hwnd,
            ID_BTN_CLEAR,
            font_body,
        );
    }

    let ok_w = s(106);
    let cancel_w = s(76);
    let ok_x = pad + inner_w - ok_w;
    let cancel_x = ok_x - cancel_w - s(8);

    create_ctrl(
        0,
        "BUTTON",
        "Batal",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        cancel_x,
        btn_y,
        cancel_w,
        btn_h,
        hwnd,
        ID_BTN_CANCEL,
        font_body,
    );

    state.btn_ok = create_ctrl(
        0,
        "BUTTON",
        "Pakai Tombol",
        WS_CHILD | WS_VISIBLE | BS_DEFPUSHBUTTON as u32,
        ok_x,
        btn_y,
        ok_w,
        btn_h,
        hwnd,
        ID_BTN_OK,
        font_body,
    );

    state.refresh_preview();

    let state_ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        if !owner.is_null() {
            EnableWindow(owner, 0);
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while !(*state_ptr).closed && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                let vk = msg.wParam as i32;
                if !is_modifier_only(vk) {
                    let st = &mut *state_ptr;
                    st.vk = vk;
                    if st.allow_modifiers {
                        st.ctrl = is_key_down_sync(VK_CONTROL as i32);
                        st.alt = is_key_down_sync(VK_MENU as i32);
                        st.shift = is_key_down_sync(VK_SHIFT as i32);
                        set_checked(st.chk_ctrl, st.ctrl);
                        set_checked(st.chk_alt, st.alt);
                        set_checked(st.chk_shift, st.shift);
                    } else {
                        st.ctrl = false;
                        st.alt = false;
                        st.shift = false;
                        st.win = false;
                    }
                    st.refresh_preview();
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !owner.is_null() {
            EnableWindow(owner, 1);
            SetForegroundWindow(owner);
        }
        DestroyWindow(hwnd);
    }

    // SAFETY: state_ptr was allocated via Box::into_raw above and dialog is now destroyed.
    let final_state = unsafe { Box::from_raw(state_ptr) };
    unsafe {
        DeleteObject(font_body as _);
        DeleteObject(font_caption as _);
        DeleteObject(font_preview as _);
        DeleteObject(final_state.bg_brush as _);
        DeleteObject(final_state.preview_brush as _);
    }

    if final_state.accepted {
        Some(KeyCaptureResult {
            vk: final_state.vk,
            ctrl: final_state.ctrl,
            alt: final_state.alt,
            shift: final_state.shift,
            win: final_state.win,
        })
    } else {
        None
    }
}

unsafe extern "system" fn dlg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DialogState };
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let st = unsafe { &mut *ptr };

    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            match id {
                ID_CHK_CTRL => {
                    st.ctrl = is_checked(st.chk_ctrl);
                    st.refresh_preview();
                }
                ID_CHK_ALT => {
                    st.alt = is_checked(st.chk_alt);
                    st.refresh_preview();
                }
                ID_CHK_SHIFT => {
                    st.shift = is_checked(st.chk_shift);
                    st.refresh_preview();
                }
                ID_CHK_WIN => {
                    st.win = is_checked(st.chk_win);
                    st.refresh_preview();
                }
                ID_BTN_CLEAR => {
                    st.vk = 0;
                    st.ctrl = false;
                    st.alt = false;
                    st.shift = false;
                    st.win = false;
                    st.accepted = true;
                    st.closed = true;
                }
                ID_BTN_OK => {
                    st.accepted = true;
                    st.closed = true;
                }
                ID_BTN_CANCEL => {
                    st.accepted = false;
                    st.closed = true;
                }
                _ => {}
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let ctrl_hwnd = lparam as HWND;
            unsafe {
                SetBkMode(hdc, TRANSPARENT as i32);
                if ctrl_hwnd == st.lbl_preview {
                    SetTextColor(hdc, rgb(37, 99, 235));
                    return st.preview_brush as LRESULT;
                }
                SetTextColor(hdc, rgb(71, 85, 105));
                st.bg_brush as LRESULT
            }
        }
        WM_CLOSE => {
            st.accepted = false;
            st.closed = true;
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
