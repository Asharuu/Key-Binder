use crate::models::{AppConfig, BinderStatus, KeybindItem, TargetScopeMode, WindowInfo};

const VK_RETURN: i32 = 0x0D;
const VK_ESCAPE: i32 = 0x1B;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookMatchAction {
    None,
    TriggerKeybind,
    ToggleMaster,
    TypingPause,
    TypingResume,
}

#[derive(Debug, Clone)]
pub struct HookMatchResult {
    pub action: HookMatchAction,
    pub matched_item: Option<KeybindItem>,
    pub suppress_keystroke: bool,
}

impl HookMatchResult {
    pub fn no_match() -> Self {
        Self {
            action: HookMatchAction::None,
            matched_item: None,
            suppress_keystroke: false,
        }
    }
}

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

pub fn is_target_window_matched(config: &AppConfig, active_window: Option<&WindowInfo>) -> bool {
    if config.target_scope == TargetScopeMode::Global {
        return true;
    }
    is_window_keyword_matched(&config.window_filter_keyword, active_window)
}

pub fn is_window_keyword_matched(raw_keyword: &str, active_window: Option<&WindowInfo>) -> bool {
    let keyword = raw_keyword.trim();
    if keyword.is_empty() {
        return true;
    }

    let Some(win) = active_window else {
        return false;
    };

    if let Some(rest) = keyword.strip_prefix('[') {
        if let Some(close_idx) = rest.find(']') {
            let proc_part = rest[..close_idx].trim();
            let title_part = rest[close_idx + 1..].trim();
            let proc_matches =
                !proc_part.is_empty() && contains_ignore_case(&win.process_name, proc_part);
            let title_matches =
                !title_part.is_empty() && contains_ignore_case(&win.title, title_part);

            if proc_matches && (title_part.is_empty() || title_matches) {
                return true;
            }
        }
    }

    contains_ignore_case(&win.title, keyword) || contains_ignore_case(&win.process_name, keyword)
}

pub fn evaluate_key_down(
    config: &AppConfig,
    current_status: BinderStatus,
    vk_code: i32,
    ctrl_down: bool,
    alt_down: bool,
    shift_down: bool,
    active_window: Option<&WindowInfo>,
) -> HookMatchResult {
    if current_status == BinderStatus::Stopped {
        return HookMatchResult::no_match();
    }

    // 1. Master Toggle Hotkey always works regardless of pause/window filter
    if config.master_toggle_virtual_key > 0
        && vk_code == config.master_toggle_virtual_key
        && ctrl_down == config.master_toggle_ctrl
        && alt_down == config.master_toggle_alt
        && shift_down == config.master_toggle_shift
    {
        return HookMatchResult {
            action: HookMatchAction::ToggleMaster,
            matched_item: None,
            suppress_keystroke: true,
        };
    }

    if current_status == BinderStatus::PausedByMaster {
        return HookMatchResult::no_match();
    }

    // 2. Optional Typing Pause / Resume
    if config.typing_pause_enabled {
        if current_status == BinderStatus::PausedByTyping {
            if !ctrl_down
                && !alt_down
                && !shift_down
                && (vk_code == VK_RETURN || vk_code == VK_ESCAPE)
            {
                return HookMatchResult {
                    action: HookMatchAction::TypingResume,
                    matched_item: None,
                    suppress_keystroke: false,
                };
            }
            return HookMatchResult::no_match();
        }

        if current_status == BinderStatus::Active
            && config.typing_pause_virtual_key > 0
            && vk_code == config.typing_pause_virtual_key
            && !ctrl_down
            && !alt_down
            && !shift_down
            && is_target_window_matched(config, active_window)
        {
            return HookMatchResult {
                action: HookMatchAction::TypingPause,
                matched_item: None,
                suppress_keystroke: false,
            };
        }
    }

    if current_status != BinderStatus::Active {
        return HookMatchResult::no_match();
    }

    // 3. Window Scope Check
    if !is_target_window_matched(config, active_window) {
        return HookMatchResult::no_match();
    }

    // 4. Keybind Lookup
    for item in &config.keybinds {
        if !item.enabled || item.virtual_key <= 0 {
            continue;
        }
        if item.virtual_key == vk_code
            && item.require_ctrl == ctrl_down
            && item.require_alt == alt_down
            && item.require_shift == shift_down
        {
            return HookMatchResult {
                action: HookMatchAction::TriggerKeybind,
                matched_item: Some(item.clone()),
                suppress_keystroke: true,
            };
        }
    }

    HookMatchResult::no_match()
}
