use crate::models::{GitHubRepoDto, GitHubUserDto};
use crate::workspace::{is_valid_relative_path, WorkspaceManager};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

#[derive(Deserialize)]
struct GitHubTreeResp {
    #[serde(default)]
    tree: Vec<GitHubTreeEntry>,
}

#[derive(Deserialize)]
struct GitHubTreeEntry {
    #[serde(default)]
    path: String,
    #[serde(rename = "type", default)]
    entry_type: String,
    size: Option<u64>,
}

#[derive(Deserialize)]
struct GitHubContentDto {
    #[serde(default)]
    sha: String,
    encoding: Option<String>,
    content: Option<String>,
}

const TEXT_EXTENSIONS: &[&str] = &[
    "rs", "toml", "md", "txt", "json", "yml", "yaml", "kt", "kts", "java", "py", "js", "jsx", "ts",
    "tsx", "html", "css", "xml", "sh", "c", "h", "cpp", "hpp", "go", "gitignore", "env", "sql",
    "gradle", "properties",
];

fn gh_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build()
}

pub fn connect_and_list_repos(token: &str) -> Result<(GitHubUserDto, Vec<GitHubRepoDto>), String> {
    let token = token.trim();
    if token.len() < 10 {
        return Err("Токен слишком короткий".to_string());
    }
    let bearer = format!("Bearer {token}");
    let agent = gh_agent();

    let user: GitHubUserDto = agent
        .get("https://api.github.com/user")
        .set("Authorization", &bearer)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .call()
        .map_err(|e| format!("шибка GitHub auth: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())?;

    let repos = list_repos(token)?;
    Ok((user, repos))
}

pub fn list_repos(token: &str) -> Result<Vec<GitHubRepoDto>, String> {
    let bearer = format!("Bearer {}", token.trim());
    gh_agent()
        .get("https://api.github.com/user/repos?sort=updated&per_page=30&affiliation=owner,collaborator")
        .set("Authorization", &bearer)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .call()
        .map_err(|e| format!("шибка загрузки репозиториев: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())
}

pub fn import_repo_to_workspace(
    token: &str,
    repo: &GitHubRepoDto,
    wm: &WorkspaceManager,
) -> Result<(String, usize), String> {
    let bearer = format!("Bearer {}", token.trim());
    let agent = gh_agent();
    let tree_url = format!(
        "https://api.github.com/repos/{}/git/trees/{}?recursive=1",
        repo.full_name, repo.default_branch
    );
    let tree: GitHubTreeResp = agent
        .get(&tree_url)
        .set("Authorization", &bearer)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .call()
        .map_err(|e| format!("шибка загрузки дерева: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())?;

    let candidates: Vec<_> = tree
        .tree
        .into_iter()
        .filter(|e| {
            e.entry_type == "blob"
                && e.size.unwrap_or(0) <= 200 * 1024
                && is_likely_text(&e.path)
                && is_valid_relative_path(&e.path)
        })
        .take(35)
        .collect();

    let ws_name = wm.create_workspace(&format!("gh_{}", repo.name))?;
    let ws_dir = wm.workspaces_root.join(&ws_name);
    let mut imported = 0usize;

    for entry in candidates {
        let url = format!(
            "https://api.github.com/repos/{}/contents/{}?ref={}",
            repo.full_name, entry.path, repo.default_branch
        );
        if let Ok(resp) = agent
            .get(&url)
            .set("Authorization", &bearer)
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", "RustCode-Desktop-IDE/1.0")
            .call()
        {
            if let Ok(dto) = resp.into_json::<GitHubContentDto>() {
                if dto.encoding.as_deref() == Some("base64") {
                    let b64 = dto.content.unwrap_or_default().replace('\n', "");
                    if let Ok(bytes) = STANDARD.decode(b64) {
                        if let Ok(text) = String::from_utf8(bytes) {
                            if wm.write_file(&ws_dir, &entry.path, &text).is_ok() {
                                imported += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((ws_name, imported))
}

pub fn push_file(
    token: &str,
    repo_full_name: &str,
    branch: &str,
    path: &str,
    content: &str,
    commit_message: &str,
) -> Result<(), String> {
    let bearer = format!("Bearer {}", token.trim());
    let agent = gh_agent();
    let url = format!("https://api.github.com/repos/{repo_full_name}/contents/{path}");

    let existing_sha = agent
        .get(&format!("{url}?ref={branch}"))
        .set("Authorization", &bearer)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .call()
        .ok()
        .and_then(|r| r.into_json::<GitHubContentDto>().ok())
        .map(|d| d.sha);

    let encoded = STANDARD.encode(content.as_bytes());
    let msg = if commit_message.trim().is_empty() {
        format!("Update {path} via RustCode")
    } else {
        commit_message.to_string()
    };

    let mut body = json!({
        "message": msg,
        "content": encoded,
        "branch": branch,
    });
    if let Some(sha) = existing_sha {
        body["sha"] = json!(sha);
    }

    agent
        .put(&url)
        .set("Authorization", &bearer)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "RustCode-Desktop-IDE/1.0")
        .send_json(body)
        .map_err(|e| format!("шибка push в GitHub: {e}"))?;
    Ok(())
}

fn is_likely_text(path: &str) -> bool {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    if file_name.eq_ignore_ascii_case("Cargo.lock") {
        return false;
    }
    if matches!(
        file_name.to_ascii_uppercase().as_str(),
        "DOCKERFILE" | "MAKEFILE" | "LICENSE" | "README"
    ) {
        return true;
    }
    let ext = file_name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    TEXT_EXTENSIONS.contains(&ext.as_str())
}