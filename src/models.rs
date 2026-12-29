use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodeLanguage {
    Rust,
    Toml,
    Kotlin,
    Python,
    JavaScript,
    Json,
    Markdown,
    Xml,
    Shell,
    Yaml,
    CCpp,
    Plain,
}

impl CodeLanguage {
    pub fn from_file_name(name: &str) -> Self {
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "rs" => Self::Rust,
            "toml" => Self::Toml,
            "kt" | "kts" => Self::Kotlin,
            "py" => Self::Python,
            "js" | "jsx" | "ts" | "tsx" | "mjs" => Self::JavaScript,
            "json" | "jsonc" => Self::Json,
            "md" | "markdown" => Self::Markdown,
            "xml" | "html" | "htm" | "svg" => Self::Xml,
            "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd" => Self::Shell,
            "yml" | "yaml" => Self::Yaml,
            "c" | "h" | "cpp" | "hpp" | "cc" => Self::CCpp,
            _ => Self::Plain,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Toml => "toml",
            Self::Kotlin => "kotlin",
            Self::Python => "python",
            Self::JavaScript => "javascript",
            Self::Json => "json",
            Self::Markdown => "markdown",
            Self::Xml => "xml",
            Self::Shell => "shell",
            Self::Yaml => "yaml",
            Self::CCpp => "c",
            Self::Plain => "plaintext",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Toml => "TOML",
            Self::Kotlin => "Kotlin",
            Self::Python => "Python",
            Self::JavaScript => "JS/TS",
            Self::Json => "JSON",
            Self::Markdown => "Markdown",
            Self::Xml => "XML/HTML",
            Self::Shell => "Shell",
            Self::Yaml => "YAML",
            Self::CCpp => "C/C++",
            Self::Plain => "Text",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Rust => "RS",
            Self::Toml => "TM",
            Self::Kotlin => "KT",
            Self::Python => "PY",
            Self::JavaScript => "JS",
            Self::Json => "{}",
            Self::Markdown => "MD",
            Self::Xml => "<>",
            Self::Shell => "$_",
            Self::Yaml => "YM",
            Self::CCpp => "C+",
            Self::Plain => "TX",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceFileNode {
    pub relative_path: String,
    pub name: String,
    pub is_directory: bool,
    pub size_bytes: u64,
    pub depth: usize,
}

#[derive(Debug, Clone)]
pub struct OpenDocument {
    pub relative_path: String,
    pub workspace_name: String,
    pub name: String,
    pub language: CodeLanguage,
    pub content: String,
    pub saved_content: String,
    pub remote_repo_full_name: Option<String>,
    pub remote_branch: Option<String>,
    pub undo_stack: Vec<String>,
    pub redo_stack: Vec<String>,
}

impl OpenDocument {
    pub fn is_dirty(&self) -> bool {
        self.content != self.saved_content
    }
}

#[derive(Debug, Clone)]
pub struct CodeSnippet {
    pub id: String,
    pub plugin_id: String,
    pub language: String,
    pub prefix: String,
    pub description: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct PluginCommand {
    pub id: String,
    pub plugin_id: String,
    pub title: String,
    pub category: String,
    pub is_built_in: bool,
}

#[derive(Debug, Clone)]
pub struct StatusBarContribution {
    pub id: String,
    pub plugin_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalStream {
    Command,
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone)]
pub struct TerminalLine {
    pub text: String,
    pub stream: TerminalStream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarView {
    Explorer,
    Plugins,
    Sandbox,
    GitHub,
    Ai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiMode {
    Gemini,
    AiStudio,
    Antigravity,
}

impl AiMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gemini => "Gemini",
            Self::AiStudio => "AI Studio",
            Self::Antigravity => "Antigravity",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiChatMessage {
    pub is_user: bool,
    pub text: String,
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub struct AntigravityFileChange {
    pub path: String,
    pub summary: String,
    pub content: String,
    pub applied: bool,
}

#[derive(Debug, Clone)]
pub struct AntigravityPlan {
    pub goal: String,
    pub summary: String,
    pub steps: Vec<String>,
    pub changes: Vec<AntigravityFileChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginCapability {
    ThemeApply,
    SyntaxGrammar,
    SnippetsContribute,
    EditorRead,
    EditorEdit,
    StatusBarItem,
    CommandRegister,
    OutputChannel,
}

impl PluginCapability {
    pub fn all() -> &'static [Self] {
        &[
            Self::ThemeApply,
            Self::SyntaxGrammar,
            Self::SnippetsContribute,
            Self::EditorRead,
            Self::EditorEdit,
            Self::StatusBarItem,
            Self::CommandRegister,
            Self::OutputChannel,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::ThemeApply => "theme.apply",
            Self::SyntaxGrammar => "syntax.grammar",
            Self::SnippetsContribute => "snippets.contribute",
            Self::EditorRead => "editor.read",
            Self::EditorEdit => "editor.edit",
            Self::StatusBarItem => "status.bar",
            Self::CommandRegister => "command.register",
            Self::OutputChannel => "output.channel",
        }
    }

    pub fn title_ru(self) -> &'static str {
        match self {
            Self::ThemeApply => "Темы оформления",
            Self::SyntaxGrammar => "рамматики языков",
            Self::SnippetsContribute => "Сниппеты кода",
            Self::EditorRead => "тение документа",
            Self::EditorEdit => "едактирование кода",
            Self::StatusBarItem => "Строка состояния",
            Self::CommandRegister => "оманды палитры",
            Self::OutputChannel => "анал вывода",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MarketplaceExtension {
    pub id: String,
    pub namespace: String,
    pub name: String,
    pub display_name: String,
    pub version: String,
    pub description: String,
    pub download_url: Option<String>,
    pub download_count: u64,
    pub average_rating: f64,
    pub verified: bool,
    pub categories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPlugin {
    pub id: String,
    pub namespace: String,
    pub name: String,
    pub display_name: String,
    pub version: String,
    pub description: String,
    pub categories: Vec<String>,
    pub download_count: u64,
    pub average_rating: f64,
    pub verified: bool,
    pub sha256_hash: String,
    pub archive_size_bytes: u64,
    pub extracted_size_bytes: u64,
    pub skipped_executables_count: usize,
    pub declared_capabilities: HashSet<PluginCapability>,
    pub granted_capabilities: HashSet<PluginCapability>,
    pub theme_names: Vec<String>,
    pub theme_paths: Vec<String>,
    pub snippet_count: usize,
    pub command_count: usize,
    pub language_count: usize,
    pub is_enabled: bool,
    pub manifest_json: String,
    pub install_dir: String,
    pub installed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub timestamp: u64,
    pub plugin_id: String,
    pub level: String,
    pub category: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitHubUserDto {
    pub id: u64,
    pub login: String,
    pub name: Option<String>,
    pub public_repos: u32,
    pub followers: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitHubRepoDto {
    pub id: u64,
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub private: bool,
    pub language: Option<String>,
    pub stargazers_count: u32,
    pub default_branch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub font_size: f32,
    pub word_wrap: bool,
    pub show_line_numbers: bool,
    pub active_theme_id: String,
    pub active_workspace: String,
    pub external_workspaces: HashMap<String, String>,
    pub github_token: Option<String>,
    pub gemini_api_key: Option<String>,
    pub gemini_base_url: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            word_wrap: false,
            show_line_numbers: true,
            active_theme_id: "builtin.rust-obsidian".to_string(),
            active_workspace: "rust-starter".to_string(),
            external_workspaces: HashMap::new(),
            github_token: None,
            gemini_api_key: None,
            gemini_base_url: String::new(),
        }
    }
}