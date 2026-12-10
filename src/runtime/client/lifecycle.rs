use super::*;

/// Resolve a possibly-relative session cwd against the process directory.
fn absolute_cwd(path: &std::path::Path) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map(|current| current.join(path)).unwrap_or_else(|_| path.to_path_buf())
    }
}

impl Bridge {
    /// Spawn the runtime subprocess and start its reader, writer, stderr, timer,
    /// and reaper threads.
    ///
    /// Returns as soon as the process exists: the handshake is not sent here, so
    /// the caller decides when to [`Bridge::initialize`]. `wake` is invoked,
    /// from a bridge thread, after every queued [`Event`] so a UI event loop can
    /// drain with [`Bridge::try_recv`]. The callback must not block.
    ///
    /// # Errors
    /// [`StartError`] when [`launch::resolve`] cannot find the checkout or
    /// Node, or when the process cannot be spawned with piped stdio.
    pub fn spawn(
        options: Options,
        wake: Box<dyn Fn() + Send + Sync>,
    ) -> Result<Bridge, StartError> {
        let spec = launch::resolve(&options, &ProcessEnvironment)?;
        let mut command = spec.command();
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| StartError::Spawn {
                program: spec.program.clone(),
                source,
            })?;

        let stdin = child.stdin.take().ok_or(StartError::MissingPipe("stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or(StartError::MissingPipe("stdout"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or(StartError::MissingPipe("stderr"))?;

        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::from(wake);
        let cwd = absolute_cwd(&options.cwd);
        let route = super::super::backend::Route {
            cwd,
            provider: options.provider,
            model: options.model,
            effort: options.reasoning_effort,
        };
        let (backend, events) = transport::StdioBackend::start(child, stdin, stdout, stderr, wake, route)
            .map_err(|source| StartError::Spawn {
                program: "runtime worker threads".into(),
                source,
            })?;
        Ok(Bridge::from_backend(Box::new(backend), events))
    }

    /// Attach to a remote host through the gateway backend (no local child).
    ///
    /// `origin` is the validated host origin and `cookie_pair` the whole
    /// Cookie header value from the /connect exchange. Connecting is
    /// deferred to [`Bridge::initialize`], which synthesizes the handshake
    /// from the $events ready frame.
    ///
    /// # Errors
    /// Never fails today: every failure surfaces asynchronously as
    /// [`Event::StartFailed`] or [`Event::Disconnected`]. The Result keeps
    /// the spawn call sites symmetric with [`Bridge::spawn`].
    pub fn spawn_remote(
        origin: &str,
        cookie_pair: &str,
        options: Options,
        wake: Box<dyn Fn() + Send + Sync>,
    ) -> Result<Bridge, StartError> {
        let route = super::super::backend::Route {
            cwd: absolute_cwd(&options.cwd),
            provider: options.provider,
            model: options.model,
            effort: options.reasoning_effort,
        };
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::from(wake);
        let (backend, events) = super::super::remote::backend::RemoteBackend::start(
            origin.to_owned(),
            cookie_pair.to_owned(),
            route,
            wake,
        );
        Ok(Bridge::from_backend(Box::new(backend), events))
    }

    /// Send the process-wide handshake and return its request id.
    ///
    /// A successful response produces [`Event::Ready`]; an error response, or
    /// silence for [`INITIALIZE_TIMEOUT`], produces [`Event::StartFailed`]. The
    /// child stays alive after a failure so the caller can retry with a
    /// different route; only transport death produces [`Event::Disconnected`].
    pub fn initialize(&self, approval_requests: bool, user_questions: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.backend.initialize(id, approval_requests, user_questions);
        id
    }

    /// Queue one user turn through the runtime's routed input entry
    /// (`session/query`), so native commands such as `/compact` still work.
    ///
    /// The response is an [`Event::Response`] carrying `{kind:"prompt",
    /// messageId}` or `{kind:"command", execution}`; it is an enqueue receipt,
    /// not completion — completion arrives as session events and
    /// [`Event::SessionStatus`].
    pub fn prompt(
        &self,
        session_id: &str,
        text: &str,
        time_zone: Option<&str>,
        agent_preset: Option<&str>,
    ) -> u64 {
        let mut params = json!({
            "sessionId": session_id,
            "contentBlocks": [{ "type": "text", "text": text }],
        });
        if let Some(zone) = time_zone {
            params["timeZone"] = json!(zone);
        }
        if let Some(preset) = agent_preset {
            params["agentPreset"] = json!(preset);
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/query", params);
        id
    }

    /// Submit one prompt with an inline image attachment.
    pub fn prompt_with_image(
        &self,
        session_id: &str,
        text: &str,
        mime: &str,
        data: &str,
        name: &str,
        time_zone: Option<&str>,
    ) -> u64 {
        self.prompt_blocks(session_id, text, &[(mime, data, name)], &[], time_zone, None)
    }

    /// Submit a prompt with either or both attachment kinds.
    pub fn prompt_blocks(
        &self,
        session_id: &str,
        text: &str,
        images: &[(&str, &str, &str)],
        file_receipts: &[&str],
        time_zone: Option<&str>,
        agent_preset: Option<&str>,
    ) -> u64 {
        let mut blocks = vec![json!({ "type": "text", "text": text })];
        for (mime, data, name) in images {
            blocks.push(json!({ "type": "image", "mimeType": mime, "data": data, "name": name }));
        }
        for receipt in file_receipts {
            blocks.push(json!({ "type": "file", "receiptId": receipt }));
        }
        let mut params = json!({
            "sessionId": session_id,
            "contentBlocks": blocks,
        });
        if let Some(zone) = time_zone {
            params["timeZone"] = json!(zone);
        }
        if let Some(preset) = agent_preset {
            params["agentPreset"] = json!(preset);
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/query", params);
        id
    }

    /// Upload one non-image file for the next prompt.
    pub fn upload_file(&self, session_id: &str, name: &str, data: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "files/upload",
            json!({ "sessionId": session_id, "name": name, "data": data }),
        );
        id
    }

    /// Restore a persisted session without sending input. History is not
    /// replayed; only newly committed events arrive.
    pub fn resume(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/resume", json!({ "sessionId": session_id }));
        id
    }

    /// List sessions on the attached runtime (`session/list`).
    ///
    /// Local mode scans the session log from disk instead and never calls
    /// this; a remote backend answers it from the host's session list.
    pub fn session_list(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/list", json!({}));
        id
    }

    /// Request the live loader plugin inventory (`plugins/list`).
    pub fn plugins_list(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "plugins/list", json!({}));
        id
    }

    /// Persist one plugin's enablement through the plugin manager.
    pub fn set_plugin_enabled(&self, entry_id: &str, enabled: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "plugins/set-enabled",
            json!({ "id": entry_id, "enabled": enabled }),
        );
        id
    }

    /// Request the live MCP connector inventory (`connectors/list`).
    pub fn connectors_list(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "connectors/list", json!({}));
        id
    }

    /// Request the profile's installed bundle inventory (`plugins/bundles`).
    pub fn plugins_bundles(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "plugins/bundles", json!({}));
        id
    }

    /// Inspect one install spec through the plugin manager, without installing.
    pub fn inspect_plugin(&self, spec: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "plugins/inspect", json!({ "spec": spec }));
        id
    }

    /// Install one bundle spec through the plugin manager.
    pub fn install_plugin(
        &self,
        spec: &str,
        enabled: bool,
        request_id: Option<&str>,
        approved_builds: &[String],
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut params = json!({ "spec": spec, "enabled": enabled });
        if let Some(request_id) = request_id {
            params["requestId"] = json!(request_id);
        }
        if !approved_builds.is_empty() {
            params["approvedBuilds"] = json!(approved_builds);
        }
        self.send(id, "plugins/install", params);
        id
    }

    /// Recover one in-flight installation by its request id, without cancelling it.
    pub fn wait_for_install(&self, request_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "plugins/wait-install", json!({ "requestId": request_id }));
        id
    }

    /// Stop one in-flight installation by its request id.
    pub fn cancel_install(&self, request_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "plugins/cancel-install", json!({ "requestId": request_id }));
        id
    }

    /// Remove one bundle through the plugin manager.
    pub fn remove_plugin(&self, name: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "plugins/remove", json!({ "name": name }));
        id
    }

    /// Select or deselect one bundle layer through the plugin manager.
    pub fn set_bundle_enabled(&self, name: &str, enabled: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "plugins/set-bundle-enabled",
            json!({ "name": name, "enabled": enabled }),
        );
        id
    }

    /// Restart one managed MCP connector.
    pub fn restart_connector(&self, name: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "connectors/restart", json!({ "name": name }));
        id
    }

    /// Start or join explicit OAuth authorization for one connector.
    pub fn authorize_connector(&self, name: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "connectors/authorize", json!({ "name": name }));
        id
    }

    /// Cancel one pending connector authorization attempt.
    pub fn cancel_connector_authorization(&self, name: &str, attempt: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "connectors/cancel-authorization",
            json!({ "name": name, "id": attempt }),
        );
        id
    }

    /// Delete one connector's local OAuth grant.
    pub fn sign_out_connector(&self, name: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "connectors/sign-out", json!({ "name": name }));
        id
    }

    /// Request the agent preset roster (`presets/list`).
    pub fn presets_list(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "presets/list", json!({}));
        id
    }

    /// Select a preset on one live blank session (`presets/select`).
    pub fn presets_select(&self, session_id: &str, agent_preset: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "presets/select",
            json!({ "sessionId": session_id, "agentPreset": agent_preset }),
        );
        id
    }

    /// Persist one preset as the default (`presets/set-default`).
    pub fn presets_set_default(&self, agent_preset: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "presets/set-default", json!({ "agentPreset": agent_preset }));
        id
    }

    /// Read one preset declaration (`presets/read`).
    pub fn presets_read(&self, agent_preset: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "presets/read", json!({ "agentPreset": agent_preset }));
        id
    }

    /// Read composition rows for one preset (`presets/composition`).
    pub fn presets_composition(&self, agent_preset: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "presets/composition", json!({ "agentPreset": agent_preset }));
        id
    }

    /// Request redacted plugin settings namespaces (`settings/describe`).
    pub fn settings_describe(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "settings/describe", json!({}));
        id
    }

    /// Apply path-addressed settings edits to one namespace.
    pub fn settings_mutate(&self, ns: &str, ops: &[Value], revision: u64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "settings/mutate",
            json!({ "ns": ns, "ops": ops, "expectedRevision": revision }),
        );
        id
    }

    /// Describe credential references.
    pub fn credentials_describe(&self, refs: &[String]) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "credentials/describe", json!({ "refs": refs }));
        id
    }

    /// Store one credential value.
    pub fn credential_set(&self, reference: &str, value: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "credentials/set",
            json!({ "ref": reference, "value": value }),
        );
        id
    }


}
