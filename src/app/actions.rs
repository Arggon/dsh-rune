//! Navigation transitions (settings, extensions, activity, attach, and
//! view-name routing), attachments, plugin and market actions, and
//! diagnostics.

use std::collections::BTreeMap;
use std::sync::mpsc;

use rune::{TextEdit, Tx};
use serde_json::Value;

use crate::model::RunStatus;

use super::helpers::base64_encode;

use super::types::*;

use super::App;

impl App {
    pub fn open_settings(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.settings_pending_ns = None;
        self.overlay = Overlay::Settings;
    }

    pub fn open_attach_chooser(&mut self) {
        self.overlay = Overlay::AttachChooser;
    }

    /// Move the Activity drill-down to the given state.
    ///
    /// This is the one transition path for Activity selection. Selecting
    /// a step also lands on the Activity tab. Returning to the overview
    /// leaves the tab unchanged.
    pub fn set_activity_drill_down(&mut self, next: ActivityDrillDown) {
        self.activity_drill_down = next;
        if matches!(next, ActivityDrillDown::Step { .. }) {
            self.session_tab = SessionTab::Activity;
        }
    }

    pub fn open_extensions(&mut self, tab: ExtensionsTab) {
        self.view = View::Extensions;
        self.extensions_tab = tab;
        self.extensions_detail = None;
        self.extensions_bundle = None;
        self.bundle_error = None;
        if tab == ExtensionsTab::Installed {
            self.request_settings();
        }
        match tab {
            ExtensionsTab::Skills => self.request_skills(),
            ExtensionsTab::Connectors => self.request_official_connectors(),
            ExtensionsTab::Discover => self.request_market_indexes(),
            _ => {}
        }
    }

    /// Load the official connector catalog once when the tab opens.
    pub fn request_official_connectors(&mut self) {
        if self.official_connectors.is_some() || self.official_catalog_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.official_catalog_request = Some(bridge.connectors_catalog());
        }
    }
    /// Open a current or legacy view name.
    ///
    /// Legacy `plugin`, `plugins`, `discover`, `market`, `skill`, `skills`,
    /// `connectors`, `connector`, and `profile` names land on the matching
    /// Extensions tab. Returns false when the name is not a known view.
    pub fn open_view_name(&mut self, name: &str) -> bool {
        let Some((view, tab)) = View::from_legacy_name(name) else {
            return false;
        };
        match view {
            View::Extensions => {
                let tab = tab.unwrap_or(self.extensions_tab);
                self.open_extensions(tab);
            }
            _ => self.view = view,
        }
        true
    }

    /// Open the generated configuration form for one plugin.
    pub fn open_plugin_config(&mut self, id: &str, package: &str) {
        let owner = crate::settings_form::PluginOwner {
            id: id.to_string(),
            package: package.to_string(),
        };
        let namespaces = self.settings_namespaces.as_deref().map_or_else(Vec::new, |rows| {
            let (groups, _) = crate::settings_form::group_namespaces(
                rows,
                std::slice::from_ref(&owner),
            );
            groups.first().map_or_else(Vec::new, |group| group.namespaces.clone())
        });
        self.open_plugin_detail(id, package, namespaces);
        self.settings_pending_ns = Some(id.to_string());
        self.request_settings();
    }

    /// Open one plugin configuration detail inside Extensions > Installed.
    pub fn open_plugin_detail(&mut self, title: &str, description: &str, namespaces: Vec<String>) {
        self.view = View::Extensions;
        self.extensions_tab = ExtensionsTab::Installed;
        self.extensions_detail = Some(PluginDetail {
            title: title.to_string(),
            description: description.to_string(),
            namespaces,
        });
        self.overlay = Overlay::None;
        self.seed_settings_edits();
        self.request_settings();
    }

    /// Return from the plugin configuration detail to the Installed list.
    ///
    /// Draft edits stay in place, matching the old behavior of closing
    /// the settings dialog without saving; opening a detail re-seeds them.
    pub fn close_plugin_detail(&mut self) {
        self.extensions_detail = None;
    }

    /// Read one image path into a staged attachment.
    pub fn attach_image(&mut self, tx: &mut Tx) {
        let input = self.attachment_path.text.trim().to_string();
        if input.is_empty() {
            self.attachment_error = Some("Enter an image path".into());
            return;
        }
        let path = expand_home(&input);
        self.attach_image_path(&path, tx);
    }

    /// Pick one image with the native chooser and stage it.
    pub fn pick_attach_image(&mut self, tx: &mut Tx) {
        match pick_paths(true) {
            Ok(paths) if !paths.is_empty() => self.attach_image_path(&paths[0].clone(), tx),
            Ok(_) => {}
            Err(error) => self.attachment_error = Some(error),
        }
    }

    /// Stage one image file at `path`.
    pub fn attach_image_path(&mut self, path: &std::path::Path, tx: &mut Tx) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.attachment_error = Some(crate::t!("notify.error.could_not_read_the_image", error = error));
                return;
            }
        };
        match stage_image_bytes(path, &bytes) {
            Ok(image) => {
                self.attachments.push(StagedAttachment::Image(image));
                self.attachment_error = None;
                self.overlay = Overlay::None;
                self.notify(crate::t!("notify.image_attached"), tx);
                tx.focus("composer", true);
            }
            Err(error) => self.attachment_error = Some(error),
        }
    }

    /// Copy one workspace image file to the clipboard.
    pub fn copy_inspector_image(&mut self, relative: &str, tx: &mut Tx) {
        let Some(root) = self.inspector_root.clone() else {
            self.notify(crate::t!("notify.workspace_tree_not_loaded"), tx);
            return;
        };
        let Some(cache) = self.image_cache.clone() else {
            self.notify(crate::t!("notify.image_preview_not_ready"), tx);
            return;
        };
        match crate::workspace_files::read_image(&root, relative, 20 * 1024 * 1024) {
            Ok(bytes) => {
                let image = cache.load(bytes);
                tx.copy_image(&image);
                self.notify(crate::t!("notify.copied_image"), tx);
            }
            Err(error) => self.notify(error, tx),
        }
    }

    /// Stage files dropped on the composer: images inline, other files queued for upload.
    pub fn accept_dropped_paths(&mut self, paths: &[std::path::PathBuf], tx: &mut Tx) {
        let dropped = classify_dropped_paths(paths);
        for path in &dropped.images {
            self.attach_image_path(path, tx);
        }
        for path in &dropped.files {
            self.attach_file_path(path, tx);
        }
        if !dropped.folders.is_empty() {
            self.notify(
                crate::t!("notify.ignored_folders", count = dropped.folders.len()),
                tx,
            );
        }
    }

    /// Stage a pasted clipboard image by its PNG bytes.
    pub fn attach_pasted_image(&mut self, bytes: &[u8], tx: &mut Tx) {
        match stage_image_bytes(std::path::Path::new("pasted.png"), bytes) {
            Ok(image) => {
                self.attachments.push(StagedAttachment::Image(image));
                self.attachment_error = None;
                self.notify(crate::t!("notify.image_attached"), tx);
                tx.focus("composer", true);
            }
            Err(error) => self.attachment_error = Some(error),
        }
    }

    /// Take a clipboard paste with an image or files; decline plain text.
    ///
    /// Returns whether the paste was consumed, so the composer can let
    /// ordinary text pastes fall through to the default insertion.
    pub fn accept_pasted_content(&mut self, content: &rune::ClipboardContent, tx: &mut Tx) -> bool {
        if let Some(image) = content.image() {
            self.attach_pasted_image(image.png(), tx);
            return true;
        }
        if !content.files().is_empty() {
            let files = content.files().to_vec();
            self.accept_dropped_paths(&files, tx);
            return true;
        }
        false
    }

    /// Drop one staged attachment by position.
    pub fn remove_attachment(&mut self, index: usize, tx: &mut Tx) {
        if index < self.attachments.len() {
            self.attachments.remove(index);
        }
        tx.instant();
    }

    /// Upload one non-image file for the next prompt.
    pub fn attach_file(&mut self, tx: &mut Tx) {
        let input = self.attach_file_path.text.trim().to_string();
        if input.is_empty() {
            self.attach_file_error = Some("Enter a file path".into());
            return;
        }
        let path = expand_home(&input);
        self.attach_file_path(&path, tx);
    }

    /// Pick files with the native chooser and queue their uploads.
    pub fn pick_attach_files(&mut self, tx: &mut Tx) {
        match pick_paths(false) {
            Ok(paths) => {
                for path in &paths {
                    self.attach_file_path(path, tx);
                }
            }
            Err(error) => self.attach_file_error = Some(error),
        }
    }

    /// Queue one file at `path` for upload as a staged attachment.
    pub fn attach_file_path(&mut self, path: &std::path::Path, tx: &mut Tx) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.attach_file_error = Some(crate::t!("notify.error.could_not_read_the_file", error = error));
                return;
            }
        };
        if bytes.len() > 10 * 1024 * 1024 {
            self.attach_file_error = Some("Files must be 10 MiB or smaller".into());
            return;
        }
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("file").to_string();
        if self.session.id.is_empty() {
            self.session.id = crate::entry::mint_session_id();
            self.session.workspace = self.config.workspace.display().to_string();
            self.session.status = RunStatus::Idle;
        }
        if self.bridge.is_none() {
            self.attach_file_error = Some(crate::t!("notify.runtime_not_running").into());
            return;
        }
        self.file_upload_queue.push_back((name, base64_encode(&bytes)));
        self.attach_file_error = None;
        self.overlay = Overlay::None;
        self.notify(crate::t!("notify.uploading_file"), tx);
        self.start_next_file_upload();
    }

    /// Start the next queued file upload when none is in flight.
    pub(super) fn start_next_file_upload(&mut self) {
        if self.file_upload_request.is_some() {
            return;
        }
        let Some((name, data)) = self.file_upload_queue.pop_front() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.file_upload_request = Some(bridge.upload_file(&self.session.id, &name, &data));
            self.pending_file_name = Some(name);
        } else {
            self.file_upload_queue.push_front((name, data));
        }
    }

    /// Query the npm registry for the latest version of every installed plugin package.
    pub fn check_plugin_updates(&mut self) {
        if self.updates_busy {
            return;
        }
        let Some(profile) = &self.profile else {
            return;
        };
        let packages: Vec<String> = {
            let mut names: Vec<String> = profile
                .plugins
                .iter()
                .map(|plugin| plugin.package.clone())
                .filter(|package| package.starts_with('@'))
                .collect();
            names.sort();
            names.dedup();
            names
        };
        if packages.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.updates_rx = Some(rx);
        self.updates_busy = true;
        self.updates_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let payload = serde_json::to_string(&packages).unwrap_or_else(|_| "[]".into());
        let script = r#"const pkgs=JSON.parse(process.argv[1]); const out={}; let index=0;
async function worker(){ while(index<pkgs.length){ const name=pkgs[index++]; try { const response=await fetch(`https://registry.npmjs.org/${encodeURIComponent(name)}/latest`,{signal:AbortSignal.timeout(8000)}); if(!response.ok) continue; const body=await response.json(); if(typeof body.version==='string') out[name]=body.version; } catch {} } }
await Promise.all(Array.from({length:8},()=>worker())); console.log(JSON.stringify(out));"#;
        let _ = std::thread::Builder::new()
            .name("dsh-plugin-updates".into())
            .spawn(move || {
                let output = std::process::Command::new("node")
                    .args(["--input-type=module", "-e", script, "--", &payload])
                    .output();
                let map = match output {
                    Ok(output) if output.status.success() => {
                        serde_json::from_slice::<BTreeMap<String, String>>(&output.stdout)
                            .unwrap_or_default()
                    }
                    _ => BTreeMap::new(),
                };
                let _ = tx.send(map);
                wake();
            });
    }

    /// Compare the checkout's CLI version with the npm registry latest.
    pub fn check_update(&mut self) {
        if self.update_busy || self.update_rx.is_some() {
            return;
        }
        let local = std::fs::read_to_string(self.config.repo_root.join("apps/cli/package.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| {
                value
                    .get("version")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_busy = true;
        self.update_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("dsh-update-check".into())
            .spawn(move || {
                let output = std::process::Command::new("node")
                    .args([
                        "--input-type=module",
                        "-e",
                        "const r=await fetch('https://registry.npmjs.org/@deepseek-ai%2Fdsh/latest',{signal:AbortSignal.timeout(8000)});if(!r.ok){console.error('HTTP '+r.status);process.exit(1)}const b=await r.json();console.log(b.version??'')",
                    ])
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        let latest = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if latest.is_empty() {
                            Err("the registry returned no version".to_string())
                        } else {
                            Ok(latest)
                        }
                    }
                    Ok(output) => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
                    Err(error) => Err(format!("cannot run node: {error}")),
                };
                let _ = tx.send(result.map(|latest| (local, latest)));
                wake();
            });
    }

    /// Install or repair a `dsh` launcher in the user's local bin directory.
    pub fn install_cli_command(&mut self, tx: &mut Tx) {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            self.notify(crate::t!("notify.home_dir_not_found"), tx);
            return;
        };
        let bin = home.join(".local/bin");
        if let Err(error) = std::fs::create_dir_all(&bin) {
            self.notify(crate::t!("notify.error.cli_install", error = error), tx);
            return;
        }
        let path = bin.join("dsh");
        if path.exists() {
            let ours = std::fs::read_to_string(&path)
                .map(|text| text.contains("apps/cli/src/bin.ts"))
                .unwrap_or(false);
            if !ours {
                self.notify(
                    crate::t!("notify.launcher_exists", path = path.display()),
                    tx,
                );
                return;
            }
        }
        let repo = self.config.repo_root.display().to_string();
        let script = format!(
            "#!/bin/sh\n# Installed by DSH Rune.\nTSX_TSCONFIG_PATH=\"{repo}/apps/cli/tsconfig.json\" exec node --import tsx/esm \"{repo}/apps/cli/src/bin.ts\" \"$@\"\n"
        );
        if let Err(error) = std::fs::write(&path, script) {
            self.notify(crate::t!("notify.error.cli_install", error = error), tx);
            return;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        self.notify(crate::t!("notify.installed_path", path = path.display()), tx);
    }

    /// Copy the redacted stderr tail alone to the clipboard.
    pub fn copy_stderr(&mut self, tx: &mut Tx) {
        tx.copy(crate::diagnostics::redact(&self.stderr_tail));
        self.notify(crate::t!("notify.stderr_copied"), tx);
    }

    /// Register Rune as the desktop handler for `dsh://` links.
    pub fn register_deep_links(&mut self, tx: &mut Tx) {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            self.notify(crate::t!("notify.home_dir_not_found"), tx);
            return;
        };
        let applications = home.join(".local/share/applications");
        if let Err(error) = std::fs::create_dir_all(&applications) {
            self.notify(crate::t!("notify.error.link_handler", error = error), tx);
            return;
        }
        let Ok(binary) = std::env::current_exe() else {
            self.notify(crate::t!("notify.rune_binary_not_found"), tx);
            return;
        };
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=DSH Rune\nComment=DeepSeek Harness desktop client\nExec=\"{}\" %u\nTerminal=false\nCategories=Development;\nMimeType=x-scheme-handler/dsh;\n",
            binary.display()
        );
        let path = applications.join("dsh-rune.desktop");
        if let Err(error) = std::fs::write(&path, entry) {
            self.notify(crate::t!("notify.error.link_handler", error = error), tx);
            return;
        }
        let status = std::process::Command::new("xdg-mime")
            .args(["default", "dsh-rune.desktop", "x-scheme-handler/dsh"])
            .status();
        match status {
            Ok(status) if status.success() => {
                self.notify(crate::t!("notify.registered_links"), tx);
            }
            Ok(status) => {
                self.notify(crate::t!("notify.xdg_mime_exited", status = status), tx);
            }
            Err(error) => self.notify(crate::t!("notify.cannot_run_xdg_mime", error = error), tx),
        }
    }

    /// Load configured plugin market indexes.
    pub fn request_market_indexes(&mut self) {
        if self.market_indexes_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.market_busy = true;
            self.market_error = None;
            self.market_indexes_request = Some(bridge.market_indexes());
        }
    }

    /// Clear the shared Extensions search text. On Discover the cleared
    /// query searches again so the unfiltered index results return.
    pub fn clear_extensions_query(&mut self) {
        self.extensions_query = TextEdit::new("");
        if self.extensions_tab == ExtensionsTab::Discover {
            self.request_market_search();
        }
    }

    /// Search the selected index with the current query.
    pub fn request_market_search(&mut self) {
        let Some(url) = self.market_selected.clone() else {
            return;
        };
        if self.market_search_request.is_some() {
            return;
        }
        let text = self.extensions_query.text.trim().to_string();
        if let Some(bridge) = &self.bridge {
            self.market_busy = true;
            self.market_error = None;
            self.market_search_snapshot = Some(MarketSearchSnapshot::new(
                url.clone(),
                &text,
                self.market_category.clone(),
            ));
            self.market_search_request =
                Some(bridge.market_search(&url, &text, self.market_category.as_deref(), 0, 30));
        }
    }

    /// Select an index and search it.
    pub fn select_market_index(&mut self, url: &str) {
        self.market_selected = Some(url.to_string());
        self.market_category = None;
        self.request_market_search();
    }

    /// Select or clear the category filter and search again.
    pub fn select_market_category(&mut self, category: Option<String>) {
        self.market_category = category;
        self.request_market_search();
    }

    /// Open one market entry's long description.
    pub fn open_market_detail(&mut self, name: &str, version: &str, tx: &mut Tx) {
        let Some(url) = self.market_selected.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.market_detail = None;
            self.market_detail_name = Some(name.to_string());
            self.market_detail_request = Some(bridge.market_detail(&url, name, version, "en"));
            self.overlay = Overlay::MarketDetail;
            self.notify(crate::t!("notify.reading_name", name = name), tx);
        }
    }

    /// Add the drafted index URL to the configured sources.
    pub fn add_market_index(&mut self, tx: &mut Tx) {
        let url = self.market_index_draft.text.trim().to_string();
        if url.is_empty() {
            let message = crate::t!("notify.enter_index_url").to_string();
            self.market_error = Some(message.clone());
            self.notify(message, tx);
            return;
        }
        if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("git+") {
            let message = crate::t!("notify.index_url_schemes").to_string();
            self.market_error = Some(message.clone());
            self.notify(message, tx);
            return;
        }
        let mut urls: Vec<String> = self
            .market_indexes
            .as_ref()
            .map(|indexes| indexes.iter().map(|index| index.url.clone()).collect())
            .unwrap_or_default();
        if urls.iter().any(|existing| existing == &url) {
            let message = crate::t!("notify.index_already_configured").to_string();
            self.market_error = Some(message.clone());
            self.notify(message, tx);
            return;
        }
        urls.push(url);
        self.market_error = None;
        if let Some(bridge) = &self.bridge {
            self.market_set_request = Some(bridge.market_set_indexes(&urls));
            self.market_busy = true;
        }
    }

    /// Remove one configured index source.
    pub fn remove_market_index(&mut self, url: &str, _tx: &mut Tx) {
        let mut urls: Vec<String> = self
            .market_indexes
            .as_ref()
            .map(|indexes| {
                indexes
                    .iter()
                    .map(|index| index.url.clone())
                    .filter(|existing| existing != url)
                    .collect()
            })
            .unwrap_or_default();
        if urls.len()
            == self
                .market_indexes
                .as_ref()
                .map(Vec::len)
                .unwrap_or_default()
        {
            return;
        }
        if self.market_selected.as_deref() == Some(url) {
            self.market_selected = None;
        }
        urls.shrink_to_fit();
        if let Some(bridge) = &self.bridge {
            self.market_set_request = Some(bridge.market_set_indexes(&urls));
            self.market_busy = true;
        }
    }

    /// Install one market entry at its default version.
    pub fn install_market_entry(&mut self, spec: &str, tx: &mut Tx) {
        if self.phase.is_ready()
            && let Some(bridge) = &self.bridge {
                self.plugin_install_ui.install_seq += 1;
                let request_id = format!("rune-install-{}", self.plugin_install_ui.install_seq);
                self.plugin_install_ui.active_request_id = Some(request_id.clone());
                self.plugin_install_ui.progress_phase = None;
                self.plugin_install_ui.progress_attempt = None;
                self.plugin_install_request =
                    Some(bridge.install_plugin(spec, true, Some(&request_id), &[]));
                self.panel_busy = true;
                self.plugin_busy = Some(spec.to_string());
                self.notify(crate::t!("notify.installing_spec", spec = spec), tx);
                return;
            }
        self.notify(crate::t!("notify.runtime_not_ready"), tx);
    }
}

pub(super) fn market_snapshot_stale(
    snapshot: Option<&MarketSearchSnapshot>,
    url: Option<&str>,
    query: &str,
    category: Option<&str>,
) -> bool {
    let Some(snapshot) = snapshot else {
        return true;
    };
    url != Some(snapshot.index_url.as_str())
        || snapshot.query.as_str() != query.trim()
        || snapshot.category.as_deref() != category
}

/// Expand a leading ~/ in a user-typed path.
fn expand_home(input: &str) -> std::path::PathBuf {
    input.strip_prefix("~/").and_then(|rest| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(rest))).unwrap_or_else(|| std::path::PathBuf::from(input))
}

/// Pick one image or many files with the native chooser.
fn pick_paths(single_image: bool) -> Result<Vec<std::path::PathBuf>, String> {
    let mut cmd = std::process::Command::new("zenity");
    cmd.args(["--file-selection", "--title=Attach"]);
    if !single_image {
        cmd.args(["--multiple", "--separator=\n"]);
    }
    let output = cmd.output().map_err(|error| crate::t!("notify.error.could_not_open_the_file_chooser", error = error))?;
    if !output.status.success() {
        return Ok(Vec::new());
    }
    let picked = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(picked.lines().filter(|line| !line.trim().is_empty()).map(std::path::PathBuf::from).collect())
}

/// MIME type for an image path by extension, or None for other files.
fn image_mime(path: &std::path::Path) -> Option<&'static str> {
    match path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => Some("image/png"),
        Some("jpg" | "jpeg") => Some("image/jpeg"),
        Some("webp") => Some("image/webp"),
        Some("gif") => Some("image/gif"),
        _ => None,
    }
}

/// Dropped paths split by how the attach handling treats them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct DroppedPaths {
    /// Image files to stage inline.
    pub images: Vec<std::path::PathBuf>,
    /// Other files to upload or copy.
    pub files: Vec<std::path::PathBuf>,
    /// Directories, which attach handling skips.
    pub folders: Vec<std::path::PathBuf>,
}

/// Split dropped paths into images, other files, and folders.
pub(super) fn classify_dropped_paths(paths: &[std::path::PathBuf]) -> DroppedPaths {
    let mut dropped = DroppedPaths::default();
    for path in paths {
        if path.is_dir() {
            dropped.folders.push(path.clone());
        } else if image_mime(path).is_some() {
            dropped.images.push(path.clone());
        } else {
            dropped.files.push(path.clone());
        }
    }
    dropped
}

/// Validate and stage image bytes read from `path`.
pub(super) fn stage_image_bytes(path: &std::path::Path, bytes: &[u8]) -> Result<ImageAttachment, String> {
    let mime = match image_mime(path) {
        Some(mime) => mime,
        None => return Err("Use a PNG, JPEG, WebP, or GIF image".to_string()),
    };
    if bytes.len() > 10 * 1024 * 1024 {
        return Err("Images must be 10 MiB or smaller".to_string());
    }
    Ok(ImageAttachment { name: path.file_name().and_then(|name| name.to_str()).unwrap_or("image").to_string(), mime: mime.to_string(), data: base64_encode(bytes) })
}


#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingBackend {
        sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>,
    }

    impl crate::runtime::backend::Backend for RecordingBackend {
        fn dispatch(&self, id: u64, method: &str, params: Value) {
            self.sent
                .lock()
                .expect("recording lock")
                .push((id, method.to_string(), params));
        }

        fn respond(&self, _id: crate::runtime::RpcId, _result: Value) {}

        fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}

        fn shutdown(&self, _id: u64) {}

        fn stderr_tail(&self) -> String {
            String::new()
        }
    }

    type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

    fn app_with_recording_bridge() -> (App, SentFrames) {
        let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let backend = RecordingBackend { sent: sent.clone() };
        let (_tx, rx) = std::sync::mpsc::channel();
        let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
        let app = App {
            phase: RuntimePhase::Ready,
            bridge: Some(bridge),
            ..Default::default()
        };
        (app, sent)
    }

    #[test]
    fn add_market_index_surfaces_validation_errors_in_the_discover_error_slot() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = App::default();
        let mut tx = rune::Tx::default();

        app.market_index_draft = TextEdit::new("not-a-url");
        app.add_market_index(&mut tx);
        assert_eq!(
            app.market_error.as_deref(),
            Some("Index URLs use https://, http://, or git+")
        );

        app.market_index_draft = TextEdit::new("  ");
        app.add_market_index(&mut tx);
        assert_eq!(app.market_error.as_deref(), Some("Enter an index URL"));

        app.market_indexes = Some(vec![crate::market::MarketIndex {
            url: "https://example.com/index.json".to_string(),
            title: "Example".to_string(),
            error: None,
        }]);
        app.market_index_draft = TextEdit::new("https://example.com/index.json");
        app.add_market_index(&mut tx);
        assert_eq!(
            app.market_error.as_deref(),
            Some("That index is already configured")
        );
        crate::i18n::set_locale("");
    }

    #[test]
    fn install_market_entry_sends_a_named_request_id_and_tracks_progress() {
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = rune::Tx::default();
        app.install_market_entry("@deepseek-ai/dsh-feishu", &mut tx);
        assert_eq!(app.plugin_install_ui.active_request_id.as_deref(), Some("rune-install-1"));
        assert!(app.note_plugin_install_progress("rune-install-1", "installing", Some(1), Some(2)));
        assert_eq!(app.plugin_install_ui.progress_phase.as_deref(), Some("installing"));
        let sent = sent.lock().expect("recording lock");
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].1, "plugins/install");
        assert_eq!(sent[0].2.get("requestId").and_then(Value::as_str), Some("rune-install-1"));
    }

    #[test]
    fn sign_out_connector_named_sends_sign_out_without_open_dialog() {
        let (mut app, sent) = app_with_recording_bridge();
        app.sign_out_connector_named("oauth-signout");
        assert!(app.connector_signout_request.is_some());
        let sent = sent.lock().expect("recording lock");
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].1, "connectors/sign-out");
        assert_eq!(sent[0].2.get("name").and_then(Value::as_str), Some("oauth-signout"));
    }

    #[test]
    fn stage_image_bytes_validates_mime_size_and_name() {
        let png = stage_image_bytes(std::path::Path::new("/tmp/diagram.PNG"), &[1, 2, 3]).expect("png stage");
        assert_eq!(png.mime, "image/png");
        assert_eq!(png.name, "diagram.PNG");
        assert!(!png.data.is_empty());
        assert!(stage_image_bytes(std::path::Path::new("notes.txt"), &[1]).is_err());
        assert!(stage_image_bytes(std::path::Path::new("big.jpg"), &vec![0u8; 10 * 1024 * 1024 + 1]).is_err());
    }

    #[test]
    fn pasted_clipboard_image_stages_and_text_paste_declines() {
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
        let image = rune::ClipboardImage::from_png(png).expect("png clipboard image");
        let content = rune::ClipboardContent::default().with_image(image);
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        assert!(app.accept_pasted_content(&content, &mut tx));
        assert_eq!(app.attachments.len(), 1);
        match &app.attachments[0] {
            StagedAttachment::Image(staged) => assert_eq!(staged.name, "pasted.png"),
            StagedAttachment::File(_) => panic!("pasted image must stage inline"),
        }
        let text = rune::ClipboardContent::new("plain text");
        assert!(!app.accept_pasted_content(&text, &mut tx));
        assert_eq!(app.attachments.len(), 1);
    }

    #[test]
    fn classify_dropped_paths_splits_images_files_and_folders() {
        let paths = vec![
            std::path::PathBuf::from("/tmp/diagram.PNG"),
            std::path::PathBuf::from("/tmp/report.pdf"),
            std::path::PathBuf::from("/tmp"),
        ];
        let dropped = classify_dropped_paths(&paths);
        assert_eq!(dropped.images, vec![std::path::PathBuf::from("/tmp/diagram.PNG")]);
        assert_eq!(dropped.files, vec![std::path::PathBuf::from("/tmp/report.pdf")]);
        assert_eq!(dropped.folders, vec![std::path::PathBuf::from("/tmp")]);
    }

    #[test]
    fn accept_dropped_paths_stages_images_and_skips_folders() {
        let dir = std::env::temp_dir().join(format!("dsh-rune-drop-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let image = dir.join("dropped.png");
        std::fs::write(&image, [1, 2, 3]).expect("drop image");
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.accept_dropped_paths(&[image.clone(), dir.clone()], &mut tx);
        assert_eq!(app.attachments.len(), 1);
        match &app.attachments[0] {
            StagedAttachment::Image(staged) => assert_eq!(staged.name, "dropped.png"),
            StagedAttachment::File(_) => panic!("dropped image must stage inline"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

}
