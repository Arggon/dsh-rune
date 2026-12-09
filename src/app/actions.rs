//! Navigation transitions (settings, extensions, activity, attach, and
//! view-name routing), attachments, plugin and market actions, and
//! diagnostics.

use std::collections::BTreeMap;
use std::sync::mpsc;

use rune::Tx;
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
        let matched = self.settings_namespaces.as_ref().and_then(|rows| {
            rows.iter()
                .position(|row| row.ns == id || row.ns == package)
        });
        self.open_settings(SettingsTab::Config);
        if let Some(index) = matched {
            self.select_settings(index);
        }
        self.settings_pending_ns = Some(id.to_string());
        self.request_settings();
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
                self.attachment_error = Some(format!("Could not read the image · {error}"));
                return;
            }
        };
        match stage_image_bytes(path, &bytes) {
            Ok(image) => {
                self.attachments.push(StagedAttachment::Image(image));
                self.attachment_error = None;
                self.overlay = Overlay::None;
                self.notify("Image attached", tx);
                tx.focus("composer", true);
            }
            Err(error) => self.attachment_error = Some(error),
        }
    }

    /// Copy one workspace image file to the clipboard.
    pub fn copy_inspector_image(&mut self, relative: &str, tx: &mut Tx) {
        let Some(root) = self.inspector_root.clone() else {
            self.notify("The workspace file tree is not loaded", tx);
            return;
        };
        let Some(cache) = self.image_cache.clone() else {
            self.notify("Image preview is not ready", tx);
            return;
        };
        match crate::workspace_files::read_image(&root, relative, 20 * 1024 * 1024) {
            Ok(bytes) => {
                let image = cache.load(bytes);
                tx.copy_image(&image);
                self.notify("Copied image", tx);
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
                format!("Ignored {} folder(s); drop individual files", dropped.folders.len()),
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
                self.notify("Image attached", tx);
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
                self.attach_file_error = Some(format!("Could not read the file · {error}"));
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
            self.attach_file_error = Some("The runtime is not running".into());
            return;
        }
        self.file_upload_queue.push_back((name, base64_encode(&bytes)));
        self.attach_file_error = None;
        self.overlay = Overlay::None;
        self.notify("Uploading file…", tx);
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
            self.notify("Cannot locate the home directory", tx);
            return;
        };
        let bin = home.join(".local/bin");
        if let Err(error) = std::fs::create_dir_all(&bin) {
            self.notify(format!("CLI install · {error}"), tx);
            return;
        }
        let path = bin.join("dsh");
        if path.exists() {
            let ours = std::fs::read_to_string(&path)
                .map(|text| text.contains("apps/cli/src/bin.ts"))
                .unwrap_or(false);
            if !ours {
                self.notify(
                    format!(
                        "{} already exists and is not Rune's launcher",
                        path.display()
                    ),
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
            self.notify(format!("CLI install · {error}"), tx);
            return;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        self.notify(format!("Installed {}", path.display()), tx);
    }

    /// Copy a redacted diagnostics report to the clipboard.
    pub fn copy_diagnostics(&mut self, tx: &mut Tx) {
        let diagnostics = self.diagnostics_json();
        let text = serde_json::to_string_pretty(&diagnostics)
            .unwrap_or_else(|_| "diagnostics unavailable".into());
        tx.copy(text);
        self.notify("Diagnostics copied", tx);
    }

    /// Diagnostics payload: explicit fields only. Remote origins are safe to
    /// show; cookie pairs and launch tokens are never included.
    pub(super) fn diagnostics_json(&self) -> serde_json::Value {
        serde_json::json!({
            "app": "DSH Rune",
            "version": env!("CARGO_PKG_VERSION"),
            "phase": match &self.phase {
                RuntimePhase::Idle => "idle",
                RuntimePhase::Starting => "starting",
                RuntimePhase::Ready => "ready",
                RuntimePhase::Failed { .. } => "failed",
            },
            "provider": self.config.provider,
            "model": self.config.model,
            "effort": self.config.effort,
            "sessionId": self.session.id,
            "workspace": self.session.workspace,
            "repository": self.config.repo_root.display().to_string(),
            "dshHome": crate::history::home().map(|home| home.display().to_string()),
            "runtimeError": match &self.phase {
                RuntimePhase::Failed { message } => Some(message.clone()),
                _ => None,
            },
            "stderrTail": self.stderr_tail,
            "connection": match &self.remote_origin {
                Some(origin) => serde_json::json!({ "mode": "remote", "origin": origin, "profileId": self.remote_profile_id }),
                None => serde_json::json!({ "mode": "local" }),
            },
        })
    }

    /// Register Rune as the desktop handler for `dsh://` links.
    pub fn register_deep_links(&mut self, tx: &mut Tx) {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            self.notify("Cannot locate the home directory", tx);
            return;
        };
        let applications = home.join(".local/share/applications");
        if let Err(error) = std::fs::create_dir_all(&applications) {
            self.notify(format!("Link handler · {error}"), tx);
            return;
        }
        let Ok(binary) = std::env::current_exe() else {
            self.notify("Cannot locate the Rune binary", tx);
            return;
        };
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=DSH Rune\nComment=DeepSeek Harness desktop client\nExec=\"{}\" %u\nTerminal=false\nCategories=Development;\nMimeType=x-scheme-handler/dsh;\n",
            binary.display()
        );
        let path = applications.join("dsh-rune.desktop");
        if let Err(error) = std::fs::write(&path, entry) {
            self.notify(format!("Link handler · {error}"), tx);
            return;
        }
        let status = std::process::Command::new("xdg-mime")
            .args(["default", "dsh-rune.desktop", "x-scheme-handler/dsh"])
            .status();
        match status {
            Ok(status) if status.success() => {
                self.notify("Registered dsh:// links", tx);
            }
            Ok(status) => {
                self.notify(format!("xdg-mime exited with {status}"), tx);
            }
            Err(error) => self.notify(format!("Cannot run xdg-mime: {error}"), tx),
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

    /// Search the selected index with the current query.
    pub fn request_market_search(&mut self) {
        let Some(url) = self.market_selected.clone() else {
            return;
        };
        if self.market_search_request.is_some() {
            return;
        }
        let text = self.market_query.text.trim().to_string();
        if let Some(bridge) = &self.bridge {
            self.market_busy = true;
            self.market_error = None;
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
            self.notify(format!("Reading {name}…"), tx);
        }
    }

    /// Add the drafted index URL to the configured sources.
    pub fn add_market_index(&mut self, tx: &mut Tx) {
        let url = self.market_index_draft.text.trim().to_string();
        if url.is_empty() {
            self.notify("Enter an index URL", tx);
            return;
        }
        if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("git+") {
            self.notify("Index URLs use https://, http://, or git+", tx);
            return;
        }
        let mut urls: Vec<String> = self
            .market_indexes
            .as_ref()
            .map(|indexes| indexes.iter().map(|index| index.url.clone()).collect())
            .unwrap_or_default();
        if urls.iter().any(|existing| existing == &url) {
            self.notify("That index is already configured", tx);
            return;
        }
        urls.push(url);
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
                self.plugin_install_request = Some(bridge.install_plugin(spec, true));
                self.panel_busy = true;
                self.plugin_busy = Some(spec.to_string());
                self.notify(format!("Installing {spec}"), tx);
                return;
            }
        self.notify("The runtime is not ready yet", tx);
    }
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
    let output = cmd.output().map_err(|error| format!("Could not open the file chooser · {error}"))?;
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

    #[test]
    fn diagnostics_include_origin_but_never_cookie_or_token() {
        let mut app = App::default();
        app.remote_doc.profiles.push(crate::remote_profile::RemoteProfile {
            id: "p1".into(),
            name: "h".into(),
            origin: "http://127.0.0.1:8787".into(),
            cookie_pair: "dsh-auth-sentinel=v2.COOKIESENTINEL.signature".into(),
        });
        app.remote_doc.active_id = Some("p1".into());
        app.remote_origin = Some("http://127.0.0.1:8787".into());
        app.remote_profile_id = Some("p1".into());
        let text = serde_json::to_string_pretty(&app.diagnostics_json()).unwrap();
        assert!(text.contains("http://127.0.0.1:8787"), "{text}");
        assert!(!text.contains("COOKIESENTINEL"), "cookie leaked into diagnostics: {text}");
        assert!(!text.contains("dsh-auth-sentinel"), "{text}");
        assert!(!text.to_lowercase().contains("token"), "{text}");
    }
}
