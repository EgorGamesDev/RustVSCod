use crate::models::TerminalStream;
use crate::theme::IdeThemePalette;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

#[derive(Debug)]
pub enum TerminalEvent {
    Line(String, TerminalStream),
    DirChanged(PathBuf),
    Finished(i32),
}

pub fn run_shell_command(
    raw_command: String,
    current_dir: PathBuf,
    base_dir: PathBuf,
    tx: Sender<TerminalEvent>,
    ctx: egui::Context,
) {
    let cmd_trimmed = raw_command.trim().to_string();
    if cmd_trimmed.is_empty() {
        return;
    }

    if cmd_trimmed == "cd" || cmd_trimmed.starts_with("cd ") {
        let arg = cmd_trimmed.trim_start_matches("cd").trim();
        let target = if arg.is_empty() || arg == "~" {
            base_dir
        } else {
            let p = PathBuf::from(arg);
            if p.is_absolute() { p } else { current_dir.join(p) }
        };
        if let Ok(canon) = std::fs::canonicalize(&target) {
            if canon.is_dir() {
                let _ = tx.send(TerminalEvent::Line(
                    format!("pwd -> {}", canon.display()),
                    TerminalStream::System,
                ));
                let _ = tx.send(TerminalEvent::DirChanged(canon));
                let _ = tx.send(TerminalEvent::Finished(0));
                ctx.request_repaint();
                return;
            }
        }
        let _ = tx.send(TerminalEvent::Line(
            format!("cd: каталог не найден: {arg}"),
            TerminalStream::Stderr,
        ));
        let _ = tx.send(TerminalEvent::Finished(1));
        ctx.request_repaint();
        return;
    }

    if cmd_trimmed == "help" {
        let help_text = "\
оступные команды RustCode PC Shell:\n\
  open gemini       - открыть чат Gemini\n\
  open ai studio    - открыть AI Studio\n\
  open antigravity  - открыть агент Antigravity\n\
  cargo check/run   - сборка/запуск Rust-проекта\n\
  rustc --version   - версия компилятора Rust\n\
  dir / ls          - список файлов\n\
  cd <папка>        - перейти в каталог\n\
  clear             - очистить терминал";
        for line in help_text.lines() {
            let _ = tx.send(TerminalEvent::Line(line.to_string(), TerminalStream::System));
        }
        let _ = tx.send(TerminalEvent::Finished(0));
        ctx.request_repaint();
        return;
    }

    thread::spawn(move || {
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            let mut c = Command::new("cmd");
            c.args(["/C", &cmd_trimmed]);
            c.creation_flags(0x0800_0000);
            c
        };

        #[cfg(not(windows))]
        let mut command = {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", &cmd_trimmed]);
            c
        };

        command
            .current_dir(&current_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        match command.spawn() {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let tx_out = tx.clone();
                    let ctx_out = ctx.clone();
                    thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        for line in reader.lines().map_while(Result::ok) {
                            let _ = tx_out.send(TerminalEvent::Line(line, TerminalStream::Stdout));
                            ctx_out.request_repaint();
                        }
                    });
                }
                if let Some(stderr) = child.stderr.take() {
                    let tx_err = tx.clone();
                    let ctx_err = ctx.clone();
                    thread::spawn(move || {
                        let reader = BufReader::new(stderr);
                        for line in reader.lines().map_while(Result::ok) {
                            let _ = tx_err.send(TerminalEvent::Line(line, TerminalStream::Stderr));
                            ctx_err.request_repaint();
                        }
                    });
                }
                let code = child.wait().map(|s| s.code().unwrap_or(0)).unwrap_or(-1);
                let _ = tx.send(TerminalEvent::Finished(code));
                ctx.request_repaint();
            }
            Err(e) => {
                let _ = tx.send(TerminalEvent::Line(
                    format!("шибка запуска команды: {e}"),
                    TerminalStream::Stderr,
                ));
                let _ = tx.send(TerminalEvent::Finished(-1));
                ctx.request_repaint();
            }
        }
    });
}

pub fn ansi_to_layout_job(
    raw: &str,
    default_color: Color32,
    palette: &IdeThemePalette,
    font_size: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font_id = FontId::monospace(font_size);

    if !raw.contains('\u{001B}') {
        job.append(
            raw,
            0.0,
            TextFormat {
                font_id,
                color: default_color,
                ..Default::default()
            },
        );
        return job;
    }

    let mut fg = default_color;
    let mut italics = false;
    let mut rest = raw;

    while let Some(esc_pos) = rest.find('\u{001B}') {
        if esc_pos > 0 {
            job.append(
                &rest[..esc_pos],
                0.0,
                TextFormat {
                    font_id: font_id.clone(),
                    color: fg,
                    italics,
                    ..Default::default()
                },
            );
        }
        let after_esc = &rest[esc_pos + 1..];
        if let Some(csi) = after_esc.strip_prefix('[') {
            if let Some(end_idx) = csi.find(|c: char| c.is_ascii_alphabetic()) {
                let params = &csi[..end_idx];
                let final_char = csi[end_idx..].chars().next().unwrap_or('m');
                if final_char == 'm' {
                    for code_str in params.split(';') {
                        let code = code_str.parse::<u16>().unwrap_or(0);
                        match code {
                            0 => {
                                fg = default_color;
                                italics = false;
                            }
                            3 => italics = true,
                            23 => italics = false,
                            39 => fg = default_color,
                            30..=37 => fg = ansi_color(code - 30, false, palette),
                            90..=97 => fg = ansi_color(code - 90, true, palette),
                            _ => {}
                        }
                    }
                }
                rest = &csi[end_idx + 1..];
                continue;
            }
        }
        rest = after_esc;
    }

    if !rest.is_empty() {
        job.append(
            rest,
            0.0,
            TextFormat {
                font_id,
                color: fg,
                italics,
                ..Default::default()
            },
        );
    }
    job
}

fn ansi_color(idx: u16, bright: bool, palette: &IdeThemePalette) -> Color32 {
    match idx {
        0 => if bright { Color32::from_rgb(0x6B, 0x72, 0x80) } else { Color32::from_rgb(0x1F, 0x29, 0x37) },
        1 => if bright { Color32::from_rgb(0xFC, 0xA5, 0xA5) } else { palette.error },
        2 => if bright { Color32::from_rgb(0x86, 0xEF, 0xAC) } else { palette.success },
        3 => if bright { Color32::from_rgb(0xFD, 0xE0, 0x47) } else { palette.warning },
        4 => Color32::from_rgb(0x60, 0xA5, 0xFA),
        5 => palette.syntax_macro,
        6 => palette.secondary,
        _ => palette.text_primary,
    }
}