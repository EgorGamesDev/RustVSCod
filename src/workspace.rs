use crate::models::WorkspaceFileNode;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

pub fn app_data_root() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let dir = base.join("RustCode");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn sanitize_id(raw: &str) -> String {
    let s: String = raw
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches(|c| c == '_' || c == '.' || c == '-');
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed.chars().take(96).collect()
    }
}

pub fn is_valid_relative_path(raw: &str) -> bool {
    let cleaned = raw.trim().replace('\\', "/");
    if cleaned.is_empty() || cleaned.starts_with('/') || cleaned.contains('\0') {
        return false;
    }
    cleaned
        .split('/')
        .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

pub fn resolve_inside(base_dir: &Path, relative_path: &str) -> Result<PathBuf, String> {
    let cleaned = relative_path.replace('\\', "/");
    let cleaned = cleaned.trim_start_matches('/');
    if cleaned.contains('\0') {
        return Err("едопустимый нулевой байт в пути".to_string());
    }
    let rel = Path::new(cleaned);
    for comp in rel.components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("аблокирован выход за пределы папки: {relative_path}"));
            }
            _ => {}
        }
    }
    let base_canon = fs::canonicalize(base_dir).unwrap_or_else(|_| base_dir.to_path_buf());
    let candidate = base_canon.join(rel);
    if candidate.exists() {
        let target_canon = fs::canonicalize(&candidate).map_err(|e| e.to_string())?;
        if !target_canon.starts_with(&base_canon) {
            return Err(format!("бнаружен выход за пределы каталога: {relative_path}"));
        }
        return Ok(target_canon);
    }
    Ok(candidate)
}

pub struct WorkspaceManager {
    pub workspaces_root: PathBuf,
}

impl WorkspaceManager {
    pub const DEFAULT_WORKSPACE: &'static str = "rust-starter";
    const MAX_EDITABLE_BYTES: u64 = 2 * 1024 * 1024;

    pub fn new() -> Self {
        let root = app_data_root().join("workspaces");
        let _ = fs::create_dir_all(&root);
        Self { workspaces_root: root }
    }

    pub fn ensure_default_workspace(&self) {
        let dir = self.workspaces_root.join(Self::DEFAULT_WORKSPACE);
        let is_empty = fs::read_dir(&dir)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true);
        if !is_empty {
            return;
        }
        let _ = fs::create_dir_all(&dir);
        let seeds = [
            ("Cargo.toml", SEED_CARGO_TOML),
            ("src/main.rs", SEED_MAIN_RS),
            ("src/lib.rs", SEED_LIB_RS),
            ("docs/plugin_sdk.rs", SEED_PLUGIN_SDK_RS),
            ("docs/rust_terminal_emulator.rs", SEED_RUST_TERMINAL_RS),
            ("README.md", SEED_README_MD),
        ];
        for (rel, content) in seeds {
            if let Ok(path) = resolve_inside(&dir, rel) {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if !path.exists() {
                    let _ = fs::write(path, content);
                }
            }
        }
    }

    pub fn workspace_dir(&self, name: &str, external: &HashMap<String, String>) -> PathBuf {
        if let Some(custom_path) = external.get(name) {
            let p = PathBuf::from(custom_path);
            if p.exists() && p.is_dir() {
                return p;
            }
        }
        self.workspaces_root.join(sanitize_id(name))
    }

    pub fn list_workspaces(&self, external: &HashMap<String, String>) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.workspaces_root) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    names.push(entry.file_name().to_string_lossy().to_string());
                }
            }
        }
        for k in external.keys() {
            if !names.contains(k) {
                names.push(k.clone());
            }
        }
        names.sort();
        if names.is_empty() {
            names.push(Self::DEFAULT_WORKSPACE.to_string());
        }
        names
    }

    pub fn create_workspace(&self, name: &str) -> Result<String, String> {
        let safe = sanitize_id(name);
        let dir = self.workspaces_root.join(&safe);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(safe)
    }

    pub fn list_file_tree(&self, root: &Path) -> Vec<WorkspaceFileNode> {
        let mut result = Vec::new();
        if !root.exists() {
            let _ = fs::create_dir_all(root);
        }
        walk_dir(root, root, 0, &mut result);
        result
    }

    pub fn read_file(&self, root: &Path, relative_path: &str) -> Result<String, String> {
        let file = resolve_inside(root, relative_path)?;
        let meta = fs::metadata(&file).map_err(|_| format!("айл не найден: {relative_path}"))?;
        if !meta.is_file() {
            return Err(format!("то каталог, а не файл: {relative_path}"));
        }
        if meta.len() > Self::MAX_EDITABLE_BYTES {
            return Err("айл превышает лимит 2  для редактора".to_string());
        }
        fs::read_to_string(&file).map_err(|e| format!("шибка чтения UTF-8: {e}"))
    }

    pub fn write_file(&self, root: &Path, relative_path: &str, content: &str) -> Result<(), String> {
        let file = resolve_inside(root, relative_path)?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&file, content).map_err(|e| e.to_string())
    }

    pub fn create_entry(&self, root: &Path, relative_path: &str, is_dir: bool) -> Result<(), String> {
        if !is_valid_relative_path(relative_path) {
            return Err(format!("едопустимый путь: {relative_path}"));
        }
        let target = resolve_inside(root, relative_path)?;
        if is_dir {
            fs::create_dir_all(&target).map_err(|e| e.to_string())
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if !target.exists() {
                fs::write(&target, default_template_for(relative_path)).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }

    pub fn delete_entry(&self, root: &Path, relative_path: &str) -> Result<(), String> {
        let target = resolve_inside(root, relative_path)?;
        let root_canon = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        if target == root_canon {
            return Err("ельзя удалить корень рабочей области".to_string());
        }
        if target.is_dir() {
            fs::remove_dir_all(&target).map_err(|e| e.to_string())
        } else {
            fs::remove_file(&target).map_err(|e| e.to_string())
        }
    }

    pub fn rename_entry(&self, root: &Path, old_rel: &str, new_name: &str) -> Result<String, String> {
        let clean = new_name.trim().replace('\\', "/");
        if clean.is_empty() || clean.contains('/') || clean == "." || clean == ".." {
            return Err(format!("едопустимое имя: {new_name}"));
        }
        let src = resolve_inside(root, old_rel)?;
        let parent = src.parent().unwrap_or(root);
        let dst = parent.join(&clean);
        fs::rename(&src, &dst).map_err(|e| e.to_string())?;
        let root_canon = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let rel = dst
            .strip_prefix(&root_canon)
            .unwrap_or(&dst)
            .to_string_lossy()
            .replace('\\', "/");
        Ok(rel)
    }

    pub fn export_zip(&self, root: &Path, dest_zip: &Path) -> Result<usize, String> {
        let file = fs::File::create(dest_zip).map_err(|e| e.to_string())?;
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut count = 0usize;
        zip_walk(root, root, &mut zip, options, &mut count)?;
        zip.finish().map_err(|e| e.to_string())?;
        Ok(count)
    }
}

fn zip_walk(
    root: &Path,
    dir: &Path,
    zip: &mut ZipWriter<fs::File>,
    options: SimpleFileOptions,
    count: &mut usize,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".git" || name == "target" {
            continue;
        }
        if path.is_dir() {
            zip_walk(root, &path, zip, options, count)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let mut f = fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            zip.start_file(rel, options).map_err(|e| e.to_string())?;
            zip.write_all(&buf).map_err(|e| e.to_string())?;
            *count += 1;
        }
    }
    Ok(())
}

fn walk_dir(root: &Path, dir: &Path, depth: usize, out: &mut Vec<WorkspaceFileNode>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    children.sort_by(|a, b| {
        let a_dir = a.is_dir();
        let b_dir = b.is_dir();
        b_dir.cmp(&a_dir).then_with(|| {
            a.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
                .cmp(&b.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase())
        })
    });

    for child in children {
        let name = child
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if name == ".git" || name == "target" {
            continue;
        }
        let rel = child
            .strip_prefix(root)
            .unwrap_or(&child)
            .to_string_lossy()
            .replace('\\', "/");
        let is_dir = child.is_dir();
        let size_bytes = if is_dir {
            0
        } else {
            fs::metadata(&child).map(|m| m.len()).unwrap_or(0)
        };
        out.push(WorkspaceFileNode {
            relative_path: rel,
            name,
            is_directory: is_dir,
            size_bytes,
            depth,
        });
        if is_dir && depth < 8 {
            walk_dir(root, &child, depth + 1, out);
        }
    }
}

fn default_template_for(path: &str) -> &'static str {
    if path.ends_with(".rs") {
        "// овый модуль Rust\npub fn hello() -> &'static str {\n    \"ривет из RustCode!\"\n}\n"
    } else if path.ends_with(".toml") {
        "[package]\nname = \"module\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"
    } else if path.ends_with(".json") {
        "{\n  \"name\": \"config\"\n}\n"
    } else if path.ends_with(".md") {
        "# аголовок\n\nписание модуля.\n"
    } else {
        ""
    }
}

const SEED_CARGO_TOML: &str = r###"[package]
name = "rustcode-demo"
version = "0.1.0"
edition = "2021"
description = "емо-проект Rust для десктопной IDE RustCode"
"###;

const SEED_MAIN_RS: &str = r###"//! лавная точка входа проекта RustCode Demo.
use rustcode_demo::{PluginManifest, SandboxPolicy, verify_sha256_prefix};

fn main() {
    let manifest = PluginManifest {
        id: "dracula-theme.theme-dracula".into(),
        version: "2.25.1".into(),
        capabilities: vec!["theme.apply".into(), "status.bar".into()],
    };

    let policy = SandboxPolicy::strict();
    let allowed = policy.check_capabilities(&manifest.capabilities);

    println!("==> RustCode Desktop IDE Engine");
    let digest = "e3b0c44298fc1c149afbf4c8996fb924";
    assert!(verify_sha256_prefix(digest));
    println!("Manifest '{}' verified: {}", manifest.id, allowed);
}
"###;

const SEED_LIB_RS: &str = r###"//! иблиотека валидации манифестов и политик песочницы плагинов.

#[derive(Debug, Clone)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SandboxPolicy {
    pub allow_network: bool,
    pub allow_shell: bool,
    pub allow_native_code: bool,
    pub allowed_capabilities: Vec<&'static str>,
}

impl SandboxPolicy {
    pub fn strict() -> Self {
        Self {
            allow_network: false,
            allow_shell: false,
            allow_native_code: false,
            allowed_capabilities: vec![
                "theme.apply",
                "syntax.grammar",
                "snippets.contribute",
                "editor.read",
                "editor.edit",
                "status.bar",
                "command.register",
                "output.channel",
            ],
        }
    }

    pub fn check_capabilities(&self, requested: &[String]) -> bool {
        requested
            .iter()
            .all(|cap| self.allowed_capabilities.contains(&cap.as_str()))
    }
}

pub fn verify_sha256_prefix(hex: &str) -> bool {
    hex.len() >= 16 && hex.chars().all(|c| c.is_ascii_hexdigit())
}
"###;

const SEED_PLUGIN_SDK_RS: &str = r###"//! Спецификация контракта Rust Plugin SDK (EditorApi + CapabilitySandbox).
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    ThemeApply,
    SyntaxGrammar,
    SnippetsContribute,
    EditorRead,
    EditorEdit,
    StatusBarItem,
    CommandRegister,
    OutputChannel,
}

#[derive(Debug, Clone)]
pub struct SandboxQuota {
    pub max_execution_time: Duration,
    pub max_archive_bytes: u64,
    pub max_extracted_bytes: u64,
    pub max_zip_entries: usize,
}
"###;

const SEED_RUST_TERMINAL_RS: &str = r###"//! рхитектура эмулятора терминала с поддержкой ANSI CSI/SGR-последовательностей.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnsiColor {
    Default,
    Indexed(u8),
}
"###;

const SEED_README_MD: &str = r###"# RustCode - есктопная IDE для  (Windows)

обро пожаловать в **RustCode Desktop**!

- ткройте любую локальную папку Windows через **роводник -> ткрыть папку**.
- апускайте реальный `cargo run`, `cargo check`, `rustc` или PowerShell прямо во встроенном **Терминале**.
- станавливайте реальные темы и сниппеты `.vsix` из **Open VSX** с проверкой SHA-256 и защитой от Zip-Slip.
- одключайте **GitHub** и **Gemini / AI Studio / Antigravity**.
"###;