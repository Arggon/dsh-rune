//! Composer microphone actions: permission gate, capture drain, and
//! the speech wire send. Capture runs on the poll path; views only
//! read state, and the transcript lands in the draft on its response.

use rune::Tx;
use rune_media::{AudioInputConfig, AudioInputStream, MicPermission};

use super::App;

impl App {
    /// Toggle capture from the composer mic button.
    pub fn toggle_mic(&mut self, tx: &mut Tx) {
        if self.voice.recording {
            self.finish_recording(tx);
            return;
        }
        if let Some(kind) = crate::voice::permission_error(self.voice.permission) {
            self.voice.error = Some(kind);
            tx.instant();
            return;
        }
        if crate::entry::is_headless_run() {
            let (stream, feeder) = match AudioInputStream::open_synthetic(AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1)) {
                Ok(pair) => pair,
                Err(_) => { self.voice.error = Some(crate::voice::RecordingError::Unavailable); tx.instant(); return; }
            };
            feeder.push_sine(220.0, 0.4, crate::voice::SAMPLE_RATE as usize / 2);
            self.voice.stream = Some(stream);
            self.voice.capture = crate::voice::VoiceCapture { samples: Vec::new(), source_rate: crate::voice::SAMPLE_RATE };
            self.voice.recording = true;
            self.voice.error = None;
            self.voice.finished = None;
            tx.instant();
            return;
        }
        match AudioInputStream::open(AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1)) {
            Ok(stream) => {
                self.voice.permission = MicPermission::Granted;
                self.voice.stream = Some(stream);
                self.voice.capture = crate::voice::VoiceCapture { samples: Vec::new(), source_rate: crate::voice::SAMPLE_RATE };
                self.voice.recording = true;
                self.voice.error = None;
                self.voice.finished = None;
            }
            Err(error) => {
                self.voice.error = Some(match error {
                    rune_media::AudioInputError::PermissionDenied(_) => crate::voice::RecordingError::Permission,
                    rune_media::AudioInputError::DeviceNotFound(_) => crate::voice::RecordingError::DeviceMissing,
                    rune_media::AudioInputError::Unsupported => crate::voice::RecordingError::Unavailable,
                    _ => crate::voice::RecordingError::Unavailable,
                });
            }
        }
        tx.instant();
    }

    /// Stop capture, encode the WAV, and surface the typed outcome.
    pub fn finish_recording(&mut self, tx: &mut Tx) {
        self.drain_voice();
        if let Some(stream) = self.voice.stream.take() { stream.stop(); }
        self.voice.recording = false;
        match self.voice.capture.finish() {
            Ok(audio) => { self.voice.finished = Some(audio); self.voice.error = None; }
            Err(kind) => { self.voice.error = Some(kind); self.voice.finished = None; }
        }
        self.voice.capture = crate::voice::VoiceCapture::default();
        tx.instant();
    }

    /// Drain buffered samples into the capture (called from poll).
    pub(super) fn drain_voice(&mut self) {
        let Some(stream) = &self.voice.stream else { return };
        let mut buf = vec![0.0f32; 4096];
        loop {
            let read = stream.try_read_samples(&mut buf);
            if read == 0 { break; }
            self.voice.capture.append(&buf[..read]);
            if read < buf.len() { break; }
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

    #[test]
    fn denied_permission_blocks_capture_with_typed_error() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.voice.permission = MicPermission::Denied;
        app.toggle_mic(&mut tx);
        assert_eq!(app.voice.error, Some(crate::voice::RecordingError::Permission));
        assert!(!app.voice.recording);
        assert!(app.voice.finished.is_none());
    }

    #[test]
    fn recording_finishes_to_wav_and_transcribe_without_bridge_refuses_typed() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.voice.stream = rune_media::AudioInputStream::open_synthetic(rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1)).map(|(stream, feeder)| { feeder.push_sine(220.0, 0.4, 8000); stream }).ok();
        app.voice.capture = crate::voice::VoiceCapture { samples: Vec::new(), source_rate: crate::voice::SAMPLE_RATE };
        app.voice.recording = true;
        assert!(app.voice.recording);
        app.finish_recording(&mut tx);
        assert!(!app.voice.recording);
        let finished = app.voice.finished.clone().expect("wav");
        let _ = &finished;
        assert_eq!(&finished.wav[0..4], b"RIFF");
        assert!(finished.wav.len() > 44);
        app.transcribe_finished(&mut tx);
        assert_eq!(app.voice.error, Some(crate::voice::RecordingError::Unavailable));
        assert!(app.draft.text.is_empty(), "transcript refusal must not touch the draft");
    }
}
