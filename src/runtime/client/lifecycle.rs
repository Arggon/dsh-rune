use super::*;

fn absolute_cwd(path: &std::path::Path) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|current| current.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

impl Bridge {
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

        let route = super::super::backend::Route {
            cwd: absolute_cwd(&options.cwd),
            provider: options.provider,
            model: options.model,
            effort: options.reasoning_effort,
        };
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::from(wake);
        let (backend, events) = transport::StdioBackend::start(
            child, stdin, stdout, stderr, wake, route,
        )
        .map_err(|source| StartError::Spawn {
            program: "runtime worker threads".into(),
            source,
        })?;
        Ok(Bridge::from_backend(Box::new(backend), events))
    }

    pub fn spawn_remote(
        origin: &str,
        cookie_pair: &str,
        _options: Options,
        wake: Box<dyn Fn() + Send + Sync>,
    ) -> Result<Bridge, StartError> {
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::from(wake);
        let (backend, events) = super::super::remote::backend::RemoteBackend::start(
            origin.to_owned(),
            cookie_pair.to_owned(),
            wake,
        );
        Ok(Bridge::from_backend(Box::new(backend), events))
    }

    pub fn initialize(&self, approval_requests: bool, user_questions: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.backend
            .initialize(id, approval_requests, user_questions);
        id
    }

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
        self.req("session/query", params)
    }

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
        self.req("session/query", params)
    }

    pub fn upload_file(&self, session_id: &str, name: &str, data: &str) -> u64 {
        self.req(
            "files/upload",
            json!({ "sessionId": session_id, "name": name, "data": data }),
        )
    }

    pub fn resume(&self, session_id: &str) -> u64 {
        self.req("session/resume", json!({ "sessionId": session_id }))
    }

    pub fn session_list(&self) -> u64 {
        self.req("session/list", json!({}))
    }

    pub fn plugins_list(&self) -> u64 {
        self.req("plugins/list", json!({}))
    }

    pub fn set_plugin_enabled(&self, entry_id: &str, enabled: bool) -> u64 {
        self.req(
            "plugins/set-enabled",
            json!({ "id": entry_id, "enabled": enabled }),
        )
    }

    pub fn connectors_list(&self) -> u64 {
        self.req("connectors/list", json!({}))
    }

    pub fn plugins_bundles(&self) -> u64 {
        self.req("plugins/bundles", json!({}))
    }

    pub fn inspect_plugin(&self, spec: &str) -> u64 {
        self.req("plugins/inspect", json!({ "spec": spec }))
    }

    pub fn install_plugin(
        &self,
        spec: &str,
        enabled: bool,
        request_id: Option<&str>,
        approved_builds: &[String],
    ) -> u64 {
        let mut params = json!({ "spec": spec, "enabled": enabled });
        if let Some(request_id) = request_id {
            params["requestId"] = json!(request_id);
        }
        if !approved_builds.is_empty() {
            params["approvedBuilds"] = json!(approved_builds);
        }
        self.req("plugins/install", params)
    }

    pub fn wait_for_install(&self, request_id: &str) -> u64 {
        self.req("plugins/wait-install", json!({ "requestId": request_id }))
    }

    pub fn cancel_install(&self, request_id: &str) -> u64 {
        self.req("plugins/cancel-install", json!({ "requestId": request_id }))
    }

    pub fn remove_plugin(&self, name: &str) -> u64 {
        self.req("plugins/remove", json!({ "name": name }))
    }

    pub fn set_bundle_enabled(&self, name: &str, enabled: bool) -> u64 {
        self.req(
            "plugins/set-bundle-enabled",
            json!({ "name": name, "enabled": enabled }),
        )
    }

    pub fn restart_connector(&self, name: &str) -> u64 {
        self.req("connectors/restart", json!({ "name": name }))
    }

    pub fn authorize_connector(&self, name: &str) -> u64 {
        self.req("connectors/authorize", json!({ "name": name }))
    }

    pub fn cancel_connector_authorization(&self, name: &str, attempt: &str) -> u64 {
        self.req(
            "connectors/cancel-authorization",
            json!({ "name": name, "id": attempt }),
        )
    }

    pub fn sign_out_connector(&self, name: &str) -> u64 {
        self.req("connectors/sign-out", json!({ "name": name }))
    }

    pub fn presets_list(&self) -> u64 {
        self.req("presets/list", json!({}))
    }

    pub fn presets_select(&self, session_id: &str, agent_preset: &str) -> u64 {
        self.req(
            "presets/select",
            json!({ "sessionId": session_id, "agentPreset": agent_preset }),
        )
    }

    pub fn permission_preset_set(&self, session_id: &str, preset: &str) -> u64 {
        self.req(
            "permission/preset-set",
            json!({ "sessionId": session_id, "preset": preset }),
        )
    }

    pub fn presets_set_default(&self, agent_preset: &str) -> u64 {
        self.req(
            "presets/set-default",
            json!({ "agentPreset": agent_preset }),
        )
    }

    pub fn presets_read(&self, agent_preset: &str) -> u64 {
        self.req("presets/read", json!({ "agentPreset": agent_preset }))
    }

    pub fn presets_composition(&self, agent_preset: &str) -> u64 {
        self.req(
            "presets/composition",
            json!({ "agentPreset": agent_preset }),
        )
    }

    pub fn settings_describe(&self) -> u64 {
        self.req("settings/describe", json!({}))
    }

    pub fn settings_mutate(&self, ns: &str, ops: &[Value], revision: u64) -> u64 {
        self.req(
            "settings/mutate",
            json!({ "ns": ns, "ops": ops, "expectedRevision": revision }),
        )
    }

    pub fn credentials_describe(&self, refs: &[String]) -> u64 {
        self.req("credentials/describe", json!({ "refs": refs }))
    }

    pub fn credential_set(&self, reference: &str, value: &str) -> u64 {
        self.req(
            "credentials/set",
            json!({ "ref": reference, "value": value }),
        )
    }
}
