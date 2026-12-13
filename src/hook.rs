use std::collections::VecDeque;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU,
    VK_RSHIFT, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED, PostMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

use crate::input_sender::InputSender;
use crate::matcher::{HookMatchAction, evaluate_key_down};
use crate::models::{AppConfig, BinderStatus, KeybindItem, TargetScopeMode};
use crate::win32::{WM_APP_HOOK_STATUS, WM_APP_KEYBIND_TRIGGERED, get_foreground_window_info};

struct HookMutableState {
    config: AppConfig,
    status: BinderStatus,
    manual_enabled: bool,
    auto_seq_hook_enabled: bool,
    active_suppressed_vk: i32,
    phys_lctrl: bool,
    phys_rctrl: bool,
    phys_lalt: bool,
    phys_ralt: bool,
    phys_lshift: bool,
    phys_rshift: bool,
    last_triggered_msg: String,
}

impl HookMutableState {
    fn reset_modifiers(&mut self) {
        self.phys_lctrl = false;
        self.phys_rctrl = false;
        self.phys_lalt = false;
        self.phys_ralt = false;
        self.phys_lshift = false;
        self.phys_rshift = false;
        self.active_suppressed_vk = 0;
    }
}

pub struct HookShared {
    sender: Arc<InputSender>,
    state: Mutex<HookMutableState>,
    queue: Mutex<VecDeque<KeybindItem>>,
    signal: Condvar,
    worker_running: AtomicBool,
    capture_suspend: AtomicBool,
    hook_handle: AtomicIsize,
    notify_hwnd: AtomicIsize,
    auto_seq_pause_cb: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    auto_seq_stop_cb: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

static GLOBAL_HOOK: OnceLock<Arc<HookShared>> = OnceLock::new();

pub struct KeyboardHookService {
    shared: Arc<HookShared>,
}

impl KeyboardHookService {
    pub fn new(sender: Arc<InputSender>) -> Self {
        let shared = Arc::new(HookShared {
            sender,
            state: Mutex::new(HookMutableState {
                config: AppConfig::default(),
                status: BinderStatus::Stopped,
                manual_enabled: false,
                auto_seq_hook_enabled: false,
                active_suppressed_vk: 0,
                phys_lctrl: false,
                phys_rctrl: false,
                phys_lalt: false,
                phys_ralt: false,
                phys_lshift: false,
                phys_rshift: false,
                last_triggered_msg: String::new(),
            }),
            queue: Mutex::new(VecDeque::new()),
            signal: Condvar::new(),
            worker_running: AtomicBool::new(false),
            capture_suspend: AtomicBool::new(false),
            hook_handle: AtomicIsize::new(0),
            notify_hwnd: AtomicIsize::new(0),
            auto_seq_pause_cb: Mutex::new(None),
            auto_seq_stop_cb: Mutex::new(None),
        });
        let _ = GLOBAL_HOOK.set(Arc::clone(&shared));
        Self { shared }
    }

    pub fn set_notify_hwnd(&self, hwnd: HWND) {
        self.shared
            .notify_hwnd
            .store(hwnd as isize, Ordering::SeqCst);
    }

    pub fn set_auto_seq_callbacks(
        &self,
        on_pause_toggle: impl Fn() + Send + Sync + 'static,
        on_stop: impl Fn() + Send + Sync + 'static,
    ) {
        *self.shared.auto_seq_pause_cb.lock().unwrap() = Some(Box::new(on_pause_toggle));
        *self.shared.auto_seq_stop_cb.lock().unwrap() = Some(Box::new(on_stop));
    }

    pub fn status(&self) -> BinderStatus {
        self.shared.state.lock().unwrap().status
    }

    pub fn is_manual_active(&self) -> bool {
        self.shared.state.lock().unwrap().manual_enabled
    }

    pub fn is_hook_installed(&self) -> bool {
        self.shared.hook_handle.load(Ordering::SeqCst) != 0
    }

    pub fn take_last_triggered_msg(&self) -> String {
        self.shared.state.lock().unwrap().last_triggered_msg.clone()
    }

    pub fn set_config(&self, cfg: AppConfig) {
        self.shared.state.lock().unwrap().config = cfg;
    }

    pub fn set_capture_suspend(&self, suspend: bool) {
        self.shared.capture_suspend.store(suspend, Ordering::SeqCst);
        if suspend {
            self.shared.state.lock().unwrap().reset_modifiers();
        }
    }

    pub fn start(&self, cfg: AppConfig) -> Result<(), String> {
        {
            let mut st = self.shared.state.lock().unwrap();
            st.config = cfg;
            st.manual_enabled = true;
            st.reset_modifiers();
        }
        self.ensure_hook_installed()?;
        self.update_status(BinderStatus::Active);
        Ok(())
    }

    pub fn stop(&self) {
        {
            let mut st = self.shared.state.lock().unwrap();
            st.manual_enabled = false;
        }
        self.update_status(BinderStatus::Stopped);
        self.uninstall_hook_if_unused();
    }

    pub fn enable_auto_seq_hook(&self, cfg: Option<AppConfig>) -> Result<(), String> {
        {
            let mut st = self.shared.state.lock().unwrap();
            if let Some(c) = cfg {
                st.config = c;
            }
            st.auto_seq_hook_enabled = true;
        }
        self.ensure_hook_installed()
    }

    pub fn disable_auto_seq_hook(&self) {
        {
            let mut st = self.shared.state.lock().unwrap();
            st.auto_seq_hook_enabled = false;
        }
        self.uninstall_hook_if_unused();
    }

    pub fn shutdown_all(&self) {
        {
            let mut st = self.shared.state.lock().unwrap();
            st.manual_enabled = false;
            st.auto_seq_hook_enabled = false;
        }
        self.uninstall_hook_forced();
        self.update_status(BinderStatus::Stopped);
    }

    fn ensure_hook_installed(&self) -> Result<(), String> {
        if self.shared.hook_handle.load(Ordering::SeqCst) != 0 {
            return Ok(());
        }

        self.start_worker_thread();

        // SAFETY: SetWindowsHookExW with WH_KEYBOARD_LL and valid module handle + callback.
        let hook = unsafe {
            let hmod = GetModuleHandleW(ptr::null());
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), hmod, 0)
        };

        if hook.is_null() {
            self.stop_worker_thread();
            return Err("Gagal memasang global keyboard hook Windows.".to_string());
        }

        self.shared
            .hook_handle
            .store(hook as isize, Ordering::SeqCst);
        Ok(())
    }

    fn uninstall_hook_if_unused(&self) {
        let keep = {
            let st = self.shared.state.lock().unwrap();
            st.manual_enabled || st.auto_seq_hook_enabled
        };
        if !keep {
            self.uninstall_hook_forced();
        }
    }

    fn uninstall_hook_forced(&self) {
        let raw = self.shared.hook_handle.swap(0, Ordering::SeqCst);
        if raw != 0 {
            // SAFETY: raw is a valid HHOOK returned by SetWindowsHookExW.
            unsafe {
                UnhookWindowsHookEx(raw as HHOOK);
            }
        }
        self.stop_worker_thread();
        self.shared.state.lock().unwrap().reset_modifiers();
    }

    fn start_worker_thread(&self) {
        if self
            .shared
            .worker_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let shared = Arc::clone(&self.shared);
        let _ = thread::Builder::new()
            .name("SafeKeyBinder_InputWorker".to_string())
            .spawn(move || worker_loop(shared));
    }

    fn stop_worker_thread(&self) {
        self.shared.worker_running.store(false, Ordering::SeqCst);
        {
            let mut q = self.shared.queue.lock().unwrap();
            q.clear();
        }
        self.shared.signal.notify_all();
    }

    fn update_status(&self, new_status: BinderStatus) {
        update_status_shared(&self.shared, new_status);
    }
}

impl Drop for KeyboardHookService {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

fn update_status_shared(shared: &HookShared, new_status: BinderStatus) {
    let changed = {
        let mut st = shared.state.lock().unwrap();
        if st.status != new_status {
            st.status = new_status;
            true
        } else {
            false
        }
    };
    if changed {
        let hwnd = shared.notify_hwnd.load(Ordering::SeqCst) as HWND;
        if !hwnd.is_null() {
            // SAFETY: PostMessageW is thread-safe for posting WM_APP messages to a valid HWND.
            unsafe {
                PostMessageW(hwnd, WM_APP_HOOK_STATUS, new_status as WPARAM, 0);
            }
        }
    }
}

fn worker_loop(shared: Arc<HookShared>) {
    while shared.worker_running.load(Ordering::SeqCst) {
        let next_item = {
            let mut q = shared.queue.lock().unwrap();
            while q.is_empty() && shared.worker_running.load(Ordering::SeqCst) {
                q = shared.signal.wait(q).unwrap();
            }
            if !shared.worker_running.load(Ordering::SeqCst) {
                break;
            }
            q.pop_front()
        };

        let Some(item) = next_item else {
            continue;
        };

        let (delay_ms, prefix_delay_ms) = {
            let st = shared.state.lock().unwrap();
            (st.config.typing_delay_ms, st.config.manual_prefix_delay_ms)
        };

        shared.sender.send_keybind(&item, delay_ms, prefix_delay_ms);

        let msg = format!(
            "Terkirim [{}] — {}",
            item.hotkey_display(),
            item.display_label()
        );
        {
            let mut st = shared.state.lock().unwrap();
            st.last_triggered_msg = msg;
        }
        let hwnd = shared.notify_hwnd.load(Ordering::SeqCst) as HWND;
        if !hwnd.is_null() {
            // SAFETY: PostMessageW is thread-safe.
            unsafe {
                PostMessageW(hwnd, WM_APP_KEYBIND_TRIGGERED, 0, 0);
            }
        }
    }
}

fn is_async_down(vk: i32) -> bool {
    // SAFETY: GetAsyncKeyState is safe for any virtual key code.
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

unsafe extern "system" fn hook_proc(n_code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let Some(shared) = GLOBAL_HOOK.get() else {
        // SAFETY: Forwarding to next hook.
        return unsafe { CallNextHookEx(ptr::null_mut(), n_code, w_param, l_param) };
    };

    if n_code >= 0 && !shared.capture_suspend.load(Ordering::SeqCst) {
        // SAFETY: l_param points to a valid KBDLLHOOKSTRUCT when n_code >= 0.
        let kbd = unsafe { &*(l_param as *const KBDLLHOOKSTRUCT) };
        let is_injected =
            (kbd.flags & LLKHF_INJECTED) != 0 || (kbd.flags & LLKHF_LOWER_IL_INJECTED) != 0;

        if !is_injected {
            let msg = w_param as u32;
            let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            let vk = kbd.vkCode as i32;

            let mut st = shared.state.lock().unwrap();

            // Update physical modifier tracking
            if is_key_down || is_key_up {
                let is_mod = match vk as u16 {
                    VK_LCONTROL => {
                        st.phys_lctrl = is_key_down;
                        true
                    }
                    VK_RCONTROL => {
                        st.phys_rctrl = is_key_down;
                        true
                    }
                    VK_CONTROL => {
                        st.phys_lctrl = is_key_down;
                        true
                    }
                    VK_LMENU => {
                        st.phys_lalt = is_key_down;
                        true
                    }
                    VK_RMENU => {
                        st.phys_ralt = is_key_down;
                        true
                    }
                    VK_MENU => {
                        st.phys_lalt = is_key_down;
                        true
                    }
                    VK_LSHIFT => {
                        st.phys_lshift = is_key_down;
                        true
                    }
                    VK_RSHIFT => {
                        st.phys_rshift = is_key_down;
                        true
                    }
                    VK_SHIFT => {
                        st.phys_lshift = is_key_down;
                        true
                    }
                    _ => false,
                };
                if is_mod {
                    drop(st);
                    return unsafe { CallNextHookEx(ptr::null_mut(), n_code, w_param, l_param) };
                }
            }

            if is_key_up {
                if vk == st.active_suppressed_vk {
                    st.active_suppressed_vk = 0;
                    return 1;
                }
            } else if is_key_down {
                if vk == st.active_suppressed_vk {
                    return 1;
                }

                // Sync stuck modifiers if safe
                if shared.sender.ms_since_last_modifier_release() > 700 {
                    if !is_async_down(VK_LCONTROL as i32) {
                        st.phys_lctrl = false;
                    }
                    if !is_async_down(VK_RCONTROL as i32) {
                        st.phys_rctrl = false;
                    }
                    if !is_async_down(VK_LMENU as i32) {
                        st.phys_lalt = false;
                    }
                    if !is_async_down(VK_RMENU as i32) {
                        st.phys_ralt = false;
                    }
                    if !is_async_down(VK_LSHIFT as i32) {
                        st.phys_lshift = false;
                    }
                    if !is_async_down(VK_RSHIFT as i32) {
                        st.phys_rshift = false;
                    }
                }

                let ctrl_down = st.phys_lctrl || st.phys_rctrl || is_async_down(VK_CONTROL as i32);
                let alt_down = st.phys_lalt || st.phys_ralt || is_async_down(VK_MENU as i32);
                let shift_down = st.phys_lshift || st.phys_rshift || is_async_down(VK_SHIFT as i32);

                // 1. Auto-Sequence Stop & Pause/Resume Hotkeys take priority while running
                if st.auto_seq_hook_enabled {
                    let seq = &st.config.auto_sequence;
                    if seq.stop_virtual_key > 0
                        && vk == seq.stop_virtual_key
                        && ctrl_down == seq.stop_ctrl
                        && alt_down == seq.stop_alt
                        && shift_down == seq.stop_shift
                    {
                        st.active_suppressed_vk = vk;
                        drop(st);
                        if let Some(cb) = shared.auto_seq_stop_cb.lock().unwrap().as_ref() {
                            cb();
                        }
                        return 1;
                    }

                    if seq.pause_resume_virtual_key > 0
                        && vk == seq.pause_resume_virtual_key
                        && ctrl_down == seq.pause_resume_ctrl
                        && alt_down == seq.pause_resume_alt
                        && shift_down == seq.pause_resume_shift
                    {
                        st.active_suppressed_vk = vk;
                        drop(st);
                        if let Some(cb) = shared.auto_seq_pause_cb.lock().unwrap().as_ref() {
                            cb();
                        }
                        return 1;
                    }
                }

                if !st.manual_enabled || st.status == BinderStatus::Stopped {
                    drop(st);
                    return unsafe { CallNextHookEx(ptr::null_mut(), n_code, w_param, l_param) };
                }

                // 2. Manual Keybinds
                let snapshot_cfg = st.config.clone();
                let snapshot_status = st.status;
                drop(st);

                let active_window = if snapshot_cfg.target_scope == TargetScopeMode::WindowFilter {
                    Some(get_foreground_window_info())
                } else {
                    None
                };

                let result = evaluate_key_down(
                    &snapshot_cfg,
                    snapshot_status,
                    vk,
                    ctrl_down,
                    alt_down,
                    shift_down,
                    active_window.as_ref(),
                );

                match result.action {
                    HookMatchAction::ToggleMaster => {
                        shared.state.lock().unwrap().active_suppressed_vk = vk;
                        let next_status = if snapshot_status == BinderStatus::Active {
                            BinderStatus::PausedByMaster
                        } else {
                            BinderStatus::Active
                        };
                        update_status_shared(shared, next_status);
                        return 1;
                    }
                    HookMatchAction::TypingPause => {
                        update_status_shared(shared, BinderStatus::PausedByTyping);
                    }
                    HookMatchAction::TypingResume => {
                        update_status_shared(shared, BinderStatus::Active);
                    }
                    HookMatchAction::TriggerKeybind => {
                        if let Some(item) = result.matched_item {
                            shared.state.lock().unwrap().active_suppressed_vk = vk;
                            {
                                let mut q = shared.queue.lock().unwrap();
                                q.push_back(item);
                            }
                            shared.signal.notify_one();
                            return 1;
                        }
                    }
                    HookMatchAction::None => {}
                }
            }
        }
    }

    // SAFETY: Standard Win32 hook chain continuation.
    unsafe { CallNextHookEx(ptr::null_mut(), n_code, w_param, l_param) }
}
