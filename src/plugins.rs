use crate::models::{
    now_millis, AuditLogEntry, CodeSnippet, InstalledPlugin, MarketplaceExtension, PluginCapability,
    PluginCommand,
};
use crate::theme::{
    parse_vscode_theme_file, strip_json_comments_and_trailing_commas, IdeThemePalette,
};
use crate::workspace::{app_data_root, resolve_inside, sanitize_id};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;
use zip::ZipArchive;

const MAX_ARCHIVE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 50 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 1_500;

const BLOCKED_EXTENSIONS: &[&str] = &[
    "dex", "jar", "class", "so", "dll", "exe", "dylib", "node", "wasm", "sh", "bash", "bat", "cmd",
    "ps1", "apk", "bin", "elf",
];

#[derive(Deserialize)]
struct OpenVsxSearchResp {
    #[serde(default)]
    extensions: Vec<OpenVsxSummary>,
}

#[derive(Deserialize)]
struct OpenVsxSummary {
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    name: String,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    description: Option<String>,
    #[serde(default)]
    version: String,
    #[serde(rename = "downloadCount", default)]
    download_count: u64,
    #[serde(rename = "averageRating", default)]
    average_rating: f64,
    #[serde(default)]
    verified: bool,
    #[serde(default)]
    categories: Vec<String>,
    files: Option<OpenVsxFiles>,
    downloads: Option<HashMap<String, String>>,
}

#[derive(Deserialize)]
struct OpenVsxFiles {
    download: Option<String>,
}

#[derive(Deserialize)]
struct OpenVsxDetail {
    files: Option<OpenVsxFiles>,
    downloads: Option<HashMap<String, String>>,
}

pub fn plugins_root_dir() -> PathBuf {
    let dir = app_data_root().join("plugins");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn load_installed_plugins() -> Vec<InstalledPlugin> {
    let path = app_data_root().join("installed_plugins.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_installed_plugins(plugins: &[InstalledPlugin]) {
    let path = app_data_root().join("installed_plugins.json");
    if let Ok(s) = serde_json::to_string_pretty(plugins) {
        let _ = fs::write(path, s);
    }
}

pub fn load_audit_logs() -> Vec<AuditLogEntry> {
    let path = app_data_root().join("audit_logs.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_audit_logs(logs: &[AuditLogEntry]) {
    let path = app_data_root().join("audit_logs.json");
    if let Ok(s) = serde_json::to_string_pretty(logs) {
        let _ = fs::write(path, s);
    }
}

pub fn search_marketplace(
    query: &str,
    category: Option<&str>,
) -> Result<Vec<MarketplaceExtension>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(25))
        .build();
    let mut req = agent
        .get("https://open-vsx.org/api/-/search")
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .query("query", query.trim())
        .query("size", "24")
        .query("sortBy", "downloadCount")
        .query("sortOrder", "desc");
    if let Some(cat) = category {
        if !cat.is_empty() {
            req = req.query("category", cat);
        }
    }
    let resp = req.call().map_err(|e| format!("шибка Open VSX: {e}"))?;
    let parsed: OpenVsxSearchResp = resp.into_json().map_err(|e| e.to_string())?;
    Ok(parsed
        .extensions
        .into_iter()
        .filter(|e| !e.namespace.is_empty() && !e.name.is_empty())
        .map(|ext| {
            let dl = ext
                .files
                .as_ref()
                .and_then(|f| f.download.clone())
                .or_else(|| ext.downloads.as_ref().and_then(|d| d.get("universal").cloned()))
                .or_else(|| ext.downloads.as_ref().and_then(|d| d.values().next().cloned()));
            let display = ext
                .display_name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ext.name.clone());
            MarketplaceExtension {
                id: format!("{}.{}", ext.namespace, ext.name),
                namespace: ext.namespace,
                name: ext.name,
                display_name: display,
                version: ext.version,
                description: ext
                    .description
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "асширение Open VSX".to_string()),
                download_url: dl,
                download_count: ext.download_count,
                average_rating: ext.average_rating,
                verified: ext.verified,
                categories: ext.categories,
            }
        })
        .collect())
}

fn is_allowed_download_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("https://") {
        return false;
    }
    let host = lower
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("");
    host == "open-vsx.org"
        || host.ends_with(".open-vsx.org")
        || host.ends_with(".blob.core.windows.net")
        || host == "github.com"
        || host.ends_with(".githubusercontent.com")
}

pub fn install_extension(ext: &MarketplaceExtension) -> Result<InstalledPlugin, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(45))
        .build();

    let detail_url = format!("https://open-vsx.org/api/{}/{}", ext.namespace, ext.name);
    let resolved_url = agent
        .get(&detail_url)
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .call()
        .ok()
        .and_then(|r| r.into_json::<OpenVsxDetail>().ok())
        .and_then(|d| {
            d.files
                .and_then(|f| f.download)
                .or_else(|| d.downloads.as_ref().and_then(|m| m.get("universal").cloned()))
                .or_else(|| d.downloads.and_then(|m| m.into_values().next()))
        })
        .or_else(|| ext.download_url.clone())
        .ok_or_else(|| format!("е найден URL пакета .vsix для {}", ext.id))?;

    if !is_allowed_download_url(&resolved_url) {
        return Err("едоверенный источник загрузки: разрешён только HTTPS с Open VSX / GitHub".to_string());
    }

    let root = plugins_root_dir();
    let safe_id = sanitize_id(&ext.id);
    let tmp_zip = root.join(format!("tmp_{safe_id}.vsix"));
    let staging = root.join(format!(".staging_{safe_id}"));
    let final_dir = resolve_inside(&root, &safe_id)?;

    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;

    let resp = agent
        .get(&resolved_url)
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .call()
        .map_err(|e| format!("шибка загрузки .vsix: {e}"))?;

    if !is_allowed_download_url(resp.get_url()) {
        return Err("еренаправление на недоверенный хост заблокировано".to_string());
    }

    let mut reader = resp.into_reader();
    let mut out_zip = fs::File::create(&tmp_zip).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut archive_bytes = 0u64;
    let mut buf = [0u8; 16 * 1024];

    loop {
        let read = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        archive_bytes += read as u64;
        if archive_bytes > MAX_ARCHIVE_BYTES {
            drop(out_zip);
            let _ = fs::remove_file(&tmp_zip);
            let _ = fs::remove_dir_all(&staging);
            return Err("ревышен лимит безопасности 25  на архив .vsix".to_string());
        }
        hasher.update(&buf[..read]);
        out_zip.write_all(&buf[..read]).map_err(|e| e.to_string())?;
    }
    drop(out_zip);

    let sha256_hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();

    let zip_file = fs::File::open(&tmp_zip).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(zip_file).map_err(|e| e.to_string())?;
    if archive.len() > MAX_ZIP_ENTRIES {
        let _ = fs::remove_file(&tmp_zip);
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("ревышен лимит файлов в архиве ({MAX_ZIP_ENTRIES})"));
    }

    let mut extracted_bytes = 0u64;
    let mut skipped_executables = Vec::new();
    let mut entry_buf = [0u8; 8 * 1024];

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        let ext_part = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        if BLOCKED_EXTENSIONS.contains(&ext_part.as_str())
            || name.contains("/bin/")
            || name.starts_with("extension/server/")
        {
            skipped_executables.push(name);
            continue;
        }

        let target = resolve_inside(&staging, &name)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out_file = fs::File::create(&target).map_err(|e| e.to_string())?;
        let mut written = 0u64;
        loop {
            let r = entry.read(&mut entry_buf).map_err(|e| e.to_string())?;
            if r == 0 {
                break;
            }
            written += r as u64;
            extracted_bytes += r as u64;
            if extracted_bytes > MAX_EXTRACTED_BYTES {
                let _ = fs::remove_file(&tmp_zip);
                let _ = fs::remove_dir_all(&staging);
                return Err("бнаружена Zip-бомба: превышен лимит 50 ".to_string());
            }
            out_file.write_all(&entry_buf[..r]).map_err(|e| e.to_string())?;
        }
        let comp = entry.compressed_size();
        if comp > 0 && written > comp * 120 && written > 1024 * 1024 {
            let _ = fs::remove_file(&tmp_zip);
            let _ = fs::remove_dir_all(&staging);
            return Err("одозрительный коэффициент сжатия (Zip-бомба)".to_string());
        }
    }
    let _ = fs::remove_file(&tmp_zip);

    let manifest_path = staging
        .join("extension/package.json")
        .exists()
        .then(|| staging.join("extension/package.json"))
        .unwrap_or_else(|| staging.join("package.json"));

    let raw_manifest = fs::read_to_string(&manifest_path).unwrap_or_else(|_| {
        json!({
            "name": ext.name,
            "publisher": ext.namespace,
            "version": ext.version,
            "displayName": ext.display_name,
            "description": ext.description
        })
        .to_string()
    });

    let cleaned_manifest = strip_json_comments_and_trailing_commas(&raw_manifest);
    let m_json: Value = serde_json::from_str(&cleaned_manifest).unwrap_or(Value::Null);

    let display_name = m_json
        .get("displayName")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty() && !s.starts_with('%'))
        .unwrap_or(&ext.display_name)
        .to_string();
    let version = m_json
        .get("version")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&ext.version)
        .to_string();
    let description = m_json
        .get("description")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty() && !s.starts_with('%'))
        .unwrap_or(&ext.description)
        .to_string();

    let mut caps = HashSet::new();
    let mut theme_names = Vec::new();
    let mut theme_paths = Vec::new();
    let mut snippet_count = 0usize;
    let mut command_count = 0usize;
    let mut language_count = 0usize;

    if let Some(contributes) = m_json.get("contributes").and_then(|v| v.as_object()) {
        if let Some(themes) = contributes.get("themes").and_then(|v| v.as_array()) {
            if !themes.is_empty() {
                caps.insert(PluginCapability::ThemeApply);
            }
            for t in themes {
                let label = t
                    .get("label")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| t.get("id").and_then(|v| v.as_str()))
                    .unwrap_or("");
                let path = t.get("path").and_then(|v| v.as_str()).unwrap_or("");
                if !label.is_empty() && !path.is_empty() {
                    theme_names.push(label.to_string());
                    theme_paths.push(path.to_string());
                }
            }
        }
        if let Some(langs) = contributes.get("languages").and_then(|v| v.as_array()) {
            language_count = langs.len();
            if language_count > 0 {
                caps.insert(PluginCapability::SyntaxGrammar);
            }
        }
        if let Some(grammars) = contributes.get("grammars").and_then(|v| v.as_array()) {
            if !grammars.is_empty() {
                caps.insert(PluginCapability::SyntaxGrammar);
            }
        }
        if let Some(snippets) = contributes.get("snippets").and_then(|v| v.as_array()) {
            snippet_count = snippets.len();
            if snippet_count > 0 {
                caps.insert(PluginCapability::SnippetsContribute);
                caps.insert(PluginCapability::EditorEdit);
            }
        }
        if let Some(commands) = contributes.get("commands").and_then(|v| v.as_array()) {
            command_count = commands.len();
            if command_count > 0 {
                caps.insert(PluginCapability::CommandRegister);
                caps.insert(PluginCapability::EditorRead);
                caps.insert(PluginCapability::StatusBarItem);
                caps.insert(PluginCapability::OutputChannel);
            }
        }
    }

    if caps.is_empty() {
        caps.insert(PluginCapability::OutputChannel);
        caps.insert(PluginCapability::StatusBarItem);
    }

    if final_dir.exists() {
        let _ = fs::remove_dir_all(&final_dir);
    }
    fs::rename(&staging, &final_dir).map_err(|e| e.to_string())?;

    Ok(InstalledPlugin {
        id: ext.id.clone(),
        namespace: ext.namespace.clone(),
        name: ext.name.clone(),
        display_name,
        version,
        description,
        categories: ext.categories.clone(),
        download_count: ext.download_count,
        average_rating: ext.average_rating,
        verified: ext.verified,
        sha256_hash,
        archive_size_bytes: archive_bytes,
        extracted_size_bytes: extracted_bytes,
        skipped_executables_count: skipped_executables.len(),
        declared_capabilities: caps.clone(),
        granted_capabilities: caps,
        theme_names,
        theme_paths,
        snippet_count,
        command_count,
        language_count,
        is_enabled: true,
        manifest_json: raw_manifest.chars().take(12_000).collect(),
        install_dir: final_dir.to_string_lossy().to_string(),
        installed_at: now_millis(),
    })
}

pub fn load_themes_from_plugins(plugins: &[InstalledPlugin]) -> Vec<IdeThemePalette> {
    let mut out = Vec::new();
    for plugin in plugins {
        if !plugin.is_enabled || !plugin.granted_capabilities.contains(&PluginCapability::ThemeApply) {
            continue;
        }
        let root = PathBuf::from(&plugin.install_dir);
        let ext_base = if root.join("extension").exists() {
            root.join("extension")
        } else {
            root
        };
        for (idx, rel) in plugin.theme_paths.iter().enumerate() {
            let label = plugin
                .theme_names
                .get(idx)
                .cloned()
                .unwrap_or_else(|| format!("{} #{}", plugin.display_name, idx + 1));
            let clean_rel = rel.trim_start_matches("./");
            if let Ok(path) = resolve_inside(&ext_base, clean_rel) {
                let theme_id = format!("{}::{}", plugin.id, sanitize_id(&label));
                if let Some(pal) = parse_vscode_theme_file(&theme_id, &label, &path) {
                    out.push(pal);
                }
            }
        }
    }
    out
}

pub fn load_snippets_from_plugins(plugins: &[InstalledPlugin]) -> Vec<CodeSnippet> {
    let mut out = Vec::new();
    for plugin in plugins {
        if !plugin.is_enabled
            || !plugin
                .granted_capabilities
                .contains(&PluginCapability::SnippetsContribute)
        {
            continue;
        }
        let root = PathBuf::from(&plugin.install_dir);
        let ext_base = if root.join("extension").exists() {
            root.join("extension")
        } else {
            root
        };
        let cleaned = strip_json_comments_and_trailing_commas(&plugin.manifest_json);
        let Ok(manifest) = serde_json::from_str::<Value>(&cleaned) else {
            continue;
        };
        let Some(snippets_arr) = manifest
            .get("contributes")
            .and_then(|c| c.get("snippets"))
            .and_then(|s| s.as_array())
        else {
            continue;
        };

        for entry in snippets_arr.iter().take(20) {
            let lang = entry
                .get("language")
                .and_then(|v| v.as_str())
                .unwrap_or("plaintext");
            let rel = entry
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim_start_matches("./");
            if rel.is_empty() {
                continue;
            }
            let Ok(path) = resolve_inside(&ext_base, rel) else {
                continue;
            };
            let Ok(raw) = fs::read_to_string(path) else {
                continue;
            };
            let Ok(obj) = serde_json::from_str::<Value>(&strip_json_comments_and_trailing_commas(&raw))
            else {
                continue;
            };
            let Some(map) = obj.as_object() else {
                continue;
            };
            for (key, s) in map.iter().take(40) {
                let prefix = match s.get("prefix") {
                    Some(Value::String(p)) => p.clone(),
                    Some(Value::Array(arr)) => {
                        arr.first().and_then(|v| v.as_str()).unwrap_or(key).to_string()
                    }
                    _ => key.clone(),
                };
                let body = match s.get("body") {
                    Some(Value::String(b)) => b.clone(),
                    Some(Value::Array(arr)) => arr
                        .iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                if !body.is_empty() {
                    out.push(CodeSnippet {
                        id: format!("{}:{lang}:{prefix}", plugin.id),
                        plugin_id: plugin.id.clone(),
                        language: lang.to_string(),
                        prefix: prefix.chars().take(24).collect(),
                        description: s
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(key)
                            .chars()
                            .take(80)
                            .collect(),
                        body,
                    });
                }
            }
        }
    }
    out
}

pub fn load_commands_from_plugins(plugins: &[InstalledPlugin]) -> Vec<PluginCommand> {
    let mut out = Vec::new();
    for plugin in plugins {
        if !plugin.is_enabled
            || !plugin
                .granted_capabilities
                .contains(&PluginCapability::CommandRegister)
        {
            continue;
        }
        let cleaned = strip_json_comments_and_trailing_commas(&plugin.manifest_json);
        let Ok(manifest) = serde_json::from_str::<Value>(&cleaned) else {
            continue;
        };
        let Some(arr) = manifest
            .get("contributes")
            .and_then(|c| c.get("commands"))
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        for obj in arr.iter().take(25) {
            let cmd_id = obj.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let title = obj.get("title").and_then(|v| v.as_str()).unwrap_or("");
            if !cmd_id.is_empty() && !title.is_empty() && !title.starts_with('%') {
                out.push(PluginCommand {
                    id: format!("{}::{cmd_id}", plugin.id),
                    plugin_id: plugin.id.clone(),
                    title: title.chars().take(60).collect(),
                    category: plugin.display_name.chars().take(24).collect(),
                    is_built_in: false,
                });
            }
        }
    }
    out
}