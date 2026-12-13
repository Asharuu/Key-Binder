use std::mem::zeroed;
use std::ptr;
use std::sync::Arc;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, HBRUSH, HFONT, InvalidateRect, SetBkMode, SetTextColor,
    TRANSPARENT, UpdateWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
    InitCommonControlsEx, LVCF_SUBITEM, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVIF_STATE, LVIF_TEXT,
    LVITEMW, LVM_DELETEALLITEMS, LVM_GETNEXTITEM, LVM_INSERTCOLUMNW,
    LVM_INSERTITEMW, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMSTATE, LVM_SETITEMTEXTW,
    LVN_ITEMCHANGED, LVNI_SELECTED, LVS_EX_CHECKBOXES, LVS_EX_FULLROWSELECT, LVS_EX_GRIDLINES,
    LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL, LVIS_SELECTED, LVIS_STATEIMAGEMASK, NMLISTVIEW,
    NMHDR, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCN_SELCHANGE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_GROUPBOX, BS_PUSHBUTTON, CBS_AUTOHSCROLL,
    CBS_DROPDOWN, CBS_DROPDOWNLIST, CBN_EDITCHANGE, CBN_SELCHANGE, CS_HREDRAW, CS_VREDRAW,
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_NUMBER, ES_READONLY, ES_WANTRETURN, GWLP_USERDATA, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, HICON, ICON_BIG, ICON_SMALL, IDC_ARROW, LB_ADDSTRING,
    LB_RESETCONTENT, LBS_NOINTEGRALHEIGHT, LoadCursorW, LookupIconIdFromDirectoryEx,
    CreateIconFromResourceEx, LR_DEFAULTCOLOR, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, SendMessageW, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY, WM_NOTIFY, WM_SETICON, WNDCLASSW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_CLIENTEDGE, WS_GROUP, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const SS_CENTER: u32 = 0x0001;
const SS_CENTERIMAGE: u32 = 0x0200;

use crate::auto_seq::AutoSequenceService;
use crate::config::ConfigService;
use crate::hook::KeyboardHookService;
use crate::models::{
    AppConfig, AutoSequenceState, BinderStatus, KeybindActionType, KeybindItem,
    SequencePatternMode, SuffixAction, TargetScopeMode, format_hotkey, format_key_name,
    format_single_line_preview, generate_id,
};
use crate::sequence::generate as generate_sequence;
use crate::ui::key_capture::{KeyCaptureOptions, show_key_capture_dialog};
use crate::ui::{
    combo_add, combo_clear, combo_get_sel, combo_set_sel, create_ctrl, create_font, get_dpi_scale,
    get_text, is_checked, msg_confirm, msg_error, msg_info, msg_warn, scale, set_checked,
    set_enabled, set_text, set_visible,
};
use crate::win32::{
    WM_APP_HOOK_STATUS, WM_APP_KEYBIND_TRIGGERED, WM_APP_SEQ_PROGRESS, get_open_windows,
    is_running_as_admin, restart_as_admin, to_wide,
};

// Control IDs
const ID_BTN_ADMIN: usize = 101;
const ID_BTN_START_STOP: usize = 102;
const ID_TAB_MAIN: usize = 103;

// Tab 0 (KeyBinder)
const ID_LV_KEYBINDS: usize = 201;
const ID_BTN_ADD: usize = 202;
const ID_BTN_DUP: usize = 203;
const ID_BTN_DEL: usize = 204;

const ID_CHK_ENABLED: usize = 210;
const ID_TXT_LABEL: usize = 211;
const ID_TXT_HOTKEY: usize = 212;
const ID_BTN_REC_HOTKEY: usize = 213;
const ID_RB_ACTION_TEXT: usize = 214;
const ID_RB_ACTION_HOTKEY: usize = 215;
const ID_TXT_MACRO: usize = 216;
const ID_TXT_PREFIX: usize = 217;
const ID_BTN_REC_PREFIX: usize = 218;
const ID_CMB_SUFFIX: usize = 219;
const ID_CMB_PRESET: usize = 220;
const ID_TXT_TARGET: usize = 221;
const ID_BTN_REC_TARGET: usize = 222;
const ID_BTN_RESET: usize = 223;
const ID_BTN_SAVE: usize = 224;

const ID_RB_SCOPE_GLOBAL: usize = 230;
const ID_RB_SCOPE_WINDOW: usize = 231;
const ID_CMB_WINDOW: usize = 232;
const ID_BTN_REFRESH_WIN: usize = 233;
const ID_TXT_MASTER: usize = 234;
const ID_BTN_REC_MASTER: usize = 235;
const ID_CHK_TYPING_PAUSE: usize = 236;
const ID_TXT_TYPING_PAUSE: usize = 237;
const ID_BTN_REC_TYPING_PAUSE: usize = 238;
const ID_TXT_DELAY: usize = 239;
const ID_TXT_TEST: usize = 240;
const ID_BTN_CLEAR_TEST: usize = 241;

// Tab 1 (Auto Sequence)
const ID_SEQ_CMB_MODE: usize = 401;
const ID_SEQ_TXT_PREFIX: usize = 402;
const ID_SEQ_TXT_SUFFIX: usize = 403;
const ID_SEQ_TXT_START: usize = 404;
const ID_SEQ_TXT_END: usize = 405;
const ID_SEQ_TXT_PAD: usize = 406;
const ID_SEQ_TXT_CUSTOM: usize = 407;
const ID_SEQ_TXT_TEMPLATE: usize = 408;
const ID_SEQ_TXT_PREFIX_KEY: usize = 409;
const ID_SEQ_BTN_PREFIX_KEY: usize = 410;
const ID_SEQ_CMB_SUFFIX: usize = 411;
const ID_SEQ_TXT_INTERVAL: usize = 412;
const ID_SEQ_TXT_COUNTDOWN: usize = 413;
const ID_SEQ_CHK_LOOP: usize = 414;
const ID_SEQ_CHK_GUARD: usize = 415;
const ID_SEQ_TXT_GUARD_WIN: usize = 416;
const ID_SEQ_TXT_PAUSE_KEY: usize = 417;
const ID_SEQ_BTN_PAUSE_KEY: usize = 418;
const ID_SEQ_TXT_STOP_KEY: usize = 419;
const ID_SEQ_BTN_STOP_KEY: usize = 420;
const ID_SEQ_BTN_PREVIEW: usize = 421;
const ID_SEQ_LIST_PREVIEW: usize = 422;
const ID_SEQ_BTN_START: usize = 423;
const ID_SEQ_BTN_PAUSE: usize = 424;
const ID_SEQ_BTN_STOP: usize = 425;

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn load_embedded_icon(size: i32) -> HICON {
    const ICO_BYTES: &[u8] = include_bytes!("../../assets/app.ico");
    // SAFETY: LookupIconIdFromDirectoryEx and CreateIconFromResourceEx parse ICO directory bytes safely.
    unsafe {
        let mut mut_buf = ICO_BYTES.to_vec();
        let offset = LookupIconIdFromDirectoryEx(mut_buf.as_mut_ptr(), 1, size, size, LR_DEFAULTCOLOR);
        if offset <= 0 || (offset as usize) >= mut_buf.len() {
            return ptr::null_mut();
        }
        let icon_slice = &mut mut_buf[offset as usize..];
        CreateIconFromResourceEx(
            icon_slice.as_mut_ptr(),
            icon_slice.len() as u32,
            1,
            0x0003_0000,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
    }
}

struct AppState {
    hwnd: HWND,
    config_service: ConfigService,
    hook_service: Arc<KeyboardHookService>,
    auto_service: Arc<AutoSequenceService>,
    config: AppConfig,

    // Editor state
    editing_id: Option<String>,
    ed_vk: i32,
    ed_ctrl: bool,
    ed_alt: bool,
    ed_shift: bool,
    ed_prefix_vk: i32,
    ed_target_vk: i32,
    ed_target_ctrl: bool,
    ed_target_alt: bool,
    ed_target_shift: bool,
    ed_target_win: bool,

    is_populating_list: bool,
    is_loading_settings: bool,
    is_updating_preset: bool,
    binder_status: BinderStatus,
    seq_items: Vec<String>,

    // Fonts & Brushes
    font_title: HFONT,
    font_section: HFONT,
    font_body: HFONT,
    font_bold: HFONT,
    font_caption: HFONT,
    font_mono: HFONT,
    br_bg: HBRUSH,
    br_surface: HBRUSH,
    br_badge_idle: HBRUSH,
    br_badge_active: HBRUSH,
    br_badge_pause: HBRUSH,

    // Header & Footer
    lbl_status_badge: HWND,
    btn_admin: HWND,
    btn_start_stop: HWND,
    tab_main: HWND,
    lbl_footer: HWND,

    // Tab containers (lists of child HWNDs to toggle visibility cleanly)
    tab0_controls: Vec<HWND>,
    tab1_controls: Vec<HWND>,
    text_action_controls: Vec<HWND>,
    hotkey_action_controls: Vec<HWND>,

    // Tab 0 Controls
    lv_keybinds: HWND,
    lbl_editor_mode: HWND,
    chk_enabled: HWND,
    txt_label: HWND,
    txt_hotkey: HWND,
    rb_action_text: HWND,
    rb_action_hotkey: HWND,
    txt_macro: HWND,
    txt_prefix: HWND,
    cmb_suffix: HWND,
    cmb_preset: HWND,
    txt_target: HWND,
    btn_save: HWND,

    rb_scope_global: HWND,
    rb_scope_window: HWND,
    cmb_window: HWND,
    btn_refresh_win: HWND,
    txt_master: HWND,
    chk_typing_pause: HWND,
    txt_typing_pause: HWND,
    btn_rec_typing_pause: HWND,
    txt_delay: HWND,
    txt_test: HWND,

    // Tab 1 Controls
    seq_cmb_mode: HWND,
    seq_txt_prefix: HWND,
    seq_txt_suffix: HWND,
    seq_txt_start: HWND,
    seq_txt_end: HWND,
    seq_txt_pad: HWND,
    seq_txt_custom: HWND,
    seq_txt_template: HWND,
    seq_txt_prefix_key: HWND,
    seq_cmb_suffix: HWND,
    seq_txt_interval: HWND,
    seq_txt_countdown: HWND,
    seq_chk_loop: HWND,
    seq_chk_guard: HWND,
    seq_txt_guard_win: HWND,
    seq_txt_pause_key: HWND,
    seq_txt_stop_key: HWND,
    seq_list_preview: HWND,
    seq_lbl_status: HWND,
    seq_btn_start: HWND,
    seq_btn_pause: HWND,
    seq_btn_stop: HWND,
}

impl AppState {
    fn save_and_sync(&self) {
        self.hook_service.set_config(self.config.clone());
        if let Err(e) = self.config_service.save(&self.config) {
            set_text(self.lbl_footer, &format!("Gagal menyimpan config: {}", e));
        }
    }

    fn set_footer(&self, text: &str) {
        set_text(self.lbl_footer, text);
    }

    fn switch_tab(&self, tab_idx: i32) {
        let show_tab0 = tab_idx == 0;
        for &h in &self.tab0_controls {
            set_visible(h, show_tab0);
        }
        for &h in &self.tab1_controls {
            set_visible(h, !show_tab0);
        }
        if show_tab0 {
            self.update_action_mode_controls();
        }
    }

    fn update_action_mode_controls(&self) {
        let is_hotkey = is_checked(self.rb_action_hotkey);
        let tab_idx = unsafe { SendMessageW(self.tab_main, TCM_GETCURSEL, 0, 0) as i32 };
        if tab_idx != 0 {
            return;
        }
        for &h in &self.text_action_controls {
            set_visible(h, !is_hotkey);
        }
        for &h in &self.hotkey_action_controls {
            set_visible(h, is_hotkey);
        }
    }

    fn update_status_ui(&mut self, status: BinderStatus) {
        self.binder_status = status;
        match status {
            BinderStatus::Active => {
                set_text(self.lbl_status_badge, "AKTIF");
                set_text(self.btn_start_stop, "Matikan KeyBinder");
            }
            BinderStatus::PausedByMaster => {
                set_text(self.lbl_status_badge, "PAUSE (MASTER)");
                set_text(self.btn_start_stop, "Matikan KeyBinder");
            }
            BinderStatus::PausedByTyping => {
                set_text(self.lbl_status_badge, "PAUSE (KETIK)");
                set_text(self.btn_start_stop, "Matikan KeyBinder");
            }
            BinderStatus::Stopped => {
                set_text(self.lbl_status_badge, "NONAKTIF");
                set_text(self.btn_start_stop, "Aktifkan KeyBinder");
            }
        }
        unsafe {
            InvalidateRect(self.lbl_status_badge, ptr::null(), 1);
        }
    }

    fn populate_keybind_list(&mut self) {
        self.is_populating_list = true;
        unsafe {
            SendMessageW(self.lv_keybinds, LVM_DELETEALLITEMS, 0, 0);
            for (idx, item) in self.config.keybinds.iter().enumerate() {
                let mut col0 = to_wide(&item.hotkey_display());
                let lvi = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: idx as i32,
                    iSubItem: 0,
                    state: 0,
                    stateMask: 0,
                    pszText: col0.as_mut_ptr(),
                    cchTextMax: 0,
                    iImage: 0,
                    lParam: idx as LPARAM,
                    iIndent: 0,
                    iGroupId: 0,
                    cColumns: 0,
                    puColumns: ptr::null_mut(),
                    piColFmt: ptr::null_mut(),
                    iGroup: 0,
                };
                SendMessageW(self.lv_keybinds, LVM_INSERTITEMW, 0, &lvi as *const _ as LPARAM);

                let label_text = if item.label.is_empty() {
                    "-".to_string()
                } else {
                    item.label.clone()
                };
                self.lv_set_subitem(idx as i32, 1, &label_text);

                if item.action_type == KeybindActionType::HotkeyFunction {
                    self.lv_set_subitem(
                        idx as i32,
                        2,
                        &format!("[Shortcut] {}", item.target_hotkey_display()),
                    );
                    self.lv_set_subitem(idx as i32, 3, "Shortcut");
                } else {
                    self.lv_set_subitem(idx as i32, 2, &format_single_line_preview(&item.text_to_send));
                    self.lv_set_subitem(idx as i32, 3, item.suffix.display());
                }

                // Set checkbox state: 2 = checked, 1 = unchecked (shifted left by 12)
                let state_img = if item.enabled { 2u32 << 12 } else { 1u32 << 12 };
                let state_lvi = LVITEMW {
                    mask: LVIF_STATE,
                    iItem: idx as i32,
                    iSubItem: 0,
                    state: state_img,
                    stateMask: LVIS_STATEIMAGEMASK,
                    ..zeroed()
                };
                SendMessageW(
                    self.lv_keybinds,
                    LVM_SETITEMSTATE,
                    idx as WPARAM,
                    &state_lvi as *const _ as LPARAM,
                );
            }
        }
        self.is_populating_list = false;
    }

    fn lv_set_subitem(&self, row: i32, col: i32, text: &str) {
        let mut w = to_wide(text);
        unsafe {
            let lvi = LVITEMW {
                mask: LVIF_TEXT,
                iItem: row,
                iSubItem: col,
                pszText: w.as_mut_ptr(),
                ..zeroed()
            };
            SendMessageW(
                self.lv_keybinds,
                LVM_SETITEMTEXTW,
                row as WPARAM,
                &lvi as *const _ as LPARAM,
            );
        }
    }

    fn lv_selected_index(&self) -> Option<usize> {
        let idx = unsafe {
            SendMessageW(
                self.lv_keybinds,
                LVM_GETNEXTITEM,
                usize::MAX,
                LVNI_SELECTED as LPARAM,
            ) as i32
        };
        if idx >= 0 && (idx as usize) < self.config.keybinds.len() {
            Some(idx as usize)
        } else {
            None
        }
    }

    fn lv_select_by_id(&self, id: &str) {
        if let Some(pos) = self.config.keybinds.iter().position(|x| x.id == id) {
            unsafe {
                let lvi = LVITEMW {
                    mask: LVIF_STATE,
                    state: LVIS_SELECTED,
                    stateMask: LVIS_SELECTED,
                    ..zeroed()
                };
                SendMessageW(
                    self.lv_keybinds,
                    LVM_SETITEMSTATE,
                    pos as WPARAM,
                    &lvi as *const _ as LPARAM,
                );
            }
        }
    }

    fn prepare_new_editor(&mut self) {
        self.editing_id = None;
        set_text(self.lbl_editor_mode, "Tambah Keybind Baru");
        set_text(self.txt_label, "");
        self.ed_vk = 0;
        self.ed_ctrl = false;
        self.ed_alt = false;
        self.ed_shift = false;
        set_text(self.txt_hotkey, "(Klik 'Rekam...')");
        set_checked(self.rb_action_text, true);
        set_checked(self.rb_action_hotkey, false);
        set_text(self.txt_macro, "");
        self.ed_prefix_vk = 0;
        set_text(self.txt_prefix, "(Tidak ada)");
        combo_set_sel(self.cmb_suffix, 0);
        self.ed_target_vk = 0;
        self.ed_target_ctrl = false;
        self.ed_target_alt = false;
        self.ed_target_shift = false;
        self.ed_target_win = false;
        set_text(self.txt_target, "(Pilih Preset atau 'Rekam Target...')");
        self.sync_preset_from_target();
        self.update_action_mode_controls();
        set_checked(self.chk_enabled, true);
        set_text(self.btn_save, "Tambah Keybind");
    }

    fn load_item_into_editor(&mut self, idx: usize) {
        let Some(item) = self.config.keybinds.get(idx).cloned() else {
            return;
        };
        self.editing_id = Some(item.id.clone());
        set_text(self.lbl_editor_mode, "Edit Keybind");
        set_text(self.txt_label, &item.label);
        self.ed_vk = item.virtual_key;
        self.ed_ctrl = item.require_ctrl;
        self.ed_alt = item.require_alt;
        self.ed_shift = item.require_shift;
        set_text(self.txt_hotkey, &item.hotkey_display());

        let is_hotkey = item.action_type == KeybindActionType::HotkeyFunction;
        set_checked(self.rb_action_hotkey, is_hotkey);
        set_checked(self.rb_action_text, !is_hotkey);

        set_text(self.txt_macro, &item.text_to_send);
        self.ed_prefix_vk = item.prefix_virtual_key;
        let prefix_disp = if self.ed_prefix_vk > 0 {
            format_key_name(self.ed_prefix_vk)
        } else {
            "(Tidak ada)".to_string()
        };
        set_text(self.txt_prefix, &prefix_disp);
        combo_set_sel(self.cmb_suffix, item.suffix.as_index());

        self.ed_target_vk = item.target_virtual_key;
        self.ed_target_ctrl = item.target_ctrl;
        self.ed_target_alt = item.target_alt;
        self.ed_target_shift = item.target_shift;
        self.ed_target_win = item.target_win;
        let target_disp = if self.ed_target_vk > 0 {
            item.target_hotkey_display()
        } else {
            "(Pilih Preset atau 'Rekam Target...')".to_string()
        };
        set_text(self.txt_target, &target_disp);
        self.sync_preset_from_target();
        self.update_action_mode_controls();

        set_checked(self.chk_enabled, item.enabled);
        set_text(self.btn_save, "Simpan Perubahan");
    }

    fn sync_preset_from_target(&mut self) {
        let matched = match (
            self.ed_target_vk,
            self.ed_target_ctrl,
            self.ed_target_alt,
            self.ed_target_shift,
            self.ed_target_win,
        ) {
            (0x09, false, true, false, false) => 1,
            (0x09, true, false, false, false) => 2,
            (0x09, true, false, true, false) => 3,
            (0x57, true, false, false, false) => 4,
            (0x54, true, false, false, false) => 5,
            (0x43, true, false, false, false) => 6,
            (0x56, true, false, false, false) => 7,
            (0x44, false, false, false, true) => 8,
            (0x73, false, true, false, false) => 9,
            _ => 0,
        };
        self.is_updating_preset = true;
        combo_set_sel(self.cmb_preset, matched);
        self.is_updating_preset = false;
    }

    fn apply_selected_preset(&mut self) {
        if self.is_updating_preset {
            return;
        }
        let idx = combo_get_sel(self.cmb_preset);
        if idx <= 0 {
            return;
        }
        self.ed_target_ctrl = false;
        self.ed_target_alt = false;
        self.ed_target_shift = false;
        self.ed_target_win = false;
        match idx {
            1 => {
                self.ed_target_vk = 0x09;
                self.ed_target_alt = true;
            }
            2 => {
                self.ed_target_vk = 0x09;
                self.ed_target_ctrl = true;
            }
            3 => {
                self.ed_target_vk = 0x09;
                self.ed_target_ctrl = true;
                self.ed_target_shift = true;
            }
            4 => {
                self.ed_target_vk = 0x57;
                self.ed_target_ctrl = true;
            }
            5 => {
                self.ed_target_vk = 0x54;
                self.ed_target_ctrl = true;
            }
            6 => {
                self.ed_target_vk = 0x43;
                self.ed_target_ctrl = true;
            }
            7 => {
                self.ed_target_vk = 0x56;
                self.ed_target_ctrl = true;
            }
            8 => {
                self.ed_target_vk = 0x44;
                self.ed_target_win = true;
            }
            9 => {
                self.ed_target_vk = 0x73;
                self.ed_target_alt = true;
            }
            _ => return,
        }
        let disp = format_hotkey(
            self.ed_target_vk,
            self.ed_target_ctrl,
            self.ed_target_alt,
            self.ed_target_shift,
            self.ed_target_win,
        );
        set_text(self.txt_target, &disp);
    }

    fn load_settings_into_ui(&mut self) {
        self.is_loading_settings = true;
        let is_window = self.config.target_scope == TargetScopeMode::WindowFilter;
        set_checked(self.rb_scope_global, !is_window);
        set_checked(self.rb_scope_window, is_window);
        set_text(self.cmb_window, &self.config.window_filter_keyword);
        set_text(
            self.txt_master,
            &format_hotkey(
                self.config.master_toggle_virtual_key,
                self.config.master_toggle_ctrl,
                self.config.master_toggle_alt,
                self.config.master_toggle_shift,
                false,
            ),
        );
        set_checked(self.chk_typing_pause, self.config.typing_pause_enabled);
        set_text(
            self.txt_typing_pause,
            &format_key_name(self.config.typing_pause_virtual_key),
        );
        set_text(self.txt_delay, &self.config.typing_delay_ms.to_string());
        self.update_settings_availability();

        // Auto Sequence fields
        let seq = &self.config.auto_sequence;
        combo_set_sel(self.seq_cmb_mode, seq.pattern_mode.as_index());
        set_text(self.seq_txt_prefix, &seq.prefix_text);
        set_text(self.seq_txt_suffix, &seq.suffix_text);
        if seq.pattern_mode == SequencePatternMode::NumberRange {
            set_text(self.seq_txt_start, &seq.number_start.to_string());
            set_text(self.seq_txt_end, &seq.number_end.to_string());
        } else {
            set_text(self.seq_txt_start, &seq.letter_start);
            set_text(self.seq_txt_end, &seq.letter_end);
        }
        set_text(self.seq_txt_pad, &seq.number_pad_digits.to_string());
        set_text(self.seq_txt_custom, &seq.custom_items_text);
        set_text(self.seq_txt_template, &seq.command_template);
        set_text(
            self.seq_txt_prefix_key,
            &if seq.prefix_virtual_key > 0 {
                format_key_name(seq.prefix_virtual_key)
            } else {
                "(Tidak ada)".to_string()
            },
        );
        combo_set_sel(self.seq_cmb_suffix, seq.suffix.as_index());
        set_text(self.seq_txt_interval, &seq.interval_ms.to_string());
        set_text(self.seq_txt_countdown, &seq.countdown_seconds.to_string());
        set_checked(self.seq_chk_loop, seq.loop_forever);
        set_checked(self.seq_chk_guard, seq.require_target_window_focus);
        set_text(self.seq_txt_guard_win, &seq.target_window_keyword);
        set_text(
            self.seq_txt_pause_key,
            &format_hotkey(
                seq.pause_resume_virtual_key,
                seq.pause_resume_ctrl,
                seq.pause_resume_alt,
                seq.pause_resume_shift,
                false,
            ),
        );
        set_text(
            self.seq_txt_stop_key,
            &format_hotkey(
                seq.stop_virtual_key,
                seq.stop_ctrl,
                seq.stop_alt,
                seq.stop_shift,
                false,
            ),
        );
        self.is_loading_settings = false;
    }

    fn update_settings_availability(&self) {
        let win_mode = is_checked(self.rb_scope_window);
        set_enabled(self.cmb_window, win_mode);
        set_enabled(self.btn_refresh_win, win_mode);

        let pause_on = is_checked(self.chk_typing_pause);
        set_enabled(self.txt_typing_pause, pause_on);
        set_enabled(self.btn_rec_typing_pause, pause_on);
    }

    fn refresh_open_windows(&self) {
        let current = get_text(self.cmb_window);
        combo_clear(self.cmb_window);
        for w in get_open_windows(true) {
            combo_add(self.cmb_window, &w.display_label());
        }
        set_text(self.cmb_window, &current);
    }

    fn read_settings_from_ui(&mut self) {
        if self.is_loading_settings {
            return;
        }
        self.config.target_scope = if is_checked(self.rb_scope_window) {
            TargetScopeMode::WindowFilter
        } else {
            TargetScopeMode::Global
        };
        self.config.window_filter_keyword = get_text(self.cmb_window);
        self.config.typing_pause_enabled = is_checked(self.chk_typing_pause);
        self.config.typing_delay_ms = get_text(self.txt_delay)
            .trim()
            .parse::<i32>()
            .unwrap_or(10)
            .clamp(0, 100);
        self.update_settings_availability();
        self.save_and_sync();
    }

    fn sync_auto_seq_from_ui(&mut self) {
        if self.is_loading_settings {
            return;
        }
        let seq = &mut self.config.auto_sequence;
        seq.pattern_mode = SequencePatternMode::from_index(combo_get_sel(self.seq_cmb_mode));
        seq.prefix_text = get_text(self.seq_txt_prefix);
        seq.suffix_text = get_text(self.seq_txt_suffix);
        let start_s = get_text(self.seq_txt_start);
        let end_s = get_text(self.seq_txt_end);
        if seq.pattern_mode == SequencePatternMode::NumberRange {
            seq.number_start = start_s.trim().parse::<i32>().unwrap_or(1);
            seq.number_end = end_s.trim().parse::<i32>().unwrap_or(50);
        } else {
            seq.letter_start = start_s;
            seq.letter_end = end_s;
        }
        seq.number_pad_digits = get_text(self.seq_txt_pad)
            .trim()
            .parse::<i32>()
            .unwrap_or(0)
            .clamp(0, 8);
        seq.custom_items_text = get_text(self.seq_txt_custom);
        seq.command_template = get_text(self.seq_txt_template);
        seq.suffix = SuffixAction::from_index(combo_get_sel(self.seq_cmb_suffix));
        seq.interval_ms = get_text(self.seq_txt_interval)
            .trim()
            .parse::<i32>()
            .unwrap_or(3500)
            .clamp(50, 600_000);
        seq.countdown_seconds = get_text(self.seq_txt_countdown)
            .trim()
            .parse::<i32>()
            .unwrap_or(3)
            .clamp(0, 30);
        seq.loop_forever = is_checked(self.seq_chk_loop);
        seq.require_target_window_focus = is_checked(self.seq_chk_guard);
        seq.target_window_keyword = get_text(self.seq_txt_guard_win);
        self.save_and_sync();
    }

    fn refresh_seq_preview(&mut self, show_errors: bool) -> bool {
        self.sync_auto_seq_from_ui();
        let res = generate_sequence(&self.config.auto_sequence);
        unsafe {
            SendMessageW(self.seq_list_preview, LB_RESETCONTENT, 0, 0);
        }
        if !res.success {
            self.seq_items.clear();
            set_text(self.seq_lbl_status, &res.error_message);
            if show_errors {
                msg_warn(self.hwnd, "Validasi Pola", &res.error_message);
            }
            return false;
        }
        self.seq_items = res.items;
        let preview_limit = self.seq_items.len().min(300);
        for (i, item) in self.seq_items.iter().take(preview_limit).enumerate() {
            let line = format!("{}. {}", i + 1, item);
            let w = to_wide(&line);
            unsafe {
                SendMessageW(
                    self.seq_list_preview,
                    LB_ADDSTRING,
                    0,
                    w.as_ptr() as LPARAM,
                );
            }
        }
        if self.seq_items.len() > preview_limit {
            let more = to_wide(&format!(
                "... (+{} item lainnya)",
                self.seq_items.len() - preview_limit
            ));
            unsafe {
                SendMessageW(
                    self.seq_list_preview,
                    LB_ADDSTRING,
                    0,
                    more.as_ptr() as LPARAM,
                );
            }
        }
        set_text(
            self.seq_lbl_status,
            &format!("Siap: {} item urutan dihasilkan.", self.seq_items.len()),
        );
        true
    }

    fn on_save_editor(&mut self) {
        if self.ed_vk <= 0 {
            msg_warn(
                self.hwnd,
                "Validasi",
                "Silakan rekam tombol Hotkey terlebih dahulu.",
            );
            return;
        }

        let is_hotkey = is_checked(self.rb_action_hotkey);
        let text_to_send = get_text(self.txt_macro);
        let suffix_idx = combo_get_sel(self.cmb_suffix).max(0);

        if is_hotkey {
            if self.ed_target_vk <= 0 {
                msg_warn(
                    self.hwnd,
                    "Validasi",
                    "Silakan pilih Preset atau rekam Shortcut Target terlebih dahulu.",
                );
                return;
            }
        } else if text_to_send.is_empty() && self.ed_prefix_vk <= 0 && suffix_idx <= 0 {
            msg_warn(
                self.hwnd,
                "Validasi",
                "Isi teks yang ingin dikirim atau pilih Prefix/Suffix.",
            );
            return;
        }

        for other in &self.config.keybinds {
            let same_id = self
                .editing_id
                .as_deref()
                .is_some_and(|id| id == other.id);
            if !same_id
                && other.virtual_key == self.ed_vk
                && other.require_ctrl == self.ed_ctrl
                && other.require_alt == self.ed_alt
                && other.require_shift == self.ed_shift
            {
                msg_warn(
                    self.hwnd,
                    "Konflik Hotkey",
                    &format!(
                        "Kombinasi tombol {} sudah dipakai oleh keybind '{}'.",
                        other.hotkey_display(),
                        other.display_label()
                    ),
                );
                return;
            }
        }

        let label = get_text(self.txt_label).trim().to_string();
        let enabled = is_checked(self.chk_enabled);
        let action_type = if is_hotkey {
            KeybindActionType::HotkeyFunction
        } else {
            KeybindActionType::TextMacro
        };

        let (is_new, target_id, display_hotkey) =
            if let Some(edit_id) = self.editing_id.clone() {
                if let Some(existing) = self.config.keybinds.iter_mut().find(|x| x.id == edit_id) {
                    existing.label = label;
                    existing.virtual_key = self.ed_vk;
                    existing.require_ctrl = self.ed_ctrl;
                    existing.require_alt = self.ed_alt;
                    existing.require_shift = self.ed_shift;
                    existing.action_type = action_type;
                    existing.target_virtual_key = self.ed_target_vk;
                    existing.target_ctrl = self.ed_target_ctrl;
                    existing.target_alt = self.ed_target_alt;
                    existing.target_shift = self.ed_target_shift;
                    existing.target_win = self.ed_target_win;
                    existing.text_to_send = text_to_send;
                    existing.prefix_virtual_key = self.ed_prefix_vk;
                    existing.suffix = SuffixAction::from_index(suffix_idx);
                    existing.enabled = enabled;
                    (false, existing.id.clone(), existing.hotkey_display())
                } else {
                    let item = self.build_new_item(
                        label,
                        action_type,
                        text_to_send,
                        suffix_idx,
                        enabled,
                    );
                    let id = item.id.clone();
                    let hk = item.hotkey_display();
                    self.config.keybinds.push(item);
                    (true, id, hk)
                }
            } else {
                let item =
                    self.build_new_item(label, action_type, text_to_send, suffix_idx, enabled);
                let id = item.id.clone();
                let hk = item.hotkey_display();
                self.config.keybinds.push(item);
                (true, id, hk)
            };

        self.save_and_sync();
        self.populate_keybind_list();
        self.lv_select_by_id(&target_id);
        if let Some(pos) = self.config.keybinds.iter().position(|x| x.id == target_id) {
            self.load_item_into_editor(pos);
        }
        self.set_footer(&format!(
            "{}{}",
            if is_new {
                "Keybind baru ditambahkan: "
            } else {
                "Keybind diperbarui: "
            },
            display_hotkey
        ));
    }

    fn build_new_item(
        &self,
        label: String,
        action_type: KeybindActionType,
        text_to_send: String,
        suffix_idx: i32,
        enabled: bool,
    ) -> KeybindItem {
        KeybindItem {
            id: generate_id(),
            enabled,
            label,
            virtual_key: self.ed_vk,
            require_ctrl: self.ed_ctrl,
            require_alt: self.ed_alt,
            require_shift: self.ed_shift,
            text_to_send,
            prefix_virtual_key: self.ed_prefix_vk,
            suffix: SuffixAction::from_index(suffix_idx),
            action_type,
            target_virtual_key: self.ed_target_vk,
            target_ctrl: self.ed_target_ctrl,
            target_alt: self.ed_target_alt,
            target_shift: self.ed_target_shift,
            target_win: self.ed_target_win,
        }
    }

    fn handle_command(&mut self, id: usize, notify_code: u16) {
        match id {
            ID_BTN_START_STOP => {
                if self.hook_service.is_manual_active() {
                    self.hook_service.stop();
                    self.set_footer("KeyBinder manual dimatikan.");
                } else {
                    match self.hook_service.start(self.config.clone()) {
                        Ok(()) => {
                            let master = format_hotkey(
                                self.config.master_toggle_virtual_key,
                                self.config.master_toggle_ctrl,
                                self.config.master_toggle_alt,
                                self.config.master_toggle_shift,
                                false,
                            );
                            self.set_footer(&format!(
                                "KeyBinder AKTIF. Tekan {} kapan saja untuk Pause/Resume.",
                                master
                            ));
                        }
                        Err(e) => msg_error(self.hwnd, "Error", &e),
                    }
                }
            }
            ID_BTN_ADMIN => {
                self.save_and_sync();
                if restart_as_admin() {
                    unsafe {
                        PostQuitMessage(0);
                    }
                } else {
                    self.set_footer("Restart sebagai Administrator dibatalkan.");
                }
            }
            ID_BTN_ADD | ID_BTN_RESET => {
                self.prepare_new_editor();
            }
            ID_BTN_DUP => {
                let Some(idx) = self.lv_selected_index() else {
                    msg_info(
                        self.hwnd,
                        "Info",
                        "Pilih keybind di daftar yang ingin diduplikat.",
                    );
                    return;
                };
                let mut copy = self.config.keybinds[idx].clone();
                copy.id = generate_id();
                copy.label = if copy.label.is_empty() {
                    "Salinan".to_string()
                } else {
                    format!("{} (Salinan)", copy.label)
                };
                copy.virtual_key = 0;
                copy.enabled = false;
                let new_id = copy.id.clone();
                self.config.keybinds.push(copy);
                self.save_and_sync();
                self.populate_keybind_list();
                self.lv_select_by_id(&new_id);
                let new_idx = self.config.keybinds.len() - 1;
                self.load_item_into_editor(new_idx);
                self.set_footer("Keybind diduplikat. Rekam tombol hotkey baru lalu simpan.");
            }
            ID_BTN_DEL => {
                let Some(idx) = self.lv_selected_index() else {
                    msg_info(self.hwnd, "Info", "Pilih keybind yang ingin dihapus.");
                    return;
                };
                let name = self.config.keybinds[idx].display_label();
                if msg_confirm(
                    self.hwnd,
                    "Konfirmasi Hapus",
                    &format!("Hapus keybind '{}'?", name),
                ) {
                    self.config.keybinds.remove(idx);
                    self.save_and_sync();
                    self.populate_keybind_list();
                    self.prepare_new_editor();
                    self.set_footer("Keybind dihapus.");
                }
            }
            ID_BTN_REC_HOTKEY => {
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Rekam Hotkey",
                        initial_vk: self.ed_vk,
                        initial_ctrl: self.ed_ctrl,
                        initial_alt: self.ed_alt,
                        initial_shift: self.ed_shift,
                        initial_win: false,
                        allow_modifiers: true,
                        allow_win: false,
                        allow_clear: false,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    self.ed_vk = r.vk;
                    self.ed_ctrl = r.ctrl;
                    self.ed_alt = r.alt;
                    self.ed_shift = r.shift;
                    set_text(
                        self.txt_hotkey,
                        &format_hotkey(r.vk, r.ctrl, r.alt, r.shift, false),
                    );
                }
            }
            ID_RB_ACTION_TEXT | ID_RB_ACTION_HOTKEY => {
                self.update_action_mode_controls();
            }
            ID_BTN_REC_PREFIX => {
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Pilih Prefix Key (Opsional)",
                        initial_vk: self.ed_prefix_vk,
                        initial_ctrl: false,
                        initial_alt: false,
                        initial_shift: false,
                        initial_win: false,
                        allow_modifiers: false,
                        allow_win: false,
                        allow_clear: true,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    self.ed_prefix_vk = r.vk;
                    let disp = if r.vk > 0 {
                        format_key_name(r.vk)
                    } else {
                        "(Tidak ada)".to_string()
                    };
                    set_text(self.txt_prefix, &disp);
                }
            }
            ID_CMB_PRESET if notify_code == CBN_SELCHANGE as u16 => {
                self.apply_selected_preset();
            }
            ID_BTN_REC_TARGET => {
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Rekam Shortcut Target (Hotkey Function)",
                        initial_vk: self.ed_target_vk,
                        initial_ctrl: self.ed_target_ctrl,
                        initial_alt: self.ed_target_alt,
                        initial_shift: self.ed_target_shift,
                        initial_win: self.ed_target_win,
                        allow_modifiers: true,
                        allow_win: true,
                        allow_clear: false,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    self.ed_target_vk = r.vk;
                    self.ed_target_ctrl = r.ctrl;
                    self.ed_target_alt = r.alt;
                    self.ed_target_shift = r.shift;
                    self.ed_target_win = r.win;
                    set_text(
                        self.txt_target,
                        &format_hotkey(r.vk, r.ctrl, r.alt, r.shift, r.win),
                    );
                    self.sync_preset_from_target();
                }
            }
            ID_BTN_SAVE => self.on_save_editor(),
            ID_RB_SCOPE_GLOBAL | ID_RB_SCOPE_WINDOW | ID_CHK_TYPING_PAUSE => {
                self.read_settings_from_ui();
            }
            ID_CMB_WINDOW
                if notify_code == CBN_SELCHANGE as u16 || notify_code == CBN_EDITCHANGE as u16 =>
            {
                self.read_settings_from_ui();
            }
            ID_TXT_DELAY if notify_code == EN_CHANGE as u16 => {
                self.read_settings_from_ui();
            }
            ID_BTN_REFRESH_WIN => {
                self.refresh_open_windows();
                self.set_footer("Daftar jendela terbuka diperbarui.");
            }
            ID_BTN_REC_MASTER => {
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Atur Master Toggle Hotkey",
                        initial_vk: self.config.master_toggle_virtual_key,
                        initial_ctrl: self.config.master_toggle_ctrl,
                        initial_alt: self.config.master_toggle_alt,
                        initial_shift: self.config.master_toggle_shift,
                        initial_win: false,
                        allow_modifiers: true,
                        allow_win: false,
                        allow_clear: false,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    if r.vk > 0 {
                        self.config.master_toggle_virtual_key = r.vk;
                        self.config.master_toggle_ctrl = r.ctrl;
                        self.config.master_toggle_alt = r.alt;
                        self.config.master_toggle_shift = r.shift;
                        let disp = format_hotkey(r.vk, r.ctrl, r.alt, r.shift, false);
                        set_text(self.txt_master, &disp);
                        self.save_and_sync();
                        self.set_footer(&format!("Master Toggle diperbarui ke {}", disp));
                    }
                }
            }
            ID_BTN_REC_TYPING_PAUSE => {
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Pilih Tombol Pause Saat Ketik",
                        initial_vk: self.config.typing_pause_virtual_key,
                        initial_ctrl: false,
                        initial_alt: false,
                        initial_shift: false,
                        initial_win: false,
                        allow_modifiers: false,
                        allow_win: false,
                        allow_clear: false,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    if r.vk > 0 {
                        self.config.typing_pause_virtual_key = r.vk;
                        let disp = format_key_name(r.vk);
                        set_text(self.txt_typing_pause, &disp);
                        self.save_and_sync();
                        self.set_footer(&format!(
                            "Tombol Pause Saat Ketik diatur ke {} (Resume: Enter/Esc).",
                            disp
                        ));
                    }
                }
            }
            ID_BTN_CLEAR_TEST => set_text(self.txt_test, ""),

            // Auto Sequence actions
            ID_SEQ_CMB_MODE if notify_code == CBN_SELCHANGE as u16 => {
                let mode = SequencePatternMode::from_index(combo_get_sel(self.seq_cmb_mode));
                self.config.auto_sequence.pattern_mode = mode;
                self.is_loading_settings = true;
                if mode == SequencePatternMode::NumberRange {
                    set_text(
                        self.seq_txt_start,
                        &self.config.auto_sequence.number_start.to_string(),
                    );
                    set_text(
                        self.seq_txt_end,
                        &self.config.auto_sequence.number_end.to_string(),
                    );
                } else {
                    set_text(self.seq_txt_start, &self.config.auto_sequence.letter_start);
                    set_text(self.seq_txt_end, &self.config.auto_sequence.letter_end);
                }
                self.is_loading_settings = false;
                self.refresh_seq_preview(false);
            }
            ID_SEQ_BTN_PREFIX_KEY => {
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Pilih Prefix Key Auto Sequence",
                        initial_vk: self.config.auto_sequence.prefix_virtual_key,
                        initial_ctrl: false,
                        initial_alt: false,
                        initial_shift: false,
                        initial_win: false,
                        allow_modifiers: false,
                        allow_win: false,
                        allow_clear: true,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    self.config.auto_sequence.prefix_virtual_key = r.vk;
                    set_text(
                        self.seq_txt_prefix_key,
                        &if r.vk > 0 {
                            format_key_name(r.vk)
                        } else {
                            "(Tidak ada)".to_string()
                        },
                    );
                    self.save_and_sync();
                }
            }
            ID_SEQ_BTN_PAUSE_KEY => {
                let seq = &self.config.auto_sequence;
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Hotkey Pause / Resume Auto Sequence",
                        initial_vk: seq.pause_resume_virtual_key,
                        initial_ctrl: seq.pause_resume_ctrl,
                        initial_alt: seq.pause_resume_alt,
                        initial_shift: seq.pause_resume_shift,
                        initial_win: false,
                        allow_modifiers: true,
                        allow_win: false,
                        allow_clear: false,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    if r.vk > 0 {
                        let s = &mut self.config.auto_sequence;
                        s.pause_resume_virtual_key = r.vk;
                        s.pause_resume_ctrl = r.ctrl;
                        s.pause_resume_alt = r.alt;
                        s.pause_resume_shift = r.shift;
                        set_text(
                            self.seq_txt_pause_key,
                            &format_hotkey(r.vk, r.ctrl, r.alt, r.shift, false),
                        );
                        self.save_and_sync();
                    }
                }
            }
            ID_SEQ_BTN_STOP_KEY => {
                let seq = &self.config.auto_sequence;
                self.hook_service.set_capture_suspend(true);
                let res = show_key_capture_dialog(
                    self.hwnd,
                    KeyCaptureOptions {
                        title: "Hotkey Emergency Stop Auto Sequence",
                        initial_vk: seq.stop_virtual_key,
                        initial_ctrl: seq.stop_ctrl,
                        initial_alt: seq.stop_alt,
                        initial_shift: seq.stop_shift,
                        initial_win: false,
                        allow_modifiers: true,
                        allow_win: false,
                        allow_clear: false,
                    },
                );
                self.hook_service.set_capture_suspend(false);
                if let Some(r) = res {
                    if r.vk > 0 {
                        let s = &mut self.config.auto_sequence;
                        s.stop_virtual_key = r.vk;
                        s.stop_ctrl = r.ctrl;
                        s.stop_alt = r.alt;
                        s.stop_shift = r.shift;
                        set_text(
                            self.seq_txt_stop_key,
                            &format_hotkey(r.vk, r.ctrl, r.alt, r.shift, false),
                        );
                        self.save_and_sync();
                    }
                }
            }
            ID_SEQ_BTN_PREVIEW => {
                self.refresh_seq_preview(true);
            }
            ID_SEQ_BTN_START => {
                if !self.refresh_seq_preview(true) {
                    return;
                }
                match self
                    .auto_service
                    .start(self.seq_items.clone(), 0, self.config.clone())
                {
                    Ok(()) => {
                        set_enabled(self.seq_btn_start, false);
                        set_enabled(self.seq_btn_pause, true);
                        set_enabled(self.seq_btn_stop, true);
                    }
                    Err(e) => msg_error(self.hwnd, "Error", &e),
                }
            }
            ID_SEQ_BTN_PAUSE => {
                self.auto_service.toggle_pause();
            }
            ID_SEQ_BTN_STOP => {
                self.auto_service.stop();
            }
            _ => {}
        }
    }

    fn handle_notify(&mut self, lparam: LPARAM) {
        let hdr = unsafe { &*(lparam as *const NMHDR) };
        if hdr.idFrom == ID_TAB_MAIN && hdr.code == TCN_SELCHANGE {
            let sel = unsafe { SendMessageW(self.tab_main, TCM_GETCURSEL, 0, 0) as i32 };
            self.switch_tab(sel);
        } else if hdr.idFrom == ID_LV_KEYBINDS && hdr.code == LVN_ITEMCHANGED {
            if self.is_populating_list {
                return;
            }
            let nmlv = unsafe { &*(lparam as *const NMLISTVIEW) };
            let idx = nmlv.iItem as usize;
            if idx >= self.config.keybinds.len() {
                return;
            }
            // Check if checkbox state changed
            let old_chk = (nmlv.uOldState & LVIS_STATEIMAGEMASK) >> 12;
            let new_chk = (nmlv.uNewState & LVIS_STATEIMAGEMASK) >> 12;
            if old_chk != new_chk && (new_chk == 1 || new_chk == 2) {
                let checked = new_chk == 2;
                if self.config.keybinds[idx].enabled != checked {
                    self.config.keybinds[idx].enabled = checked;
                    if self.editing_id.as_deref() == Some(self.config.keybinds[idx].id.as_str()) {
                        set_checked(self.chk_enabled, checked);
                    }
                    self.save_and_sync();
                    let lbl = self.config.keybinds[idx].display_label();
                    self.set_footer(&format!(
                        "Keybind '{}' {}.",
                        lbl,
                        if checked { "diaktifkan" } else { "dinonaktifkan" }
                    ));
                }
                return;
            }
            // Check if row selection changed
            if (nmlv.uNewState & LVIS_SELECTED) != 0 && (nmlv.uOldState & LVIS_SELECTED) == 0 {
                self.load_item_into_editor(idx);
            }
        }
    }
}

pub fn run_main_window(
    config_service: ConfigService,
    hook_service: Arc<KeyboardHookService>,
    auto_service: Arc<AutoSequenceService>,
) {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_LISTVIEW_CLASSES | ICC_TAB_CLASSES,
        };
        InitCommonControlsEx(&icc);
    }

    let dpi = get_dpi_scale();
    let s = |v: i32| scale(v, dpi);

    let cls_name = to_wide("SafeKeyBinder_RustMainWnd");
    let br_bg = unsafe { CreateSolidBrush(rgb(248, 250, 252)) };
    let br_surface = unsafe { CreateSolidBrush(rgb(255, 255, 255)) };
    let br_badge_idle = unsafe { CreateSolidBrush(rgb(226, 232, 240)) };
    let br_badge_active = unsafe { CreateSolidBrush(rgb(220, 252, 231)) };
    let br_badge_pause = unsafe { CreateSolidBrush(rgb(254, 243, 199)) };

    let hinst = unsafe { GetModuleHandleW(ptr::null()) };
    let icon_big = load_embedded_icon(32);
    let icon_small = load_embedded_icon(16);
    unsafe {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(main_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon_big,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: br_bg,
            lpszMenuName: ptr::null(),
            lpszClassName: cls_name.as_ptr(),
        };
        RegisterClassW(&wc);
    }

    let win_w = s(980);
    let win_h = s(690);
    let (x, y) = unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        (((sw - win_w) / 2).max(10), ((sh - win_h) / 2).max(10))
    };

    let title = to_wide("SafeKeyBinder — Compact Rust Edition");
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
            x,
            y,
            win_w,
            win_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return;
    }

    unsafe {
        if !icon_big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon_big as LPARAM);
        }
        if !icon_small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon_small as LPARAM);
        }
    }

    hook_service.set_notify_hwnd(hwnd);
    auto_service.set_notify_hwnd(hwnd);

    let font_title = create_font("Segoe UI", 13, true, dpi);
    let font_section = create_font("Segoe UI", 10, true, dpi);
    let font_body = create_font("Segoe UI", 9, false, dpi);
    let font_bold = create_font("Segoe UI", 9, true, dpi);
    let font_caption = create_font("Segoe UI", 8, false, dpi);
    let font_mono = create_font("Consolas", 9, true, dpi);

    let config = config_service.load();

    // --- Header Bar ---
    create_ctrl(
        0,
        "STATIC",
        "SafeKeyBinder",
        WS_CHILD | WS_VISIBLE,
        s(16),
        s(10),
        s(200),
        s(24),
        hwnd,
        0,
        font_title,
    );
    create_ctrl(
        0,
        "STATIC",
        "Compact Native Rust  •  KeyBinder, Hotkey Function & Auto Sequence",
        WS_CHILD | WS_VISIBLE,
        s(16),
        s(34),
        s(440),
        s(18),
        hwnd,
        0,
        font_caption,
    );

    let lbl_status_badge = create_ctrl(
        0,
        "STATIC",
        "NONAKTIF",
        WS_CHILD | WS_VISIBLE | WS_BORDER | SS_CENTER | SS_CENTERIMAGE,
        s(560),
        s(14),
        s(112),
        s(30),
        hwnd,
        0,
        font_bold,
    );

    let admin_now = is_running_as_admin();
    let btn_admin = create_ctrl(
        0,
        "BUTTON",
        if admin_now { "Mode Admin" } else { "Buka sbg Admin" },
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        s(680),
        s(14),
        s(116),
        s(30),
        hwnd,
        ID_BTN_ADMIN,
        font_body,
    );
    if admin_now {
        set_enabled(btn_admin, false);
    }

    let btn_start_stop = create_ctrl(
        0,
        "BUTTON",
        "Aktifkan KeyBinder",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        s(804),
        s(14),
        s(146),
        s(30),
        hwnd,
        ID_BTN_START_STOP,
        font_bold,
    );

    // --- Main Tab Control ---
    let tab_main = create_ctrl(
        0,
        "SysTabControl32",
        "",
        WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
        s(12),
        s(58),
        s(940),
        s(564),
        hwnd,
        ID_TAB_MAIN,
        font_body,
    );
    unsafe {
        let mut t0 = to_wide("KeyBinder (Hotkey Manual & Function)");
        let item0 = TCITEMW {
            mask: TCIF_TEXT,
            pszText: t0.as_mut_ptr(),
            ..zeroed()
        };
        SendMessageW(tab_main, TCM_INSERTITEMW, 0, &item0 as *const _ as LPARAM);

        let mut t1 = to_wide("Auto Sequence (Urutan Otomatis)");
        let item1 = TCITEMW {
            mask: TCIF_TEXT,
            pszText: t1.as_mut_ptr(),
            ..zeroed()
        };
        SendMessageW(tab_main, TCM_INSERTITEMW, 1, &item1 as *const _ as LPARAM);
    }

    // --- Footer Status Bar ---
    let lbl_footer = create_ctrl(
        0,
        "STATIC",
        "Siap. Klik 'Aktifkan KeyBinder' untuk mulai menggunakan hotkey secara global.",
        WS_CHILD | WS_VISIBLE,
        s(16),
        s(628),
        s(934),
        s(20),
        hwnd,
        0,
        font_caption,
    );

    // =========================================================
    // TAB 0: KeyBinder (Manual & Hotkey Function)
    // =========================================================
    let mut tab0_controls: Vec<HWND> = Vec::new();
    let mut text_action_controls: Vec<HWND> = Vec::new();
    let mut hotkey_action_controls: Vec<HWND> = Vec::new();

    let mut add_t0 = |h: HWND| -> HWND {
        tab0_controls.push(h);
        h
    };

    // Left: List + Toolbar
    add_t0(create_ctrl(
        0,
        "STATIC",
        "Daftar Keybind",
        WS_CHILD | WS_VISIBLE,
        s(24),
        s(94),
        s(140),
        s(22),
        hwnd,
        0,
        font_section,
    ));
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "+ Tambah",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        s(220),
        s(90),
        s(76),
        s(26),
        hwnd,
        ID_BTN_ADD,
        font_bold,
    ));
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Duplikat",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        s(302),
        s(90),
        s(70),
        s(26),
        hwnd,
        ID_BTN_DUP,
        font_body,
    ));
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Hapus",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        s(378),
        s(90),
        s(68),
        s(26),
        hwnd,
        ID_BTN_DEL,
        font_body,
    ));

    let lv_keybinds = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "SysListView32",
        "",
        WS_CHILD | WS_VISIBLE | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS,
        s(24),
        s(122),
        s(422),
        s(466),
        hwnd,
        ID_LV_KEYBINDS,
        font_body,
    ));
    unsafe {
        SendMessageW(
            lv_keybinds,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES) as LPARAM,
        );
        let cols = [
            ("Hotkey", s(96)),
            ("Label", s(98)),
            ("Aksi / Teks", s(156)),
            ("Info", s(66)),
        ];
        for (i, (name, width)) in cols.iter().enumerate() {
            let mut w = to_wide(name);
            let lvc = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH | LVCF_SUBITEM,
                fmt: 0,
                cx: *width,
                pszText: w.as_mut_ptr(),
                cchTextMax: 0,
                iSubItem: i as i32,
                iImage: 0,
                iOrder: 0,
                cxMin: 0,
                cxDefault: 0,
                cxIdeal: 0,
            };
            SendMessageW(lv_keybinds, LVM_INSERTCOLUMNW, i, &lvc as *const _ as LPARAM);
        }
    }

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Centang kotak di kiri baris untuk aktif/nonaktifkan hotkey secara cepat.",
        WS_CHILD | WS_VISIBLE,
        s(24),
        s(594),
        s(422),
        s(18),
        hwnd,
        0,
        font_caption,
    ));

    // Right Top: Editor GroupBox
    let rx = s(460);
    let rw = s(478);
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Editor Keybind",
        WS_CHILD | WS_VISIBLE | BS_GROUPBOX as u32,
        rx,
        s(88),
        rw,
        s(276),
        hwnd,
        0,
        font_section,
    ));

    let lbl_editor_mode = add_t0(create_ctrl(
        0,
        "STATIC",
        "Tambah Keybind Baru",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        s(110),
        s(240),
        s(20),
        hwnd,
        0,
        font_bold,
    ));
    let chk_enabled = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Aktifkan",
        WS_CHILD | WS_VISIBLE | BS_AUTOCHECKBOX as u32,
        rx + rw - s(88),
        s(108),
        s(76),
        s(22),
        hwnd,
        ID_CHK_ENABLED,
        font_body,
    ));

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Label (Opsional)",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        s(138),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_label = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        rx + s(120),
        s(135),
        rw - s(134),
        s(24),
        hwnd,
        ID_TXT_LABEL,
        font_body,
    ));

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Tombol Hotkey",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        s(168),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_hotkey = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | ES_READONLY as u32 | ES_AUTOHSCROLL as u32,
        rx + s(120),
        s(165),
        rw - s(242),
        s(24),
        hwnd,
        ID_TXT_HOTKEY,
        font_mono,
    ));
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Rekam...",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + rw - s(114),
        s(164),
        s(100),
        s(26),
        hwnd,
        ID_BTN_REC_HOTKEY,
        font_body,
    ));

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Tipe Aksi",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        s(198),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let rb_action_text = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Kirim Teks (Macro)",
        WS_CHILD | WS_VISIBLE | WS_GROUP | BS_AUTORADIOBUTTON as u32,
        rx + s(120),
        s(196),
        s(146),
        s(22),
        hwnd,
        ID_RB_ACTION_TEXT,
        font_body,
    ));
    let rb_action_hotkey = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Hotkey Function (Shortcut)",
        WS_CHILD | WS_VISIBLE | BS_AUTORADIOBUTTON as u32,
        rx + s(272),
        s(196),
        s(196),
        s(22),
        hwnd,
        ID_RB_ACTION_HOTKEY,
        font_body,
    ));

    // --- Sub-panel A: Text Macro ---
    let lbl_macro = add_t0(create_ctrl(
        0,
        "STATIC",
        "Teks / Isi Macro",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        s(226),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_macro = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD
            | WS_VISIBLE
            | WS_VSCROLL
            | ES_MULTILINE as u32
            | ES_AUTOVSCROLL as u32
            | ES_WANTRETURN as u32,
        rx + s(120),
        s(224),
        rw - s(134),
        s(58),
        hwnd,
        ID_TXT_MACRO,
        font_body,
    ));
    let lbl_pre = add_t0(create_ctrl(
        0,
        "STATIC",
        "Prefix & Suffix",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        s(292),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_prefix = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | ES_READONLY as u32,
        rx + s(120),
        s(289),
        s(94),
        s(24),
        hwnd,
        ID_TXT_PREFIX,
        font_body,
    ));
    let btn_prefix = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Prefix...",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + s(218),
        s(288),
        s(66),
        s(26),
        hwnd,
        ID_BTN_REC_PREFIX,
        font_body,
    ));
    let lbl_suf = add_t0(create_ctrl(
        0,
        "STATIC",
        "Suffix:",
        WS_CHILD | WS_VISIBLE,
        rx + s(296),
        s(292),
        s(42),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let cmb_suffix = add_t0(create_ctrl(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | WS_VISIBLE | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
        rx + s(342),
        s(289),
        s(122),
        s(140),
        hwnd,
        ID_CMB_SUFFIX,
        font_body,
    ));
    for opt in ["Tidak ada", "Enter", "Tab", "Space"] {
        combo_add(cmb_suffix, opt);
    }
    text_action_controls.extend([
        lbl_macro, txt_macro, lbl_pre, txt_prefix, btn_prefix, lbl_suf, cmb_suffix,
    ]);

    // --- Sub-panel B: Hotkey Function (Shortcut) ---
    let lbl_preset = add_t0(create_ctrl(
        0,
        "STATIC",
        "Preset Cepat",
        WS_CHILD,
        rx + s(12),
        s(228),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let cmb_preset = add_t0(create_ctrl(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
        rx + s(120),
        s(225),
        rw - s(134),
        s(220),
        hwnd,
        ID_CMB_PRESET,
        font_body,
    ));
    for p in [
        "(Kustom / Rekam Sendiri)",
        "Alt + Tab  —  Pindah Aplikasi",
        "Ctrl + Tab  —  Tab Berikutnya",
        "Ctrl + Shift + Tab  —  Tab Sebelumnya",
        "Ctrl + W  —  Tutup Tab",
        "Ctrl + T  —  Tab Baru",
        "Ctrl + C  —  Copy",
        "Ctrl + V  —  Paste",
        "Win + D  —  Tampilkan Desktop",
        "Alt + F4  —  Tutup Aplikasi",
    ] {
        combo_add(cmb_preset, p);
    }
    let lbl_target = add_t0(create_ctrl(
        0,
        "STATIC",
        "Shortcut Target",
        WS_CHILD,
        rx + s(12),
        s(260),
        s(104),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_target = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_READONLY as u32 | ES_AUTOHSCROLL as u32,
        rx + s(120),
        s(257),
        rw - s(248),
        s(24),
        hwnd,
        ID_TXT_TARGET,
        font_mono,
    ));
    let btn_rec_target = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Rekam Target...",
        WS_CHILD | BS_PUSHBUTTON as u32,
        rx + rw - s(120),
        s(256),
        s(106),
        s(26),
        hwnd,
        ID_BTN_REC_TARGET,
        font_body,
    ));
    let lbl_hk_hint = add_t0(create_ctrl(
        0,
        "STATIC",
        "Contoh: Hotkey '\\' -> Target 'Alt + Tab' agar menekan '\\' langsung pindah tab/jendela.",
        WS_CHILD,
        rx + s(120),
        s(288),
        rw - s(134),
        s(30),
        hwnd,
        0,
        font_caption,
    ));
    hotkey_action_controls.extend([
        lbl_preset,
        cmb_preset,
        lbl_target,
        txt_target,
        btn_rec_target,
        lbl_hk_hint,
    ]);

    // Editor Action Buttons
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Batal / Baru",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + s(12),
        s(326),
        s(96),
        s(28),
        hwnd,
        ID_BTN_RESET,
        font_body,
    ));
    let btn_save = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Tambah Keybind",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + rw - s(142),
        s(326),
        s(128),
        s(28),
        hwnd,
        ID_BTN_SAVE,
        font_bold,
    ));

    // Right Middle: Pengaturan Universal
    let sy = s(370);
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Pengaturan Universal & Kontrol",
        WS_CHILD | WS_VISIBLE | BS_GROUPBOX as u32,
        rx,
        sy,
        rw,
        s(144),
        hwnd,
        0,
        font_section,
    ));

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Target Aplikasi",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        sy + s(24),
        s(100),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let rb_scope_global = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Semua Aplikasi (Global)",
        WS_CHILD | WS_VISIBLE | WS_GROUP | BS_AUTORADIOBUTTON as u32,
        rx + s(120),
        sy + s(22),
        s(164),
        s(22),
        hwnd,
        ID_RB_SCOPE_GLOBAL,
        font_body,
    ));
    let rb_scope_window = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Hanya Aplikasi Tertentu",
        WS_CHILD | WS_VISIBLE | BS_AUTORADIOBUTTON as u32,
        rx + s(292),
        sy + s(22),
        s(170),
        s(22),
        hwnd,
        ID_RB_SCOPE_WINDOW,
        font_body,
    ));

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Filter Window",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        sy + s(52),
        s(100),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let cmb_window = add_t0(create_ctrl(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | WS_VISIBLE | CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32 | WS_VSCROLL,
        rx + s(120),
        sy + s(49),
        rw - s(214),
        s(180),
        hwnd,
        ID_CMB_WINDOW,
        font_body,
    ));
    let btn_refresh_win = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Refresh",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + rw - s(86),
        sy + s(48),
        s(72),
        s(25),
        hwnd,
        ID_BTN_REFRESH_WIN,
        font_body,
    ));

    add_t0(create_ctrl(
        0,
        "STATIC",
        "Master Toggle",
        WS_CHILD | WS_VISIBLE,
        rx + s(12),
        sy + s(82),
        s(100),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_master = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | ES_READONLY as u32,
        rx + s(120),
        sy + s(79),
        s(134),
        s(24),
        hwnd,
        ID_TXT_MASTER,
        font_mono,
    ));
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Ubah...",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + s(260),
        sy + s(78),
        s(62),
        s(25),
        hwnd,
        ID_BTN_REC_MASTER,
        font_body,
    ));
    add_t0(create_ctrl(
        0,
        "STATIC",
        "Delay (ms):",
        WS_CHILD | WS_VISIBLE,
        rx + s(332),
        sy + s(82),
        s(66),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let txt_delay = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "10",
        WS_CHILD | WS_VISIBLE | ES_NUMBER as u32,
        rx + s(402),
        sy + s(79),
        s(62),
        s(24),
        hwnd,
        ID_TXT_DELAY,
        font_body,
    ));

    let chk_typing_pause = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Pause saat ketik:",
        WS_CHILD | WS_VISIBLE | BS_AUTOCHECKBOX as u32,
        rx + s(12),
        sy + s(110),
        s(114),
        s(22),
        hwnd,
        ID_CHK_TYPING_PAUSE,
        font_body,
    ));
    let txt_typing_pause = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | ES_READONLY as u32,
        rx + s(130),
        sy + s(109),
        s(90),
        s(24),
        hwnd,
        ID_TXT_TYPING_PAUSE,
        font_body,
    ));
    let btn_rec_typing_pause = add_t0(create_ctrl(
        0,
        "BUTTON",
        "Pilih...",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + s(226),
        sy + s(108),
        s(64),
        s(25),
        hwnd,
        ID_BTN_REC_TYPING_PAUSE,
        font_body,
    ));

    // Right Bottom: Kotak Uji Coba
    let ty = s(520);
    add_t0(create_ctrl(
        0,
        "STATIC",
        "Kotak Uji Coba (Aktifkan KeyBinder lalu klik di bawah & tekan hotkey)",
        WS_CHILD | WS_VISIBLE,
        rx,
        ty + s(4),
        rw - s(84),
        s(18),
        hwnd,
        0,
        font_caption,
    ));
    add_t0(create_ctrl(
        0,
        "BUTTON",
        "Bersihkan",
        WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
        rx + rw - s(76),
        ty,
        s(76),
        s(24),
        hwnd,
        ID_BTN_CLEAR_TEST,
        font_body,
    ));
    let txt_test = add_t0(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32,
        rx,
        ty + s(28),
        rw,
        s(64),
        hwnd,
        ID_TXT_TEST,
        font_body,
    ));

    // =========================================================
    // TAB 1: Auto Sequence (Urutan Otomatis)
    // =========================================================
    let mut tab1_controls: Vec<HWND> = Vec::new();
    let mut add_t1 = |h: HWND| -> HWND {
        tab1_controls.push(h);
        h
    };

    let lx = s(24);
    let lw = s(492);
    add_t1(create_ctrl(
        0,
        "BUTTON",
        "Pengaturan Urutan Otomatis",
        WS_CHILD | BS_GROUPBOX as u32,
        lx,
        s(90),
        lw,
        s(516),
        hwnd,
        0,
        font_section,
    ));

    let mut qy = s(116);
    add_t1(create_ctrl(
        0,
        "STATIC",
        "Mode Pola",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_cmb_mode = add_t1(create_ctrl(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
        lx + s(126),
        qy,
        s(220),
        s(120),
        hwnd,
        ID_SEQ_CMB_MODE,
        font_body,
    ));
    for m in [
        "Rentang Huruf (a..z / aa..zz)",
        "Rentang Angka (1..50)",
        "Daftar Manual (1 item/baris)",
    ] {
        combo_add(seq_cmb_mode, m);
    }
    qy += s(32);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Prefix / Suffix",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_prefix = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_AUTOHSCROLL as u32,
        lx + s(126),
        qy,
        s(164),
        s(24),
        hwnd,
        ID_SEQ_TXT_PREFIX,
        font_body,
    ));
    let seq_txt_suffix = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_AUTOHSCROLL as u32,
        lx + s(298),
        qy,
        s(180),
        s(24),
        hwnd,
        ID_SEQ_TXT_SUFFIX,
        font_body,
    ));
    qy += s(32);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Awal / Akhir / Pad",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_start = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_AUTOHSCROLL as u32,
        lx + s(126),
        qy,
        s(104),
        s(24),
        hwnd,
        ID_SEQ_TXT_START,
        font_body,
    ));
    let seq_txt_end = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_AUTOHSCROLL as u32,
        lx + s(238),
        qy,
        s(104),
        s(24),
        hwnd,
        ID_SEQ_TXT_END,
        font_body,
    ));
    let seq_txt_pad = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "0",
        WS_CHILD | ES_NUMBER as u32,
        lx + s(350),
        qy,
        s(60),
        s(24),
        hwnd,
        ID_SEQ_TXT_PAD,
        font_body,
    ));
    qy += s(32);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Daftar Manual",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_custom = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | WS_VSCROLL | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32,
        lx + s(126),
        qy,
        s(352),
        s(76),
        hwnd,
        ID_SEQ_TXT_CUSTOM,
        font_body,
    ));
    qy += s(84);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Template ({item})",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_template = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_AUTOHSCROLL as u32,
        lx + s(126),
        qy,
        s(352),
        s(24),
        hwnd,
        ID_SEQ_TXT_TEMPLATE,
        font_body,
    ));
    qy += s(32);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Prefix Key / Suffix",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_prefix_key = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_READONLY as u32,
        lx + s(126),
        qy,
        s(100),
        s(24),
        hwnd,
        ID_SEQ_TXT_PREFIX_KEY,
        font_body,
    ));
    add_t1(create_ctrl(
        0,
        "BUTTON",
        "Pilih...",
        WS_CHILD | BS_PUSHBUTTON as u32,
        lx + s(232),
        qy - s(1),
        s(62),
        s(26),
        hwnd,
        ID_SEQ_BTN_PREFIX_KEY,
        font_body,
    ));
    let seq_cmb_suffix = add_t1(create_ctrl(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
        lx + s(304),
        qy,
        s(174),
        s(120),
        hwnd,
        ID_SEQ_CMB_SUFFIX,
        font_body,
    ));
    for opt in ["Tidak ada", "Enter", "Tab", "Space"] {
        combo_add(seq_cmb_suffix, opt);
    }
    qy += s(32);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Interval (ms) / Dtk",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_interval = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "3500",
        WS_CHILD | ES_NUMBER as u32,
        lx + s(126),
        qy,
        s(90),
        s(24),
        hwnd,
        ID_SEQ_TXT_INTERVAL,
        font_body,
    ));
    let seq_txt_countdown = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "3",
        WS_CHILD | ES_NUMBER as u32,
        lx + s(224),
        qy,
        s(60),
        s(24),
        hwnd,
        ID_SEQ_TXT_COUNTDOWN,
        font_body,
    ));
    let seq_chk_loop = add_t1(create_ctrl(
        0,
        "BUTTON",
        "Ulangi terus (Loop)",
        WS_CHILD | BS_AUTOCHECKBOX as u32,
        lx + s(296),
        qy + s(1),
        s(180),
        s(22),
        hwnd,
        ID_SEQ_CHK_LOOP,
        font_body,
    ));
    qy += s(32);

    let seq_chk_guard = add_t1(create_ctrl(
        0,
        "BUTTON",
        "Wajib Fokus Window:",
        WS_CHILD | BS_AUTOCHECKBOX as u32,
        lx + s(12),
        qy + s(1),
        s(146),
        s(22),
        hwnd,
        ID_SEQ_CHK_GUARD,
        font_body,
    ));
    let seq_txt_guard_win = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_AUTOHSCROLL as u32,
        lx + s(162),
        qy,
        s(316),
        s(24),
        hwnd,
        ID_SEQ_TXT_GUARD_WIN,
        font_body,
    ));
    qy += s(34);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Hotkey Pause",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_pause_key = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_READONLY as u32,
        lx + s(126),
        qy,
        s(140),
        s(24),
        hwnd,
        ID_SEQ_TXT_PAUSE_KEY,
        font_mono,
    ));
    add_t1(create_ctrl(
        0,
        "BUTTON",
        "Ubah...",
        WS_CHILD | BS_PUSHBUTTON as u32,
        lx + s(272),
        qy - s(1),
        s(70),
        s(26),
        hwnd,
        ID_SEQ_BTN_PAUSE_KEY,
        font_body,
    ));
    qy += s(32);

    add_t1(create_ctrl(
        0,
        "STATIC",
        "Hotkey Stop",
        WS_CHILD,
        lx + s(12),
        qy + s(3),
        s(110),
        s(20),
        hwnd,
        0,
        font_body,
    ));
    let seq_txt_stop_key = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        "",
        WS_CHILD | ES_READONLY as u32,
        lx + s(126),
        qy,
        s(140),
        s(24),
        hwnd,
        ID_SEQ_TXT_STOP_KEY,
        font_mono,
    ));
    add_t1(create_ctrl(
        0,
        "BUTTON",
        "Ubah...",
        WS_CHILD | BS_PUSHBUTTON as u32,
        lx + s(272),
        qy - s(1),
        s(70),
        s(26),
        hwnd,
        ID_SEQ_BTN_STOP_KEY,
        font_body,
    ));

    // Tab 1 Right: Preview & Controls
    let srx = s(528);
    let srw = s(410);
    add_t1(create_ctrl(
        0,
        "STATIC",
        "Preview Daftar Urutan",
        WS_CHILD,
        srx,
        s(94),
        s(200),
        s(22),
        hwnd,
        0,
        font_section,
    ));
    add_t1(create_ctrl(
        0,
        "BUTTON",
        "Generate Preview",
        WS_CHILD | BS_PUSHBUTTON as u32,
        srx + srw - s(136),
        s(90),
        s(136),
        s(26),
        hwnd,
        ID_SEQ_BTN_PREVIEW,
        font_body,
    ));
    let seq_list_preview = add_t1(create_ctrl(
        WS_EX_CLIENTEDGE,
        "LISTBOX",
        "",
        WS_CHILD | WS_VSCROLL | LBS_NOINTEGRALHEIGHT as u32,
        srx,
        s(122),
        srw,
        s(390),
        hwnd,
        ID_SEQ_LIST_PREVIEW,
        font_mono,
    ));
    let seq_lbl_status = add_t1(create_ctrl(
        0,
        "STATIC",
        "Klik 'Generate Preview' untuk melihat daftar item.",
        WS_CHILD,
        srx,
        s(522),
        srw,
        s(36),
        hwnd,
        0,
        font_body,
    ));
    let seq_btn_start = add_t1(create_ctrl(
        0,
        "BUTTON",
        "Mulai Urutan",
        WS_CHILD | BS_PUSHBUTTON as u32,
        srx,
        s(566),
        s(146),
        s(32),
        hwnd,
        ID_SEQ_BTN_START,
        font_bold,
    ));
    let seq_btn_pause = add_t1(create_ctrl(
        0,
        "BUTTON",
        "Jeda / Lanjut",
        WS_CHILD | BS_PUSHBUTTON as u32,
        srx + s(154),
        s(566),
        s(124),
        s(32),
        hwnd,
        ID_SEQ_BTN_PAUSE,
        font_body,
    ));
    let seq_btn_stop = add_t1(create_ctrl(
        0,
        "BUTTON",
        "Stop",
        WS_CHILD | BS_PUSHBUTTON as u32,
        srx + s(286),
        s(566),
        s(124),
        s(32),
        hwnd,
        ID_SEQ_BTN_STOP,
        font_bold,
    ));
    set_enabled(seq_btn_pause, false);
    set_enabled(seq_btn_stop, false);

    let mut state = Box::new(AppState {
        hwnd,
        config_service,
        hook_service,
        auto_service,
        config,
        editing_id: None,
        ed_vk: 0,
        ed_ctrl: false,
        ed_alt: false,
        ed_shift: false,
        ed_prefix_vk: 0,
        ed_target_vk: 0,
        ed_target_ctrl: false,
        ed_target_alt: false,
        ed_target_shift: false,
        ed_target_win: false,
        is_populating_list: false,
        is_loading_settings: false,
        is_updating_preset: false,
        binder_status: BinderStatus::Stopped,
        seq_items: Vec::new(),
        font_title,
        font_section,
        font_body,
        font_bold,
        font_caption,
        font_mono,
        br_bg,
        br_surface,
        br_badge_idle,
        br_badge_active,
        br_badge_pause,
        lbl_status_badge,
        btn_admin,
        btn_start_stop,
        tab_main,
        lbl_footer,
        tab0_controls,
        tab1_controls,
        text_action_controls,
        hotkey_action_controls,
        lv_keybinds,
        lbl_editor_mode,
        chk_enabled,
        txt_label,
        txt_hotkey,
        rb_action_text,
        rb_action_hotkey,
        txt_macro,
        txt_prefix,
        cmb_suffix,
        cmb_preset,
        txt_target,
        btn_save,
        rb_scope_global,
        rb_scope_window,
        cmb_window,
        btn_refresh_win,
        txt_master,
        chk_typing_pause,
        txt_typing_pause,
        btn_rec_typing_pause,
        txt_delay,
        txt_test,
        seq_cmb_mode,
        seq_txt_prefix,
        seq_txt_suffix,
        seq_txt_start,
        seq_txt_end,
        seq_txt_pad,
        seq_txt_custom,
        seq_txt_template,
        seq_txt_prefix_key,
        seq_cmb_suffix,
        seq_txt_interval,
        seq_txt_countdown,
        seq_chk_loop,
        seq_chk_guard,
        seq_txt_guard_win,
        seq_txt_pause_key,
        seq_txt_stop_key,
        seq_list_preview,
        seq_lbl_status,
        seq_btn_start,
        seq_btn_pause,
        seq_btn_stop,
    });

    state.load_settings_into_ui();
    state.populate_keybind_list();
    state.prepare_new_editor();
    state.refresh_open_windows();
    state.refresh_seq_preview(false);
    state.update_status_ui(BinderStatus::Stopped);
    state.switch_tab(0);

    let state_ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Cleanup
    let final_state = unsafe { Box::from_raw(state_ptr) };
    final_state.auto_service.stop();
    final_state.hook_service.shutdown_all();
    let _ = final_state.config_service.save(&final_state.config);
    unsafe {
        DeleteObject(final_state.font_title as _);
        DeleteObject(final_state.font_section as _);
        DeleteObject(final_state.font_body as _);
        DeleteObject(final_state.font_bold as _);
        DeleteObject(final_state.font_caption as _);
        DeleteObject(final_state.font_mono as _);
        DeleteObject(final_state.br_bg as _);
        DeleteObject(final_state.br_surface as _);
        DeleteObject(final_state.br_badge_idle as _);
        DeleteObject(final_state.br_badge_active as _);
        DeleteObject(final_state.br_badge_pause as _);
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let st = unsafe { &mut *ptr };

    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            st.handle_command(id, code);
            0
        }
        WM_NOTIFY => {
            st.handle_notify(lparam);
            0
        }
        WM_APP_HOOK_STATUS => {
            let status = match wparam {
                1 => BinderStatus::Active,
                2 => BinderStatus::PausedByMaster,
                3 => BinderStatus::PausedByTyping,
                _ => BinderStatus::Stopped,
            };
            st.update_status_ui(status);
            0
        }
        WM_APP_KEYBIND_TRIGGERED => {
            let text = st.hook_service.take_last_triggered_msg();
            if !text.is_empty() {
                st.set_footer(&text);
            }
            0
        }
        WM_APP_SEQ_PROGRESS => {
            let prog = st.auto_service.latest_progress();
            set_text(st.seq_lbl_status, &prog.status_message);
            let active = matches!(
                prog.state,
                AutoSequenceState::Countdown
                    | AutoSequenceState::Running
                    | AutoSequenceState::Paused
                    | AutoSequenceState::WaitingWindow
            );
            set_enabled(st.seq_btn_start, !active);
            set_enabled(st.seq_btn_pause, active);
            set_enabled(st.seq_btn_stop, active);
            set_text(
                st.seq_btn_pause,
                if prog.state == AutoSequenceState::Paused {
                    "Lanjutkan"
                } else {
                    "Jeda (Pause)"
                },
            );
            0
        }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let ctrl = lparam as HWND;
            unsafe {
                SetBkMode(hdc, TRANSPARENT as i32);
                if ctrl == st.lbl_status_badge {
                    match st.binder_status {
                        BinderStatus::Active => {
                            SetTextColor(hdc, rgb(21, 128, 61));
                            return st.br_badge_active as LRESULT;
                        }
                        BinderStatus::PausedByMaster | BinderStatus::PausedByTyping => {
                            SetTextColor(hdc, rgb(180, 83, 9));
                            return st.br_badge_pause as LRESULT;
                        }
                        BinderStatus::Stopped => {
                            SetTextColor(hdc, rgb(71, 85, 105));
                            return st.br_badge_idle as LRESULT;
                        }
                    }
                }
                SetTextColor(hdc, rgb(15, 23, 42));
                st.br_bg as LRESULT
            }
        }
        WM_CLOSE => {
            st.auto_service.stop();
            st.hook_service.shutdown_all();
            let _ = st.config_service.save(&st.config);
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
