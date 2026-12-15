use super::*;

impl Bridge {
    pub fn credential_unset(&self, reference: &str) -> u64 {
        self.req("credentials/unset", json!({ "ref": reference }))
    }

    pub fn product_analytics_enabled(&self) -> u64 {
        self.req("productAnalytics/enabled", json!({}))
    }

    pub fn product_analytics_report(&self, event: &Value) -> u64 {
        self.req("productAnalytics/report", json!({ "event": event }))
    }

    pub fn market_indexes(&self) -> u64 {
        self.req("market/list-indexes", json!({}))
    }

    pub fn market_set_indexes(&self, urls: &[String]) -> u64 {
        self.req("market/set-indexes", json!({ "urls": urls }))
    }

    pub fn market_search(
        &self,
        url: &str,
        text: &str,
        category: Option<&str>,
        offset: u64,
        limit: u64,
    ) -> u64 {
        let mut params = json!({ "url": url, "text": text, "offset": offset, "limit": limit });
        if let Some(category) = category {
            params["category"] = json!(category);
        }
        self.req("market/search", params)
    }

    pub fn market_detail(&self, url: &str, name: &str, version: &str, language: &str) -> u64 {
        self.req(
            "market/read-detail",
            json!({
                "url": url,
                "name": name,
                "version": version,
                "language": language,
            }),
        )
    }

    pub fn action_card_act(
        &self,
        session_id: &str,
        card_id: &str,
        verb: &str,
        payload: Option<Value>,
    ) -> u64 {
        let mut params = json!({
            "sessionId": session_id,
            "cardId": card_id,
            "verb": verb,
        });
        if let Some(payload) = payload {
            params["payload"] = payload;
        }
        self.req("action-cards/act", params)
    }

    pub fn action_card_describe(&self, session_id: &str, card_id: &str) -> u64 {
        self.req(
            "action-cards/describe",
            json!({
                "sessionId": session_id,
                "cardId": card_id,
            }),
        )
    }

    pub fn schedule_create(&self, params: Value) -> u64 {
        self.req("schedule/create", params)
    }

    pub fn connectors_catalog(&self) -> u64 {
        self.req("connectors/catalog", json!({}))
    }

    pub fn schedule_catalog(&self) -> u64 {
        self.req("schedule/catalog", json!({}))
    }

    pub fn jobs_list(&self, session_id: &str) -> u64 {
        self.req("jobs/list", json!({ "sessionId": session_id }))
    }

    pub fn jobs_kill(&self, session_id: &str, job_id: &str) -> u64 {
        self.req(
            "jobs/kill",
            json!({ "sessionId": session_id, "jobId": job_id }),
        )
    }

    pub fn jobs_observe(&self, session_id: Option<&str>, job_id: &str, from: Option<u64>) -> u64 {
        let mut params = json!({ "jobId": job_id });
        if let Some(session_id) = session_id {
            params["sessionId"] = json!(session_id);
        }
        if let Some(from) = from {
            params["from"] = json!(from);
        }
        self.req("jobs/observe", params)
    }
    pub fn schedule_edit(
        &self,
        task: &str,
        action: &str,
        patch: Option<Value>,
        expected_updated_at: Option<&str>,
    ) -> u64 {
        let mut params = json!({ "id": task, "action": action });
        if let Some(patch) = patch {
            params["patch"] = patch;
        }
        if let Some(expected) = expected_updated_at {
            params["expectedUpdatedAt"] = json!(expected);
        }
        self.req("schedule/edit", params)
    }

    pub fn schedule_run(&self, task: &str) -> u64 {
        self.req("schedule/run", json!({ "id": task }))
    }

    pub fn rename_session(&self, session_id: &str, title: &str) -> u64 {
        self.req(
            "session/rename",
            json!({ "sessionId": session_id, "title": title }),
        )
    }

    pub fn fork_session(&self, session_id: &str) -> u64 {
        self.req("session/fork", json!({ "sessionId": session_id }))
    }

    pub fn fork_session_at(&self, session_id: &str, seq: u64) -> u64 {
        self.req(
            "session/fork",
            json!({ "sessionId": session_id, "atSeq": seq }),
        )
    }

    pub fn sidechat_fork(&self, session_id: &str) -> u64 {
        self.req("sidechat/fork", json!({ "sessionId": session_id }))
    }

    pub fn retry_session(&self, session_id: &str) -> u64 {
        self.req("session/retry", json!({ "sessionId": session_id }))
    }

    pub fn cancel_session(&self, session_id: &str) -> u64 {
        self.req("session/cancel", json!({ "sessionId": session_id }))
    }

    pub fn queued_edit(&self, session_id: &str, item_id: &str, text: &str) -> u64 {
        self.req(
            "session/queue/edit",
            json!({ "sessionId": session_id, "itemId": item_id, "text": text }),
        )
    }

    pub fn queued_remove(&self, session_id: &str, item_id: &str) -> u64 {
        self.req(
            "session/queue/remove",
            json!({ "sessionId": session_id, "itemId": item_id }),
        )
    }

    pub fn queued_steer(&self, session_id: &str, item_id: &str) -> u64 {
        self.req(
            "session/queue/steer",
            json!({ "sessionId": session_id, "itemId": item_id }),
        )
    }

    pub fn account_state(&self) -> u64 {
        self.req("account/state", json!({}))
    }

    pub fn account_profile(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/profile",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    pub fn account_balance(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/balance",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    pub fn account_sign_out(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/sign-out",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    pub fn account_sign_in(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/sign-in",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    pub fn account_cancel_sign_in(&self, attempt: &str) -> u64 {
        self.req("account/cancel-sign-in", json!({ "attemptId": attempt }))
    }

    pub fn account_notifications(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/notifications",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    pub fn account_notification_event(
        &self,
        id: &str,
        event: &str,
        locale: &str,
        offset: i64,
    ) -> u64 {
        self.req(
            "account/notification-event",
            json!({
                "id": id,
                "event": event,
                "locale": locale,
                "timezoneOffsetSeconds": offset
            }),
        )
    }

    pub fn commands_list(&self, session_id: &str) -> u64 {
        self.req("commands/list", json!({ "sessionId": session_id }))
    }

    pub fn skills_list(&self, cwd: &str) -> u64 {
        self.req("skills/list", json!({ "cwd": cwd }))
    }

    pub fn speech_transcribe(&self, audio_base64: &str) -> u64 {
        self.req("speech/transcribe", json!({ "audioBase64": audio_base64 }))
    }

    pub fn speech_catalog(&self) -> u64 {
        self.req("speech/catalog", json!({}))
    }

    pub fn speech_configure(&self, patch: Value) -> u64 {
        self.req("speech/configure", json!({ "patch": patch }))
    }

    pub fn speech_prepare(&self, provider_id: &str, download_source: Option<&str>) -> u64 {
        let mut params = json!({ "providerId": provider_id });
        if let Some(source) = download_source {
            params["options"] = json!({ "downloadSource": source });
        }
        self.req("speech/prepare", params)
    }

    pub fn speech_cancel_preparation(&self, provider_id: &str) -> u64 {
        self.req(
            "speech/cancel-preparation",
            json!({ "providerId": provider_id }),
        )
    }

    pub fn environment_state(&self, session_id: &str) -> u64 {
        self.req(
            "environmentOption/state",
            json!({ "sessionId": session_id }),
        )
    }

    pub fn environment_list_directories(&self, handle: &str, path: &str) -> u64 {
        self.req(
            "environmentOption/listDirectories",
            json!({ "handle": handle, "path": path }),
        )
    }

    pub fn environment_set_selection(&self, session_id: &str, handle: &str, cwd: &str) -> u64 {
        self.req(
            "environmentOption/setSelection",
            json!({ "sessionId": session_id, "handle": handle, "cwd": cwd }),
        )
    }

    pub fn environment_clear_selection(&self, session_id: &str) -> u64 {
        self.req(
            "environmentOption/clearSelection",
            json!({ "sessionId": session_id }),
        )
    }

    pub fn read_aloud_plan(&self, session_id: &str, message_id: &str) -> u64 {
        self.req(
            "readAloud/plan",
            json!({ "sessionId": session_id, "messageId": message_id }),
        )
    }

    pub fn read_aloud_configure(&self, voice: &str) -> u64 {
        self.req("readAloud/configure", json!({ "voice": voice }))
    }

    pub fn read_aloud_follow(&self) -> u64 {
        self.req("readAloud/follow", json!({}))
    }

    pub fn read_aloud_synthesize(
        &self,
        session_id: &str,
        message_id: &str,
        seq: u64,
        voice: &str,
        start: u64,
        end: u64,
    ) -> u64 {
        self.req(
            "readAloud/synthesize",
            json!({
                "sessionId": session_id,
                "messageId": message_id,
                "seq": seq,
                "voice": voice,
                "start": start,
                "end": end,
            }),
        )
    }

    pub fn read_aloud_sample(&self, voice: &str, language: &str) -> u64 {
        self.req(
            "readAloud/sample",
            json!({ "voice": voice, "language": language }),
        )
    }

    pub fn read_aloud_cancel(&self, id: u64) -> u64 {
        self.req("readAloud/cancel", json!({ "id": id }))
    }

    pub fn claude_code_mods_watch_band(&self, agent_id: &str) -> u64 {
        self.req("claudeCodeMods/watchBand", json!({ "agentId": agent_id }))
    }

    pub fn claude_code_mods_press_band(
        &self,
        agent_id: &str,
        generation: u64,
        action_id: &str,
    ) -> u64 {
        self.req(
            "claudeCodeMods/pressBand",
            json!({
                "agentId": agent_id,
                "generation": generation,
                "actionId": action_id,
            }),
        )
    }

    pub fn im_connector_watch(&self) -> u64 {
        self.req("imConnector/watch", json!({}))
    }

    pub fn im_connector_check(&self, id: &str) -> u64 {
        self.req("imConnector/check", json!({ "id": id }))
    }

    pub fn im_connector_create(&self, request: &Value) -> u64 {
        self.req("imConnector/create", json!({ "request": request }))
    }

    pub fn im_connector_update(&self, id: &str, patch: &Value) -> u64 {
        self.req("imConnector/update", json!({ "id": id, "patch": patch }))
    }

    pub fn im_connector_set_secret(&self, id: &str, secret: &str) -> u64 {
        self.req(
            "imConnector/setSecret",
            json!({ "id": id, "secret": secret }),
        )
    }

    pub fn im_connector_remove_bot(&self, id: &str) -> u64 {
        self.req("imConnector/removeBot", json!({ "id": id }))
    }

    pub fn im_connector_provision(&self, request: &Value) -> u64 {
        self.req("imConnector/provision", json!({ "request": request }))
    }

    pub fn cot_translation_limits(&self) -> u64 {
        self.req("cotTranslation/limits", json!({}))
    }

    pub fn chat_import_limits(&self) -> u64 {
        self.req("deepseekChatImport/limits", json!({}))
    }

    pub fn chat_import_upload(&self, workspace_id: &str, path: &str) -> u64 {
        self.req(
            "deepseekChatImport/upload",
            json!({ "workspaceId": workspace_id, "path": path }),
        )
    }

    pub fn cot_translation_translate(&self, request: &Value) -> u64 {
        self.req("cotTranslation/translate", json!({ "request": request }))
    }

    pub fn forge_review_threads(&self, url: &str, head_sha: &str, fresh: bool) -> u64 {
        self.req(
            "forgePanel/reviewThreads",
            json!({ "url": url, "headSha": head_sha, "fresh": fresh }),
        )
    }

    pub fn forge_review_thread_write(&self, url: &str, write: &Value) -> u64 {
        self.req(
            "forgePanel/reviewThreadWrite",
            json!({ "url": url, "write": write }),
        )
    }

    pub fn forge_review_submit(&self, url: &str, request: &Value) -> u64 {
        self.req(
            "forgePanel/reviewSubmit",
            json!({ "url": url, "request": request }),
        )
    }

    pub fn forge_panel_track(&self, session_id: &str, url: &str) -> u64 {
        self.req(
            "forgePanel/track",
            json!({ "sessionId": session_id, "url": url }),
        )
    }

    pub fn forge_change_request_review(
        &self,
        session_id: &str,
        url: &str,
        head_sha: &str,
        fresh: bool,
    ) -> u64 {
        self.req(
            "forgePanel/changeRequestReview",
            json!({ "sessionId": session_id, "url": url, "headSha": head_sha, "fresh": fresh }),
        )
    }

    pub fn forge_change_request_review_write(
        &self,
        session_id: &str,
        url: &str,
        write: &Value,
    ) -> u64 {
        self.req(
            "forgePanel/changeRequestReviewWrite",
            json!({ "sessionId": session_id, "url": url, "write": write }),
        )
    }

    pub fn worktree_create(
        &self,
        session_id: &str,
        name: Option<&str>,
        from: Option<&str>,
        fetch: Option<bool>,
    ) -> u64 {
        let mut params = json!({ "sessionId": session_id });
        if let Some(name) = name {
            params["name"] = json!(name);
        }
        if let Some(from) = from {
            params["from"] = json!(from);
        }
        if let Some(fetch) = fetch {
            params["fetch"] = json!(fetch);
        }
        self.req("worktrees/createRemote", params)
    }

    pub fn worktree_enter(&self, session_id: &str, name: &str) -> u64 {
        self.req(
            "worktrees/enterRemote",
            json!({ "sessionId": session_id, "name": name }),
        )
    }

    pub fn worktree_restore(
        &self,
        session_id: &str,
        path: &str,
        branch: &str,
        base_commit: &str,
        repository_root: &str,
    ) -> u64 {
        self.req(
            "worktrees/restoreRemote",
            json!({
                "sessionId": session_id,
                "path": path,
                "branch": branch,
                "baseCommit": base_commit,
                "repositoryRoot": repository_root,
            }),
        )
    }

    pub fn worktree_exit(&self, session_id: &str) -> u64 {
        self.req("worktrees/exitRemote", json!({ "sessionId": session_id }))
    }

    pub fn forge_panel_follow(&self, session_id: &str) -> u64 {
        self.req("forgePanel/follow", json!({ "sessionId": session_id }))
    }

    pub fn session_status_list(&self) -> u64 {
        self.req("session-status/list", json!({}))
    }

    pub fn agent_team_set_enabled(&self, session_id: &str, enabled: bool) -> u64 {
        self.req(
            "agentTeams/setEnabled",
            json!({ "agentId": session_id, "enabled": enabled }),
        )
    }

    pub fn session_context_pressure(&self, session_id: &str) -> u64 {
        self.req(
            "session/context-pressure",
            json!({ "sessionId": session_id }),
        )
    }

    pub fn session_status_mark(&self, session_id: &str, action: &Value) -> u64 {
        self.req(
            "session-status/mark",
            json!({ "sessionId": session_id, "action": action }),
        )
    }

    pub fn skills_get(&self, name: &str, cwd: &str) -> u64 {
        self.req("skills/get", json!({ "name": name, "cwd": cwd }))
    }

    pub fn feedback_list(&self, session_id: &str) -> u64 {
        self.req("feedback/list", json!({ "sessionId": session_id }))
    }

    pub fn feedback_put(
        &self,
        session_id: &str,
        message_id: &str,
        rating: &str,
        version: Option<&str>,
        note: Option<&str>,
        category: Option<&str>,
    ) -> u64 {
        let mut params = json!({
            "sessionId": session_id,
            "messageId": message_id,
            "rating": rating,
            "ifVersion": version
        });
        if let Some(note) = note {
            params["note"] = json!(note);
        }
        if let Some(category) = category {
            params["category"] = json!(category);
        }
        self.req("feedback/put", params)
    }

    pub fn feedback_delete(&self, session_id: &str, message_id: &str, version: &str) -> u64 {
        self.req(
            "feedback/delete",
            json!({ "sessionId": session_id, "messageId": message_id, "ifVersion": version }),
        )
    }

    pub fn set_working_directory(&self, session_id: &str, path: &str) -> u64 {
        self.req(
            "session/working-directory/set",
            json!({ "sessionId": session_id, "path": path }),
        )
    }

    pub fn respond(&self, id: RpcId, result: Value) {
        self.backend.respond(id, result);
    }

    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    pub fn shutdown(&self) {
        if self.shutting_down.swap(true, Ordering::SeqCst) {
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.backend.shutdown(id);
    }

    pub(super) fn req(&self, method: &str, params: Value) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, method, params);
        id
    }

    pub(super) fn send(&self, id: u64, method: &str, params: Value) {
        self.backend.dispatch(id, method, params);
    }
}
