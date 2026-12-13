use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SuffixAction {
    #[default]
    None = 0,
    Enter = 1,
    Tab = 2,
    Space = 3,
}

impl SuffixAction {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Enter,
            2 => Self::Tab,
            3 => Self::Space,
            _ => Self::None,
        }
    }

    pub fn as_index(self) -> i32 {
        self as i32
    }

    pub fn from_xml(s: &str) -> Self {
        match s.trim() {
            "Enter" | "1" => Self::Enter,
            "Tab" | "2" => Self::Tab,
            "Space" | "3" => Self::Space,
            _ => Self::None,
        }
    }

    pub fn to_xml(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Enter => "Enter",
            Self::Tab => "Tab",
            Self::Space => "Space",
        }
    }

    pub fn display(self) -> &'static str {
        match self {
            Self::None => "Tidak ada",
            Self::Enter => "Enter",
            Self::Tab => "Tab",
            Self::Space => "Space",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeybindActionType {
    #[default]
    TextMacro = 0,
    HotkeyFunction = 1,
}

impl KeybindActionType {
    pub fn from_xml(s: &str) -> Self {
        match s.trim() {
            "HotkeyFunction" | "1" => Self::HotkeyFunction,
            _ => Self::TextMacro,
        }
    }

    pub fn to_xml(self) -> &'static str {
        match self {
            Self::TextMacro => "TextMacro",
            Self::HotkeyFunction => "HotkeyFunction",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TargetScopeMode {
    #[default]
    Global = 0,
    WindowFilter = 1,
}

impl TargetScopeMode {
    pub fn from_xml(s: &str) -> Self {
        match s.trim() {
            "WindowFilter" | "1" => Self::WindowFilter,
            _ => Self::Global,
        }
    }

    pub fn to_xml(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::WindowFilter => "WindowFilter",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BinderStatus {
    #[default]
    Stopped = 0,
    Active = 1,
    PausedByMaster = 2,
    PausedByTyping = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SequencePatternMode {
    #[default]
    LetterRange = 0,
    NumberRange = 1,
    CustomList = 2,
}

impl SequencePatternMode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::NumberRange,
            2 => Self::CustomList,
            _ => Self::LetterRange,
        }
    }

    pub fn as_index(self) -> i32 {
        self as i32
    }

    pub fn from_xml(s: &str) -> Self {
        match s.trim() {
            "NumberRange" | "1" => Self::NumberRange,
            "CustomList" | "2" => Self::CustomList,
            _ => Self::LetterRange,
        }
    }

    pub fn to_xml(self) -> &'static str {
        match self {
            Self::LetterRange => "LetterRange",
            Self::NumberRange => "NumberRange",
            Self::CustomList => "CustomList",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoSequenceState {
    #[default]
    Idle = 0,
    Countdown = 1,
    Running = 2,
    Paused = 3,
    WaitingWindow = 4,
    Completed = 5,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub handle: isize,
    pub process_name: String,
    pub title: String,
}

impl WindowInfo {
    pub fn display_label(&self) -> String {
        if self.process_name.is_empty() {
            self.title.clone()
        } else {
            format!("[{}] {}", self.process_name, self.title)
        }
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn generate_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{:016x}{:016x}", (ts & 0xFFFF_FFFF_FFFF_FFFF) as u64, seq)
}

#[derive(Debug, Clone)]
pub struct KeybindItem {
    pub id: String,
    pub enabled: bool,
    pub label: String,
    pub virtual_key: i32,
    pub require_ctrl: bool,
    pub require_alt: bool,
    pub require_shift: bool,
    pub text_to_send: String,
    pub prefix_virtual_key: i32,
    pub suffix: SuffixAction,
    pub action_type: KeybindActionType,
    pub target_virtual_key: i32,
    pub target_ctrl: bool,
    pub target_alt: bool,
    pub target_shift: bool,
    pub target_win: bool,
}

impl Default for KeybindItem {
    fn default() -> Self {
        Self {
            id: generate_id(),
            enabled: true,
            label: String::new(),
            virtual_key: 0,
            require_ctrl: false,
            require_alt: false,
            require_shift: false,
            text_to_send: String::new(),
            prefix_virtual_key: 0,
            suffix: SuffixAction::None,
            action_type: KeybindActionType::TextMacro,
            target_virtual_key: 0,
            target_ctrl: false,
            target_alt: false,
            target_shift: false,
            target_win: false,
        }
    }
}

impl KeybindItem {
    pub fn hotkey_display(&self) -> String {
        format_hotkey(
            self.virtual_key,
            self.require_ctrl,
            self.require_alt,
            self.require_shift,
            false,
        )
    }

    pub fn target_hotkey_display(&self) -> String {
        format_hotkey(
            self.target_virtual_key,
            self.target_ctrl,
            self.target_alt,
            self.target_shift,
            self.target_win,
        )
    }

    pub fn display_label(&self) -> String {
        if !self.label.is_empty() {
            return self.label.clone();
        }
        if self.action_type == KeybindActionType::HotkeyFunction && self.target_virtual_key > 0 {
            return self.target_hotkey_display();
        }
        self.hotkey_display()
    }
}

#[derive(Debug, Clone)]
pub struct AutoSequenceConfig {
    pub pattern_mode: SequencePatternMode,
    pub prefix_text: String,
    pub suffix_text: String,
    pub letter_start: String,
    pub letter_end: String,
    pub number_start: i32,
    pub number_end: i32,
    pub number_pad_digits: i32,
    pub custom_items_text: String,
    pub command_template: String,
    pub prefix_virtual_key: i32,
    pub prefix_delay_ms: i32,
    pub suffix: SuffixAction,
    pub typing_delay_ms: i32,
    pub interval_ms: i32,
    pub countdown_seconds: i32,
    pub loop_forever: bool,
    pub require_target_window_focus: bool,
    pub target_window_keyword: String,
    pub pause_resume_virtual_key: i32,
    pub pause_resume_ctrl: bool,
    pub pause_resume_alt: bool,
    pub pause_resume_shift: bool,
    pub stop_virtual_key: i32,
    pub stop_ctrl: bool,
    pub stop_alt: bool,
    pub stop_shift: bool,
}

impl Default for AutoSequenceConfig {
    fn default() -> Self {
        Self {
            pattern_mode: SequencePatternMode::LetterRange,
            prefix_text: "77".to_string(),
            suffix_text: String::new(),
            letter_start: "a".to_string(),
            letter_end: "z".to_string(),
            number_start: 1,
            number_end: 50,
            number_pad_digits: 0,
            custom_items_text: "77a\r\n77b\r\n77c".to_string(),
            command_template: "warp {item}".to_string(),
            prefix_virtual_key: 0xBF, // '/'
            prefix_delay_ms: 120,
            suffix: SuffixAction::Enter,
            typing_delay_ms: 10,
            interval_ms: 3500,
            countdown_seconds: 3,
            loop_forever: false,
            require_target_window_focus: false,
            target_window_keyword: String::new(),
            pause_resume_virtual_key: 0x75, // F6
            pause_resume_ctrl: false,
            pause_resume_alt: false,
            pause_resume_shift: false,
            stop_virtual_key: 0x76, // F7
            stop_ctrl: false,
            stop_alt: false,
            stop_shift: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub target_scope: TargetScopeMode,
    pub window_filter_keyword: String,
    pub master_toggle_virtual_key: i32,
    pub master_toggle_ctrl: bool,
    pub master_toggle_alt: bool,
    pub master_toggle_shift: bool,
    pub typing_pause_enabled: bool,
    pub typing_pause_virtual_key: i32,
    pub typing_delay_ms: i32,
    pub manual_prefix_delay_ms: i32,
    pub keybinds: Vec<KeybindItem>,
    pub auto_sequence: AutoSequenceConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            target_scope: TargetScopeMode::Global,
            window_filter_keyword: String::new(),
            master_toggle_virtual_key: 0x13, // VK_PAUSE
            master_toggle_ctrl: false,
            master_toggle_alt: false,
            master_toggle_shift: false,
            typing_pause_enabled: false,
            typing_pause_virtual_key: 0x54, // 'T'
            typing_delay_ms: 10,
            manual_prefix_delay_ms: 80,
            keybinds: Vec::new(),
            auto_sequence: AutoSequenceConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn create_default() -> Self {
        let mut cfg = Self::default();
        cfg.keybinds.push(KeybindItem {
            label: "Contoh Salam Cepat".to_string(),
            virtual_key: 0x77, // F8
            text_to_send: "Halo! Ini contoh teks otomatis dari SafeKeyBinder.".to_string(),
            suffix: SuffixAction::None,
            enabled: true,
            ..Default::default()
        });
        cfg.keybinds.push(KeybindItem {
            label: "Pindah Tab (Alt+Tab)".to_string(),
            virtual_key: 0xDC, // '\'
            action_type: KeybindActionType::HotkeyFunction,
            target_virtual_key: 0x09, // Tab
            target_alt: true,
            enabled: false,
            ..Default::default()
        });
        cfg
    }
}

pub fn format_hotkey(vk: i32, ctrl: bool, alt: bool, shift: bool, win: bool) -> String {
    if vk <= 0 {
        return "(Belum diatur)".to_string();
    }
    let mut parts: Vec<String> = Vec::with_capacity(5);
    if ctrl {
        parts.push("Ctrl".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Shift".to_string());
    }
    if win {
        parts.push("Win".to_string());
    }
    parts.push(format_key_name(vk));
    parts.join(" + ")
}

pub fn format_key_name(vk: i32) -> String {
    if vk <= 0 {
        return "(Kosong)".to_string();
    }
    match vk {
        0x0D => "Enter".to_string(),
        0x1B => "Esc".to_string(),
        0x09 => "Tab".to_string(),
        0x20 => "Space".to_string(),
        0x08 => "Backspace".to_string(),
        0x13 => "Pause".to_string(),
        0x14 => "CapsLock".to_string(),
        0x91 => "ScrollLock".to_string(),
        0x2C => "PrintScreen".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0x26 => "Up".to_string(),
        0x28 => "Down".to_string(),
        0x25 => "Left".to_string(),
        0x27 => "Right".to_string(),
        0xBD => "-".to_string(),
        0xBB => "=".to_string(),
        0xDB => "[".to_string(),
        0xDD => "]".to_string(),
        0xDC => "\\".to_string(),
        0xBA => ";".to_string(),
        0xDE => "'".to_string(),
        0xBC => ",".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xC0 => "`".to_string(),
        0x6A => "Numpad *".to_string(),
        0x6B => "Numpad +".to_string(),
        0x6D => "Numpad -".to_string(),
        0x6E => "Numpad .".to_string(),
        0x6F => "Numpad /".to_string(),
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x60..=0x69 => format!("Numpad {}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => format!("VK_{:02X}", vk),
    }
}

pub fn format_single_line_preview(text: &str) -> String {
    if text.is_empty() {
        return "(Kosong)".to_string();
    }
    let clean = text.replace("\r\n", " ↵ ").replace('\n', " ↵ ");
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() > 48 {
        let truncated: String = chars[..45].iter().collect();
        format!("{}...", truncated)
    } else {
        clean
    }
}
