//! The runtime bridge: one DSH SDK subprocess owned by the app.
//!
//! [`Bridge`] is the only public type here. It queues frames for a writer
//! thread, drains [`Event`]s produced by the reader thread, and exposes the
//! handshake and turn entry points. Worker threads live in
//! [`super::transport`]; wire decoding lives in [`super::protocol`].
//!
//! The bridge never blocks the UI: every method either enqueues a frame or
//! reads an already-queued event. Answers to runtime requests (approvals, user
//! questions) are sent later with [`Bridge::respond`], so the reader never waits
//! on the UI.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::launch::{self, LaunchError, ProcessEnvironment};
use super::protocol::RpcId;
use super::transport::{self, TimerMsg, WriteJob};
use super::{Event, Options};

/// Bound on the `initialize` handshake; a silent runtime fails the handshake.
pub const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(10);
/// Number of stderr lines retained for diagnostics.
pub use super::transport::STDERR_RING_LINES;

/// Why a bridge could not be created.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// Repository, entry point, or Node executable is missing.
    #[error("cannot launch the DSH runtime: {0}")]
    Launch(#[from] LaunchError),
    /// The process or one of its worker threads could not be started.
    #[error("failed to start {program}: {source}")]
    Spawn {
        /// Program (or thread) that was attempted.
        program: PathBuf,
        /// Underlying failure.
        #[source]
        source: std::io::Error,
    },
    /// A piped standard stream is unavailable after spawn.
    #[error("runtime process has no piped {0}")]
    MissingPipe(&'static str),
}

/// The running SDK runtime: queue frames, drain events, shut down cleanly.
///
/// `Bridge` is intentionally single-owner: it holds the event receiver, so it
/// is [`Send`] but not [`Sync`]. Keep it on the UI thread and call
/// [`Bridge::try_recv`] when [`Bridge::spawn`]'s wake callback fires.
pub struct Bridge {
    writer: Sender<WriteJob>,
    events: std::sync::mpsc::Receiver<Event>,
    stderr: Arc<Mutex<std::collections::VecDeque<String>>>,
    next_id: AtomicU64,
    initialize_id: Arc<AtomicU64>,
    ignored_ids: Arc<Mutex<HashSet<u64>>>,
    timers: Sender<TimerMsg>,
    shutdown: Sender<()>,
    dead: Arc<AtomicBool>,
    shutting_down: AtomicBool,
    cwd: PathBuf,
    provider: String,
    model: String,
    reasoning_effort: Option<String>,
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

        let ignored_ids = Arc::new(Mutex::new(HashSet::new()));
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::from(wake);
        let transport =
            transport::start(child, stdin, stdout, stderr, wake, Arc::clone(&ignored_ids))
                .map_err(|source| StartError::Spawn {
                    program: "runtime worker threads".into(),
                    source,
                })?;

        let cwd = if options.cwd.is_absolute() {
            options.cwd.clone()
        } else {
            std::env::current_dir()
                .map(|current| current.join(&options.cwd))
                .unwrap_or_else(|_| options.cwd.clone())
        };
        Ok(Bridge {
            writer: transport.writer,
            events: transport.events,
            stderr: Arc::clone(&transport.shared.stderr),
            next_id: AtomicU64::new(1),
            initialize_id: Arc::clone(&transport.shared.initialize_id),
            ignored_ids,
            timers: transport.timers,
            shutdown: transport.shutdown,
            dead: Arc::clone(&transport.shared.dead),
            shutting_down: AtomicBool::new(false),
            cwd,
            provider: options.provider,
            model: options.model,
            reasoning_effort: options.reasoning_effort,
        })
    }

    /// Send the process-wide handshake and return its request id.
    ///
    /// A successful response produces [`Event::Ready`]; an error response, or
    /// silence for [`INITIALIZE_TIMEOUT`], produces [`Event::StartFailed`]. The
    /// child stays alive after a failure so the caller can retry with a
    /// different route; only transport death produces [`Event::Disconnected`].
    pub fn initialize(&self, approval_requests: bool, user_questions: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut params = json!({
            "cwd": self.cwd.to_string_lossy(),
            "provider": self.provider,
            "model": self.model,
            "approvalRequests": approval_requests,
            "capabilities": { "userQuestions": user_questions },
        });
        if let Some(effort) = &self.reasoning_effort {
            params["reasoningEffort"] = json!(effort);
        }
        self.initialize_id.store(id, Ordering::SeqCst);
        if self.dead.load(Ordering::SeqCst) {
            // The transport already reported its disconnect; do not arm a timer
            // that would report a second, misleading failure ten seconds later.
            self.initialize_id.store(0, Ordering::SeqCst);
            return id;
        }
        let _ = self.timers.send(TimerMsg::Arm {
            id,
            after: INITIALIZE_TIMEOUT,
        });
        self.send(id, "initialize", params);
        id
    }

    /// Queue one user turn through the runtime's routed input entry
    /// (`session/query`), so native commands such as `/compact` still work.
    ///
    /// The response is an [`Event::Response`] carrying `{kind:"prompt",
    /// messageId}` or `{kind:"command", execution}`; it is an enqueue receipt,
    /// not completion — completion arrives as session events and
    /// [`Event::SessionStatus`].
    pub fn prompt(&self, session_id: &str, text: &str, time_zone: Option<&str>) -> u64 {
        let mut params = json!({
            "sessionId": session_id,
            "contentBlocks": [{ "type": "text", "text": text }],
        });
        if let Some(zone) = time_zone {
            params["timeZone"] = json!(zone);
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
        self.prompt_blocks(session_id, text, Some((mime, data, name)), None, time_zone)
    }

    /// Submit a prompt with either or both attachment kinds.
    pub fn prompt_blocks(
        &self,
        session_id: &str,
        text: &str,
        image: Option<(&str, &str, &str)>,
        file_receipt: Option<&str>,
        time_zone: Option<&str>,
    ) -> u64 {
        let mut blocks = vec![json!({ "type": "text", "text": text })];
        if let Some((mime, data, name)) = image {
            blocks.push(json!({ "type": "image", "mimeType": mime, "data": data, "name": name }));
        }
        if let Some(receipt) = file_receipt {
            blocks.push(json!({ "type": "file", "receiptId": receipt }));
        }
        let mut params = json!({
            "sessionId": session_id,
            "contentBlocks": blocks,
        });
        if let Some(zone) = time_zone {
            params["timeZone"] = json!(zone);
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

    /// Install one bundle spec through the plugin manager.
    pub fn install_plugin(&self, spec: &str, enabled: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "plugins/install",
            json!({ "spec": spec, "enabled": enabled }),
        );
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

    /// Remove one credential value.
    pub fn credential_unset(&self, reference: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "credentials/unset", json!({ "ref": reference }));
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

    /// Act on one action card.
    pub fn action_card_act(&self, session_id: &str, card_id: &str, verb: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(
            id,
            "action-cards/act",
            json!({
                "sessionId": session_id,
                "cardId": card_id,
                "verb": verb,
            }),
        );
        id
    }

    /// Request the Host schedule catalog.
    pub fn schedule_catalog(&self) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.send(id, "schedule/catalog", json!({}));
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
        let _ = self
            .writer
            .send(WriteJob::Frame(super::protocol::response_frame(
                &id, result,
            )));
    }

    /// Drain one queued event without blocking.
    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Last [`STDERR_RING_LINES`] stderr lines, oldest first.
    pub fn stderr_tail(&self) -> String {
        self.stderr
            .lock()
            .map(|ring| ring.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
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
        if let Ok(mut ignored) = self.ignored_ids.lock() {
            ignored.insert(id);
        }
        let _ = self
            .writer
            .send(WriteJob::Frame(super::protocol::request_frame(
                id, "shutdown", None,
            )));
        let _ = self.writer.send(WriteJob::Close);
        let _ = self.shutdown.send(());
    }

    fn send(&self, id: u64, method: &str, params: Value) {
        let _ = self
            .writer
            .send(WriteJob::Frame(super::protocol::request_frame(
                id,
                method,
                Some(params),
            )));
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Drain events until one matches or the deadline passes.
    fn wait_for(
        bridge: &Bridge,
        timeout: Duration,
        predicate: impl Fn(&Event) -> bool,
    ) -> Option<Event> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            while let Some(event) = bridge.try_recv() {
                if predicate(&event) {
                    return Some(event);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    /// Manual end-to-end smoke: real Node runtime, real handshake, real shutdown.
    ///
    /// Ignored by default because it needs a complete DSH checkout with
    /// `node_modules` plus a Node executable; every other test in this module is
    /// pure. Run it explicitly when the fixture above is available:
    /// `DSH_RUNE_REPO=/path/to/deepseek-harness cargo test -- --ignored`.
    #[test]
    #[ignore = "spawns the real DSH runtime; run with: cargo test -- --ignored"]
    fn spawns_initializes_and_shuts_down_a_real_runtime() {
        // Let production resolution find the checkout: the caller's hint is the
        // worktree root, which may lack `node_modules`; `DSH_RUNE_REPO` can point
        // at another checkout of the same revision.
        let worktree = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("repository root above apps/rune")
            .to_path_buf();
        let home = std::env::temp_dir().join(format!("dsh-rune-smoke-{}", std::process::id()));
        let options = Options {
            repo_root: worktree.clone(),
            provider: "deepseek-official".to_owned(),
            model: "deepseek-flash".to_owned(),
            cwd: worktree,
            reasoning_effort: None,
            dsh_home: Some(home.clone()),
        };
        let bridge = match Bridge::spawn(options, Box::new(|| {})) {
            Ok(bridge) => bridge,
            Err(StartError::Launch(error)) => {
                eprintln!("skipping: no launchable checkout ({error})");
                return;
            }
            Err(error) => panic!("spawn failed: {error}"),
        };
        let _handshake = bridge.initialize(true, true);
        let ready = wait_for(&bridge, Duration::from_secs(30), |event| {
            matches!(
                event,
                Event::Ready { .. } | Event::StartFailed { .. } | Event::Disconnected { .. }
            )
        });
        match ready {
            Some(Event::Ready { server_name }) => {
                assert_eq!(server_name, "deepseek-harness-sdk-runtime");
            }
            other => panic!(
                "runtime did not become ready: {other:?}; stderr: {}",
                bridge.stderr_tail()
            ),
        }
        bridge.shutdown();
        let disconnected = wait_for(&bridge, Duration::from_secs(15), |event| {
            matches!(event, Event::Disconnected { .. })
        });
        assert!(disconnected.is_some(), "no disconnect after shutdown");
        let _ = std::fs::remove_dir_all(&home);
    }
}
