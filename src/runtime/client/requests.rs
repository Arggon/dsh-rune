use super::*;

impl Bridge {
    /// Remove one credential value.
    pub fn credential_unset(&self, reference: &str) -> u64 {
        self.req("credentials/unset", json!({ "ref": reference }))
    }

    /// Read the Host product-analytics collection policy snapshot.
    pub fn product_analytics_enabled(&self) -> u64 {
        self.req("productAnalytics/enabled", json!({}))
    }

    /// Report one gated product event to Host intake.
    pub fn product_analytics_report(&self, event: &Value) -> u64 {
        self.req("productAnalytics/report", json!({ "event": event }))
    }

    /// List configured plugin market indexes.
    pub fn market_indexes(&self) -> u64 {
        self.req("market/list-indexes", json!({}))
    }

    /// Replace configured plugin market indexes.
    pub fn market_set_indexes(&self, urls: &[String]) -> u64 {
        self.req("market/set-indexes", json!({ "urls": urls }))
    }

    /// Search one configured plugin market index.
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

    /// Read one market entry's long description.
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

    /// Act on one action card, optionally carrying the card-kind payload.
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

    /// Read catalog details for one plugin-recommendation card.
    pub fn action_card_describe(&self, session_id: &str, card_id: &str) -> u64 {
        self.req(
            "action-cards/describe",
            json!({
                "sessionId": session_id,
                "cardId": card_id,
            }),
        )
    }

    /// Create one Host schedule task from validated params.
    pub fn schedule_create(&self, params: Value) -> u64 {
        self.req("schedule/create", params)
    }

    /// List the official connector catalog embedded in the runtime.
    pub fn connectors_catalog(&self) -> u64 {
        self.req("connectors/catalog", json!({}))
    }

    /// Request the Host schedule catalog.
    pub fn schedule_catalog(&self) -> u64 {
        self.req("schedule/catalog", json!({}))
    }

    /// Snapshot the background jobs one session can see.
    pub fn jobs_list(&self, session_id: &str) -> u64 {
        self.req("jobs/list", json!({ "sessionId": session_id }))
    }

    /// Stop one background job on the human's behalf.
    pub fn jobs_kill(&self, session_id: &str, job_id: &str) -> u64 {
        self.req(
            "jobs/kill",
            json!({ "sessionId": session_id, "jobId": job_id }),
        )
    }

    /// Read one job's retained output from an absolute offset.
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
    /// Pause, resume, edit, or delete one scheduled task.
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

    /// Run one scheduled task now.
    pub fn schedule_run(&self, task: &str) -> u64 {
        self.req("schedule/run", json!({ "id": task }))
    }

    /// Rename one persisted or live session.
    pub fn rename_session(&self, session_id: &str, title: &str) -> u64 {
        self.req(
            "session/rename",
            json!({ "sessionId": session_id, "title": title }),
        )
    }

    /// Fork one session at its latest completed-turn boundary.
    pub fn fork_session(&self, session_id: &str) -> u64 {
        self.req("session/fork", json!({ "sessionId": session_id }))
    }

    /// Fork a Session at one inclusive completed source event.
    pub fn fork_session_at(&self, session_id: &str, seq: u64) -> u64 {
        self.req(
            "session/fork",
            json!({ "sessionId": session_id, "atSeq": seq }),
        )
    }

    /// Fork a session into a side conversation; the Host selects the cut
    /// point and the response result carries the child `{sessionId}`.
    pub fn sidechat_fork(&self, session_id: &str) -> u64 {
        self.req("sidechat/fork", json!({ "sessionId": session_id }))
    }

    /// Retry the latest eligible failed generation.
    pub fn retry_session(&self, session_id: &str) -> u64 {
        self.req("session/retry", json!({ "sessionId": session_id }))
    }

    /// Cancel the active turn of a live session, keeping queued input.
    pub fn cancel_session(&self, session_id: &str) -> u64 {
        self.req("session/cancel", json!({ "sessionId": session_id }))
    }

    /// Replace the text of one queued prompt.
    pub fn queued_edit(&self, session_id: &str, item_id: &str, text: &str) -> u64 {
        self.req(
            "session/queue/edit",
            json!({ "sessionId": session_id, "itemId": item_id, "text": text }),
        )
    }

    /// Remove one queued prompt.
    pub fn queued_remove(&self, session_id: &str, item_id: &str) -> u64 {
        self.req(
            "session/queue/remove",
            json!({ "sessionId": session_id, "itemId": item_id }),
        )
    }

    /// Steer the running turn toward one queued prompt.
    pub fn queued_steer(&self, session_id: &str, item_id: &str) -> u64 {
        self.req(
            "session/queue/steer",
            json!({ "sessionId": session_id, "itemId": item_id }),
        )
    }

    /// Read DeepSeek account status and links.
    pub fn account_state(&self) -> u64 {
        self.req("account/state", json!({}))
    }

    /// Read the account profile.
    pub fn account_profile(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/profile",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    /// Read account wallet balances.
    pub fn account_balance(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/balance",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    /// Remove the local account grant.
    pub fn account_sign_out(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/sign-out",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    /// Start browser sign-in for the DeepSeek account.
    pub fn account_sign_in(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/sign-in",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    /// Cancel one pending account sign-in attempt.
    pub fn account_cancel_sign_in(&self, attempt: &str) -> u64 {
        self.req("account/cancel-sign-in", json!({ "attemptId": attempt }))
    }

    /// Read unconsumed DeepSeek account notifications.
    pub fn account_notifications(&self, locale: &str, offset: i64) -> u64 {
        self.req(
            "account/notifications",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        )
    }

    /// Report an account-notification interaction.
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

    /// List slash commands available in one session.
    pub fn commands_list(&self, session_id: &str) -> u64 {
        self.req("commands/list", json!({ "sessionId": session_id }))
    }

    /// List the Host skill inventory for a working directory.
    pub fn skills_list(&self, cwd: &str) -> u64 {
        self.req("skills/list", json!({ "cwd": cwd }))
    }

    /// Transcribe one finished WAV recording through the Host speech wire.
    pub fn speech_transcribe(&self, audio_base64: &str) -> u64 {
        self.req("speech/transcribe", json!({ "audioBase64": audio_base64 }))
    }

    /// Read the speech provider roster, resolved selection, and intake limits.
    pub fn speech_catalog(&self) -> u64 {
        self.req("speech/catalog", json!({}))
    }

    /// Persist recognition preferences; omitted patch fields keep saved values.
    #[allow(dead_code)] // wire-complete: no preference UI calls it yet
    pub fn speech_configure(&self, patch: Value) -> u64 {
        self.req("speech/configure", json!({ "patch": patch }))
    }

    /// Start preparing one provider's resources, e.g. a local model download.
    pub fn speech_prepare(&self, provider_id: &str, download_source: Option<&str>) -> u64 {
        let mut params = json!({ "providerId": provider_id });
        if let Some(source) = download_source {
            params["options"] = json!({ "downloadSource": source });
        }
        self.req("speech/prepare", params)
    }

    /// Cancel one provider's in-flight resource preparation.
    pub fn speech_cancel_preparation(&self, provider_id: &str) -> u64 {
        self.req(
            "speech/cancel-preparation",
            json!({ "providerId": provider_id }),
        )
    }

    /// Read execution environments, selection, and start directory.
    pub fn environment_state(&self, session_id: &str) -> u64 {
        self.req(
            "environmentOption/state",
            json!({ "sessionId": session_id }),
        )
    }

    /// List one directory of an execution environment.
    pub fn environment_list_directories(&self, handle: &str, path: &str) -> u64 {
        self.req(
            "environmentOption/listDirectories",
            json!({ "handle": handle, "path": path }),
        )
    }

    /// Record the execution environment and cwd for a session.
    pub fn environment_set_selection(&self, session_id: &str, handle: &str, cwd: &str) -> u64 {
        self.req(
            "environmentOption/setSelection",
            json!({ "sessionId": session_id, "handle": handle, "cwd": cwd }),
        )
    }

    /// Return a session's tool calls to the local machine.
    pub fn environment_clear_selection(&self, session_id: &str) -> u64 {
        self.req(
            "environmentOption/clearSelection",
            json!({ "sessionId": session_id }),
        )
    }

    /// Plan one read-aloud reading from its session and message identity.
    pub fn read_aloud_plan(&self, session_id: &str, message_id: &str) -> u64 {
        self.req(
            "readAloud/plan",
            json!({ "sessionId": session_id, "messageId": message_id }),
        )
    }

    /// Save the voice later readings use.
    pub fn read_aloud_configure(&self, voice: &str) -> u64 {
        self.req("readAloud/configure", json!({ "voice": voice }))
    }

    /// First status item of the `readAloud/follow` stream (voices,
    /// configured voice, sample rate) via the WatchFirst plan.
    #[allow(dead_code)] // requested on Settings>General open; see request_read_aloud_follow
    pub fn read_aloud_follow(&self) -> u64 {
        self.req("readAloud/follow", json!({}))
    }

    /// Synthesize one planned segment; frames arrive as successive
    /// `Event::Response`s under the returned id, ending with the
    /// `{streamEnded: true}` marker.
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

    /// Audition one voice; frames arrive like `read_aloud_synthesize`.
    #[allow(dead_code)] // wire-complete: no sample UI calls it yet
    pub fn read_aloud_sample(&self, voice: &str, language: &str) -> u64 {
        self.req(
            "readAloud/sample",
            json!({ "voice": voice, "language": language }),
        )
    }

    /// Cancel the stream behind a synthesize/sample request id.
    pub fn read_aloud_cancel(&self, id: u64) -> u64 {
        self.req("readAloud/cancel", json!({ "id": id }))
    }

    /// Open the Claude Code mods band watch stream for a session (`agentId`);
    /// snapshots arrive as successive `Event::Response`s under the returned
    /// id, ending with `{streamEnded: true}` on host half-close or a typed
    /// error when the namespace is absent. Cancel via `read_aloud_cancel`.
    pub fn claude_code_mods_watch_band(&self, agent_id: &str) -> u64 {
        self.req("claudeCodeMods/watchBand", json!({ "agentId": agent_id }))
    }

    /// Press one band button of the named generation; the unary result is
    /// the snapshot after the press.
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

    /// Open the IM connector watch (first snapshot as unary result).
    pub fn im_connector_watch(&self) -> u64 {
        self.req("imConnector/watch", json!({}))
    }

    /// Check one IM bot's platform-application readiness.
    pub fn im_connector_check(&self, id: &str) -> u64 {
        self.req("imConnector/check", json!({ "id": id }))
    }

    /// Create one IM bot from its platform credentials; the request nests
    /// under `request`, mirroring `cot_translation_translate`.
    pub fn im_connector_create(&self, request: &Value) -> u64 {
        self.req("imConnector/create", json!({ "request": request }))
    }

    /// Replace fields of one stored IM bot; omitted patch fields keep
    /// their stored value.
    pub fn im_connector_update(&self, id: &str, patch: &Value) -> u64 {
        self.req("imConnector/update", json!({ "id": id, "patch": patch }))
    }

    /// Replace one IM bot's application secret.
    pub fn im_connector_set_secret(&self, id: &str, secret: &str) -> u64 {
        self.req(
            "imConnector/setSecret",
            json!({ "id": id, "secret": secret }),
        )
    }

    /// Delete one IM bot, its admission rule, and its secret record.
    pub fn im_connector_remove_bot(&self, id: &str) -> u64 {
        self.req("imConnector/removeBot", json!({ "id": id }))
    }

    /// Start platform provisioning of one IM bot (QR/link flow); frames
    /// arrive as successive `Event::Response`s under the returned id
    /// (`notice` frames, then the final `created` frame; stream end is
    /// `{streamEnded: true}`), mirroring `read_aloud_synthesize`. Cancel
    /// via `read_aloud_cancel` (the generic stream-cancel intercept).
    pub fn im_connector_provision(&self, request: &Value) -> u64 {
        self.req("imConnector/provision", json!({ "request": request }))
    }

    /// Read expanded-reasoning translation preferences and the request limit.
    pub fn cot_translation_limits(&self) -> u64 {
        self.req("cotTranslation/limits", json!({}))
    }

    /// Read the DeepSeek chat import upload-size limit before picking a
    /// file; the bridge response carries `{maxUploadBytes}` (owner-only
    /// on the host, so a non-owner principal gets a typed error).
    pub fn chat_import_limits(&self) -> u64 {
        self.req("deepseekChatImport/limits", json!({}))
    }

    /// Upload one staged export archive through the remote backend's
    /// synthetic `deepseekChatImport/upload` intercept (raw POST with
    /// progress frames under this request id).
    pub fn chat_import_upload(&self, workspace_id: &str, path: &str) -> u64 {
        self.req(
            "deepseekChatImport/upload",
            json!({ "workspaceId": workspace_id, "path": path }),
        )
    }

    /// Translate one complete reasoning fragment through the selected route.
    pub fn cot_translation_translate(&self, request: &Value) -> u64 {
        self.req("cotTranslation/translate", json!({ "request": request }))
    }

    /// Read the review threads of one change request at its head
    /// (`forgePanel/reviewThreads`, review-page twin). The result is a
    /// `ForgeReviewData` value; a host without a warm snapshot answers
    /// a typed refusal and the caller keeps the CLI path.
    pub fn forge_review_threads(&self, url: &str, head_sha: &str, fresh: bool) -> u64 {
        self.req(
            "forgePanel/reviewThreads",
            json!({ "url": url, "headSha": head_sha, "fresh": fresh }),
        )
    }

    /// Write to the review threads of one change request
    /// (`forgePanel/reviewThreadWrite`): reply, resolve, edit/delete,
    /// add-pending, submit/discard-pending, fenced by the write's own
    /// `headSha`. The result is a `ForgeReviewWriteResult` value.
    pub fn forge_review_thread_write(&self, url: &str, write: &Value) -> u64 {
        self.req(
            "forgePanel/reviewThreadWrite",
            json!({ "url": url, "write": write }),
        )
    }

    /// Submit one completed review or line comment on a change request
    /// (`forgePanel/reviewSubmit`). The result is a
    /// `ForgeReviewResult` value.
    pub fn forge_review_submit(&self, url: &str, request: &Value) -> u64 {
        self.req(
            "forgePanel/reviewSubmit",
            json!({ "url": url, "request": request }),
        )
    }

    /// Bind one change request to a session (`forgePanel/track`): the
    /// session-scoped twin reads require this binding first. The result
    /// is void; a typed error only marks the binding unusable here.
    pub fn forge_panel_track(&self, session_id: &str, url: &str) -> u64 {
        self.req(
            "forgePanel/track",
            json!({ "sessionId": session_id, "url": url }),
        )
    }

    /// Read the review threads of the change request bound to a session
    /// (`forgePanel/changeRequestReview`). The result is the same
    /// `ForgeReviewData` value as `forge_review_threads`.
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

    /// Write to the review threads bound to a session
    /// (`forgePanel/changeRequestReviewWrite`): same write values and
    /// `ForgeReviewWriteResult` outcome as `forge_review_thread_write`.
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

    /// Create a Host worktree for one session (`worktrees/createRemote`):
    /// the Host creates the branch and checkout, enters it (recording
    /// `plugin:worktree/created`), and returns the created checkout.
    /// Absent optionals keep the Host defaults (generated name, HEAD,
    /// no fetch).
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

    /// Enter an existing Host worktree of one session
    /// (`worktrees/enterRemote`): the Host moves the session into the
    /// pool checkout `name` (recording `plugin:worktree/entered`) and
    /// returns the entered checkout.
    pub fn worktree_enter(&self, session_id: &str, name: &str) -> u64 {
        self.req(
            "worktrees/enterRemote",
            json!({ "sessionId": session_id, "name": name }),
        )
    }

    /// Restore a removed Host worktree for one session
    /// (`worktrees/restoreRemote`): checked out again at its recorded
    /// directory without moving the session; the result carries the
    /// restored path and whether the branch was recreated.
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

    /// Return one session from its Host worktree to the checkout it
    /// entered that worktree from (`worktrees/exitRemote`); the result
    /// is the worktree the session left.
    #[allow(dead_code)] // wire-complete: no exit-worktree UI action calls it yet
    pub fn worktree_exit(&self, session_id: &str) -> u64 {
        self.req("worktrees/exitRemote", json!({ "sessionId": session_id }))
    }

    /// Open the forge panel follow stream for a session
    /// (`forgePanel/follow`); panel states arrive as successive
    /// `Event::Response`s under the returned id, ending with
    /// `{streamEnded: true}` on host half-close or a typed error when
    /// the namespace is absent. Opening the stream registers the host
    /// watch that polls bound change requests, warming the snapshots
    /// the review-thread reads fence on. Cancel via `read_aloud_cancel`.
    pub fn forge_panel_follow(&self, session_id: &str) -> u64 {
        self.req("forgePanel/follow", json!({ "sessionId": session_id }))
    }

    /// Read Host-shared session reading records.
    pub fn session_status_list(&self) -> u64 {
        self.req("session-status/list", json!({}))
    }

    /// Read one session's Host token-meter context pressure.
    pub fn session_context_pressure(&self, session_id: &str) -> u64 {
        self.req(
            "session/context-pressure",
            json!({ "sessionId": session_id }),
        )
    }

    /// Record one reading-state change for a session on the Host.
    pub fn session_status_mark(&self, session_id: &str, action: &Value) -> u64 {
        self.req(
            "session-status/mark",
            json!({ "sessionId": session_id, "action": action }),
        )
    }

    /// Load one skill definition for a working directory.
    pub fn skills_get(&self, name: &str, cwd: &str) -> u64 {
        self.req("skills/get", json!({ "name": name, "cwd": cwd }))
    }

    /// Read message feedback for one session.
    pub fn feedback_list(&self, session_id: &str) -> u64 {
        self.req("feedback/list", json!({ "sessionId": session_id }))
    }

    /// Rate one assistant message.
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

    /// Remove one message rating.
    pub fn feedback_delete(&self, session_id: &str, message_id: &str, version: &str) -> u64 {
        self.req(
            "feedback/delete",
            json!({ "sessionId": session_id, "messageId": message_id, "ifVersion": version }),
        )
    }

    /// Change one session's working directory and return the validated path in
    /// the [`Event::Response`] result.
    pub fn set_working_directory(&self, session_id: &str, path: &str) -> u64 {
        self.req(
            "session/working-directory/set",
            json!({ "sessionId": session_id, "path": path }),
        )
    }

    /// Answer a runtime request (approval or user question), echoing its id.
    ///
    /// The result is sent as-is: `{"outcome":"allowed-once"}`, `{"answers":[…]}`,
    /// or `{"cancelled":true}`. Answering never blocks the reader; the runtime
    /// waits for this call.
    pub fn respond(&self, id: RpcId, result: Value) {
        self.backend.respond(id, result);
    }

    /// Drain one queued event without blocking.
    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Ask the runtime to shut down and reap it in the background.
    ///
    /// Idempotent and non-blocking: queues `shutdown`, closes the child's stdin,
    /// then lets the owner thread run the bounded ladder (EOF ≤6 s, `SIGTERM`
    /// ≤3 s, `SIGKILL` ≤3 s). The UI never waits for the process to exit.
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
