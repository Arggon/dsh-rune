use rune::Tx;
use rune_media::{AudioInputConfig, AudioInputStream, MicPermission};

use super::App;

impl App {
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

    pub fn cancel_speech_preparation(&mut self, tx: &mut Tx) {
        let Some(provider_id) = self.voice.preparing_provider.clone() else {
            return;
        };
        self.cancel_speech_preparation_for(&provider_id, tx);
    }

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

    pub fn open_voice_setup(&mut self, tx: &mut Tx) {
        if self.bridge.is_none() {
            return;
        }
        self.overlay = crate::app::Overlay::VoiceSetup;
        self.refresh_mic_devices();
        self.start_mic_preview(tx);
        self.request_speech_catalog(tx);
    }

    fn refresh_mic_devices(&mut self) {
        self.voice.mic_devices = if crate::entry::is_headless_run() {
            Vec::new()
        } else {
            rune_media::list_audio_input_devices()
        };
    }

    pub fn selected_mic_device_id(&self) -> Option<String> {
        let rows = crate::voice::mic_device_rows(
            &self.voice.mic_devices,
            self.session_state.mic_device_id.as_deref(),
        );
        crate::voice::effective_mic_device_id(&rows)
    }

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

    pub fn stop_mic_preview(&mut self) {
        if let Some(stream) = self.voice.preview_stream.take() {
            stream.stop();
        }
        self.voice.preview_level = 0.0;
        self.voice.preview_failed = false;
    }

    pub fn select_mic_device(&mut self, device_id: &str, tx: &mut Tx) {
        self.session_state.mic_device_id = (!device_id.is_empty()).then(|| device_id.to_string());
        self.session_state.save();
        self.start_mic_preview(tx);
    }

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

    pub(super) fn sync_capture_level(&mut self) -> bool {
        if !self.voice.recording {
            return false;
        }
        self.drain_voice();
        let Some(stream) = &self.voice.stream else {
            self.voice.capture_level = 0.0;
            return false;
        };
        let level = stream.rms_level();
        let changed = (level - self.voice.capture_level).abs() > 0.001;
        self.voice.capture_level = level;
        let sampled = match self.voice.capture_waveform_at {
            None => true,
            Some(at) => self.now - at >= crate::voice::CAPTURE_WAVEFORM_INTERVAL_SECS,
        };
        if sampled {
            crate::voice::push_capture_level(&mut self.voice.capture_waveform, level);
            self.voice.capture_waveform_at = Some(self.now);
        }
        changed || sampled
    }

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

    pub fn toggle_mic(&mut self, tx: &mut Tx) {
        if self.voice.recording {
            self.finish_recording(tx);
            return;
        }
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
            self.voice.capture_level = 0.0;
            self.voice.capture_waveform = [0.0; crate::voice::CAPTURE_WAVEFORM_BARS];
            self.voice.capture_waveform_at = None;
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
                self.voice.capture_level = 0.0;
                self.voice.capture_waveform = [0.0; crate::voice::CAPTURE_WAVEFORM_BARS];
                self.voice.capture_waveform_at = None;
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

    pub fn finish_recording(&mut self, tx: &mut Tx) {
        self.drain_voice();
        self.cancel_speech_preparation(tx);
        if let Some(stream) = self.voice.stream.take() {
            stream.stop();
        }
        self.voice.recording = false;
        self.voice.capture_level = 0.0;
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
mod tests;
