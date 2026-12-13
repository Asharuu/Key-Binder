use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::models::{
    AppConfig, AutoSequenceConfig, KeybindActionType, KeybindItem, SequencePatternMode,
    SuffixAction, TargetScopeMode, generate_id,
};

pub struct ConfigService {
    path: PathBuf,
}

impl ConfigService {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> AppConfig {
        if !self.path.exists() {
            let defaults = AppConfig::create_default();
            let _ = self.save(&defaults);
            return defaults;
        }

        match fs::read_to_string(&self.path) {
            Ok(xml) => parse_app_config(&xml).unwrap_or_else(AppConfig::create_default),
            Err(_) => AppConfig::create_default(),
        }
    }

    pub fn save(&self, cfg: &AppConfig) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent)?;
            }
        }
        let xml = serialize_app_config(cfg);
        let tmp_path = self.path.with_extension("xml.tmp");
        fs::write(&tmp_path, xml.as_bytes())?;
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(ch),
        }
    }
    out
}

fn xml_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel_end) = s[i..].find(';') {
                let entity = &s[i + 1..i + rel_end];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                    }
                    _ if entity.starts_with('#') => entity[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32),
                    _ => None,
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i += rel_end + 1;
                    continue;
                }
            }
        }
        if let Some(ch) = s[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn push_tag(buf: &mut String, indent: &str, name: &str, value: &str) {
    if value.is_empty() {
        buf.push_str(indent);
        buf.push('<');
        buf.push_str(name);
        buf.push_str(" />\r\n");
    } else {
        buf.push_str(indent);
        buf.push('<');
        buf.push_str(name);
        buf.push('>');
        buf.push_str(&xml_escape(value));
        buf.push_str("</");
        buf.push_str(name);
        buf.push_str(">\r\n");
    }
}

fn push_bool(buf: &mut String, indent: &str, name: &str, value: bool) {
    push_tag(buf, indent, name, if value { "true" } else { "false" });
}

fn push_i32(buf: &mut String, indent: &str, name: &str, value: i32) {
    push_tag(buf, indent, name, &value.to_string());
}

pub fn serialize_app_config(cfg: &AppConfig) -> String {
    let mut s = String::with_capacity(4096);
    s.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n");
    s.push_str("<AppConfig>\r\n");
    push_tag(&mut s, "  ", "TargetScope", cfg.target_scope.to_xml());
    push_tag(&mut s, "  ", "WindowFilterKeyword", &cfg.window_filter_keyword);
    push_i32(&mut s, "  ", "MasterToggleVirtualKey", cfg.master_toggle_virtual_key);
    push_bool(&mut s, "  ", "MasterToggleCtrl", cfg.master_toggle_ctrl);
    push_bool(&mut s, "  ", "MasterToggleAlt", cfg.master_toggle_alt);
    push_bool(&mut s, "  ", "MasterToggleShift", cfg.master_toggle_shift);
    push_bool(&mut s, "  ", "TypingPauseEnabled", cfg.typing_pause_enabled);
    push_i32(&mut s, "  ", "TypingPauseVirtualKey", cfg.typing_pause_virtual_key);
    push_i32(&mut s, "  ", "TypingDelayMs", cfg.typing_delay_ms);
    push_i32(&mut s, "  ", "ManualPrefixDelayMs", cfg.manual_prefix_delay_ms);

    s.push_str("  <Keybinds>\r\n");
    for item in &cfg.keybinds {
        s.push_str("    <KeybindItem>\r\n");
        push_tag(&mut s, "      ", "Id", &item.id);
        push_bool(&mut s, "      ", "Enabled", item.enabled);
        push_tag(&mut s, "      ", "Label", &item.label);
        push_i32(&mut s, "      ", "VirtualKey", item.virtual_key);
        push_bool(&mut s, "      ", "RequireCtrl", item.require_ctrl);
        push_bool(&mut s, "      ", "RequireAlt", item.require_alt);
        push_bool(&mut s, "      ", "RequireShift", item.require_shift);
        push_tag(&mut s, "      ", "TextToSend", &item.text_to_send);
        push_i32(&mut s, "      ", "PrefixVirtualKey", item.prefix_virtual_key);
        push_tag(&mut s, "      ", "Suffix", item.suffix.to_xml());
        push_tag(&mut s, "      ", "ActionType", item.action_type.to_xml());
        push_i32(&mut s, "      ", "TargetVirtualKey", item.target_virtual_key);
        push_bool(&mut s, "      ", "TargetCtrl", item.target_ctrl);
        push_bool(&mut s, "      ", "TargetAlt", item.target_alt);
        push_bool(&mut s, "      ", "TargetShift", item.target_shift);
        push_bool(&mut s, "      ", "TargetWin", item.target_win);
        s.push_str("    </KeybindItem>\r\n");
    }
    s.push_str("  </Keybinds>\r\n");

    let seq = &cfg.auto_sequence;
    s.push_str("  <AutoSequence>\r\n");
    push_tag(&mut s, "    ", "PatternMode", seq.pattern_mode.to_xml());
    push_tag(&mut s, "    ", "PrefixText", &seq.prefix_text);
    push_tag(&mut s, "    ", "SuffixText", &seq.suffix_text);
    push_tag(&mut s, "    ", "LetterStart", &seq.letter_start);
    push_tag(&mut s, "    ", "LetterEnd", &seq.letter_end);
    push_i32(&mut s, "    ", "NumberStart", seq.number_start);
    push_i32(&mut s, "    ", "NumberEnd", seq.number_end);
    push_i32(&mut s, "    ", "NumberPadDigits", seq.number_pad_digits);
    push_tag(&mut s, "    ", "CustomItemsText", &seq.custom_items_text);
    push_tag(&mut s, "    ", "CommandTemplate", &seq.command_template);
    push_i32(&mut s, "    ", "PrefixVirtualKey", seq.prefix_virtual_key);
    push_i32(&mut s, "    ", "PrefixDelayMs", seq.prefix_delay_ms);
    push_tag(&mut s, "    ", "Suffix", seq.suffix.to_xml());
    push_i32(&mut s, "    ", "TypingDelayMs", seq.typing_delay_ms);
    push_i32(&mut s, "    ", "IntervalMs", seq.interval_ms);
    push_i32(&mut s, "    ", "CountdownSeconds", seq.countdown_seconds);
    push_bool(&mut s, "    ", "LoopForever", seq.loop_forever);
    push_bool(
        &mut s,
        "    ",
        "RequireTargetWindowFocus",
        seq.require_target_window_focus,
    );
    push_tag(&mut s, "    ", "TargetWindowKeyword", &seq.target_window_keyword);
    push_i32(&mut s, "    ", "PauseResumeVirtualKey", seq.pause_resume_virtual_key);
    push_bool(&mut s, "    ", "PauseResumeCtrl", seq.pause_resume_ctrl);
    push_bool(&mut s, "    ", "PauseResumeAlt", seq.pause_resume_alt);
    push_bool(&mut s, "    ", "PauseResumeShift", seq.pause_resume_shift);
    push_i32(&mut s, "    ", "StopVirtualKey", seq.stop_virtual_key);
    push_bool(&mut s, "    ", "StopCtrl", seq.stop_ctrl);
    push_bool(&mut s, "    ", "StopAlt", seq.stop_alt);
    push_bool(&mut s, "    ", "StopShift", seq.stop_shift);
    s.push_str("  </AutoSequence>\r\n");

    s.push_str("</AppConfig>\r\n");
    s
}

fn extract_tag<'a>(src: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = src.find(&open)? + open.len();
    let end = src[start..].find(&close)? + start;
    Some(&src[start..end])
}

fn extract_all_blocks<'a>(src: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let mut blocks = Vec::new();
    let mut cursor = 0;
    while let Some(rel_start) = src[cursor..].find(&open) {
        let start = cursor + rel_start + open.len();
        if let Some(rel_end) = src[start..].find(&close) {
            let end = start + rel_end;
            blocks.push(&src[start..end]);
            cursor = end + close.len();
        } else {
            break;
        }
    }
    blocks
}

fn parse_str(src: &str, tag: &str) -> Option<String> {
    extract_tag(src, tag).map(xml_unescape)
}

fn parse_bool(src: &str, tag: &str) -> Option<bool> {
    extract_tag(src, tag).map(|v| v.trim().eq_ignore_ascii_case("true"))
}

fn parse_i32(src: &str, tag: &str) -> Option<i32> {
    extract_tag(src, tag).and_then(|v| v.trim().parse::<i32>().ok())
}

pub fn parse_app_config(xml: &str) -> Option<AppConfig> {
    if !xml.contains("<AppConfig") {
        return None;
    }

    // Strip <Keybinds> and <AutoSequence> when reading top-level tags so nested names never collide.
    let keybinds_block = extract_tag(xml, "Keybinds").unwrap_or("");
    let auto_seq_block = extract_tag(xml, "AutoSequence").unwrap_or("");

    let mut top_xml = xml.to_string();
    if let (Some(s), Some(e)) = (top_xml.find("<Keybinds>"), top_xml.find("</Keybinds>")) {
        top_xml.replace_range(s..e + "</Keybinds>".len(), "");
    }
    if let (Some(s), Some(e)) = (
        top_xml.find("<AutoSequence>"),
        top_xml.find("</AutoSequence>"),
    ) {
        top_xml.replace_range(s..e + "</AutoSequence>".len(), "");
    }

    let mut cfg = AppConfig::default();
    if let Some(v) = extract_tag(&top_xml, "TargetScope") {
        cfg.target_scope = TargetScopeMode::from_xml(v);
    }
    if let Some(v) = parse_str(&top_xml, "WindowFilterKeyword") {
        cfg.window_filter_keyword = v;
    }
    if let Some(v) = parse_i32(&top_xml, "MasterToggleVirtualKey") {
        cfg.master_toggle_virtual_key = v;
    }
    if let Some(v) = parse_bool(&top_xml, "MasterToggleCtrl") {
        cfg.master_toggle_ctrl = v;
    }
    if let Some(v) = parse_bool(&top_xml, "MasterToggleAlt") {
        cfg.master_toggle_alt = v;
    }
    if let Some(v) = parse_bool(&top_xml, "MasterToggleShift") {
        cfg.master_toggle_shift = v;
    }
    if let Some(v) = parse_bool(&top_xml, "TypingPauseEnabled") {
        cfg.typing_pause_enabled = v;
    }
    if let Some(v) = parse_i32(&top_xml, "TypingPauseVirtualKey") {
        cfg.typing_pause_virtual_key = v;
    }
    if let Some(v) = parse_i32(&top_xml, "TypingDelayMs") {
        cfg.typing_delay_ms = v;
    }
    if let Some(v) = parse_i32(&top_xml, "ManualPrefixDelayMs") {
        cfg.manual_prefix_delay_ms = if v > 0 { v } else { 80 };
    }

    for block in extract_all_blocks(keybinds_block, "KeybindItem") {
        let mut item = KeybindItem::default();
        item.id = parse_str(block, "Id")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(generate_id);
        if let Some(v) = parse_bool(block, "Enabled") {
            item.enabled = v;
        }
        if let Some(v) = parse_str(block, "Label") {
            item.label = v;
        }
        if let Some(v) = parse_i32(block, "VirtualKey") {
            item.virtual_key = v;
        }
        if let Some(v) = parse_bool(block, "RequireCtrl") {
            item.require_ctrl = v;
        }
        if let Some(v) = parse_bool(block, "RequireAlt") {
            item.require_alt = v;
        }
        if let Some(v) = parse_bool(block, "RequireShift") {
            item.require_shift = v;
        }
        if let Some(v) = parse_str(block, "TextToSend") {
            item.text_to_send = v;
        }
        if let Some(v) = parse_i32(block, "PrefixVirtualKey") {
            item.prefix_virtual_key = v;
        }
        if let Some(v) = extract_tag(block, "Suffix") {
            item.suffix = SuffixAction::from_xml(v);
        }
        if let Some(v) = extract_tag(block, "ActionType") {
            item.action_type = KeybindActionType::from_xml(v);
        }
        if let Some(v) = parse_i32(block, "TargetVirtualKey") {
            item.target_virtual_key = v;
        }
        if let Some(v) = parse_bool(block, "TargetCtrl") {
            item.target_ctrl = v;
        }
        if let Some(v) = parse_bool(block, "TargetAlt") {
            item.target_alt = v;
        }
        if let Some(v) = parse_bool(block, "TargetShift") {
            item.target_shift = v;
        }
        if let Some(v) = parse_bool(block, "TargetWin") {
            item.target_win = v;
        }
        cfg.keybinds.push(item);
    }

    if !auto_seq_block.is_empty() {
        let mut seq = AutoSequenceConfig::default();
        if let Some(v) = extract_tag(auto_seq_block, "PatternMode") {
            seq.pattern_mode = SequencePatternMode::from_xml(v);
        }
        if let Some(v) = parse_str(auto_seq_block, "PrefixText") {
            seq.prefix_text = v;
        }
        if let Some(v) = parse_str(auto_seq_block, "SuffixText") {
            seq.suffix_text = v;
        }
        if let Some(v) = parse_str(auto_seq_block, "LetterStart") {
            seq.letter_start = v;
        }
        if let Some(v) = parse_str(auto_seq_block, "LetterEnd") {
            seq.letter_end = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "NumberStart") {
            seq.number_start = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "NumberEnd") {
            seq.number_end = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "NumberPadDigits") {
            seq.number_pad_digits = v;
        }
        if let Some(v) = parse_str(auto_seq_block, "CustomItemsText") {
            seq.custom_items_text = v;
        }
        if let Some(v) = parse_str(auto_seq_block, "CommandTemplate") {
            seq.command_template = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "PrefixVirtualKey") {
            seq.prefix_virtual_key = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "PrefixDelayMs") {
            seq.prefix_delay_ms = v;
        }
        if let Some(v) = extract_tag(auto_seq_block, "Suffix") {
            seq.suffix = SuffixAction::from_xml(v);
        }
        if let Some(v) = parse_i32(auto_seq_block, "TypingDelayMs") {
            seq.typing_delay_ms = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "IntervalMs") {
            seq.interval_ms = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "CountdownSeconds") {
            seq.countdown_seconds = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "LoopForever") {
            seq.loop_forever = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "RequireTargetWindowFocus") {
            seq.require_target_window_focus = v;
        }
        if let Some(v) = parse_str(auto_seq_block, "TargetWindowKeyword") {
            seq.target_window_keyword = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "PauseResumeVirtualKey") {
            seq.pause_resume_virtual_key = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "PauseResumeCtrl") {
            seq.pause_resume_ctrl = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "PauseResumeAlt") {
            seq.pause_resume_alt = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "PauseResumeShift") {
            seq.pause_resume_shift = v;
        }
        if let Some(v) = parse_i32(auto_seq_block, "StopVirtualKey") {
            seq.stop_virtual_key = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "StopCtrl") {
            seq.stop_ctrl = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "StopAlt") {
            seq.stop_alt = v;
        }
        if let Some(v) = parse_bool(auto_seq_block, "StopShift") {
            seq.stop_shift = v;
        }
        cfg.auto_sequence = seq;
    }

    Some(cfg)
}
