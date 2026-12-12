//! Composer microphone actions: permission gate, capture drain, and
//! the speech wire send. Capture runs on the poll path; views only
//! read state, and the transcript lands in the draft on its response.

use rune::Tx;
use rune_media::{AudioInputConfig, AudioInputStream, MicPermission};

use super::App;

impl App {
    /// Fetch the speech catalog once for this mic-open (no-op without a
    /// bridge or while a fetch is already pending). The response handler
    /// folds it into [`crate::voice::VoiceState::speech_catalog`] and runs
    /// the prepare trigger; there is no polling loop.
    pub fn request_speech_catalog(&mut self, tx: &mut Tx) {
        if self.voice.speech_catalog_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.voice.speech_catalog_request = Some(bridge.speech_catalog());
        tx.instant();
    }

    /// Persist recognition preferences through `speech/configure`
    /// (the patch fields keep their saved values when omitted). The ack
    /// alone carries no roster, so one catalog refetch follows it.
    #[allow(dead_code)] // wire-complete: no preference UI calls it yet
    pub fn configure_speech(&mut self, patch: serde_json::Value, tx: &mut Tx) {
        if self.voice.speech_configure_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.voice.speech_configure_request = Some(bridge.speech_configure(patch));
        tx.instant();
    }

    /// The prepare trigger, run on every catalog fold: when the resolved
    /// provider is still unprepared and no prepare was dispatched for it
    /// yet, dispatch `speech/prepare` for that provider before any
    /// capture/transcribe round. Already-prepared, in-progress, and
    /// unavailable providers never trigger a dispatch.
    pub(super) fn maybe_prepare_speech(&mut self, tx: &mut Tx) {
        let Some(catalog) = &self.voice.speech_catalog else {
            return;
        };
        let Some(provider_id) = catalog.auto_provider_needs_prepare() else {
            return;
        };
        if self.voice.preparing_provider.as_deref() == Some(provider_id.as_str())
            || self.voice.speech_prepare_request.is_some()
        {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        let id = bridge.speech_prepare(&provider_id, None);
        self.voice.speech_prepare_request = Some((id, provider_id.clone()));
        self.voice.preparing_provider = Some(provider_id);
        tx.instant();
    }

    /// Cancel the pending preparation, if any (mic toggled off while
    /// preparing): dispatch `speech/cancel-preparation` for the provider
    /// the prepare trigger admitted and clear the trigger marker. The ack
    /// folds one catalog refetch like every prepare ack.
    pub fn cancel_speech_preparation(&mut self, tx: &mut Tx) {
        let Some(provider_id) = self.voice.preparing_provider.clone() else {
            return;
        };
        self.cancel_speech_preparation_for(&provider_id, tx);
    }

    /// Cancel one provider's preparation from the voice-setup dialog:
    /// the same dispatch slot and fold as the mic-trigger cancel, with
    /// the trigger marker cleared only for the triggered provider.
    pub fn cancel_speech_preparation_for(&mut self, provider_id: &str, tx: &mut Tx) {
        if self.voice.speech_cancel_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.voice.speech_cancel_request = Some(bridge.speech_cancel_preparation(provider_id));
        if self.voice.preparing_provider.as_deref() == Some(provider_id) {
            self.voice.preparing_provider = None;
            self.voice.speech_prepare_request = None;
        }
        tx.instant();
    }

    /// Dispatch explicit preparation for one provider from the
    /// voice-setup dialog (the manual path beside the mic-open
    /// trigger): one prepare slot owns the wire, the ack folds one
    /// catalog refetch, and the triggered marker stops a second
    /// dispatch from the mic-open path. Refuses without a bridge or
    /// while any prepare/cancel is already in flight.
    pub fn prepare_speech_for(&mut self, provider_id: &str, tx: &mut Tx) {
        if provider_id.is_empty()
            || self.voice.speech_prepare_request.is_some()
            || self.voice.speech_cancel_request.is_some()
        {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        let id = bridge.speech_prepare(provider_id, None);
        self.voice.speech_prepare_request = Some((id, provider_id.to_string()));
        self.voice.preparing_provider = Some(provider_id.to_string());
        tx.instant();
    }

    /// Select one provider explicitly from the voice-setup dialog
    /// (`speech/configure` patch `{providerId}`); the ack folds one
    /// catalog refetch. Selecting the already-resolved provider is a
    /// no-op, and an empty id never reaches the wire.
    pub fn select_speech_provider(&mut self, provider_id: &str, tx: &mut Tx) {
        if provider_id.is_empty() {
            return;
        }
        if let Some(catalog) = &self.voice.speech_catalog
            && catalog.selection_provider_id == provider_id
            && catalog.selection_mode == "explicit"
        {
            return;
        }
        self.configure_speech(serde_json::json!({ "providerId": provider_id }), tx);
    }

    /// Open the voice-setup dialog and fetch the catalog for it (the
    /// mic-area setup chip): no overlay without a bridge, and one
    /// in-flight fetch at a time.
    pub fn open_voice_setup(&mut self, tx: &mut Tx) {
        if self.bridge.is_none() {
            return;
        }
        self.overlay = crate::app::Overlay::VoiceSetup;
        self.refresh_mic_devices();
        self.start_mic_preview(tx);
        self.request_speech_catalog(tx);
    }

    /// Enumerate input devices for the voice-setup dialog (pure OS
    /// listing, no stream opened). Headless runs skip the OS entirely
    /// and report the honest empty list.
    fn refresh_mic_devices(&mut self) {
        self.voice.mic_devices = if crate::entry::is_headless_run() {
            Vec::new()
        } else {
            rune_media::list_audio_input_devices()
        };
    }

    /// The persisted mic selection resolved against the last
    /// enumeration: `None` is the system default, and an unknown stored
    /// id falls back to the default row (never an error).
    pub fn selected_mic_device_id(&self) -> Option<String> {
        let rows = crate::voice::mic_device_rows(
            &self.voice.mic_devices,
            self.session_state.mic_device_id.as_deref(),
        );
        crate::voice::effective_mic_device_id(&rows)
    }

    /// Open the live preview stream on the selected device while the
    /// voice-setup dialog is open (Web `Recording.preview()` ownership:
    /// the dialog owns it, close/selection-change disposes it). A failed
    /// open surfaces typed failure state instead of a meter; headless
    /// uses the synthetic stream so tests never touch real devices.
    fn start_mic_preview(&mut self, tx: &mut Tx) {
        self.stop_mic_preview();
        let device_id = self.selected_mic_device_id();
        let mut config = AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1);
        if let Some(id) = &device_id {
            config = config.device_id(id.clone());
        }
        let opened = if crate::entry::is_headless_run() {
            AudioInputStream::open_synthetic(config).map(|(stream, feeder)| {
                feeder.push_sine(220.0, 0.4, crate::voice::SAMPLE_RATE as usize / 2);
                stream
            })
        } else {
            AudioInputStream::open(config)
        };
        match opened {
            Ok(stream) => {
                self.voice.preview_stream = Some(stream);
                self.voice.preview_device_id = device_id.unwrap_or_default();
                self.voice.preview_level = 0.0;
                self.voice.preview_failed = false;
            }
            Err(_) => {
                self.voice.preview_stream = None;
                self.voice.preview_failed = true;
                self.voice.preview_level = 0.0;
            }
        }
        tx.instant();
    }

    /// Stop the preview stream and reset its level (dialog close,
    /// selection change, or dialog left). Idempotent.
    pub fn stop_mic_preview(&mut self) {
        if let Some(stream) = self.voice.preview_stream.take() {
            stream.stop();
        }
        self.voice.preview_level = 0.0;
        self.voice.preview_failed = false;
    }

    /// Select a microphone from the voice-setup dialog: persist the
    /// choice client-side (Web `selected.id ''` = system default) and
    /// restart the preview on the new device.
    pub fn select_mic_device(&mut self, device_id: &str, tx: &mut Tx) {
        self.session_state.mic_device_id = (!device_id.is_empty()).then(|| device_id.to_string());
        self.session_state.save();
        self.start_mic_preview(tx);
    }

    /// Poll-side preview sync (called from the app poll): while the
    /// voice-setup dialog is open, keep the preview on the selected
    /// device and fold its RMS level into state for the pure dialog
    /// render. When the dialog is not open, any preview is stopped.
    /// Returns true when the level changed enough to repaint.
    pub(super) fn sync_mic_preview(&mut self, tx: &mut Tx) -> bool {
        if !matches!(self.overlay, crate::app::Overlay::VoiceSetup) {
            if self.voice.preview_stream.is_some() {
                self.stop_mic_preview();
                return true;
            }
            return false;
        }
        let want = self.selected_mic_device_id().unwrap_or_default();
        if self.voice.preview_stream.is_none() && !self.voice.preview_failed {
            self.start_mic_preview(tx);
            return true;
        }
        if self.voice.preview_device_id != want {
            self.start_mic_preview(tx);
            return true;
        }
        let Some(stream) = &self.voice.preview_stream else {
            return false;
        };
        let level = stream.rms_level();
        let changed = (level - self.voice.preview_level).abs() > 0.001;
        self.voice.preview_level = level;
        changed
    }

    /// Fold one speech-wire response (catalog / prepare / configure /
    /// cancel-preparation acks) into voice state. Returns `Err(result)`
    /// untouched when the id belongs to none of them, mirroring the
    /// host-response chain.
    pub(super) fn fold_speech_response(
        &mut self,
        id: u64,
        result: Result<serde_json::Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<serde_json::Value, crate::runtime::RpcError>> {
        if Some(id) == self.voice.speech_catalog_request {
            self.voice.speech_catalog_request = None;
            match result {
                Ok(value) => match crate::voice::parse_speech_catalog(&value) {
                    Some(catalog) => {
                        self.voice.catalog_failed = false;
                        // A refetched catalog that no longer reports the
                        // triggered provider unprepared closes the trigger:
                        // its preparation is under way (or done) on the Host.
                        let triggered = self.voice.preparing_provider.clone();
                        self.voice.speech_catalog = Some(catalog);
                        if let Some(triggered) = triggered
                            && self.voice.speech_catalog.as_ref().is_some_and(|catalog| {
                                catalog
                                    .selected_provider()
                                    .is_some_and(|provider| provider.id == triggered)
                            })
                            && self
                                .voice
                                .speech_catalog
                                .as_ref()
                                .and_then(|catalog| catalog.selected_provider())
                                .is_some_and(|provider| !provider.preparation.needs_prepare())
                        {
                            self.voice.preparing_provider = None;
                        }
                    }
                    None => {
                        self.voice.catalog_failed = true;
                        self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                        self.notify(crate::t!("notify.transcription_unavailable"), tx);
                    }
                },
                Err(_) => {
                    self.voice.catalog_failed = true;
                    self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                    self.notify(crate::t!("notify.transcription_unavailable"), tx);
                }
            }
            self.maybe_prepare_speech(tx);
            tx.instant();
            return Ok(());
        }
        if let Some((prepare_id, _)) = self.voice.speech_prepare_request
            && prepare_id == id
        {
            self.voice.speech_prepare_request = None;
            match result {
                Ok(_) => {
                    // Prepare admits resources asynchronously: the ack
                    // carries no roster, so one catalog refetch is the
                    // only follow-up (the wire emits no progress event).
                    self.request_speech_catalog(tx);
                }
                Err(_) => {
                    self.voice.preparing_provider = None;
                    self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                    self.notify(crate::t!("notify.transcription_unavailable"), tx);
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.voice.speech_configure_request {
            self.voice.speech_configure_request = None;
            match result {
                Ok(_) => self.request_speech_catalog(tx),
                Err(_) => {
                    self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                    self.notify(crate::t!("notify.transcription_unavailable"), tx);
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.voice.speech_cancel_request {
            self.voice.speech_cancel_request = None;
            match result {
                Ok(_) => self.request_speech_catalog(tx),
                Err(_) => {
                    self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                    self.notify(crate::t!("notify.transcription_unavailable"), tx);
                }
            }
            tx.instant();
            return Ok(());
        }
        Err(result)
    }

    /// Toggle capture from the composer mic button.
    pub fn toggle_mic(&mut self, tx: &mut Tx) {
        if self.voice.recording {
            self.finish_recording(tx);
            return;
        }
        // Mic opened: one catalog fetch runs the prepare trigger. The
        // fetch never blocks capture — with the provider already prepared
        // (unknown or ready) the capture path is unchanged — and a later
        // toggle off cancels any preparation this dispatch admitted.
        self.request_speech_catalog(tx);
        if let Some(kind) = crate::voice::permission_error(self.voice.permission) {
            self.voice.error = Some(kind);
            tx.instant();
            return;
        }
        if crate::entry::is_headless_run() {
            let (stream, feeder) = match AudioInputStream::open_synthetic(AudioInputConfig::new(
                crate::voice::SAMPLE_RATE,
                1,
            )) {
                Ok(pair) => pair,
                Err(_) => {
                    self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                    tx.instant();
                    return;
                }
            };
            feeder.push_sine(220.0, 0.4, crate::voice::SAMPLE_RATE as usize / 2);
            self.voice.stream = Some(stream);
            self.voice.capture = crate::voice::VoiceCapture {
                samples: Vec::new(),
                source_rate: crate::voice::SAMPLE_RATE,
            };
            self.voice.recording = true;
            self.voice.error = None;
            self.voice.finished = None;
            tx.instant();
            return;
        }
        let mut capture_config = AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1);
        if let Some(device_id) = self.selected_mic_device_id() {
            capture_config = capture_config.device_id(device_id);
        }
        match AudioInputStream::open(capture_config) {
            Ok(stream) => {
                self.voice.permission = MicPermission::Granted;
                self.voice.stream = Some(stream);
                self.voice.capture = crate::voice::VoiceCapture {
                    samples: Vec::new(),
                    source_rate: crate::voice::SAMPLE_RATE,
                };
                self.voice.recording = true;
                self.voice.error = None;
                self.voice.finished = None;
            }
            Err(error) => {
                self.voice.error = Some(match error {
                    rune_media::AudioInputError::PermissionDenied(_) => {
                        crate::voice::RecordingError::Permission
                    }
                    rune_media::AudioInputError::DeviceNotFound(_) => {
                        crate::voice::RecordingError::DeviceMissing
                    }
                    rune_media::AudioInputError::Unsupported => {
                        crate::voice::RecordingError::Unavailable
                    }
                    _ => crate::voice::RecordingError::Unavailable,
                });
            }
        }
        tx.instant();
    }

    /// Stop capture, encode the WAV, and surface the typed outcome.
    pub fn finish_recording(&mut self, tx: &mut Tx) {
        self.drain_voice();
        self.cancel_speech_preparation(tx);
        if let Some(stream) = self.voice.stream.take() {
            stream.stop();
        }
        self.voice.recording = false;
        match self.voice.capture.finish() {
            Ok(audio) => {
                self.voice.finished = Some(audio);
                self.voice.error = None;
            }
            Err(kind) => {
                self.voice.error = Some(kind);
                self.voice.finished = None;
            }
        }
        self.voice.capture = crate::voice::VoiceCapture::default();
        tx.instant();
    }

    /// Drain buffered samples into the capture (called from poll).
    pub(super) fn drain_voice(&mut self) {
        let Some(stream) = &self.voice.stream else {
            return;
        };
        let mut buf = vec![0.0f32; 4096];
        loop {
            let read = stream.try_read_samples(&mut buf);
            if read == 0 {
                break;
            }
            self.voice.capture.append(&buf[..read]);
            if read < buf.len() {
                break;
            }
        }
    }

    /// Transcribe the finished capture through the speech wire; the
    /// transcript inserts into the composer draft when the response
    /// lands (see the speech response handler). Without a finished
    /// capture, a pending request, or a bridge, this is the typed
    /// unavailable refusal and the draft is never touched.
    pub fn transcribe_finished(&mut self, tx: &mut Tx) {
        if self.voice.speech_request.is_some() {
            return;
        }
        let Some(finished) = self.voice.finished.as_ref() else {
            self.voice.error = Some(crate::voice::RecordingError::Unavailable);
            self.notify(crate::t!("notify.transcription_unavailable"), tx);
            return;
        };
        let Some(bridge) = &self.bridge else {
            self.voice.error = Some(crate::voice::RecordingError::Unavailable);
            self.notify(crate::t!("notify.transcription_unavailable"), tx);
            return;
        };
        let encoded = super::helpers::base64_encode(&finished.wav);
        self.voice.speech_session = Some(self.session.id.clone());
        self.voice.speech_request = Some(bridge.speech_transcribe(&encoded));
        self.voice.error = None;
        tx.instant();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingBackend {
        sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, serde_json::Value)>>>,
    }

    impl crate::runtime::backend::Backend for RecordingBackend {
        fn dispatch(&self, id: u64, method: &str, params: serde_json::Value) {
            self.sent
                .lock()
                .expect("recording lock")
                .push((id, method.to_string(), params));
        }

        fn respond(&self, _id: crate::runtime::RpcId, _result: serde_json::Value) {}

        fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}

        fn shutdown(&self, _id: u64) {}
    }

    type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, serde_json::Value)>>>;

    fn app_with_recording_bridge() -> (App, SentFrames) {
        let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let backend = RecordingBackend { sent: sent.clone() };
        let (_tx, rx) = std::sync::mpsc::channel();
        let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
        let app = App {
            bridge: Some(bridge),
            ..Default::default()
        };
        (app, sent)
    }

    fn catalog_fixture(phase: &str) -> serde_json::Value {
        serde_json::json!({
            "providers": [{
                "id": "sensevoice-local",
                "name": "SenseVoice Local",
                "location": "host-local",
                "languages": ["auto", "en"],
                "preparation": { "phase": phase },
            }],
            "selection": { "mode": "auto", "providerId": "sensevoice-local", "language": "auto" },
            "maxAudioBytes": 4194304,
            "maxDurationSeconds": 120,
        })
    }

    fn sent_methods(sent: &SentFrames) -> Vec<String> {
        sent.lock()
            .expect("recording lock")
            .iter()
            .map(|(_, method, _)| method.clone())
            .collect()
    }

    #[test]
    fn catalog_without_bridge_dispatches_nothing() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.request_speech_catalog(&mut tx);
        assert_eq!(app.voice.speech_catalog_request, None);
        app.configure_speech(serde_json::json!({ "language": "en" }), &mut tx);
        assert_eq!(app.voice.speech_configure_request, None);
        app.cancel_speech_preparation(&mut tx);
        assert_eq!(app.voice.speech_cancel_request, None);
    }

    #[test]
    fn catalog_configure_and_prepare_ack_fold_and_refetch() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.request_speech_catalog(&mut tx);
        let catalog_id = app.voice.speech_catalog_request.expect("catalog id");
        assert_eq!(sent_methods(&sent), ["speech/catalog"]);
        // The resolved provider is unprepared: folding the catalog must
        // dispatch the prepare trigger before any capture round.
        app.handle_response_host(catalog_id, Ok(catalog_fixture("unprepared")), &mut tx)
            .expect("handled");
        assert_eq!(app.voice.speech_catalog_request, None);
        assert!(app.voice.speech_catalog.is_some());
        let (prepare_id, provider_id) = app
            .voice
            .speech_prepare_request
            .clone()
            .expect("prepare dispatched");
        assert_eq!(provider_id, "sensevoice-local");
        assert_eq!(
            app.voice.preparing_provider.as_deref(),
            Some("sensevoice-local")
        );
        assert_eq!(sent_methods(&sent), ["speech/catalog", "speech/prepare"]);
        assert_eq!(
            sent.lock().expect("recording lock")[1].2,
            serde_json::json!({ "providerId": "sensevoice-local" })
        );
        // The prepare ack carries no roster: exactly one catalog refetch
        // follows, and a second fold never re-dispatches prepare.
        app.handle_response_host(prepare_id, Ok(serde_json::json!({})), &mut tx)
            .expect("handled");
        assert_eq!(app.voice.speech_prepare_request, None);
        assert!(app.voice.speech_catalog_request.is_some());
        let refetch_id = app.voice.speech_catalog_request.expect("refetch id");
        app.handle_response_host(refetch_id, Ok(catalog_fixture("downloading")), &mut tx)
            .expect("handled");
        assert_eq!(sent_methods(&sent).len(), 3, "no second prepare dispatch");
        assert_eq!(app.voice.preparing_provider, None);
        // Configure rides the same wire and folds into one catalog refetch.
        app.configure_speech(serde_json::json!({ "language": "en" }), &mut tx);
        let configure_id = app.voice.speech_configure_request.expect("configure id");
        assert_eq!(
            sent_methods(&sent).last().map(String::as_str),
            Some("speech/configure")
        );
        app.handle_response_host(configure_id, Ok(serde_json::json!({})), &mut tx)
            .expect("handled");
        assert_eq!(app.voice.speech_configure_request, None);
        assert!(app.voice.speech_catalog_request.is_some());
    }

    #[test]
    fn ready_provider_never_prepares_and_toggle_off_cancels() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.request_speech_catalog(&mut tx);
        let catalog_id = app.voice.speech_catalog_request.expect("catalog id");
        app.handle_response_host(catalog_id, Ok(catalog_fixture("ready")), &mut tx)
            .expect("handled");
        assert_eq!(app.voice.speech_prepare_request, None);
        assert_eq!(sent_methods(&sent), ["speech/catalog"]);
        // A triggered prepare cancelled by the mic toggle off: one
        // cancel-preparation dispatch, marker cleared, draft untouched.
        app.voice.preparing_provider = Some("sensevoice-local".to_string());
        app.voice.speech_prepare_request = Some((7, "sensevoice-local".to_string()));
        app.draft = rune::TextEdit::new("keep me");
        app.cancel_speech_preparation(&mut tx);
        assert_eq!(app.voice.preparing_provider, None);
        assert_eq!(app.voice.speech_prepare_request, None);
        let cancel_id = app.voice.speech_cancel_request.expect("cancel id");
        assert_eq!(
            sent_methods(&sent).last().map(String::as_str),
            Some("speech/cancel-preparation")
        );
        assert_eq!(app.draft.text, "keep me");
        app.handle_response_host(cancel_id, Ok(serde_json::json!({})), &mut tx)
            .expect("handled");
        assert_eq!(app.voice.speech_cancel_request, None);
        assert!(app.voice.speech_catalog_request.is_some());
    }

    #[test]
    fn denied_permission_blocks_capture_with_typed_error() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.voice.permission = MicPermission::Denied;
        app.toggle_mic(&mut tx);
        assert_eq!(
            app.voice.error,
            Some(crate::voice::RecordingError::Permission)
        );
        assert!(!app.voice.recording);
        assert!(app.voice.finished.is_none());
    }

    #[test]
    fn recording_finishes_to_wav_and_transcribe_without_bridge_refuses_typed() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.voice.stream = rune_media::AudioInputStream::open_synthetic(
            rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
        )
        .map(|(stream, feeder)| {
            feeder.push_sine(220.0, 0.4, 8000);
            stream
        })
        .ok();
        app.voice.capture = crate::voice::VoiceCapture {
            samples: Vec::new(),
            source_rate: crate::voice::SAMPLE_RATE,
        };
        app.voice.recording = true;
        assert!(app.voice.recording);
        app.finish_recording(&mut tx);
        assert!(!app.voice.recording);
        let finished = app.voice.finished.clone().expect("wav");
        let _ = &finished;
        assert_eq!(&finished.wav[0..4], b"RIFF");
        assert!(finished.wav.len() > 44);
        app.transcribe_finished(&mut tx);
        assert_eq!(
            app.voice.error,
            Some(crate::voice::RecordingError::Unavailable)
        );
        assert!(
            app.draft.text.is_empty(),
            "transcript refusal must not touch the draft"
        );
    }

    #[test]
    fn mic_selection_resolves_unknown_and_empty_to_system_default() {
        let mut app = App::default();
        app.voice.mic_devices = vec![
            rune_media::AudioInputDevice::new("mic-a", "Mic A", true, 1, 48_000),
            rune_media::AudioInputDevice::new("mic-b", "Mic B", false, 1, 48_000),
        ];
        // No stored selection: the system default carries no device id.
        assert_eq!(app.selected_mic_device_id(), None);
        app.session_state.mic_device_id = Some("mic-b".to_string());
        assert_eq!(app.selected_mic_device_id().as_deref(), Some("mic-b"));
        // An unknown stored id (unplugged) falls back, never an error.
        app.session_state.mic_device_id = Some("mic-gone".to_string());
        assert_eq!(app.selected_mic_device_id(), None);
    }

    #[test]
    fn mic_selection_persists_and_restarts_preview_headless() {
        let (mut app, _sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        // The preview lifecycle is exercised against the synthetic
        // stream only; the resolution logic is pinned by the pure
        // helper tests in `voice::tests`.
        app.voice.mic_devices = vec![rune_media::AudioInputDevice::new(
            "mic-usb",
            "USB Microphone",
            true,
            1,
            48_000,
        )];
        app.overlay = crate::app::Overlay::VoiceSetup;
        app.select_mic_device("mic-usb", &mut tx);
        assert_eq!(app.session_state.mic_device_id.as_deref(), Some("mic-usb"));
        assert_eq!(app.selected_mic_device_id().as_deref(), Some("mic-usb"));
        // Open the synthetic preview directly through the poll sync:
        // a stale/foreign preview device restarts on the selection.
        let (stream, feeder) = rune_media::AudioInputStream::open_synthetic(
            rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
        )
        .expect("synthetic");
        feeder.push_sine(220.0, 0.4, 8000);
        app.voice.preview_stream = Some(stream);
        app.voice.preview_device_id = "foreign".to_string();
        assert!(app.sync_mic_preview(&mut tx));
        // The restart opened the preview on the selected device (or
        // failed typed on a host with no such device); either way the
        // foreign device marker is gone.
        assert_ne!(app.voice.preview_device_id, "foreign");
        // Closing the dialog stops the preview via the poll sync.
        app.overlay = crate::app::Overlay::None;
        assert!(app.sync_mic_preview(&mut tx));
        assert!(app.voice.preview_stream.is_none());
        assert_eq!(app.voice.preview_level, 0.0);
    }
}
