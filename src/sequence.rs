use crate::models::{AutoSequenceConfig, SequencePatternMode};

pub const MAX_GENERATED_ITEMS: usize = 5000;

#[derive(Debug, Clone)]
pub struct SequenceGenerationResult {
    pub success: bool,
    pub error_message: String,
    pub items: Vec<String>,
}

impl SequenceGenerationResult {
    fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            error_message: msg.into(),
            items: Vec::new(),
        }
    }

    fn ok(items: Vec<String>) -> Self {
        Self {
            success: true,
            error_message: String::new(),
            items,
        }
    }
}

pub fn generate(config: &AutoSequenceConfig) -> SequenceGenerationResult {
    match config.pattern_mode {
        SequencePatternMode::LetterRange => generate_letters(config),
        SequencePatternMode::NumberRange => generate_numbers(config),
        SequencePatternMode::CustomList => generate_custom_list(config),
    }
}

pub fn format_command(template: &str, item: &str) -> String {
    if template.is_empty() {
        return item.to_string();
    }
    if template.to_lowercase().contains("{item}") {
        replace_ignore_case(template, "{item}", item)
    } else {
        format!("{}{}", template, item)
    }
}

fn generate_letters(config: &AutoSequenceConfig) -> SequenceGenerationResult {
    let start = config.letter_start.trim();
    let end = config.letter_end.trim();

    if start.is_empty() || end.is_empty() {
        return SequenceGenerationResult::err(
            "Huruf Awal dan Huruf Akhir wajib diisi (contoh: a sampai z).",
        );
    }

    if start.len() != end.len() {
        return SequenceGenerationResult::err(
            "Panjang huruf Awal dan Akhir harus sama (misal 'a' ke 'z', atau 'aa' ke 'zz').",
        );
    }

    if start.len() > 3 {
        return SequenceGenerationResult::err(
            "Maksimal 3 huruf kombinasi (contoh: aaa sampai zzz).",
        );
    }

    let use_upper = start.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    let start_lower = start.to_ascii_lowercase();
    let end_lower = end.to_ascii_lowercase();

    if !start_lower.bytes().all(|b| b.is_ascii_lowercase())
        || !end_lower.bytes().all(|b| b.is_ascii_lowercase())
    {
        return SequenceGenerationResult::err("Rentang huruf hanya boleh berisi huruf A-Z.");
    }

    let start_val = base26_to_i64(&start_lower);
    let end_val = base26_to_i64(&end_lower);
    if start_val > end_val {
        return SequenceGenerationResult::err(
            "Huruf Awal tidak boleh lebih besar dari Huruf Akhir.",
        );
    }

    let count = (end_val - start_val + 1) as usize;
    if count > MAX_GENERATED_ITEMS {
        return SequenceGenerationResult::err(format!(
            "Jumlah item ({}) melebihi batas aman {} item.",
            count, MAX_GENERATED_ITEMS
        ));
    }

    let width = start.len();
    let mut items = Vec::with_capacity(count);
    for val in start_val..=end_val {
        let mut letters = i64_to_base26(val, width);
        if use_upper {
            letters = letters.to_ascii_uppercase();
        }
        items.push(format!("{}{}{}", config.prefix_text, letters, config.suffix_text));
    }

    SequenceGenerationResult::ok(items)
}

fn generate_numbers(config: &AutoSequenceConfig) -> SequenceGenerationResult {
    if config.number_start > config.number_end {
        return SequenceGenerationResult::err(
            "Angka Awal tidak boleh lebih besar dari Angka Akhir.",
        );
    }

    let count = (config.number_end as i64 - config.number_start as i64 + 1) as usize;
    if count > MAX_GENERATED_ITEMS {
        return SequenceGenerationResult::err(format!(
            "Jumlah item ({}) melebihi batas aman {} item.",
            count, MAX_GENERATED_ITEMS
        ));
    }

    let pad = config.number_pad_digits.clamp(0, 8) as usize;
    let mut items = Vec::with_capacity(count);
    for n in config.number_start..=config.number_end {
        let num_str = if pad > 0 {
            format!("{:0width$}", n, width = pad)
        } else {
            n.to_string()
        };
        items.push(format!("{}{}{}", config.prefix_text, num_str, config.suffix_text));
    }

    SequenceGenerationResult::ok(items)
}

fn generate_custom_list(config: &AutoSequenceConfig) -> SequenceGenerationResult {
    let mut items = Vec::new();
    for line in config.custom_items_text.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            items.push(trimmed.to_string());
            if items.len() >= MAX_GENERATED_ITEMS {
                break;
            }
        }
    }

    if items.is_empty() {
        return SequenceGenerationResult::err("Daftar manual masih kosong. Isi minimal 1 baris.");
    }

    SequenceGenerationResult::ok(items)
}

fn base26_to_i64(s: &str) -> i64 {
    s.bytes().fold(0i64, |acc, b| acc * 26 + (b - b'a') as i64)
}

fn i64_to_base26(mut value: i64, width: usize) -> String {
    let mut buf = vec![b'a'; width];
    for i in (0..width).rev() {
        buf[i] = b'a' + (value % 26) as u8;
        value /= 26;
    }
    String::from_utf8(buf).unwrap_or_default()
}

fn replace_ignore_case(source: &str, needle: &str, replacement: &str) -> String {
    let lower_src = source.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    while let Some(rel) = lower_src[cursor..].find(&lower_needle) {
        let pos = cursor + rel;
        out.push_str(&source[cursor..pos]);
        out.push_str(replacement);
        cursor = pos + needle.len();
    }
    out.push_str(&source[cursor..]);
    out
}
