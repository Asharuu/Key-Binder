use std::mem::size_of;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MapVirtualKeyW,
    SendInput, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RETURN, VK_RMENU,
    VK_RSHIFT, VK_RWIN, VK_SPACE, VK_TAB,
};

use crate::models::{KeybindActionType, KeybindItem, SuffixAction};

pub struct InputSender {
    send_lock: Mutex<()>,
    last_modifier_release: Mutex<Option<Instant>>,
}

impl InputSender {
    pub fn new() -> Self {
        Self {
            send_lock: Mutex::new(()),
            last_modifier_release: Mutex::new(None),
        }
    }

    pub fn ms_since_last_modifier_release(&self) -> u128 {
        let guard = self.last_modifier_release.lock().unwrap();
        match *guard {
            Some(t) => t.elapsed().as_millis(),
            None => u128::MAX,
        }
    }

    pub fn send_keybind(&self, item: &KeybindItem, typing_delay_ms: i32, prefix_delay_ms: i32) -> u32 {
        let _guard = self.send_lock.lock().unwrap();
        let mut total_sent = 0u32;

        if self.release_held_modifiers() {
            thread::sleep(Duration::from_millis(25));
        }

        if item.action_type == KeybindActionType::HotkeyFunction {
            if item.target_virtual_key > 0 {
                total_sent += self.send_hotkey_combination(
                    item.target_virtual_key,
                    item.target_ctrl,
                    item.target_alt,
                    item.target_shift,
                    item.target_win,
                );
            }
            return total_sent;
        }

        if item.prefix_virtual_key > 0 {
            total_sent += self.send_virtual_key(item.prefix_virtual_key);
            let wait = if prefix_delay_ms > 0 {
                prefix_delay_ms as u64
            } else {
                60
            };
            thread::sleep(Duration::from_millis(wait));
        }

        if !item.text_to_send.is_empty() {
            total_sent += self.send_text(&item.text_to_send, typing_delay_ms);
        }

        let suffix_vk = get_suffix_vk(item.suffix);
        if suffix_vk > 0 {
            thread::sleep(Duration::from_millis(40));
            total_sent += self.send_virtual_key(suffix_vk);
        }

        total_sent
    }

    pub fn send_hotkey_combination(
        &self,
        vk: i32,
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
    ) -> u32 {
        if vk <= 0 {
            return 0;
        }

        let mut pressed: Vec<i32> = Vec::with_capacity(4);
        let mut total = 0u32;

        if ctrl {
            total += dispatch_single(create_shortcut_key_input(VK_LCONTROL as i32, false));
            pressed.push(VK_LCONTROL as i32);
        }
        if alt {
            total += dispatch_single(create_shortcut_key_input(VK_LMENU as i32, false));
            pressed.push(VK_LMENU as i32);
        }
        if shift {
            total += dispatch_single(create_shortcut_key_input(VK_LSHIFT as i32, false));
            pressed.push(VK_LSHIFT as i32);
        }
        if win {
            total += dispatch_single(create_shortcut_key_input(VK_LWIN as i32, false));
            pressed.push(VK_LWIN as i32);
        }

        if !pressed.is_empty() {
            thread::sleep(Duration::from_millis(20));
        }

        total += dispatch_single(create_shortcut_key_input(vk, false));
        thread::sleep(Duration::from_millis(35));
        total += dispatch_single(create_shortcut_key_input(vk, true));

        if !pressed.is_empty() {
            thread::sleep(Duration::from_millis(20));
            for &mod_vk in pressed.iter().rev() {
                total += dispatch_single(create_shortcut_key_input(mod_vk, true));
            }
            let mut ts = self.last_modifier_release.lock().unwrap();
            *ts = Some(Instant::now());
        }

        total
    }

    pub fn send_text(&self, text: &str, typing_delay_ms: i32) -> u32 {
        if text.is_empty() {
            return 0;
        }

        let chars: Vec<char> = text.chars().collect();
        let inter_char_delay = if typing_delay_ms > 0 {
            typing_delay_ms as u64
        } else if chars.len() > 80 {
            1
        } else {
            5
        };

        let mut total = 0u32;
        for (idx, &ch) in chars.iter().enumerate() {
            if ch == '\r' {
                continue;
            }
            if ch == '\n' {
                total += self.send_virtual_key(VK_RETURN as i32);
            } else if ch == '\t' {
                total += self.send_virtual_key(VK_TAB as i32);
            } else {
                total += send_unicode_char(ch);
            }

            if idx + 1 < chars.len() {
                thread::sleep(Duration::from_millis(inter_char_delay));
            }
        }
        total
    }

    pub fn send_virtual_key(&self, vk: i32) -> u32 {
        if vk <= 0 {
            return 0;
        }
        let mut sent = 0u32;
        sent += dispatch_single(create_virtual_key_input(vk, false));
        thread::sleep(Duration::from_millis(35));
        sent += dispatch_single(create_virtual_key_input(vk, true));
        sent
    }

    pub fn release_held_modifiers(&self) -> bool {
        let modifier_vks: [i32; 8] = [
            VK_LCONTROL as i32,
            VK_RCONTROL as i32,
            VK_LSHIFT as i32,
            VK_RSHIFT as i32,
            VK_LMENU as i32,
            VK_RMENU as i32,
            VK_LWIN as i32,
            VK_RWIN as i32,
        ];

        let mut ups = Vec::new();
        for &vk in &modifier_vks {
            // SAFETY: GetAsyncKeyState is safe to call with any virtual key code.
            let down = unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
            if down {
                ups.push(create_virtual_key_input(vk, true));
            }
        }

        if ups.is_empty() {
            return false;
        }

        {
            let mut ts = self.last_modifier_release.lock().unwrap();
            *ts = Some(Instant::now());
        }

        dispatch_inputs(&ups);
        true
    }
}

fn get_suffix_vk(suffix: SuffixAction) -> i32 {
    match suffix {
        SuffixAction::Enter => VK_RETURN as i32,
        SuffixAction::Tab => VK_TAB as i32,
        SuffixAction::Space => VK_SPACE as i32,
        SuffixAction::None => 0,
    }
}

fn send_unicode_char(ch: char) -> u32 {
    let mut buf = [0u16; 2];
    let encoded = ch.encode_utf16(&mut buf);
    let mut sent = 0u32;
    for &unit in encoded.iter() {
        sent += dispatch_single(create_unicode_input(unit, false));
        thread::sleep(Duration::from_millis(5));
        sent += dispatch_single(create_unicode_input(unit, true));
    }
    sent
}

fn create_unicode_input(code_unit: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: code_unit,
                dwFlags: KEYEVENTF_UNICODE | if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn create_shortcut_key_input(vk: i32, key_up: bool) -> INPUT {
    let mut flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
    if is_extended_key(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    // SAFETY: MapVirtualKeyW is safe with any virtual key code.
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 };

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk as u16,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn create_virtual_key_input(vk: i32, key_up: bool) -> INPUT {
    let mut flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
    if is_extended_key(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    // SAFETY: MapVirtualKeyW is safe with any virtual key code.
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 };
    if scan != 0 {
        flags |= KEYEVENTF_SCANCODE;
    }

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: if scan != 0 { 0 } else { vk as u16 },
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn is_extended_key(vk: i32) -> bool {
    matches!(
        vk,
        0xA3 | 0xA5 | 0x5B | 0x5C | 0x21..=0x28 | 0x2D | 0x2E | 0x6F
    )
}

fn dispatch_single(input: INPUT) -> u32 {
    let arr = [input];
    // SAFETY: arr has 1 valid INPUT struct and cbSize matches size_of::<INPUT>().
    unsafe { SendInput(1, arr.as_ptr(), size_of::<INPUT>() as i32) }
}

fn dispatch_inputs(inputs: &[INPUT]) -> u32 {
    if inputs.is_empty() {
        return 0;
    }
    // SAFETY: inputs slice is valid for inputs.len() elements.
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) }
}
