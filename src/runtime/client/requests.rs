use super::*;

impl Bridge {
    /// Remove one credential value.
    pub fn credential_unset(&self, reference: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "credentials/unset", json!({ "ref": reference }));
        id
    }


    /// Read the Host product-analytics collection policy snapshot.
    pub fn product_analytics_enabled(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "productAnalytics/enabled", json!({}));
        id
    }

    /// Report one gated product event to Host intake.
    pub fn product_analytics_report(&self, event: &Value) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "productAnalytics/report", json!({ "event": event }));
        id
    }

    /// List configured plugin market indexes.
    pub fn market_indexes(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "market/list-indexes", json!({}));
        id
    }

    /// Replace configured plugin market indexes.
    pub fn market_set_indexes(&self, urls: &[String]) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "market/set-indexes", json!({ "urls": urls }));
        id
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
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut params = json!({ "url": url, "text": text, "offset": offset, "limit": limit });
        if let Some(category) = category {
            params["category"] = json!(category);
        }
        self.send(
            id,
            "market/search",
            params,
        );
        id
    }

    /// Read one market entry's long description.
    pub fn market_detail(&self, url: &str, name: &str, version: &str, language: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "market/read-detail",
            json!({
                "url": url,
                "name": name,
                "version": version,
                "language": language,
            }),
        );
        id
    }

    /// Act on one action card, optionally carrying the card-kind payload.
    pub fn action_card_act(&self, session_id: &str, card_id: &str, verb: &str, payload: Option<Value>) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut params = json!({
            "sessionId": session_id,
            "cardId": card_id,
            "verb": verb,
        });
        if let Some(payload) = payload {
            params["payload"] = payload;
        }
        self.send(id, "action-cards/act", params);
        id
    }

    /// Read catalog details for one plugin-recommendation card.
    pub fn action_card_describe(&self, session_id: &str, card_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "action-cards/describe",
            json!({
                "sessionId": session_id,
                "cardId": card_id,
            }),
        );
        id
    }

    /// Create one Host schedule task from validated params.
    pub fn schedule_create(&self, params: Value) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "schedule/create", params);
        id
    }

    /// List the official connector catalog embedded in the runtime.
    pub fn connectors_catalog(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "connectors/catalog", json!({}));
        id
    }

    /// Request the Host schedule catalog.
    pub fn schedule_catalog(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "schedule/catalog", json!({}));
        id
    }

    /// Snapshot the background jobs one session can see.
    pub fn jobs_list(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "jobs/list", json!({ "sessionId": session_id }));
        id
    }

    /// Stop one background job on the human's behalf.
    pub fn jobs_kill(&self, session_id: &str, job_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "jobs/kill", json!({ "sessionId": session_id, "jobId": job_id }));
        id
    }

    /// Read one job's retained output from an absolute offset.
    pub fn jobs_observe(&self, session_id: Option<&str>, job_id: &str, from: Option<u64>) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut params = json!({ "jobId": job_id });
        if let Some(session_id) = session_id {
            params["sessionId"] = json!(session_id);
        }
        if let Some(from) = from {
            params["from"] = json!(from);
        }
        self.send(id, "jobs/observe", params);
        id
    }
    /// Pause, resume, edit, or delete one scheduled task.
    pub fn schedule_edit(
        &self,
        task: &str,
        action: &str,
        patch: Option<Value>,
        expected_updated_at: Option<&str>,
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut params = json!({ "id": task, "action": action });
        if let Some(patch) = patch {
            params["patch"] = patch;
        }
        if let Some(expected) = expected_updated_at {
            params["expectedUpdatedAt"] = json!(expected);
        }
        self.send(id, "schedule/edit", params);
        id
    }

    /// Run one scheduled task now.
    pub fn schedule_run(&self, task: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "schedule/run", json!({ "id": task }));
        id
    }

    /// Rename one persisted or live session.
    pub fn rename_session(&self, session_id: &str, title: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "session/rename",
            json!({ "sessionId": session_id, "title": title }),
        );
        id
    }

    /// Fork one session at its latest completed-turn boundary.
    pub fn fork_session(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/fork", json!({ "sessionId": session_id }));
        id
    }

    /// Fork a Session at one inclusive completed source event.
    pub fn fork_session_at(&self, session_id: &str, seq: u64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "session/fork",
            json!({ "sessionId": session_id, "atSeq": seq }),
        );
        id
    }

    /// Retry the latest eligible failed generation.
    pub fn retry_session(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/retry", json!({ "sessionId": session_id }));
        id
    }

    /// Cancel the active turn of a live session, keeping queued input.
    pub fn cancel_session(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/cancel", json!({ "sessionId": session_id }));
        id
    }

    /// Replace the text of one queued prompt.
    pub fn queued_edit(&self, session_id: &str, item_id: &str, text: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "session/queue/edit",
            json!({ "sessionId": session_id, "itemId": item_id, "text": text }),
        );
        id
    }

    /// Remove one queued prompt.
    pub fn queued_remove(&self, session_id: &str, item_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "session/queue/remove",
            json!({ "sessionId": session_id, "itemId": item_id }),
        );
        id
    }

    /// Steer the running turn toward one queued prompt.
    pub fn queued_steer(&self, session_id: &str, item_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "session/queue/steer",
            json!({ "sessionId": session_id, "itemId": item_id }),
        );
        id
    }

    /// Read DeepSeek account status and links.
    pub fn account_state(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "account/state", json!({}));
        id
    }

    /// Read the account profile.
    pub fn account_profile(&self, locale: &str, offset: i64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "account/profile",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        );
        id
    }

    /// Read account wallet balances.
    pub fn account_balance(&self, locale: &str, offset: i64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "account/balance",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        );
        id
    }

    /// Remove the local account grant.
    pub fn account_sign_out(&self, locale: &str, offset: i64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "account/sign-out",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        );
        id
    }

    /// Start browser sign-in for the DeepSeek account.
    pub fn account_sign_in(&self, locale: &str, offset: i64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "account/sign-in",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        );
        id
    }

    /// Cancel one pending account sign-in attempt.
    pub fn account_cancel_sign_in(&self, attempt: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "account/cancel-sign-in",
            json!({ "attemptId": attempt }),
        );
        id
    }

    /// Read unconsumed DeepSeek account notifications.
    pub fn account_notifications(&self, locale: &str, offset: i64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "account/notifications",
            json!({ "locale": locale, "timezoneOffsetSeconds": offset }),
        );
        id
    }

    /// Report an account-notification interaction.
    pub fn account_notification_event(&self, id: &str, event: &str, locale: &str, offset: i64) -> u64 {
        let request = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            request,
            "account/notification-event",
            json!({
                "id": id,
                "event": event,
                "locale": locale,
                "timezoneOffsetSeconds": offset
            }),
        );
        request
    }

    /// List slash commands available in one session.
    pub fn commands_list(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "commands/list", json!({ "sessionId": session_id }));
        id
    }

    /// List the Host skill inventory for a working directory.
    pub fn skills_list(&self, cwd: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "skills/list", json!({ "cwd": cwd }));
        id
    }

    /// Transcribe one finished WAV recording through the Host speech wire.
    pub fn speech_transcribe(&self, audio_base64: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "speech/transcribe", json!({ "audioBase64": audio_base64 }));
        id
    }

    /// Read Host-shared session reading records.
    pub fn session_status_list(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session-status/list", json!({}));
        id
    }

    /// Read one session's Host token-meter context pressure.
    pub fn session_context_pressure(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session/context-pressure", json!({ "sessionId": session_id }));
        id
    }

    /// Record one reading-state change for a session on the Host.
    pub fn session_status_mark(&self, session_id: &str, action: &Value) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "session-status/mark", json!({ "sessionId": session_id, "action": action }));
        id
    }

    /// Load one skill definition for a working directory.
    pub fn skills_get(&self, name: &str, cwd: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "skills/get", json!({ "name": name, "cwd": cwd }));
        id
    }

    /// Read message feedback for one session.
    pub fn feedback_list(&self, session_id: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "feedback/list", json!({ "sessionId": session_id }));
        id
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
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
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
        self.send(
            id,
            "feedback/put",
            params,
        );
        id
    }

    /// Remove one message rating.
    pub fn feedback_delete(&self, session_id: &str, message_id: &str, version: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "feedback/delete",
            json!({ "sessionId": session_id, "messageId": message_id, "ifVersion": version }),
        );
        id
    }

    /// Change one session's working directory and return the validated path in
    /// the [`Event::Response`] result.
    pub fn set_working_directory(&self, session_id: &str, path: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "session/working-directory/set",
            json!({ "sessionId": session_id, "path": path }),
        );
        id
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

    /// Last [`STDERR_RING_LINES`] stderr lines, oldest first.
    pub fn stderr_tail(&self) -> String {
        self.backend.stderr_tail()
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

    pub(super) fn send(&self, id: u64, method: &str, params: Value) {
        self.backend.dispatch(id, method, params);
    }
}
