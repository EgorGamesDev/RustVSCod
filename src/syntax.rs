use crate::models::CodeLanguage;
use crate::theme::IdeThemePalette;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};

const RUST_KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "const", "static", "pub", "use", "mod", "struct", "enum", "impl",
    "trait", "where", "for", "in", "while", "loop", "if", "else", "match", "return", "break",
    "continue", "async", "await", "move", "ref", "self", "Self", "super", "crate", "as", "dyn",
    "unsafe", "extern", "type", "true", "false",
];

const RUST_TYPES: &[&str] = &[
    "String", "str", "Vec", "Option", "Some", "None", "Result", "Ok", "Err", "Box", "Rc", "Arc",
    "HashMap", "BTreeMap", "usize", "isize", "u8", "u16", "u32", "u64", "u128", "i8", "i16",
    "i32", "i64", "i128", "f32", "f64", "bool", "char", "Duration",
];

const COMMON_KEYWORDS: &[&str] = &[
    "fun", "val", "var", "class", "object", "interface", "package", "import", "def", "from",
    "elif", "except", "try", "finally", "lambda", "with", "pass", "function", "export", "default",
    "new", "this", "null", "undefined", "void", "int", "long", "float", "double", "boolean",
    "switch", "case", "do", "echo", "if", "else", "for", "while", "return", "true", "false",
];

pub fn highlight_to_layout_job(
    code: &str,
    language: CodeLanguage,
    palette: &IdeThemePalette,
    font_size: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font_id = FontId::monospace(font_size);

    let append_seg = |job: &mut LayoutJob, text: &str, color: Color32, italics: bool| {
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color,
                italics,
                ..Default::default()
            },
        );
    };

    if language == CodeLanguage::Plain || code.is_empty() {
        append_seg(&mut job, code, palette.text_primary, false);
        return job;
    }

    let bytes = code.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let hash_comments = matches!(
        language,
        CodeLanguage::Python | CodeLanguage::Toml | CodeLanguage::Shell | CodeLanguage::Yaml
    );

    let mut normal_start = 0;
    let flush_normal = |job: &mut LayoutJob, start: usize, end: usize| {
        if start < end {
            append_seg(job, &code[start..end], palette.text_primary, false);
        }
    };

    while i < n {
        let b = bytes[i];
        let next = if i + 1 < n { bytes[i + 1] } else { 0 };

        if (!hash_comments && b == b'/' && next == b'/') || (hash_comments && b == b'#') {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            append_seg(&mut job, &code[start..i], palette.syntax_comment, true);
            normal_start = i;
            continue;
        }

        if b == b'/' && next == b'*' {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            append_seg(&mut job, &code[start..i], palette.syntax_comment, true);
            normal_start = i;
            continue;
        }

        if language == CodeLanguage::Rust && b == b'#' && (next == b'[' || next == b'!') {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            while i < n && bytes[i] != b']' && bytes[i] != b'\n' {
                i += 1;
            }
            if i < n && bytes[i] == b']' {
                i += 1;
            }
            append_seg(&mut job, &code[start..i], palette.syntax_attribute, false);
            normal_start = i;
            continue;
        }

        if language == CodeLanguage::Markdown && b == b'#' && (i == 0 || bytes[i - 1] == b'\n') {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            append_seg(&mut job, &code[start..i], palette.syntax_keyword, false);
            normal_start = i;
            continue;
        }

        if language == CodeLanguage::Toml && b == b'[' && (i == 0 || bytes[i - 1] == b'\n') {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            while i < n && bytes[i] != b']' && bytes[i] != b'\n' {
                i += 1;
            }
            if i < n && bytes[i] == b']' {
                i += 1;
            }
            append_seg(&mut job, &code[start..i], palette.syntax_type, false);
            normal_start = i;
            continue;
        }

        if b == b'"' || (b == b'\'' && language != CodeLanguage::Rust) {
            flush_normal(&mut job, normal_start, i);
            let quote = b;
            let start = i;
            i += 1;
            while i < n {
                let sc = bytes[i];
                if sc == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                i += 1;
                if sc == quote {
                    break;
                }
            }
            append_seg(&mut job, &code[start..i], palette.syntax_string, false);
            normal_start = i;
            continue;
        }

        if language == CodeLanguage::Rust && b == b'\'' && next.is_ascii_alphabetic() {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i < n && bytes[i] == b'\'' {
                i += 1;
                append_seg(&mut job, &code[start..i], palette.syntax_string, false);
            } else {
                append_seg(&mut job, &code[start..i], palette.syntax_attribute, false);
            }
            normal_start = i;
            continue;
        }

        if b.is_ascii_digit() && (i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_')) {
            flush_normal(&mut job, normal_start, i);
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_') {
                i += 1;
            }
            append_seg(&mut job, &code[start..i], palette.syntax_number, false);
            normal_start = i;
            continue;
        }

        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &code[start..i];
            let after = if i < n { bytes[i] } else { 0 };
            let mut color_opt = None;
            let mut end = i;

            if language == CodeLanguage::Rust && after == b'!' {
                color_opt = Some(palette.syntax_macro);
                end = i + 1;
                i += 1;
            } else if (language == CodeLanguage::Rust && RUST_KEYWORDS.contains(&word))
                || (language != CodeLanguage::Rust && COMMON_KEYWORDS.contains(&word))
            {
                color_opt = Some(palette.syntax_keyword);
            } else if language == CodeLanguage::Rust && RUST_TYPES.contains(&word) {
                color_opt = Some(palette.syntax_type);
            } else if after == b'(' {
                color_opt = Some(palette.syntax_function);
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && word.len() > 1 {
                color_opt = Some(palette.syntax_type);
            }

            if let Some(c) = color_opt {
                flush_normal(&mut job, normal_start, start);
                append_seg(&mut job, &code[start..end], c, false);
                normal_start = end;
            }
            continue;
        }

        if let Some(ch) = code[i..].chars().next() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    flush_normal(&mut job, normal_start, n);
    job
}