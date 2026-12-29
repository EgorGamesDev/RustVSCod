#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod github;
mod models;
mod plugins;
mod syntax;
mod terminal;
mod theme;
mod workspace;

use crate::models::{
    now_millis, AiChatMessage, AiMode, AntigravityPlan, AppConfig, AuditLogEntry, CodeLanguage,
    CodeSnippet, GitHubRepoDto, GitHubUserDto, InstalledPlugin, MarketplaceExtension, OpenDocument,
    PluginCapability, PluginCommand, SidebarView, StatusBarContribution, TerminalLine,
    TerminalStream, WorkspaceFileNode,
};
use crate::terminal::TerminalEvent;
use crate::theme::{apply_palette_to_ctx, built_in_palettes, IdeThemePalette};
use crate::workspace::{app_data_root, sanitize_id, WorkspaceManager};
use eframe::egui;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

enum BgEvent {
    MarketplaceResults(Result<Vec<MarketplaceExtension>, String>),
    PluginInstalled(Result<InstalledPlugin, String>),
    GitHubConnected(Result<(GitHubUserDto, Vec<GitHubRepoDto>), String>),
    GitHubRepos(Result<Vec<GitHubRepoDto>, String>),
    GitHubImported(Result<(String, String, String, usize), String>),
    GitHubPushed(Result<String, String>),
    GeminiReply(Result<String, String>),
    AiStudioOutput(Result<String, String>),
    AntigravityDone(Result<AntigravityPlan, String>),
}

struct RustCodeApp {
    config: AppConfig,
    wm: WorkspaceManager,
    workspaces: Vec<String>,
    file_tree: Vec<WorkspaceFileNode>,
    open_docs: Vec<OpenDocument>,
    active_doc_path: Option<String>,

    sidebar_view: SidebarView,
    show_sidebar: bool,
    show_terminal: bool,
    show_search_bar: bool,
    show_snippets_bar: bool,
    show_command_palette: bool,
    command_palette_query: String,

    search_query: String,
    replace_query: String,

    terminal_lines: Vec<TerminalLine>,
    terminal_input: String,
    terminal_history: Vec<String>,
    terminal_dir: PathBuf,
    is_terminal_running: bool,
    term_tx: Sender<TerminalEvent>,
    term_rx: Receiver<TerminalEvent>,

    marketplace_query: String,
    marketplace_results: Vec<MarketplaceExtension>,
    is_searching_marketplace: bool,
    is_installing_plugin: bool,
    marketplace_error: Option<String>,
    installed_plugins: Vec<InstalledPlugin>,
    selected_plugin_id: Option<String>,
    available_palettes: Vec<IdeThemePalette>,
    active_palette: IdeThemePalette,
    plugin_snippets: Vec<CodeSnippet>,
    plugin_commands: Vec<PluginCommand>,
    status_contributions: Vec<StatusBarContribution>,
    audit_logs: Vec<AuditLogEntry>,

    github_token_input: String,
    github_user: Option<GitHubUserDto>,
    github_repos: Vec<GitHubRepoDto>,
    is_github_loading: bool,
    github_error: Option<String>,
    linked_repos: HashMap<String, (String, String)>,
    commit_msg_dialog: Option<String>,

    ai_mode: AiMode,
    ai_messages: Vec<AiChatMessage>,
    ai_chat_input: String,
    ai_attach_active_file: bool,
    is_ai_busy: bool,
    ai_studio_system: String,
    ai_studio_prompt: String,
    ai_studio_output: String,
    ai_studio_temp: f32,
    ai_studio_fast: bool,
    antigravity_goal: String,
    antigravity_plan: Option<AntigravityPlan>,
    ai_error: Option<String>,
    show_api_key_dialog: bool,
    api_key_input: String,
    api_base_url_input: String,

    create_entry_modal: Option<bool>,
    create_entry_path: String,
    rename_modal: Option<(String, String)>,
    status_banner: Option<(String, u64)>,

    bg_tx: Sender<BgEvent>,
    bg_rx: Receiver<BgEvent>,
}

impl RustCodeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = load_config();
        let wm = WorkspaceManager::new();
        wm.ensure_default_workspace();

        let workspaces = wm.list_workspaces(&config.external_workspaces);
        let active_ws = if workspaces.contains(&config.active_workspace) {
            config.active_workspace.clone()
        } else {
            workspaces
                .first()
                .cloned()
                .unwrap_or_else(|| WorkspaceManager::DEFAULT_WORKSPACE.to_string())
        };
        let ws_dir = wm.workspace_dir(&active_ws, &config.external_workspaces);
        let file_tree = wm.list_file_tree(&ws_dir);

        let installed_plugins = plugins::load_installed_plugins();
        let audit_logs = plugins::load_audit_logs();

        let (term_tx, term_rx) = mpsc::channel();
        let (bg_tx, bg_rx) = mpsc::channel();

        let mut app = Self {
            api_base_url_input: config.gemini_base_url.clone(),
            config,
            wm,
            workspaces,
            file_tree,
            open_docs: Vec::new(),
            active_doc_path: None,
            sidebar_view: SidebarView::Explorer,
            show_sidebar: true,
            show_terminal: true,
            show_search_bar: false,
            show_snippets_bar: false,
            show_command_palette: false,
            command_palette_query: String::new(),
            search_query: String::new(),
            replace_query: String::new(),
            terminal_lines: vec![TerminalLine {
                text: "RustCode PC Shell готов. ведите help, cargo check, rustc --version или open gemini."
                    .to_string(),
                stream: TerminalStream::System,
            }],
            terminal_input: String::new(),
            terminal_history: Vec::new(),
            terminal_dir: ws_dir,
            is_terminal_running: false,
            term_tx,
            term_rx,
            marketplace_query: "theme".to_string(),
            marketplace_results: Vec::new(),
            is_searching_marketplace: false,
            is_installing_plugin: false,
            marketplace_error: None,
            installed_plugins,
            selected_plugin_id: None,
            available_palettes: Vec::new(),
            active_palette: theme::rust_obsidian_palette(),
            plugin_snippets: Vec::new(),
            plugin_commands: Vec::new(),
            status_contributions: Vec::new(),
            audit_logs,
            github_token_input: String::new(),
            github_user: None,
            github_repos: Vec::new(),
            is_github_loading: false,
            github_error: None,
            linked_repos: HashMap::new(),
            commit_msg_dialog: None,
            ai_mode: AiMode::Gemini,
            ai_messages: Vec::new(),
            ai_chat_input: String::new(),
            ai_attach_active_file: true,
            is_ai_busy: false,
            ai_studio_system: "Ты - опытный инженер по Rust. иши чистый, идиоматичный код и поясняй решения по-русски.".to_string(),
            ai_studio_prompt: String::new(),
            ai_studio_output: String::new(),
            ai_studio_temp: 0.4,
            ai_studio_fast: false,
            antigravity_goal: String::new(),
            antigravity_plan: None,
            ai_error: None,
            show_api_key_dialog: false,
            api_key_input: String::new(),
            create_entry_modal: None,
            create_entry_path: String::new(),
            rename_modal: None,
            status_banner: None,
            bg_tx,
            bg_rx,
        };

        app.config.active_workspace = active_ws;
        app.rebuild_plugin_contributions(&cc.egui_ctx);

        let starter = app
            .file_tree
            .iter()
            .find(|n| !n.is_directory && n.relative_path == "src/main.rs")
            .or_else(|| app.file_tree.iter().find(|n| !n.is_directory))
            .map(|n| n.relative_path.clone());
        if let Some(rel) = starter {
            app.open_file(&rel);
        }

        app.search_marketplace(None, &cc.egui_ctx);
        if let Some(tok) = app.config.github_token.clone() {
            app.connect_github(tok, &cc.egui_ctx);
        }

        app
    }

    fn current_workspace_dir(&self) -> PathBuf {
        self.wm
            .workspace_dir(&self.config.active_workspace, &self.config.external_workspaces)
    }

    fn set_banner(&mut self, msg: impl Into<String>) {
        self.status_banner = Some((msg.into(), now_millis() + 4500));
    }

    fn add_audit(&mut self, plugin_id: &str, level: &str, category: &str, msg: &str) {
        self.audit_logs.insert(
            0,
            AuditLogEntry {
                timestamp: now_millis(),
                plugin_id: plugin_id.to_string(),
                level: level.to_string(),
                category: category.to_string(),
                message: msg.to_string(),
            },
        );
        self.audit_logs.truncate(200);
        plugins::save_audit_logs(&self.audit_logs);
    }

    fn rebuild_plugin_contributions(&mut self, ctx: &egui::Context) {
        let mut palettes = built_in_palettes();
        palettes.extend(plugins::load_themes_from_plugins(&self.installed_plugins));
        self.active_palette = palettes
            .iter()
            .find(|p| p.id == self.config.active_theme_id)
            .cloned()
            .unwrap_or_else(theme::rust_obsidian_palette);
        self.available_palettes = palettes;
        apply_palette_to_ctx(ctx, &self.active_palette);

        let mut snippets = default_rust_snippets();
        snippets.extend(plugins::load_snippets_from_plugins(&self.installed_plugins));
        self.plugin_snippets = snippets;

        let mut cmds = built_in_commands();
        cmds.extend(plugins::load_commands_from_plugins(&self.installed_plugins));
        self.plugin_commands = cmds;
    }

    fn refresh_file_tree(&mut self) {
        self.workspaces = self.wm.list_workspaces(&self.config.external_workspaces);
        let dir = self.current_workspace_dir();
        self.file_tree = self.wm.list_file_tree(&dir);
    }

    fn switch_workspace(&mut self, name: String) {
        self.config.active_workspace = name.clone();
        save_config(&self.config);
        let dir = self.current_workspace_dir();
        self.terminal_dir = dir.clone();
        self.file_tree = self.wm.list_file_tree(&dir);
        self.open_docs.clear();
        self.active_doc_path = None;
        let first = self
            .file_tree
            .iter()
            .find(|n| !n.is_directory && n.relative_path.ends_with(".rs"))
            .or_else(|| self.file_tree.iter().find(|n| !n.is_directory))
            .map(|n| n.relative_path.clone());
        if let Some(f) = first {
            self.open_file(&f);
        }
        self.set_banner(format!("абочая область: {name}"));
    }

    fn open_external_folder(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            let folder_name = folder
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "local_project".to_string());
            let ws_key = format!("pc_{}", sanitize_id(&folder_name));
            self.config
                .external_workspaces
                .insert(ws_key.clone(), folder.to_string_lossy().to_string());
            self.workspaces = self.wm.list_workspaces(&self.config.external_workspaces);
            self.switch_workspace(ws_key);
        }
    }

    fn open_file(&mut self, relative_path: &str) {
        let ws = self.config.active_workspace.clone();
        if self
            .open_docs
            .iter()
            .any(|d| d.relative_path == relative_path && d.workspace_name == ws)
        {
            self.active_doc_path = Some(relative_path.to_string());
            return;
        }
        let dir = self.current_workspace_dir();
        match self.wm.read_file(&dir, relative_path) {
            Ok(content) => {
                let name = relative_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(relative_path)
                    .to_string();
                let linked = self.linked_repos.get(&ws).cloned();
                let doc = OpenDocument {
                    relative_path: relative_path.to_string(),
                    workspace_name: ws,
                    language: CodeLanguage::from_file_name(&name),
                    name,
                    saved_content: content.clone(),
                    content,
                    remote_repo_full_name: linked.as_ref().map(|x| x.0.clone()),
                    remote_branch: linked.as_ref().map(|x| x.1.clone()),
                    undo_stack: Vec::new(),
                    redo_stack: Vec::new(),
                };
                self.open_docs.push(doc);
                self.active_doc_path = Some(relative_path.to_string());
            }
            Err(e) => self.set_banner(e),
        }
    }

    fn active_doc_index(&self) -> Option<usize> {
        let path = self.active_doc_path.as_ref()?;
        self.open_docs.iter().position(|d| &d.relative_path == path)
    }

    fn save_active_doc(&mut self) {
        let Some(idx) = self.active_doc_index() else {
            return;
        };
        let dir = self.current_workspace_dir();
        let doc = &mut self.open_docs[idx];
        match self.wm.write_file(&dir, &doc.relative_path, &doc.content) {
            Ok(()) => {
                doc.saved_content = doc.content.clone();
                let name = doc.name.clone();
                self.set_banner(format!("Сохранено: {name}"));
            }
            Err(e) => self.set_banner(format!("шибка сохранения: {e}")),
        }
    }

    fn execute_terminal(&mut self, raw: String, ctx: &egui::Context) {
        let cmd = raw.trim().to_string();
        if cmd.is_empty() {
            return;
        }
        if cmd == "clear" {
            self.terminal_lines.clear();
            return;
        }
        let lower = cmd.to_ascii_lowercase();
        if lower == "open gemini" {
            self.terminal_lines.push(TerminalLine {
                text: format!("$ {cmd}"),
                stream: TerminalStream::Command,
            });
            self.sidebar_view = SidebarView::Ai;
            self.show_sidebar = true;
            self.ai_mode = AiMode::Gemini;
            return;
        }
        if lower == "open ai studio" || lower == "open aistudio" {
            self.terminal_lines.push(TerminalLine {
                text: format!("$ {cmd}"),
                stream: TerminalStream::Command,
            });
            self.sidebar_view = SidebarView::Ai;
            self.show_sidebar = true;
            self.ai_mode = AiMode::AiStudio;
            return;
        }
        if lower == "open antigravity" {
            self.terminal_lines.push(TerminalLine {
                text: format!("$ {cmd}"),
                stream: TerminalStream::Command,
            });
            self.sidebar_view = SidebarView::Ai;
            self.show_sidebar = true;
            self.ai_mode = AiMode::Antigravity;
            return;
        }

        self.terminal_lines.push(TerminalLine {
            text: format!("$ {cmd}"),
            stream: TerminalStream::Command,
        });
        if !self.terminal_history.contains(&cmd) {
            self.terminal_history.insert(0, cmd.clone());
            self.terminal_history.truncate(20);
        }
        self.is_terminal_running = true;
        terminal::run_shell_command(
            cmd,
            self.terminal_dir.clone(),
            self.current_workspace_dir(),
            self.term_tx.clone(),
            ctx.clone(),
        );
    }

    fn search_marketplace(&mut self, category: Option<String>, ctx: &egui::Context) {
        self.is_searching_marketplace = true;
        self.marketplace_error = None;
        let q = self.marketplace_query.clone();
        let tx = self.bg_tx.clone();
        let ctx_c = ctx.clone();
        thread::spawn(move || {
            let res = plugins::search_marketplace(&q, category.as_deref());
            let _ = tx.send(BgEvent::MarketplaceResults(res));
            ctx_c.request_repaint();
        });
    }

    fn install_extension(&mut self, ext: MarketplaceExtension, ctx: &egui::Context) {
        self.is_installing_plugin = true;
        self.add_audit(&ext.id, "INFO", "DOWNLOAD", "апрос .vsix из Open VSX");
        let tx = self.bg_tx.clone();
        let ctx_c = ctx.clone();
        thread::spawn(move || {
            let res = plugins::install_extension(&ext);
            let _ = tx.send(BgEvent::PluginInstalled(res));
            ctx_c.request_repaint();
        });
    }

    fn connect_github(&mut self, token: String, ctx: &egui::Context) {
        self.is_github_loading = true;
        self.github_error = None;
        let tx = self.bg_tx.clone();
        let ctx_c = ctx.clone();
        thread::spawn(move || {
            let res = github::connect_and_list_repos(&token);
            let _ = tx.send(BgEvent::GitHubConnected(res));
            ctx_c.request_repaint();
        });
    }

    fn apply_theme(&mut self, theme_id: &str, ctx: &egui::Context) {
        self.config.active_theme_id = theme_id.to_string();
        save_config(&self.config);
        self.rebuild_plugin_contributions(ctx);
        let name = self.active_palette.name.clone();
        self.add_audit(
            theme_id.split("::").next().unwrap_or("ide"),
            "SUCCESS",
            "THEME",
            &format!("рименена тема: {name}"),
        );
        self.set_banner(format!("Тема активна: {name}"));
    }

    fn execute_command(&mut self, cmd: &PluginCommand, ctx: &egui::Context) {
        self.show_command_palette = false;
        match cmd.id.as_str() {
            "ide.save" => self.save_active_doc(),
            "ide.open_folder" => self.open_external_folder(),
            "ide.search" => self.show_search_bar = !self.show_search_bar,
            "ide.terminal" => self.show_terminal = !self.show_terminal,
            "ide.plugins" => {
                self.sidebar_view = SidebarView::Plugins;
                self.show_sidebar = true;
            }
            "ide.sandbox" => {
                self.sidebar_view = SidebarView::Sandbox;
                self.show_sidebar = true;
            }
            "ide.github" => {
                self.sidebar_view = SidebarView::GitHub;
                self.show_sidebar = true;
            }
            "ide.ai.gemini" => {
                self.sidebar_view = SidebarView::Ai;
                self.show_sidebar = true;
                self.ai_mode = AiMode::Gemini;
            }
            "ide.ai.studio" => {
                self.sidebar_view = SidebarView::Ai;
                self.show_sidebar = true;
                self.ai_mode = AiMode::AiStudio;
            }
            "ide.ai.antigravity" => {
                self.sidebar_view = SidebarView::Ai;
                self.show_sidebar = true;
                self.ai_mode = AiMode::Antigravity;
            }
            "ide.theme.obsidian" => self.apply_theme("builtin.rust-obsidian", ctx),
            "ide.theme.paper" => self.apply_theme("builtin.rust-paper", ctx),
            _ => {
                self.add_audit(
                    &cmd.plugin_id,
                    "INFO",
                    "API_CALL",
                    &format!("оманда палитры: {}", cmd.title),
                );
                self.set_banner(format!("оманда: {}", cmd.title));
            }
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.term_rx.try_recv() {
            match ev {
                TerminalEvent::Line(text, stream) => {
                    self.terminal_lines.push(TerminalLine { text, stream });
                    if self.terminal_lines.len() > 400 {
                        let drain_n = self.terminal_lines.len() - 400;
                        self.terminal_lines.drain(0..drain_n);
                    }
                }
                TerminalEvent::DirChanged(dir) => {
                    self.terminal_dir = dir;
                }
                TerminalEvent::Finished(code) => {
                    if code != 0 {
                        self.terminal_lines.push(TerminalLine {
                            text: format!("[код выхода: {code}]"),
                            stream: TerminalStream::System,
                        });
                    }
                    self.is_terminal_running = false;
                    self.refresh_file_tree();
                }
            }
        }

        while let Ok(ev) = self.bg_rx.try_recv() {
            match ev {
                BgEvent::MarketplaceResults(res) => {
                    self.is_searching_marketplace = false;
                    match res {
                        Ok(list) => self.marketplace_results = list,
                        Err(e) => self.marketplace_error = Some(e),
                    }
                }
                BgEvent::PluginInstalled(res) => {
                    self.is_installing_plugin = false;
                    match res {
                        Ok(plugin) => {
                            let id = plugin.id.clone();
                            let name = plugin.display_name.clone();
                            let sha = plugin.sha256_hash.clone();
                            self.installed_plugins.retain(|p| p.id != id);
                            self.installed_plugins.insert(0, plugin);
                            plugins::save_installed_plugins(&self.installed_plugins);
                            self.rebuild_plugin_contributions(ctx);
                            self.add_audit(
                                &id,
                                "SUCCESS",
                                "VERIFY",
                                &format!("становлен | SHA-256: {}...", &sha[..12.min(sha.len())]),
                            );
                            self.set_banner(format!("становлен «{name}»"));
                        }
                        Err(e) => {
                            self.add_audit("open-vsx", "ERROR", "DOWNLOAD", &e);
                            self.set_banner(format!("шибка установки: {e}"));
                        }
                    }
                }
                BgEvent::GitHubConnected(res) => {
                    self.is_github_loading = false;
                    match res {
                        Ok((user, repos)) => {
                            if !self.github_token_input.trim().is_empty() {
                                self.config.github_token =
                                    Some(self.github_token_input.trim().to_string());
                                save_config(&self.config);
                            }
                            self.set_banner(format!("GitHub подключён: @{}", user.login));
                            self.github_user = Some(user);
                            self.github_repos = repos;
                        }
                        Err(e) => self.github_error = Some(e),
                    }
                }
                BgEvent::GitHubRepos(res) => {
                    self.is_github_loading = false;
                    match res {
                        Ok(r) => self.github_repos = r,
                        Err(e) => self.github_error = Some(e),
                    }
                }
                BgEvent::GitHubImported(res) => {
                    self.is_github_loading = false;
                    match res {
                        Ok((ws_name, full_name, branch, count)) => {
                            self.linked_repos.insert(ws_name.clone(), (full_name.clone(), branch));
                            self.refresh_file_tree();
                            self.switch_workspace(ws_name);
                            self.sidebar_view = SidebarView::Explorer;
                            self.set_banner(format!("мпортировано {count} файлов из {full_name}"));
                        }
                        Err(e) => self.set_banner(format!("шибка импорта: {e}")),
                    }
                }
                BgEvent::GitHubPushed(res) => match res {
                    Ok(msg) => self.set_banner(msg),
                    Err(e) => self.set_banner(format!("шибка push: {e}")),
                },
                BgEvent::GeminiReply(res) => {
                    self.is_ai_busy = false;
                    match res {
                        Ok(txt) => self.ai_messages.push(AiChatMessage {
                            is_user: false,
                            text: txt,
                            is_error: false,
                        }),
                        Err(e) => self.ai_messages.push(AiChatMessage {
                            is_user: false,
                            text: e,
                            is_error: true,
                        }),
                    }
                }
                BgEvent::AiStudioOutput(res) => {
                    self.is_ai_busy = false;
                    match res {
                        Ok(txt) => self.ai_studio_output = txt,
                        Err(e) => self.ai_error = Some(e),
                    }
                }
                BgEvent::AntigravityDone(res) => {
                    self.is_ai_busy = false;
                    match res {
                        Ok(plan) => self.antigravity_plan = Some(plan),
                        Err(e) => self.ai_error = Some(e),
                    }
                }
            }
        }
    }
}

impl eframe::App for RustCodeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events(ctx);

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_active_doc();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::P)) {
            self.show_command_palette = !self.show_command_palette;
        }

        let p = self.active_palette.clone();

        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::default().fill(p.surface).inner_margin(egui::Margin::symmetric(10, 6)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(p.primary, egui::RichText::new("🦀 RustCode PC").strong());
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!("роект: {}", self.config.active_workspace))
                            .color(p.text_secondary),
                    );
                    if ui.button("📂 ткрыть папку ").clicked() {
                        self.open_external_folder();
                    }
                    if ui.button("💾 кспорт ZIP").clicked() {
                        if let Some(dest) = rfd::FileDialog::new()
                            .set_file_name(&format!("{}.zip", self.config.active_workspace))
                            .add_filter("ZIP", &["zip"])
                            .save_file()
                        {
                            let dir = self.current_workspace_dir();
                            match self.wm.export_zip(&dir, &dest) {
                                Ok(n) => self.set_banner(format!("Сохранено в архив: {n} файлов")),
                                Err(e) => self.set_banner(format!("шибка ZIP: {e}")),
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("⌘ алитра (Ctrl+Shift+P)").clicked() {
                            self.show_command_palette = true;
                        }
                        if ui.selectable_label(self.show_terminal, "🖥 Терминал").clicked() {
                            self.show_terminal = !self.show_terminal;
                        }
                        if ui.selectable_label(self.show_sidebar, "◧ анель").clicked() {
                            self.show_sidebar = !self.show_sidebar;
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::default().fill(p.status_bar_bg).inner_margin(egui::Margin::symmetric(10, 4)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let enabled_plugins = self.installed_plugins.iter().filter(|x| x.is_enabled).count();
                    ui.colored_label(p.secondary, format!("🧩 {enabled_plugins} плаг."));
                    ui.separator();
                    if ui.selectable_label(false, format!("🎨 {}", p.name)).clicked() {
                        self.show_command_palette = true;
                    }
                    for item in &self.status_contributions {
                        ui.separator();
                        ui.colored_label(p.primary, &item.text);
                    }
                    if let Some(idx) = self.active_doc_index() {
                        let doc = &self.open_docs[idx];
                        ui.separator();
                        ui.colored_label(
                            p.status_bar_fg,
                            format!(
                                "{} · {} стр. · {} симв.",
                                doc.language.label(),
                                doc.content.lines().count().max(1),
                                doc.content.chars().count()
                            ),
                        );
                    }
                    if let Some((msg, until)) = &self.status_banner {
                        if now_millis() <= *until {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.colored_label(p.success, msg);
                            });
                        }
                    }
                });
            });

        egui::SidePanel::left("activity_bar")
            .resizable(false)
            .exact_width(52.0)
            .frame(egui::Frame::default().fill(p.surface).inner_margin(egui::Margin::same(6)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let items = [
                        (SidebarView::Explorer, "📁", "роводник"),
                        (SidebarView::Plugins, "🧩", "Open VSX лагины"),
                        (SidebarView::Sandbox, "🛡", "есочница"),
                        (SidebarView::GitHub, "🐙", "GitHub"),
                        (SidebarView::Ai, "✨", "AI Suite (Gemini / Studio / Antigravity)"),
                    ];
                    for (view, icon, tip) in items {
                        let selected = self.show_sidebar && self.sidebar_view == view;
                        let resp = ui
                            .add_sized(
                                [38.0, 38.0],
                                egui::Button::new(egui::RichText::new(icon).size(18.0))
                                    .fill(if selected { p.surface_high } else { egui::Color32::TRANSPARENT }),
                            )
                            .on_hover_text(tip);
                        if resp.clicked() {
                            if selected {
                                self.show_sidebar = false;
                            } else {
                                self.sidebar_view = view;
                                self.show_sidebar = true;
                            }
                        }
                        ui.add_space(4.0);
                    }
                });
            });

        if self.show_sidebar {
            egui::SidePanel::left("sidebar_panel")
                .default_width(310.0)
                .width_range(220.0..=520.0)
                .frame(egui::Frame::default().fill(p.surface_variant).inner_margin(egui::Margin::same(10)))
                .show(ctx, |ui| match self.sidebar_view {
                    SidebarView::Explorer => self.ui_explorer(ui),
                    SidebarView::Plugins => self.ui_plugins(ui, ctx),
                    SidebarView::Sandbox => self.ui_sandbox(ui),
                    SidebarView::GitHub => self.ui_github(ui, ctx),
                    SidebarView::Ai => self.ui_ai(ui, ctx),
                });
        }

        if self.show_terminal {
            egui::TopBottomPanel::bottom("terminal_panel")
                .resizable(true)
                .default_height(210.0)
                .min_height(120.0)
                .frame(egui::Frame::default().fill(p.background).inner_margin(egui::Margin::same(8)))
                .show(ctx, |ui| self.ui_terminal(ui, ctx));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(p.background).inner_margin(egui::Margin::same(0)))
            .show(ctx, |ui| self.ui_editor(ui));

        self.ui_modals(ctx);
    }
}

impl RustCodeApp {
    fn ui_explorer(&mut self, ui: &mut egui::Ui) {
        let p = self.active_palette.clone();
        ui.horizontal(|ui| {
            ui.heading("роводник");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("↻").on_hover_text("бновить").clicked() {
                    self.refresh_file_tree();
                }
                if ui.button("📁+").on_hover_text("овая папка").clicked() {
                    self.create_entry_modal = Some(true);
                    self.create_entry_path = "src/models".to_string();
                }
                if ui.button("📄+").on_hover_text("овый файл").clicked() {
                    self.create_entry_modal = Some(false);
                    self.create_entry_path = "src/utils.rs".to_string();
                }
            });
        });

        let current_ws = self.config.active_workspace.clone();
        let mut switch_to = None;
        egui::ComboBox::from_id_salt("ws_combo")
            .selected_text(&current_ws)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for ws in &self.workspaces {
                    if ui.selectable_label(ws == &current_ws, ws).clicked() {
                        switch_to = Some(ws.clone());
                    }
                }
            });
        if let Some(ws) = switch_to {
            self.switch_workspace(ws);
        }
        ui.separator();

        let mut open_req = None;
        let mut del_req = None;
        let mut ren_req = None;
        let active_path = self.active_doc_path.clone();

        egui::ScrollArea::vertical().show(ui, |ui| {
            for node in &self.file_tree {
                ui.horizontal(|ui| {
                    ui.add_space((node.depth as f32) * 14.0);
                    let is_active = active_path.as_deref() == Some(&node.relative_path);
                    let label = if node.is_directory {
                        format!("📁 {}", node.name)
                    } else {
                        let lang = CodeLanguage::from_file_name(&node.name);
                        format!("[{}] {}", lang.badge(), node.name)
                    };
                    let resp = ui.selectable_label(
                        is_active,
                        egui::RichText::new(label).color(if is_active { p.primary } else { p.text_primary }),
                    );
                    if resp.clicked() && !node.is_directory {
                        open_req = Some(node.relative_path.clone());
                    }
                    resp.context_menu(|ui| {
                        if ui.button("ереименовать").clicked() {
                            ren_req = Some((node.relative_path.clone(), node.name.clone()));
                            ui.close_menu();
                        }
                        if ui.button("далить").clicked() {
                            del_req = Some(node.relative_path.clone());
                            ui.close_menu();
                        }
                    });
                });
            }
        });

        if let Some(path) = open_req {
            self.open_file(&path);
        }
        if let Some((old_p, name)) = ren_req {
            self.rename_modal = Some((old_p, name));
        }
        if let Some(del_p) = del_req {
            let dir = self.current_workspace_dir();
            if self.wm.delete_entry(&dir, &del_p).is_ok() {
                self.open_docs.retain(|d| d.relative_path != del_p);
                if self.active_doc_path.as_deref() == Some(&del_p) {
                    self.active_doc_path = self.open_docs.last().map(|d| d.relative_path.clone());
                }
                self.refresh_file_tree();
                self.set_banner(format!("далено: {del_p}"));
            }
        }
    }

    fn ui_editor(&mut self, ui: &mut egui::Ui) {
        let p = self.active_palette.clone();

        egui::Frame::default()
            .fill(p.surface)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut select_path = None;
                        let mut close_path = None;
                        for doc in &self.open_docs {
                            let is_active = self.active_doc_path.as_deref() == Some(&doc.relative_path);
                            let dirty_mark = if doc.is_dirty() { " ●" } else { "" };
                            let text = format!("[{}] {}{}", doc.language.badge(), doc.name, dirty_mark);
                            if ui.selectable_label(is_active, text).clicked() {
                                select_path = Some(doc.relative_path.clone());
                            }
                            if ui.small_button("×").clicked() {
                                close_path = Some(doc.relative_path.clone());
                            }
                            ui.separator();
                        }
                        if let Some(sp) = select_path {
                            self.active_doc_path = Some(sp);
                        }
                        if let Some(cp) = close_path {
                            self.open_docs.retain(|d| d.relative_path != cp);
                            if self.active_doc_path.as_deref() == Some(&cp) {
                                self.active_doc_path = self.open_docs.last().map(|d| d.relative_path.clone());
                            }
                        }
                    });
                });
            });

        let Some(idx) = self.active_doc_index() else {
            ui.centered_and_justified(|ui| {
                ui.label("айл не открыт. ыберите файл в проводнике слева.");
            });
            return;
        };

        egui::Frame::default()
            .fill(p.surface_variant)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("💾 Сохранить (Ctrl+S)").clicked() {
                        self.save_active_doc();
                    }
                    let doc = &mut self.open_docs[idx];
                    if ui.add_enabled(!doc.undo_stack.is_empty(), egui::Button::new("↶ Undo")).clicked() {
                        if let Some(prev) = doc.undo_stack.pop() {
                            doc.redo_stack.push(doc.content.clone());
                            doc.content = prev;
                        }
                    }
                    if ui.add_enabled(!doc.redo_stack.is_empty(), egui::Button::new("↷ Redo")).clicked() {
                        if let Some(next) = doc.redo_stack.pop() {
                            doc.undo_stack.push(doc.content.clone());
                            doc.content = next;
                        }
                    }
                    if ui.selectable_label(self.show_search_bar, "🔍 оиск").clicked() {
                        self.show_search_bar = !self.show_search_bar;
                    }
                    if ui.button("✨ ормат (trim)").clicked() {
                        let formatted = doc
                            .content
                            .lines()
                            .map(|l| l.trim_end())
                            .collect::<Vec<_>>()
                            .join("\n")
                            + "\n";
                        doc.undo_stack.push(doc.content.clone());
                        doc.content = formatted;
                    }
                    if ui.selectable_label(self.config.word_wrap, "↩ еренос").clicked() {
                        self.config.word_wrap = !self.config.word_wrap;
                        save_config(&self.config);
                    }
                    if ui.small_button("A-").clicked() {
                        self.config.font_size = (self.config.font_size - 1.0).max(10.0);
                        save_config(&self.config);
                    }
                    ui.label(format!("{:.0}", self.config.font_size));
                    if ui.small_button("A+").clicked() {
                        self.config.font_size = (self.config.font_size + 1.0).min(24.0);
                        save_config(&self.config);
                    }
                    if ui.selectable_label(self.show_snippets_bar, "📎 Сниппеты").clicked() {
                        self.show_snippets_bar = !self.show_snippets_bar;
                    }
                    let has_gh = self.github_user.is_some()
                        && (doc.remote_repo_full_name.is_some()
                            || self.linked_repos.contains_key(&doc.workspace_name));
                    if has_gh && ui.button("☁ Push GitHub").clicked() {
                        self.commit_msg_dialog = Some(format!("Update {} via RustCode", doc.name));
                    }
                });
            });

        if self.show_search_bar {
            egui::Frame::default()
                .fill(p.surface_high)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("айти:");
                        ui.text_edit_singleline(&mut self.search_query);
                        ui.label("аменить:");
                        ui.text_edit_singleline(&mut self.replace_query);
                        if ui.button("аменить всё").clicked() && !self.search_query.is_empty() {
                            let doc = &mut self.open_docs[idx];
                            let count = doc.content.matches(&self.search_query).count();
                            if count > 0 {
                                doc.undo_stack.push(doc.content.clone());
                                doc.content = doc.content.replace(&self.search_query, &self.replace_query);
                                self.set_banner(format!("аменено вхождений: {count}"));
                            }
                        }
                    });
                });
        }

        if self.show_snippets_bar {
            egui::Frame::default()
                .fill(p.surface)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let lang_id = self.open_docs[idx].language.id();
                            let mut insert_body = None;
                            for sn in &self.plugin_snippets {
                                if sn.language.eq_ignore_ascii_case(lang_id) || sn.plugin_id != "builtin" {
                                    if ui.button(format!("{} · {}", sn.prefix, sn.description)).clicked() {
                                        insert_body = Some(sn.body.clone());
                                    }
                                }
                            }
                            if let Some(body) = insert_body {
                                let doc = &mut self.open_docs[idx];
                                doc.undo_stack.push(doc.content.clone());
                                if !doc.content.ends_with('\n') && !doc.content.is_empty() {
                                    doc.content.push('\n');
                                }
                                doc.content.push_str(&body);
                            }
                        });
                    });
                });
        }

        let font_size = self.config.font_size;
        let word_wrap = self.config.word_wrap;
        let show_lines = self.config.show_line_numbers;
        let lang = self.open_docs[idx].language;
        let mut prev_content = self.open_docs[idx].content.clone();

        egui::ScrollArea::both()
            .id_salt("code_scroll")
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if show_lines {
                        let line_count = prev_content.lines().count().max(1);
                        let nums: String = (1..=line_count)
                            .map(|n| format!("{n:>4}\n"))
                            .collect();
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(nums)
                                    .font(egui::FontId::monospace(font_size))
                                    .color(p.gutter_text),
                            )
                            .selectable(false),
                        );
                        ui.separator();
                    }

                    let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                        let mut job = syntax::highlight_to_layout_job(text.as_str(), lang, &p, font_size);
                        job.wrap.max_width = if word_wrap { wrap_width } else { f32::INFINITY };
                        ui.fonts(|f| f.layout_job(job))
                    };

                    let doc = &mut self.open_docs[idx];
                    let resp = ui.add_sized(
                        ui.available_size(),
                        egui::TextEdit::multiline(&mut doc.content)
                            .font(egui::FontId::monospace(font_size))
                            .code_editor()
                            .frame(false)
                            .desired_width(f32::INFINITY)
                            .layouter(&mut layouter),
                    );
                    if resp.changed() && doc.content != prev_content {
                        if doc.undo_stack.len() >= 40 {
                            doc.undo_stack.remove(0);
                        }
                        doc.undo_stack.push(std::mem::take(&mut prev_content));
                        doc.redo_stack.clear();
                    }
                });
            });
    }

    fn ui_terminal(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.active_palette.clone();
        ui.horizontal(|ui| {
            ui.colored_label(p.secondary, egui::RichText::new("🖥 Терминал ").strong());
            ui.label(
                egui::RichText::new(self.terminal_dir.to_string_lossy().as_ref())
                    .small()
                    .color(p.text_muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("чистить").clicked() {
                    self.terminal_lines.clear();
                }
                for quick in ["help", "rustc --version", "cargo check", "cargo run", "open gemini"] {
                    if ui.small_button(quick).clicked() {
                        self.execute_terminal(quick.to_string(), ctx);
                    }
                }
            });
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("term_scroll")
            .stick_to_bottom(true)
            .max_height((ui.available_height() - 34.0).max(40.0))
            .show(ui, |ui| {
                for line in &self.terminal_lines {
                    let default_c = match line.stream {
                        TerminalStream::Command => p.primary,
                        TerminalStream::Stdout => p.text_primary,
                        TerminalStream::Stderr => p.error,
                        TerminalStream::System => p.secondary,
                    };
                    let job = terminal::ansi_to_layout_job(&line.text, default_c, p, 12.5);
                    ui.label(job);
                }
            });

        ui.horizontal(|ui| {
            ui.colored_label(p.primary, "$");
            let resp = ui.add_sized(
                [ui.available_width() - 90.0, 24.0],
                egui::TextEdit::singleline(&mut self.terminal_input)
                    .font(egui::FontId::monospace(13.0))
                    .hint_text("ведите команду (cargo run, dir, open gemini…)"),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("ыполнить").clicked() || enter) && !self.terminal_input.trim().is_empty() {
                let cmd = std::mem::take(&mut self.terminal_input);
                self.execute_terminal(cmd, ctx);
                resp.request_focus();
            }
        });
    }

    fn ui_plugins(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.active_palette.clone();
        ui.heading("лагины Open VSX и Темы");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.marketplace_query);
            if ui.button("оиск").clicked() {
                self.search_marketplace(None, ctx);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (lbl, q, cat) in [
                ("Темы", "theme", Some("Themes")),
                ("Dracula", "dracula", Some("Themes")),
                ("Tokyo Night", "tokyo night", Some("Themes")),
                ("Rust", "rust", None),
            ] {
                if ui.small_button(lbl).clicked() {
                    self.marketplace_query = q.to_string();
                    self.search_marketplace(cat.map(str::to_string), ctx);
                }
            }
        });

        ui.separator();
        ui.label(egui::RichText::new("ктивная тема IDE:").strong());
        ui.horizontal_wrapped(|ui| {
            let mut apply_id = None;
            for pal in &self.available_palettes {
                let sel = pal.id == self.config.active_theme_id;
                if ui.selectable_label(sel, &pal.name).clicked() {
                    apply_id = Some(pal.id.clone());
                }
            }
            if let Some(id) = apply_id {
                self.apply_theme(&id, ctx);
            }
        });

        ui.separator();
        if self.is_searching_marketplace || self.is_installing_plugin {
            ui.spinner();
        }
        if let Some(err) = &self.marketplace_error {
            ui.colored_label(p.error, err);
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(egui::RichText::new(format!("становленные ({}):", self.installed_plugins.len())).strong());
            let mut toggle_idx = None;
            let mut remove_id = None;
            for (idx, pl) in self.installed_plugins.iter().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&pl.display_name).strong());
                        ui.label(format!("v{}", pl.version));
                        if ui.button(if pl.is_enabled { "ыкл" } else { "кл" }).clicked() {
                            toggle_idx = Some(idx);
                        }
                        if ui.button("🗑").clicked() {
                            remove_id = Some(pl.id.clone());
                        }
                    });
                    ui.label(
                        egui::RichText::new(format!(
                            "SHA-256: {}… · Тем: {} · аблокир. bin: {}",
                            &pl.sha256_hash[..12.min(pl.sha256_hash.len())],
                            pl.theme_names.len(),
                            pl.skipped_executables_count
                        ))
                        .small()
                        .color(p.text_muted),
                    );
                });
            }
            if let Some(idx) = toggle_idx {
                self.installed_plugins[idx].is_enabled = !self.installed_plugins[idx].is_enabled;
                plugins::save_installed_plugins(&self.installed_plugins);
                self.rebuild_plugin_contributions(ctx);
            }
            if let Some(id) = remove_id {
                if let Some(pl) = self.installed_plugins.iter().find(|x| x.id == id) {
                    let _ = fs::remove_dir_all(&pl.install_dir);
                }
                self.installed_plugins.retain(|x| x.id != id);
                plugins::save_installed_plugins(&self.installed_plugins);
                self.rebuild_plugin_contributions(ctx);
            }

            ui.separator();
            ui.label(egui::RichText::new("аталог Open VSX:").strong());
            let installed_ids: std::collections::HashSet<_> =
                self.installed_plugins.iter().map(|x| x.id.as_str()).collect();
            let mut to_install = None;
            for ext in &self.marketplace_results {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&ext.display_name).strong());
                        ui.label(format!("v{}", ext.version));
                    });
                    ui.label(egui::RichText::new(&ext.description).small().color(p.text_secondary));
                    if installed_ids.contains(ext.id.as_str()) {
                        ui.colored_label(p.success, "✓ становлен");
                    } else if ext.download_url.is_some() && ui.button("Скачать .vsix").clicked() {
                        to_install = Some(ext.clone());
                    }
                });
            }
            if let Some(ext) = to_install {
                self.install_extension(ext, ctx);
            }
        });
    }

    fn ui_sandbox(&mut self, ui: &mut egui::Ui) {
        let p = self.active_palette.clone();
        ui.heading("есочница плагинов");
        ui.label("имиты: .vsix ≤ 25  · Zip-бомба ≤ 50  · ез .exe/.dll/.so/.bat");
        ui.separator();

        if !self.installed_plugins.is_empty() {
            let current_sel = self
                .selected_plugin_id
                .clone()
                .unwrap_or_else(|| self.installed_plugins[0].id.clone());
            self.selected_plugin_id = Some(current_sel.clone());

            if let Some(idx) = self.installed_plugins.iter().position(|x| x.id == current_sel) {
                ui.label(egui::RichText::new("рава выбранного плагина:").strong());
                let mut changed = false;
                for &cap in PluginCapability::all() {
                    if self.installed_plugins[idx].declared_capabilities.contains(&cap) {
                        let mut granted = self.installed_plugins[idx].granted_capabilities.contains(&cap);
                        if ui.checkbox(&mut granted, cap.title_ru()).changed() {
                            if granted {
                                self.installed_plugins[idx].granted_capabilities.insert(cap);
                            } else {
                                self.installed_plugins[idx].granted_capabilities.remove(&cap);
                            }
                            changed = true;
                        }
                    }
                }
                if changed {
                    plugins::save_installed_plugins(&self.installed_plugins);
                }
            }
        }

        ui.horizontal_wrapped(|ui| {
            if ui.button("Тест readDocument()").clicked() {
                let len = self.active_doc_index().map(|i| self.open_docs[i].content.len()).unwrap_or(0);
                self.add_audit("sandbox.probe", "INFO", "API_CALL", &format!("readDocument() -> {len} симв."));
            }
            if ui.button("Тест setStatusBar()").clicked() {
                self.status_contributions.retain(|c| c.id != "probe");
                self.status_contributions.push(StatusBarContribution {
                    id: "probe".to_string(),
                    plugin_id: "sandbox.probe".to_string(),
                    text: "🦀 Sandbox OK".to_string(),
                });
                self.add_audit("sandbox.probe", "SUCCESS", "API_CALL", "window.setStatusBarItem");
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("урнал IPC ({}):", self.audit_logs.len())).strong());
            if ui.small_button("чистить").clicked() {
                self.audit_logs.clear();
                plugins::save_audit_logs(&self.audit_logs);
            }
        });

        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in &self.audit_logs {
                let c = match entry.level.as_str() {
                    "SUCCESS" => p.success,
                    "WARNING" => p.warning,
                    "BLOCKED" | "ERROR" => p.error,
                    _ => p.secondary,
                };
                ui.colored_label(c, format!("[{}] {} · {}", entry.category, entry.plugin_id, entry.message));
            }
        });
    }

    fn ui_github(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.active_palette.clone();
        ui.heading("GitHub");
        if self.github_user.is_none() {
            ui.label("Personal Access Token (repo):");
            ui.add(egui::TextEdit::singleline(&mut self.github_token_input).password(true));
            if let Some(err) = &self.github_error {
                ui.colored_label(p.error, err);
            }
            if ui.button("одключиться").clicked() && !self.github_token_input.trim().is_empty() {
                let tok = self.github_token_input.clone();
                self.connect_github(tok, ctx);
            }
        } else if let Some(user) = self.github_user.clone() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("@{}", user.login)).strong());
                if ui.button("ыйти").clicked() {
                    self.github_user = None;
                    self.github_repos.clear();
                    self.config.github_token = None;
                    save_config(&self.config);
                }
            });
            ui.separator();
            if self.is_github_loading {
                ui.spinner();
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut import_repo = None;
                for repo in &self.github_repos {
                    ui.group(|ui| {
                        ui.label(egui::RichText::new(&repo.full_name).strong());
                        if let Some(d) = &repo.description {
                            ui.label(egui::RichText::new(d).small().color(p.text_secondary));
                        }
                        if ui.button("мпорт в проект").clicked() {
                            import_repo = Some(repo.clone());
                        }
                    });
                }
                if let Some(repo) = import_repo {
                    if let Some(tok) = self.config.github_token.clone() {
                        self.is_github_loading = true;
                        let tx = self.bg_tx.clone();
                        let ctx_c = ctx.clone();
                        let wm = WorkspaceManager::new();
                        thread::spawn(move || {
                            let res = github::import_repo_to_workspace(&tok, &repo, &wm)
                                .map(|(ws, cnt)| (ws, repo.full_name, repo.default_branch, cnt));
                            let _ = tx.send(BgEvent::GitHubImported(res));
                            ctx_c.request_repaint();
                        });
                    }
                }
            });
        }
    }

    fn ui_ai(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.active_palette.clone();
        ui.horizontal(|ui| {
            ui.heading("AI Suite");
            if ui.button("🔑 API-ключ").clicked() {
                self.show_api_key_dialog = true;
            }
        });
        ui.horizontal(|ui| {
            for mode in [AiMode::Gemini, AiMode::AiStudio, AiMode::Antigravity] {
                if ui.selectable_label(self.ai_mode == mode, mode.label()).clicked() {
                    self.ai_mode = mode;
                }
            }
        });
        ui.checkbox(&mut self.ai_attach_active_file, "рикреплять активный файл");
        if self.is_ai_busy {
            ui.spinner();
        }
        if let Some(err) = &self.ai_error {
            ui.colored_label(p.error, err);
        }
        ui.separator();

        match self.ai_mode {
            AiMode::Gemini => {
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 95.0).max(80.0))
                    .show(ui, |ui| {
                        let mut insert_text = None;
                        for msg in &self.ai_messages {
                            ui.group(|ui| {
                                let role = if msg.is_user { "ы:" } else { "Gemini:" };
                                ui.colored_label(if msg.is_user { p.primary } else { p.secondary }, role);
                                ui.label(&msg.text);
                                if !msg.is_user && !msg.is_error && msg.text.contains("```") {
                                    if ui.small_button("ставить код в редактор").clicked() {
                                        insert_text = Some(msg.text.clone());
                                    }
                                }
                            });
                        }
                        if let Some(md) = insert_text {
                            if let Some(idx) = self.active_doc_index() {
                                let code = ai::extract_first_code_block(&md).unwrap_or(md);
                                let doc = &mut self.open_docs[idx];
                                doc.undo_stack.push(doc.content.clone());
                                doc.content.push_str("\n\n");
                                doc.content.push_str(&code);
                            }
                        }
                    });
                ui.text_edit_multiline(&mut self.ai_chat_input);
                if ui.button("тправить").clicked() && !self.ai_chat_input.trim().is_empty() && !self.is_ai_busy {
                    let prompt = std::mem::take(&mut self.ai_chat_input);
                    self.ai_messages.push(AiChatMessage {
                        is_user: true,
                        text: prompt.clone(),
                        is_error: false,
                    });
                    self.is_ai_busy = true;
                    let key = self.config.gemini_api_key.clone().unwrap_or_default();
                    let base = self.config.gemini_base_url.clone();
                    let hist = self.ai_messages.clone();
                    let file_ctx = if self.ai_attach_active_file {
                        self.active_doc_index().map(|i| {
                            let d = &self.open_docs[i];
                            format!("айл {}:\n```\n{}\n```", d.relative_path, d.content)
                        })
                    } else {
                        None
                    };
                    let tx = self.bg_tx.clone();
                    let ctx_c = ctx.clone();
                    thread::spawn(move || {
                        let res = ai::send_gemini_chat(&key, &base, &hist, &prompt, file_ctx.as_deref());
                        let _ = tx.send(BgEvent::GeminiReply(res));
                        ctx_c.request_repaint();
                    });
                }
            }
            AiMode::AiStudio => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label("Системная инструкция:");
                    ui.text_edit_multiline(&mut self.ai_studio_system);
                    ui.checkbox(&mut self.ai_studio_fast, "ыстрая модель (Flash)");
                    ui.add(egui::Slider::new(&mut self.ai_studio_temp, 0.0..=1.6).text("Temperature"));
                    ui.label("ромпт:");
                    ui.text_edit_multiline(&mut self.ai_studio_prompt);
                    if ui.button("апустить AI Studio").clicked() && !self.is_ai_busy {
                        self.is_ai_busy = true;
                        self.ai_error = None;
                        let key = self.config.gemini_api_key.clone().unwrap_or_default();
                        let base = self.config.gemini_base_url.clone();
                        let sys = self.ai_studio_system.clone();
                        let pr = self.ai_studio_prompt.clone();
                        let temp = self.ai_studio_temp;
                        let fast = self.ai_studio_fast;
                        let tx = self.bg_tx.clone();
                        let ctx_c = ctx.clone();
                        thread::spawn(move || {
                            let res = ai::run_ai_studio(&key, &base, &sys, &pr, temp, fast);
                            let _ = tx.send(BgEvent::AiStudioOutput(res));
                            ctx_c.request_repaint();
                        });
                    }
                    if !self.ai_studio_output.is_empty() {
                        ui.separator();
                        ui.label(&self.ai_studio_output);
                    }
                });
            }
            AiMode::Antigravity => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label("ель для агента:");
                    ui.text_edit_multiline(&mut self.antigravity_goal);
                    if ui.button("остроить план и код").clicked() && !self.is_ai_busy {
                        self.is_ai_busy = true;
                        self.ai_error = None;
                        let key = self.config.gemini_api_key.clone().unwrap_or_default();
                        let base = self.config.gemini_base_url.clone();
                        let goal = self.antigravity_goal.clone();
                        let tree_sum: String = self
                            .file_tree
                            .iter()
                            .map(|n| n.relative_path.as_str())
                            .collect::<Vec<_>>()
                            .join("\n");
                        let (af_name, af_body) = match self.active_doc_index() {
                            Some(i) => (
                                Some(self.open_docs[i].relative_path.clone()),
                                Some(self.open_docs[i].content.clone()),
                            ),
                            None => (None, None),
                        };
                        let tx = self.bg_tx.clone();
                        let ctx_c = ctx.clone();
                        thread::spawn(move || {
                            let res = ai::run_antigravity_agent(
                                &key,
                                &base,
                                &goal,
                                &tree_sum,
                                af_name.as_deref(),
                                af_body.as_deref(),
                            );
                            let _ = tx.send(BgEvent::AntigravityDone(res));
                            ctx_c.request_repaint();
                        });
                    }
                    if let Some(plan) = &mut self.antigravity_plan {
                        ui.separator();
                        ui.label(egui::RichText::new(&plan.summary).strong());
                        let mut apply_idx = None;
                        for (i, ch) in plan.changes.iter().enumerate() {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new(&ch.path).strong());
                                ui.label(&ch.summary);
                                if ch.applied {
                                    ui.colored_label(p.success, "✓ рименено");
                                } else if ui.button("рименить").clicked() {
                                    apply_idx = Some(i);
                                }
                            });
                        }
                        if let Some(i) = apply_idx {
                            let dir = self.wm.workspace_dir(&self.config.active_workspace, &self.config.external_workspaces);
                            let ch = &mut plan.changes[i];
                            if self.wm.write_file(&dir, &ch.path, &ch.content).is_ok() {
                                ch.applied = true;
                                let path = ch.path.clone();
                                self.refresh_file_tree();
                                self.open_file(&path);
                                self.set_banner(format!("рименено: {path}"));
                            }
                        }
                    }
                });
            }
        }
    }

    fn ui_modals(&mut self, ctx: &egui::Context) {
        if self.show_command_palette {
            egui::Window::new("алитра команд")
                .collapsible(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 48.0])
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut self.command_palette_query);
                    ui.separator();
                    let q = self.command_palette_query.to_ascii_lowercase();
                    let cmds = self.plugin_commands.clone();
                    let mut chosen = None;
                    for cmd in &cmds {
                        if q.is_empty()
                            || cmd.title.to_ascii_lowercase().contains(&q)
                            || cmd.category.to_ascii_lowercase().contains(&q)
                        {
                            if ui.button(format!("[{}] {}", cmd.category, cmd.title)).clicked() {
                                chosen = Some(cmd.clone());
                            }
                        }
                    }
                    if let Some(c) = chosen {
                        self.execute_command(&c, ctx);
                    }
                    if ui.button("акрыть").clicked() {
                        self.show_command_palette = false;
                    }
                });
        }

        if let Some(is_dir) = self.create_entry_modal {
            egui::Window::new(if is_dir { "овая папка" } else { "овый файл" })
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut self.create_entry_path);
                    ui.horizontal(|ui| {
                        if ui.button("Создать").clicked() {
                            let dir = self.current_workspace_dir();
                            let path = self.create_entry_path.clone();
                            match self.wm.create_entry(&dir, &path, is_dir) {
                                Ok(()) => {
                                    self.refresh_file_tree();
                                    if !is_dir {
                                        self.open_file(&path);
                                    }
                                    self.create_entry_modal = None;
                                }
                                Err(e) => self.set_banner(e),
                            }
                        }
                        if ui.button("тмена").clicked() {
                            self.create_entry_modal = None;
                        }
                    });
                });
        }

        if let Some((old_path, mut new_name)) = self.rename_modal.take() {
            let mut keep_open = true;
            egui::Window::new("ереименовать")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut new_name);
                    ui.horizontal(|ui| {
                        if ui.button("Сохранить").clicked() {
                            let dir = self.current_workspace_dir();
                            if self.wm.rename_entry(&dir, &old_path, &new_name).is_ok() {
                                self.refresh_file_tree();
                            }
                            keep_open = false;
                        }
                        if ui.button("тмена").clicked() {
                            keep_open = false;
                        }
                    });
                });
            if keep_open {
                self.rename_modal = Some((old_path, new_name));
            }
        }

        if self.show_api_key_dialog {
            egui::Window::new("API-ключ Gemini")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Google AI Studio API Key:");
                    ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true));
                    ui.label("HTTPS-прокси (необязательно):");
                    ui.text_edit_singleline(&mut self.api_base_url_input);
                    ui.horizontal(|ui| {
                        if ui.button("Сохранить").clicked() {
                            if let Some(norm) = ai::validate_custom_base_url(&self.api_base_url_input) {
                                if !self.api_key_input.trim().is_empty() {
                                    self.config.gemini_api_key = Some(self.api_key_input.trim().to_string());
                                }
                                self.config.gemini_base_url = norm;
                                save_config(&self.config);
                                self.show_api_key_dialog = false;
                                self.set_banner("астройки Gemini сохранены");
                            } else {
                                self.set_banner("екорректный HTTPS-URL прокси");
                            }
                        }
                        if ui.button("тмена").clicked() {
                            self.show_api_key_dialog = false;
                        }
                    });
                });
        }

        if let Some(mut msg) = self.commit_msg_dialog.take() {
            let mut keep_open = true;
            egui::Window::new("тправить в GitHub")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut msg);
                    ui.horizontal(|ui| {
                        if ui.button("Commit & Push").clicked() {
                            if let (Some(idx), Some(tok)) = (self.active_doc_index(), self.config.github_token.clone()) {
                                let doc = &self.open_docs[idx];
                                let repo = doc
                                    .remote_repo_full_name
                                    .clone()
                                    .or_else(|| self.linked_repos.get(&doc.workspace_name).map(|x| x.0.clone()));
                                let branch = doc
                                    .remote_branch
                                    .clone()
                                    .or_else(|| self.linked_repos.get(&doc.workspace_name).map(|x| x.1.clone()))
                                    .unwrap_or_else(|| "main".to_string());
                                if let Some(repo_full) = repo {
                                    let rel = doc.relative_path.clone();
                                    let body = doc.content.clone();
                                    let m = msg.clone();
                                    let tx = self.bg_tx.clone();
                                    let ctx_c = ctx.clone();
                                    thread::spawn(move || {
                                        let res = github::push_file(&tok, &repo_full, &branch, &rel, &body, &m)
                                            .map(|_| format!("тправлено в {repo_full} ({branch})"));
                                        let _ = tx.send(BgEvent::GitHubPushed(res));
                                        ctx_c.request_repaint();
                                    });
                                }
                            }
                            keep_open = false;
                        }
                        if ui.button("тмена").clicked() {
                            keep_open = false;
                        }
                    });
                });
            if keep_open {
                self.commit_msg_dialog = Some(msg);
            }
        }
    }
}

fn load_config() -> AppConfig {
    let path = app_data_root().join("config.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(cfg: &AppConfig) {
    let path = app_data_root().join("config.json");
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, s);
    }
}

fn default_rust_snippets() -> Vec<CodeSnippet> {
    vec![
        CodeSnippet {
            id: "builtin:fn".into(),
            plugin_id: "builtin".into(),
            language: "rust".into(),
            prefix: "fn".into(),
            description: "ункция Rust".into(),
            body: "pub fn name(arg: &str) -> Result<(), Box<dyn std::error::Error>> {\n    Ok(())\n}\n".into(),
        },
        CodeSnippet {
            id: "builtin:test".into(),
            plugin_id: "builtin".into(),
            language: "rust".into(),
            prefix: "test".into(),
            description: "Unit-тест".into(),
            body: "#[test]\nfn works() {\n    assert_eq!(2 + 2, 4);\n}\n".into(),
        },
    ]
}

fn built_in_commands() -> Vec<PluginCommand> {
    vec![
        PluginCommand { id: "ide.open_folder".into(), plugin_id: "ide".into(), title: "ткрыть папку Windows ".into(), category: "айл".into(), is_built_in: true },
        PluginCommand { id: "ide.save".into(), plugin_id: "ide".into(), title: "Сохранить файл (Ctrl+S)".into(), category: "айл".into(), is_built_in: true },
        PluginCommand { id: "ide.search".into(), plugin_id: "ide".into(), title: "оиск и замена".into(), category: "едактор".into(), is_built_in: true },
        PluginCommand { id: "ide.terminal".into(), plugin_id: "ide".into(), title: "оказать/скрыть терминал".into(), category: "ид".into(), is_built_in: true },
        PluginCommand { id: "ide.plugins".into(), plugin_id: "ide".into(), title: "лагины Open VSX".into(), category: "лагины".into(), is_built_in: true },
        PluginCommand { id: "ide.sandbox".into(), plugin_id: "ide".into(), title: "есочница и журнал IPC".into(), category: "лагины".into(), is_built_in: true },
        PluginCommand { id: "ide.github".into(), plugin_id: "ide".into(), title: "ккаунт и репозитории GitHub".into(), category: "GitHub".into(), is_built_in: true },
        PluginCommand { id: "ide.ai.gemini".into(), plugin_id: "ai".into(), title: "open Gemini".into(), category: "".into(), is_built_in: true },
        PluginCommand { id: "ide.ai.studio".into(), plugin_id: "ai".into(), title: "open AI Studio".into(), category: "".into(), is_built_in: true },
        PluginCommand { id: "ide.ai.antigravity".into(), plugin_id: "ai".into(), title: "open Antigravity".into(), category: "".into(), is_built_in: true },
        PluginCommand { id: "ide.theme.obsidian".into(), plugin_id: "ide".into(), title: "Тема: Rust Obsidian (Тёмная)".into(), category: "Тема".into(), is_built_in: true },
        PluginCommand { id: "ide.theme.paper".into(), plugin_id: "ide".into(), title: "Тема: Rust Paper (Светлая)".into(), category: "Тема".into(), is_built_in: true },
    ]
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustCode - Desktop IDE")
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "RustCode",
        options,
        Box::new(|cc| Ok(Box::new(RustCodeApp::new(cc)))),
    )
}