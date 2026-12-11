//! Schedules, workspaces, inspector, terminal, and composer completion.

use std::path::PathBuf;
use std::sync::mpsc;

use rune::{TextEdit, Tx};
use serde_json::json;

use super::types::*;

use super::App;

impl App {
    /// Pause or resume one scheduled task through the Host scheduler.
    pub fn set_schedule_active(&mut self, task: &str, active: bool, updated_at: Option<&str>) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        let patch = json!({ "active": active });
        self.schedule_action_request =
            Some(bridge.schedule_edit(task, "update", Some(patch), updated_at));
        self.schedule_busy = true;
    }

    /// Run one scheduled task now.
    pub fn run_schedule(&mut self, task: &str) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.schedule_action_request = Some(bridge.schedule_run(task));
        self.schedule_busy = true;
    }

    /// Delete one scheduled task.
    pub fn delete_schedule(&mut self, task: &str, updated_at: Option<&str>) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.schedule_action_request = Some(bridge.schedule_edit(task, "delete", None, updated_at));
        self.schedule_busy = true;
    }

    /// Open a new session in one Host workspace.
    pub fn start_in_workspace(&mut self, index: usize) {
        let Some(workspace) = self.workspaces.get(index).cloned() else {
            return;
        };
        self.start_in_directory(PathBuf::from(workspace.path));
    }

    /// Start a fresh session in an arbitrary directory.
    pub fn start_in_directory(&mut self, directory: PathBuf) {
        self.config.workspace = directory;
        self.new_session();
        self.session.workspace = self.config.workspace.display().to_string();
        self.pending_cwd = Some(self.session.workspace.clone());
        self.terminals.clear();
        self.terminal_active = 0;
        self.terminal_screen = None;
        self.terminal_error = None;
        self.view = View::Session;
        self.overlay = Overlay::None;
        self.inspector_root = None;
        self.files.clear();
        self.file_preview = None;
        self.selected_file = None;
        self.file_tree_expanded.clear();
        if self.inspector_open {
            self.refresh_inspector();
        }
    }

    /// Open the previewed workspace file in the desktop's default application.
    pub fn open_inspector_file(&mut self, relative: &str, tx: &mut Tx) {
        let Some(root) = &self.inspector_root else {
            self.notify(crate::t!("notify.workspace_tree_not_loaded"), tx);
            return;
        };
        let path = root.join(relative);
        match std::process::Command::new("xdg-open").arg(&path).spawn() {
            Ok(_) => {}
            Err(error) => self.notify(crate::t!("notify.error.could_not_open_the_file", error = error), tx),
        }
    }

    /// Save a copy of the previewed workspace file through the native save dialog.
    pub fn save_inspector_file_as(&mut self, relative: &str, tx: &mut Tx) {
        let Some(root) = &self.inspector_root else {
            self.notify(crate::t!("notify.workspace_tree_not_loaded"), tx);
            return;
        };
        let name = std::path::Path::new(relative)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("download");
        let output = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--save",
                "--confirm-overwrite",
                "--title=Save a copy",
            ])
            .arg(format!("--filename={name}"))
            .output();
        let target = match output {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
            Ok(_) => return,
            Err(error) => {
                self.notify(crate::t!("notify.error.could_not_open_the_save_dialog", error = error), tx);
                return;
            }
        };
        if target.is_empty() {
            return;
        }
        match std::fs::copy(root.join(relative), &target) {
            Ok(_) => self.notify(crate::t!("notify.saved_copy"), tx),
            Err(error) => self.notify(crate::t!("notify.error.could_not_save_the_file", error = error), tx),
        }
    }

    /// Pick files with the native chooser and copy them into the workspace.
    pub fn upload_files(&mut self, tx: &mut Tx) {
        if self.inspector_root.is_none() {
            self.notify(crate::t!("notify.workspace_tree_not_loaded"), tx);
            return;
        }
        let output = std::process::Command::new("zenity")
            .args(["--file-selection", "--multiple", "--title=Upload to workspace"])
            .output();
        let text = match output {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).into_owned(),
            Ok(_) => return,
            Err(error) => {
                self.notify(crate::t!("notify.error.could_not_open_the_file_chooser", error = error), tx);
                return;
            }
        };
        let sources: Vec<PathBuf> = text.lines().filter(|line| !line.trim().is_empty()).map(PathBuf::from).collect();
        self.start_workspace_upload(sources, tx);
    }

    /// Copy files dropped on the workspace tree into the workspace root.
    pub fn accept_dropped_workspace_paths(&mut self, paths: &[PathBuf], tx: &mut Tx) {
        let dropped = super::actions::classify_dropped_paths(paths);
        let mut sources = dropped.images;
        sources.extend(dropped.files);
        if !dropped.folders.is_empty() {
            self.notify(
                crate::t!("notify.ignored_folders", count = dropped.folders.len()),
                tx,
            );
        }
        self.start_workspace_upload(sources, tx);
    }

    /// Copy `sources` into the workspace root on the upload thread.
    pub fn start_workspace_upload(&mut self, sources: Vec<PathBuf>, tx: &mut Tx) {
        let Some(root) = self.inspector_root.clone() else {
            self.notify(crate::t!("notify.workspace_tree_not_loaded"), tx);
            return;
        };
        if sources.is_empty() {
            return;
        }
        let conflicts = crate::workspace_files::upload_conflicts(&root, &sources);
        if !conflicts.is_empty() {
            match crate::workspace_files::confirm_overwrite(&conflicts) {
                Ok(true) => {}
                Ok(false) => {
                    self.notify(crate::t!("notify.upload_cancelled"), tx);
                    return;
                }
                Err(error) => {
                    self.notify(error, tx);
                    return;
                }
            }
        }
        if self.inspector_rx.is_none() {
            let (tx_channel, rx) = mpsc::channel();
            self.inspector_tx = Some(tx_channel);
            self.inspector_rx = Some(rx);
        }
        let (Some(upload_tx), Some(wake)) = (self.inspector_tx.clone(), self.wake.clone()) else {
            self.notify(crate::t!("notify.panel_channel_not_ready"), tx);
            return;
        };
        self.inspector_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-workspace-upload".into())
            .spawn(move || {
                let result = crate::workspace_files::copy_uploads(&root, &sources);
                let _ = upload_tx.send(InspectorEvent::Uploaded { result });
                wake();
            });
    }

    /// Copy the previewed image to the clipboard, when an image is showing.
    pub fn copy_preview_image(&mut self, tx: &mut Tx) {
        let (Some(cache), Some(bytes)) = (self.image_cache.clone(), self.file_image.clone()) else {
            self.notify(crate::t!("notify.preview_image_first"), tx);
            return;
        };
        let image = cache.load(bytes);
        tx.copy_image(&image);
        self.notify(crate::t!("notify.copied_image"), tx);
    }

    /// Render the previewed document at full fidelity in the browser.
    pub fn render_inspector_file(&mut self, relative: &str, tx: &mut Tx) {
        use crate::workspace_files::RenderKind;
        let Some(root) = self.inspector_root.clone() else {
            self.notify(crate::t!("notify.workspace_tree_not_loaded"), tx);
            return;
        };
        let Some(kind) = crate::workspace_files::render_kind(std::path::Path::new(relative)) else {
            self.notify(crate::t!("notify.no_rendered_preview"), tx);
            return;
        };
        let target = match crate::workspace_files::render_source(&root, relative) {
            Ok(target) => target,
            Err(error) => {
                self.notify(error, tx);
                return;
            }
        };
        match kind {
            RenderKind::Direct => {
                self.open_browser_file(&target, vec![root.display().to_string()]);
            }
            RenderKind::Convert => {
                if self.inspector_rx.is_none() {
                    let (tx_channel, rx) = mpsc::channel();
                    self.inspector_tx = Some(tx_channel);
                    self.inspector_rx = Some(rx);
                }
                let (Some(convert_tx), Some(wake)) = (self.inspector_tx.clone(), self.wake.clone()) else {
                    self.notify(crate::t!("notify.panel_channel_not_ready"), tx);
                    return;
                };
                let _ = std::thread::Builder::new()
                    .name("dsh-render-preview".into())
                    .spawn(move || {
                        let result = crate::workspace_files::converted_pdf(&target);
                        let _ = convert_tx.send(InspectorEvent::Rendered { result });
                        wake();
                    });
            }
        }
    }

    /// Open the active workspace in the desktop file manager.
    pub fn open_workspace(&mut self, tx: &mut Tx) {
        let path = self.config.workspace.display().to_string();
        match std::process::Command::new("xdg-open").arg(&path).spawn() {
            Ok(_) => self.notify(crate::t!("notify.opened_workspace"), tx),
            Err(error) => self.notify(crate::t!("notify.error.could_not_open_the_workspace", error = error), tx),
        }
    }

    /// Open the rename dialog for one workspace.
    pub fn open_workspace_rename(&mut self, id: &str, title: &str, tx: &mut Tx) {
        self.workspace_rename_field = TextEdit::new(title);
        self.workspace_rename_target = Some(id.to_string());
        self.overlay = Overlay::RenameWorkspace { id: id.to_string() };
        tx.focus("rename-workspace", true);
    }

    /// Submit the workspace rename dialog.
    pub fn save_workspace_rename(&mut self, tx: &mut Tx) {
        let Some(id) = self.workspace_rename_target.clone() else {
            return;
        };
        let Some(home) = crate::history::home() else {
            self.notify(crate::t!("notify.harness_home_unavailable"), tx);
            return;
        };
        match crate::dsh_state::rename_workspace(&home, &id, &self.workspace_rename_field.text) {
            Ok(()) => {
                self.workspaces = crate::dsh_state::read_workspaces(&home);
                self.overlay = Overlay::None;
                self.notify(crate::t!("notify.workspace_renamed"), tx);
            }
            Err(error) => self.notify(crate::t!("notify.error.workspace", error = error), tx),
        }
    }

    /// Remove one workspace from the Host store.
    pub fn delete_workspace(&mut self, id: &str, tx: &mut Tx) {
        let Some(home) = crate::history::home() else {
            self.notify(crate::t!("notify.harness_home_unavailable"), tx);
            return;
        };
        match crate::dsh_state::delete_workspace(&home, id) {
            Ok(()) => {
                self.workspaces = crate::dsh_state::read_workspaces(&home);
                self.notify(crate::t!("notify.workspace_removed"), tx);
            }
            Err(error) => self.notify(crate::t!("notify.error.workspace", error = error), tx),
        }
    }

    /// Pick a directory with the native chooser and add it to the Host workspace store.
    pub fn add_workspace(&mut self, tx: &mut Tx) {
        let output = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Add workspace"])
            .output();
        let path = match output {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
            Ok(_) => return,
            Err(error) => {
                self.notify(crate::t!("notify.error.could_not_open_the_file_chooser", error = error), tx);
                return;
            }
        };
        if path.is_empty() {
            return;
        }
        let Some(home) = crate::history::home() else {
            self.notify(crate::t!("notify.harness_home_unavailable"), tx);
            return;
        };
        match crate::dsh_state::create_workspace(&home, std::path::Path::new(&path), "") {
            Ok(workspace) => {
                self.workspaces = crate::dsh_state::read_workspaces(&home);
                self.notify(crate::t!("notify.workspace_added", title = workspace.title), tx);
            }
            Err(error) => self.notify(crate::t!("notify.error.workspace", error = error), tx),
        }
    }

    /// Show the active session's review panel.
    pub fn open_review(&mut self) {
        self.view = View::Review;
    }

    /// Switch the inspector tab, starting the shell the first time Terminal opens.
    pub fn set_inspector_tab(&mut self, tab: InspectorTab) {
        self.inspector_tab = tab;
        if tab == InspectorTab::Terminal {
            self.ensure_terminal();
        }
    }

    /// Start the PTY shell for the session workspace when it is not running yet.
    pub fn ensure_terminal(&mut self) {
        if !self.terminals.is_empty() || self.terminal_screen.is_some() {
            return;
        }
        self.new_terminal();
    }

    /// Open one more PTY tab in the session workspace.
    pub fn new_terminal(&mut self) {
        let cwd = PathBuf::from(if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        });
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let wake_fn: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(move || wake());
        let shell = self.session_state.terminal_shell.trim().to_string();
        match crate::terminal::TerminalSession::spawn_configured(
            &cwd,
            (!shell.is_empty()).then_some(shell.as_str()),
            48,
            28,
            self.session_state.terminal_scrollback,
            wake_fn,
        ) {
            Ok(terminal) => {
                terminal.resize(48, 28);
                self.terminals.push(terminal);
                self.terminal_active = self.terminals.len() - 1;
                self.terminal_screen = None;
                self.terminal_error = None;
            }
            Err(error) => {
                self.terminal_error = Some(error);
            }
        }
    }

    /// Close one terminal tab and keep the active index in range.
    pub fn close_terminal(&mut self, index: usize) {
        if index >= self.terminals.len() {
            return;
        }
        self.terminals.remove(index);
        if index < self.terminal_active {
            self.terminal_active -= 1;
        } else if self.terminal_active >= self.terminals.len() {
            self.terminal_active = self.terminals.len().saturating_sub(1);
        }
    }

    /// Active terminal tab, when one is open.
    pub fn active_terminal(&self) -> Option<&crate::terminal::TerminalSession> {
        self.terminals.get(self.terminal_active)
    }

    /// Show or hide the right inspector.
    pub fn toggle_inspector(&mut self) {
        self.inspector_open = !self.inspector_open;
        if self.inspector_open {
            self.refresh_inspector();
        }
    }

    /// Read the workspace tree and git facts on a worker thread.
    pub fn refresh_inspector(&mut self) {
        if self.inspector_busy {
            return;
        }
        let root = PathBuf::from(if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        });
        let root = if root.as_os_str().is_empty() {
            self.config.workspace.clone()
        } else {
            root
        };
        if self.inspector_root.as_ref() == Some(&root) && !self.files.is_empty() {
            return;
        }
        if self.inspector_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.inspector_tx = Some(tx);
            self.inspector_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.inspector_tx.clone(), self.wake.clone()) else {
            return;
        };
        self.inspector_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-inspector-read".into())
            .spawn(move || {
                let files = crate::workspace_files::scan(&root, 2_000);
                let environment = crate::workspace_files::read_environment(&root);
                let _ = tx.send(InspectorEvent::Loaded {
                    root,
                    files,
                    environment,
                });
                wake();
            });
    }

    /// Open the Review view at one changed file.
    pub fn open_review_file(&mut self, path: &str) {
        if let Some(index) = self.session.review.files.iter().position(|file| file.path == path) {
            self.review_file = index;
        }
        self.review_tab = ReviewTab::Changes;
        self.view = View::Review;
    }

    /// Toggle one inspector folder between expanded and collapsed.
    ///
    /// Selection lands on the folder either way, so collapsing a folder
    /// that contains the selected file moves selection to the folder row
    /// and clears any preview through open_file.
    pub fn toggle_file_folder(&mut self, relative: &str) {
        if !self.files.iter().any(|file| file.dir && file.relative == relative) {
            return;
        }
        if !self.file_tree_expanded.remove(relative) {
            self.file_tree_expanded.insert(relative.to_string());
        }
        self.open_file(relative);
    }

    /// Select one workspace tree row and load its preview.
    ///
    /// Selection lands synchronously (a directory row selects and clears any
    /// preview); the bounded text or image read then runs on a worker thread
    /// and lands through InspectorEvent Preview, which the frame poll applies
    /// and marks the view changed. Callers that already hold a Tx (keyboard
    /// navigation) add tx.instant() so the selection paints in the same
    /// interaction.
    pub fn open_file(&mut self, relative: &str) {
        self.selected_file = Some(relative.to_string());
        self.file_preview = None;
        self.file_image = None;
        if self.files.iter().any(|file| file.dir && file.relative == relative) {
            return;
        }
        let Some(root) = self.inspector_root.clone() else {
            return;
        };
        let (Some(tx), Some(wake)) = (self.inspector_tx.clone(), self.wake.clone()) else {
            return;
        };
        let relative = relative.to_string();
        let _ = std::thread::Builder::new()
            .name("dsh-file-preview".into())
            .spawn(move || {
                let extension = std::path::Path::new(&relative)
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let image = matches!(
                    extension.as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "avif" | "svg"
                );
                let result = if image {
                    crate::workspace_files::read_image(&root, &relative, 20 * 1024 * 1024).map(
                        |bytes| {
                            let preview = crate::workspace_files::Preview {
                                text: String::new(),
                                bytes: bytes.len() as u64,
                                truncated: false,
                            };
                            (
                                preview,
                                Some(std::sync::Arc::from(bytes.into_boxed_slice())),
                            )
                        },
                    )
                } else {
                    crate::workspace_files::read_preview(&root, &relative, 64 * 1024)
                        .map(|preview| (preview, None))
                };
                let _ = tx.send(InspectorEvent::Preview { relative, result });
                wake();
            });
    }

    /// Open the selected file in a text editor overlay.
    pub fn open_file_editor(&mut self, tx: &mut Tx) {
        let Some(preview) = &self.file_preview else {
            self.notify(crate::t!("notify.select_text_file_first"), tx);
            return;
        };
        if preview.truncated {
            self.notify(crate::t!("notify.truncated_preview_edit"), tx);
            return;
        }
        self.file_editor = TextEdit::new(&preview.text);
        self.file_editor_path = Some(preview.relative.clone());
        self.file_editor_root = self
            .inspector_root
            .clone()
            .or_else(|| Some(self.config.workspace.clone()));
        self.file_editor_error = None;
        self.overlay = Overlay::FileEditor;
        tx.focus("file-editor", true);
    }

    /// Save the file editor buffer into the workspace.
    pub fn save_file_editor(&mut self, tx: &mut Tx) {
        let (Some(relative), Some(root)) =
            (self.file_editor_path.clone(), self.file_editor_root.clone())
        else {
            return;
        };
        if let Err(error) =
            crate::workspace_files::write_file(&root, &relative, &self.file_editor.text)
        {
            self.file_editor_error = Some(error);
            return;
        }
        if let Some(preview) = &mut self.file_preview {
            preview.text = self.file_editor.text.clone();
        }
        self.notify(crate::t!("notify.saved_value", value = relative), tx);
        self.overlay = Overlay::None;
    }

    /// Put a workspace-reference marker in the composer and focus it for completion.
    pub fn compose_reference(&mut self, tx: &mut Tx) {
        let mut text = self.draft.text.clone();
        if text.chars().last().is_some_and(|c| !c.is_whitespace()) {
            text.push(' ');
        }
        text.push('@');
        self.draft = TextEdit::new(text);
        self.overlay = Overlay::None;
        self.refresh_inspector();
        tx.focus("composer", true);
    }

    /// Request the command inventory when the composer enters slash-command mode.
    pub fn on_composer_changed(&mut self) {
        let text = self.draft.text.trim_start();
        if text
            .split_whitespace()
            .last()
            .is_some_and(|token| token.starts_with('@') && token.len() > 1)
        {
            self.refresh_inspector();
            return;
        }
        if !text.starts_with('/') || text.contains(char::is_whitespace) {
            return;
        }
        if self.session.id.is_empty()
            || self.commands_request.is_some()
            || self.commands_session.as_deref() == Some(&self.session.id)
        {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.commands_request = Some(bridge.commands_list(&self.session.id));
        }
    }

    /// Complete a slash command from the popup.
    pub fn complete_command(&mut self, name: &str, tx: &mut Tx) {
        self.draft = TextEdit::new(format!("/{name} "));
        self.commands = Vec::new();
        tx.focus("composer", true);
    }

    /// Session-attributed paths in recency order: the selected file, then each
    /// turn's changed and presented files newest first, then reviewed files.
    pub fn recent_reference_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        let mut push = |path: &str| {
            if !path.is_empty() && !paths.iter().any(|seen| seen == path) {
                paths.push(path.to_string());
            }
        };
        if let Some(selected) = &self.selected_file {
            push(selected);
        }
        for turn in self.session.turns.iter().rev() {
            for path in turn.presented_files.iter().chain(turn.changed_files.iter()) {
                push(path);
            }
        }
        for file in &self.session.review.files {
            push(&file.path);
        }
        paths
    }

    /// Files matching the active `@` reference prefix.
    ///
    /// A bare `@` lists session-attributed recent paths first; a typed prefix
    /// ranks attributed paths, then name matches, then path substring matches.
    pub fn matching_files(&self) -> Vec<&crate::workspace_files::FileEntry> {
        let Some(token) = self.draft.text.split_whitespace().last() else {
            return Vec::new();
        };
        let Some(prefix) = token.strip_prefix('@') else {
            return Vec::new();
        };
        let recent = self.recent_reference_paths();
        let rank = |relative: &str| recent.iter().position(|path| path == relative).unwrap_or(usize::MAX);
        let lowered = prefix.to_lowercase();
        let mut matches: Vec<&crate::workspace_files::FileEntry> = self
            .files
            .iter()
            .filter(|file| !file.dir)
            .filter(|file| {
                prefix.is_empty()
                    || file.relative.to_lowercase().contains(&lowered)
                    || file.name.to_lowercase().starts_with(&lowered)
            })
            .collect();
        matches.sort_by_key(|file| (rank(&file.relative), !file.name.to_lowercase().starts_with(&lowered)));
        matches.truncate(8);
        matches
    }

    /// Replace the active `@` token with a workspace-relative path.
    pub fn complete_reference(&mut self, relative: &str, tx: &mut Tx) {
        let mut parts: Vec<String> = self
            .draft
            .text
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if let Some(last) = parts.last_mut()
            && last.starts_with('@') {
                *last = format!("@{relative}");
            }
        self.draft = TextEdit::new(format!("{} ", parts.join(" ")));
        let token = format!("@{relative}");
        if let Some(start) = self.draft.text.rfind(&token) {
            self.draft.replace_with_pill(start..start + token.len(), relative.to_string(), &token);
        }
        tx.focus("composer", true);
    }

    /// Commands matching the current slash prefix.
    pub fn matching_commands(&self) -> Vec<&crate::host_state::CommandInfo> {
        let text = self.draft.text.trim_start();
        let Some(prefix) = text.strip_prefix('/') else {
            return Vec::new();
        };
        if prefix.contains(char::is_whitespace) {
            return Vec::new();
        }
        self.commands
            .iter()
            .filter(|command| command.name.starts_with(prefix))
            .take(6)
            .collect()
    }

    /// Refresh feedback for the current session.
    pub fn request_feedback(&mut self) {
        if self.feedback_list_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.feedback_list_request = Some(bridge.feedback_list(&self.session.id));
        }
    }

    /// Load the Host skill inventory for the active workspace.
    pub fn request_skills(&mut self) {
        if self.skills_request.is_some() || self.skills.is_some() {
            return;
        }
        let cwd = if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        };
        if let Some(bridge) = &self.bridge {
            self.skills_request = Some(bridge.skills_list(&cwd));
        }
    }

    /// Drop the cached skill inventory and fetch it again.
    pub fn refresh_skills(&mut self) {
        self.skills = None;
        self.skills_request = None;
        self.request_skills();
    }

    /// Rate one assistant message, or remove the rating when it is already active.
    pub fn rate_message(&mut self, message_id: &str, rating: &str, tx: &mut Tx) {
        if self.bridge.is_none() {
            self.notify(crate::t!("notify.feedback_needs_runtime"), tx);
            return;
        }
        let existing = self.feedback.get(message_id);
        if existing.is_some_and(|item| item.rating == rating) {
            let version = existing.unwrap().version.clone();
            if let Some(bridge) = &self.bridge {
                self.feedback_action_request =
                    Some(bridge.feedback_delete(&self.session.id, message_id, &version));
            }
            return;
        }
        self.feedback_target = Some((message_id.to_string(), rating.to_string()));
        self.feedback_note = TextEdit::new("");
        self.feedback_category = None;
        self.overlay = Overlay::Feedback {
            rating: rating.to_string(),
        };
        tx.focus("feedback-note", true);
    }

    /// Save the pending rating, optionally with a note and category.
    pub fn submit_feedback(&mut self, details: bool) {
        let Some((message_id, rating)) = self.feedback_target.clone() else {
            return;
        };
        let note = if details {
            let note = self.feedback_note.text.trim().to_string();
            (!note.is_empty()).then_some(note)
        } else {
            None
        };
        let category = if details {
            self.feedback_category.clone()
        } else {
            None
        };
        let version = self
            .feedback
            .get(&message_id)
            .map(|item| item.version.clone());
        if let Some(bridge) = &self.bridge {
            self.feedback_action_request = Some(bridge.feedback_put(
                &self.session.id,
                &message_id,
                &rating,
                version.as_deref(),
                note.as_deref(),
                category.as_deref(),
            ));
        }
        self.overlay = Overlay::None;
    }
}
