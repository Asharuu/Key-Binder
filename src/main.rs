#![windows_subsystem = "windows"]

mod auto_seq;
mod config;
mod hook;
mod input_sender;
mod matcher;
mod models;
mod sequence;
mod ui;
mod win32;

use std::sync::Arc;

use windows_sys::Win32::UI::WindowsAndMessaging::SetProcessDPIAware;

use crate::auto_seq::AutoSequenceService;
use crate::config::ConfigService;
use crate::hook::KeyboardHookService;
use crate::input_sender::InputSender;
use crate::ui::main_window::run_main_window;
use crate::win32::get_exe_dir;

fn main() {
    // SAFETY: SetProcessDPIAware has no preconditions.
    unsafe {
        SetProcessDPIAware();
    }

    let config_path = get_exe_dir().join("SafeKeyBinder.config.xml");
    let config_service = ConfigService::new(config_path);
    let input_sender = Arc::new(InputSender::new());
    let hook_service = Arc::new(KeyboardHookService::new(Arc::clone(&input_sender)));
    let auto_service = Arc::new(AutoSequenceService::new(
        Arc::clone(&input_sender),
        Arc::clone(&hook_service),
    ));

    run_main_window(config_service, hook_service, auto_service);
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::INPUT;

    use crate::config::{parse_app_config, serialize_app_config};
    use crate::matcher::{HookMatchAction, evaluate_key_down};
    use crate::models::{
        AppConfig, AutoSequenceConfig, BinderStatus, KeybindActionType, KeybindItem,
        SequencePatternMode, SuffixAction, TargetScopeMode, WindowInfo, format_hotkey,
    };
    use crate::sequence::{format_command, generate};

    #[test]
    fn win32_input_struct_size_matches_platform_abi() {
        let expected = if size_of::<usize>() == 8 { 40 } else { 28 };
        assert_eq!(size_of::<INPUT>(), expected);
    }

    #[test]
    fn xml_roundtrip_preserves_unicode_and_hotkey_function() {
        let mut cfg = AppConfig::create_default();
        cfg.target_scope = TargetScopeMode::WindowFilter;
        cfg.window_filter_keyword = "[notepad] Catatan".to_string();
        cfg.typing_pause_enabled = true;
        cfg.typing_delay_ms = 5;

        cfg.keybinds.push(KeybindItem {
            label: "Pindah Tab".to_string(),
            virtual_key: 0xDC, // '\'
            action_type: KeybindActionType::HotkeyFunction,
            target_virtual_key: 0x09, // Tab
            target_alt: true,
            enabled: true,
            ..Default::default()
        });
        cfg.keybinds.push(KeybindItem {
            label: "Unicode & XML".to_string(),
            virtual_key: 0x31,
            require_ctrl: true,
            text_to_send: "Halo <Dunia> & 'Rust' — ✓".to_string(),
            suffix: SuffixAction::Enter,
            ..Default::default()
        });

        let xml = serialize_app_config(&cfg);
        let loaded = parse_app_config(&xml).expect("XML should parse");

        assert_eq!(loaded.target_scope, TargetScopeMode::WindowFilter);
        assert_eq!(loaded.window_filter_keyword, "[notepad] Catatan");
        assert!(loaded.typing_pause_enabled);
        assert_eq!(loaded.typing_delay_ms, 5);
        assert_eq!(loaded.keybinds.len(), 4);

        let hk = &loaded.keybinds[2];
        assert_eq!(hk.action_type, KeybindActionType::HotkeyFunction);
        assert_eq!(hk.hotkey_display(), "\\");
        assert_eq!(hk.target_hotkey_display(), "Alt + Tab");

        let uni = &loaded.keybinds[3];
        assert_eq!(uni.text_to_send, "Halo <Dunia> & 'Rust' — ✓");
        assert_eq!(uni.suffix, SuffixAction::Enter);
    }

    #[test]
    fn matcher_handles_hotkey_function_modifiers_window_filter_and_master_toggle() {
        let mut cfg = AppConfig::default();
        cfg.target_scope = TargetScopeMode::WindowFilter;
        cfg.window_filter_keyword = "[chrome] Google".to_string();
        cfg.keybinds.push(KeybindItem {
            label: "Switch Tab".to_string(),
            virtual_key: 0xDC,
            action_type: KeybindActionType::HotkeyFunction,
            target_virtual_key: 0x09,
            target_alt: true,
            enabled: true,
            ..Default::default()
        });

        let chrome = WindowInfo {
            handle: 1,
            process_name: "chrome".to_string(),
            title: "Google Chrome".to_string(),
        };
        let notepad = WindowInfo {
            handle: 2,
            process_name: "notepad".to_string(),
            title: "Untitled".to_string(),
        };

        let r1 = evaluate_key_down(&cfg, BinderStatus::Active, 0xDC, false, false, false, Some(&chrome));
        assert_eq!(r1.action, HookMatchAction::TriggerKeybind);
        assert!(r1.suppress_keystroke);
        assert_eq!(r1.matched_item.unwrap().target_hotkey_display(), "Alt + Tab");

        let r2 = evaluate_key_down(&cfg, BinderStatus::Active, 0xDC, false, false, false, Some(&notepad));
        assert_eq!(r2.action, HookMatchAction::None);

        let r3 = evaluate_key_down(&cfg, BinderStatus::Active, 0x13, false, false, false, None);
        assert_eq!(r3.action, HookMatchAction::ToggleMaster);
    }

    #[test]
    fn sequence_generator_letters_numbers_and_command_template() {
        let mut cfg = AutoSequenceConfig::default();
        cfg.pattern_mode = SequencePatternMode::LetterRange;
        cfg.prefix_text = "77".to_string();
        cfg.letter_start = "a".to_string();
        cfg.letter_end = "z".to_string();
        let r = generate(&cfg);
        assert!(r.success);
        assert_eq!(r.items.len(), 26);
        assert_eq!(r.items[0], "77a");
        assert_eq!(r.items[25], "77z");

        cfg.pattern_mode = SequencePatternMode::NumberRange;
        cfg.prefix_text = "world".to_string();
        cfg.number_start = 1;
        cfg.number_end = 5;
        cfg.number_pad_digits = 3;
        let rn = generate(&cfg);
        assert!(rn.success);
        assert_eq!(rn.items[0], "world001");
        assert_eq!(rn.items[4], "world005");

        assert_eq!(format_command("/warp {item}", "77a"), "/warp 77a");
        assert_eq!(format_hotkey(0x44, false, false, false, true), "Win + D");
    }
}
