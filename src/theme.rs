use egui::{Color32, CornerRadius, Stroke, Visuals};
use serde_json::Value;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct IdeThemePalette {
    pub id: String,
    pub name: String,
    pub is_dark: bool,
    pub background: Color32,
    pub surface: Color32,
    pub surface_variant: Color32,
    pub surface_high: Color32,
    pub border: Color32,
    pub primary: Color32,
    pub secondary: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub success: Color32,
    pub selection: Color32,
    pub gutter_text: Color32,
    pub status_bar_bg: Color32,
    pub status_bar_fg: Color32,
    pub syntax_keyword: Color32,
    pub syntax_string: Color32,
    pub syntax_comment: Color32,
    pub syntax_number: Color32,
    pub syntax_type: Color32,
    pub syntax_function: Color32,
    pub syntax_macro: Color32,
    pub syntax_attribute: Color32,
}

pub fn rust_obsidian_palette() -> IdeThemePalette {
    IdeThemePalette {
        id: "builtin.rust-obsidian".to_string(),
        name: "Rust Obsidian".to_string(),
        is_dark: true,
        background: Color32::from_rgb(0x0F, 0x11, 0x17),
        surface: Color32::from_rgb(0x16, 0x19, 0x22),
        surface_variant: Color32::from_rgb(0x1D, 0x21, 0x2C),
        surface_high: Color32::from_rgb(0x25, 0x2A, 0x38),
        border: Color32::from_rgb(0x2B, 0x31, 0x42),
        primary: Color32::from_rgb(0xE8, 0x72, 0x3A),
        secondary: Color32::from_rgb(0x3C, 0xC6, 0xB8),
        text_primary: Color32::from_rgb(0xE6, 0xEA, 0xF2),
        text_secondary: Color32::from_rgb(0xAE, 0xB7, 0xCA),
        text_muted: Color32::from_rgb(0x6F, 0x7A, 0x91),
        error: Color32::from_rgb(0xF8, 0x71, 0x71),
        warning: Color32::from_rgb(0xEA, 0xB3, 0x08),
        success: Color32::from_rgb(0x4A, 0xDE, 0x80),
        selection: Color32::from_rgba_unmultiplied(0xE8, 0x72, 0x3A, 0x48),
        gutter_text: Color32::from_rgb(0x56, 0x60, 0x75),
        status_bar_bg: Color32::from_rgb(0x13, 0x16, 0x1E),
        status_bar_fg: Color32::from_rgb(0xAE, 0xB7, 0xCA),
        syntax_keyword: Color32::from_rgb(0xFF, 0x8E, 0x53),
        syntax_string: Color32::from_rgb(0x7F, 0xD9, 0x9E),
        syntax_comment: Color32::from_rgb(0x63, 0x70, 0x89),
        syntax_number: Color32::from_rgb(0xF0, 0xC6, 0x74),
        syntax_type: Color32::from_rgb(0x5D, 0xD8, 0xC9),
        syntax_function: Color32::from_rgb(0x79, 0xB8, 0xFF),
        syntax_macro: Color32::from_rgb(0xD2, 0xA8, 0xFF),
        syntax_attribute: Color32::from_rgb(0xEA, 0xB3, 0x08),
    }
}

pub fn rust_paper_light_palette() -> IdeThemePalette {
    IdeThemePalette {
        id: "builtin.rust-paper".to_string(),
        name: "Rust Paper (Light)".to_string(),
        is_dark: false,
        background: Color32::from_rgb(0xF7, 0xF5, 0xF2),
        surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        surface_variant: Color32::from_rgb(0xED, 0xEA, 0xE4),
        surface_high: Color32::from_rgb(0xE2, 0xDD, 0xD4),
        border: Color32::from_rgb(0xD5, 0xCF, 0xC4),
        primary: Color32::from_rgb(0xC8, 0x52, 0x1E),
        secondary: Color32::from_rgb(0x0F, 0x76, 0x6E),
        text_primary: Color32::from_rgb(0x1C, 0x1F, 0x26),
        text_secondary: Color32::from_rgb(0x4B, 0x55, 0x65),
        text_muted: Color32::from_rgb(0x78, 0x82, 0x96),
        error: Color32::from_rgb(0xDC, 0x26, 0x26),
        warning: Color32::from_rgb(0xB4, 0x53, 0x09),
        success: Color32::from_rgb(0x15, 0x80, 0x3D),
        selection: Color32::from_rgba_unmultiplied(0xC8, 0x52, 0x1E, 0x38),
        gutter_text: Color32::from_rgb(0x8C, 0x94, 0xA4),
        status_bar_bg: Color32::from_rgb(0xE9, 0xE4, 0xDB),
        status_bar_fg: Color32::from_rgb(0x33, 0x39, 0x45),
        syntax_keyword: Color32::from_rgb(0xB9, 0x43, 0x11),
        syntax_string: Color32::from_rgb(0x16, 0x65, 0x34),
        syntax_comment: Color32::from_rgb(0x7C, 0x85, 0x94),
        syntax_number: Color32::from_rgb(0x9A, 0x34, 0x12),
        syntax_type: Color32::from_rgb(0x0F, 0x76, 0x6E),
        syntax_function: Color32::from_rgb(0x1D, 0x4E, 0xD8),
        syntax_macro: Color32::from_rgb(0x7E, 0x22, 0xCE),
        syntax_attribute: Color32::from_rgb(0xA1, 0x62, 0x07),
    }
}

pub fn built_in_palettes() -> Vec<IdeThemePalette> {
    vec![rust_obsidian_palette(), rust_paper_light_palette()]
}

pub fn apply_palette_to_ctx(ctx: &egui::Context, p: &IdeThemePalette) {
    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = p.surface;
    visuals.window_fill = p.surface_variant;
    visuals.extreme_bg_color = p.background;
    visuals.faint_bg_color = p.surface_high;
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0, p.primary);
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_corner_radius = CornerRadius::same(10);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);

    visuals.widgets.inactive.bg_fill = p.surface_variant;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_secondary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = p.surface_high;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.primary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = p.primary;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);
}

pub fn strip_json_comments_and_trailing_commas(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_string = false;

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied().unwrap_or('\0');
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(next);
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            i += 1;
        } else if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
        } else if c == '/' && next == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
        } else {
            out.push(c);
            i += 1;
        }
    }

    let out_chars: Vec<char> = out.chars().collect();
    let mut cleaned = String::with_capacity(out.len());
    let mut j = 0;
    let mut in_str = false;
    while j < out_chars.len() {
        let c = out_chars[j];
        if in_str {
            cleaned.push(c);
            if c == '\\' && j + 1 < out_chars.len() {
                cleaned.push(out_chars[j + 1]);
                j += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            j += 1;
        } else if c == '"' {
            in_str = true;
            cleaned.push(c);
            j += 1;
        } else if c == ',' {
            let mut k = j + 1;
            while k < out_chars.len() && out_chars[k].is_whitespace() {
                k += 1;
            }
            if k < out_chars.len() && (out_chars[k] == '}' || out_chars[k] == ']') {
                j += 1;
            } else {
                cleaned.push(c);
                j += 1;
            }
        } else {
            cleaned.push(c);
            j += 1;
        }
    }
    cleaned
}

pub fn parse_vscode_theme_file(
    theme_id: &str,
    display_name: &str,
    file_path: &Path,
) -> Option<IdeThemePalette> {
    let meta = fs::metadata(file_path).ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let raw = fs::read_to_string(file_path).ok()?;
    let cleaned = strip_json_comments_and_trailing_commas(&raw);
    let json: Value = serde_json::from_str(&cleaned).ok()?;

    let colors = json.get("colors").and_then(|v| v.as_object());
    let get_color = |key: &str| -> Option<Color32> {
        colors
            .and_then(|m| m.get(key))
            .and_then(|v| v.as_str())
            .and_then(parse_hex_color)
    };

    let bg = get_color("editor.background").or_else(|| get_color("sideBar.background"));
    let is_dark = if let Some(c) = bg {
        luminance(c) < 0.45
    } else {
        json.get("type").and_then(|v| v.as_str()).unwrap_or("dark") != "light"
    };
    let base = if is_dark {
        rust_obsidian_palette()
    } else {
        rust_paper_light_palette()
    };

    let background = bg.unwrap_or(base.background);
    let surface = get_color("sideBar.background")
        .or_else(|| get_color("activityBar.background"))
        .unwrap_or_else(|| adjust_brightness(background, if is_dark { 0.04 } else { -0.03 }));
    let surface_variant = get_color("editorGroupHeader.tabsBackground")
        .or_else(|| get_color("tab.inactiveBackground"))
        .unwrap_or_else(|| adjust_brightness(surface, if is_dark { 0.04 } else { -0.03 }));
    let surface_high = get_color("editor.lineHighlightBackground")
        .unwrap_or_else(|| adjust_brightness(surface_variant, if is_dark { 0.05 } else { -0.04 }));
    let border = get_color("editorGroup.border")
        .or_else(|| get_color("panel.border"))
        .unwrap_or(base.border);
    let text_primary = get_color("editor.foreground")
        .or_else(|| get_color("foreground"))
        .unwrap_or(base.text_primary);
    let text_secondary = text_primary.gamma_multiply(0.76);
    let text_muted = text_primary.gamma_multiply(0.5);
    let primary = get_color("activityBarBadge.background")
        .or_else(|| get_color("button.background"))
        .or_else(|| get_color("focusBorder"))
        .unwrap_or(base.primary);
    let secondary = get_color("terminal.ansiCyan")
        .or_else(|| get_color("textLink.foreground"))
        .unwrap_or(base.secondary);

    let mut kw = base.syntax_keyword;
    let mut str_c = base.syntax_string;
    let mut cmt = base.syntax_comment;
    let mut num = base.syntax_number;
    let mut typ = base.syntax_type;
    let mut fun = base.syntax_function;
    let mut mac = base.syntax_macro;

    if let Some(tokens) = json.get("tokenColors").and_then(|v| v.as_array()) {
        for item in tokens {
            let Some(fg) = item
                .get("settings")
                .and_then(|s| s.get("foreground"))
                .and_then(|v| v.as_str())
                .and_then(parse_hex_color)
            else {
                continue;
            };
            let scopes: Vec<String> = match item.get("scope") {
                Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_ascii_lowercase()).collect(),
                Some(Value::Array(arr)) => arr
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(|x| x.trim().to_ascii_lowercase())
                    .collect(),
                _ => Vec::new(),
            };
            for scope in scopes {
                if scope.contains("comment") {
                    cmt = fg;
                } else if scope.contains("string") {
                    str_c = fg;
                } else if scope.contains("keyword") || scope.contains("storage") {
                    kw = fg;
                } else if scope.contains("constant.numeric") {
                    num = fg;
                } else if scope.contains("entity.name.type") || scope.contains("support.type") {
                    typ = fg;
                } else if scope.contains("entity.name.function") || scope.contains("support.function") {
                    fun = fg;
                } else if scope.contains("entity.name.tag") || scope.contains("variable.other.constant") {
                    mac = fg;
                }
            }
        }
    }

    Some(IdeThemePalette {
        id: theme_id.to_string(),
        name: display_name.to_string(),
        is_dark,
        background,
        surface,
        surface_variant,
        surface_high,
        border,
        primary,
        secondary,
        text_primary,
        text_secondary,
        text_muted,
        error: get_color("errorForeground").unwrap_or(base.error),
        warning: get_color("editorWarning.foreground").unwrap_or(base.warning),
        success: get_color("terminal.ansiGreen").unwrap_or(base.success),
        selection: get_color("editor.selectionBackground").unwrap_or_else(|| primary.gamma_multiply(0.3)),
        gutter_text: get_color("editorLineNumber.foreground").unwrap_or(text_muted),
        status_bar_bg: get_color("statusBar.background").unwrap_or(surface),
        status_bar_fg: get_color("statusBar.foreground").unwrap_or(text_secondary),
        syntax_keyword: kw,
        syntax_string: str_c,
        syntax_comment: cmt,
        syntax_number: num,
        syntax_type: typ,
        syntax_function: fun,
        syntax_macro: mac,
        syntax_attribute: num,
    })
}

fn parse_hex_color(raw: &str) -> Option<Color32> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some(Color32::from_rgb(r, g, b))
        }
        _ => None,
    }
}

fn luminance(c: Color32) -> f32 {
    0.2126 * (c.r() as f32 / 255.0)
        + 0.7152 * (c.g() as f32 / 255.0)
        + 0.0722 * (c.b() as f32 / 255.0)
}

fn adjust_brightness(c: Color32, delta: f32) -> Color32 {
    let shift = (delta * 255.0) as i32;
    Color32::from_rgb(
        (c.r() as i32 + shift).clamp(0, 255) as u8,
        (c.g() as i32 + shift).clamp(0, 255) as u8,
        (c.b() as i32 + shift).clamp(0, 255) as u8,
    )
}