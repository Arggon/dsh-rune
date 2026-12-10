//! Microphone capture: permission mapping, 16 kHz mono WAV encoding,
//! bounded recording state, and transcript draft insertion.

use rune_media::{AudioInputStream, MicPermission, list_audio_input_devices};
#[cfg(test)]
use rune_media::AudioInputConfig;

/// Sample rate the Host speech intake accepts.
pub const SAMPLE_RATE: u32 = 16_000;
/// Host intake cap mirrored for client-side refusal.
#[allow(dead_code)]
pub const MAX_AUDIO_BYTES: usize = 4 * 1024 * 1024;
/// Host intake duration cap in seconds.
pub const MAX_SECONDS: f64 = 120.0;

/// Capture failures with stable kinds, mirroring the Web RecordingError set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum RecordingError {
    Unavailable,
    Permission,
    Empty,
    Cancelled,
    Interrupted,
    DeviceMissing,
}

/// Map framework permission onto the client error set.
pub fn permission_error(permission: MicPermission) -> Option<RecordingError> {
    match permission {
        MicPermission::Granted => None,
        MicPermission::Denied | MicPermission::Restricted => Some(RecordingError::Permission),
        MicPermission::Undetermined => None,
    }
}

/// Encode mono samples as canonical PCM16 WAV at 16 kHz, clamped like
/// the Web encodeWave: negative peaks scale by 32768, positive by 32767.
pub fn encode_wave(samples: &[f32]) -> Vec<u8> {
    let data_len = samples.len().saturating_mul(2);
    let mut bytes = vec![0u8; 44 + data_len];
    bytes[0..4].copy_from_slice(b"RIFF");
    let riff_size = (bytes.len() as u32).wrapping_sub(8);
    bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
    bytes[8..12].copy_from_slice(b"WAVE");
    bytes[12..16].copy_from_slice(b"fmt ");
    bytes[16..20].copy_from_slice(&16u32.to_le_bytes());
    bytes[20..22].copy_from_slice(&1u16.to_le_bytes());
    bytes[22..24].copy_from_slice(&1u16.to_le_bytes());
    bytes[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes[28..32].copy_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    bytes[32..34].copy_from_slice(&2u16.to_le_bytes());
    bytes[34..36].copy_from_slice(&16u16.to_le_bytes());
    bytes[36..40].copy_from_slice(b"data");
    bytes[40..44].copy_from_slice(&(data_len as u32).to_le_bytes());
    for (index, sample) in samples.iter().enumerate() {
        let value = sample.clamp(-1.0, 1.0);
        let scaled = (value * if value < 0.0 { 32768.0 } else { 32767.0 }).round();
        let code = scaled.clamp(-32768.0, 32767.0) as i16;
        bytes[44 + index * 2..46 + index * 2].copy_from_slice(&code.to_le_bytes());
    }
    bytes
}

/// Linear resample to 16 kHz mono; identity at 16 kHz.
pub fn resample_16k(samples: &[f32], source_rate: u32) -> Vec<f32> {
    if source_rate == SAMPLE_RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = source_rate as f64 / SAMPLE_RATE as f64;
    let count = (samples.len() as f64 / ratio).floor() as usize;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let pos = index as f64 * ratio;
        let base = pos.floor() as usize;
        let frac = pos - base as f64;
        let a = samples.get(base).copied().unwrap_or(0.0);
        let b = samples.get(base + 1).copied().unwrap_or(a);
        out.push((a as f64 * (1.0 - frac) + b as f64 * frac) as f32);
    }
    out
}

/// One finished capture ready for transcription.
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedAudio {
    /// Complete WAV bytes.
    pub wav: Vec<u8>,
    /// Capture sample rate before resampling.
    pub source_rate: u32,
}

/// Bounded in-memory recording drained from the input stream in poll.
#[derive(Clone, Debug, Default)]
pub struct VoiceCapture {
    /// Retained mono samples at the capture rate, capped at MAX_SECONDS.
    pub samples: Vec<f32>,
    /// Capture rate of retained samples.
    pub source_rate: u32,
}

impl VoiceCapture {
    /// Append one chunk, dropping beyond the duration cap.
    pub fn append(&mut self, chunk: &[f32]) {
        if self.source_rate == 0 {
            self.source_rate = SAMPLE_RATE;
        }
        let cap = (MAX_SECONDS * self.source_rate as f64) as usize;
        let room = cap.saturating_sub(self.samples.len());
        self.samples.extend_from_slice(&chunk[..chunk.len().min(room)]);
    }

    /// Finish into WAV bytes, or Empty when nothing was captured.
    pub fn finish(&self) -> Result<CapturedAudio, RecordingError> {
        if self.samples.is_empty() {
            return Err(RecordingError::Empty);
        }
        let rate = if self.source_rate == 0 { SAMPLE_RATE } else { self.source_rate };
        let mono = resample_16k(&self.samples, rate);
        Ok(CapturedAudio { wav: encode_wave(&mono), source_rate: rate })
    }
}

/// Live input device ids for the picker; empty when none enumerate.
#[allow(dead_code)]
pub fn input_devices() -> Vec<String> {
    list_audio_input_devices().into_iter().map(|d| d.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_wave_golden_header_and_clamping() {
        let wav = encode_wave(&[0.0, 0.5, -0.5, 1.0, -1.0, 2.0]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), (wav.len() - 8) as u32);
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 32_000);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 12);
        let code = |i: usize| i16::from_le_bytes(wav[44 + i * 2..46 + i * 2].try_into().unwrap());
        assert_eq!(code(0), 0);
        assert_eq!(code(1), 16384);
        assert_eq!(code(2), -16384);
        assert_eq!(code(3), 32767);
        assert_eq!(code(4), -32768);
        assert_eq!(code(5), 32767);
    }

    #[test]
    fn permission_states_map_to_typed_errors() {
        assert_eq!(permission_error(MicPermission::Granted), None);
        assert_eq!(permission_error(MicPermission::Undetermined), None);
        assert_eq!(permission_error(MicPermission::Denied), Some(RecordingError::Permission));
        assert_eq!(permission_error(MicPermission::Restricted), Some(RecordingError::Permission));
    }

    #[test]
    fn capture_caps_duration_and_resamples() {
        let mut capture = VoiceCapture { samples: Vec::new(), source_rate: 32_000 };
        capture.append(&vec![0.25f32; 4_000_000]);
        assert_eq!(capture.samples.len(), 3_840_000);
        let done = capture.finish().expect("capture");
        assert_eq!(done.wav.len(), 44 + 1_920_000 * 2);
        assert!(done.wav.len() <= MAX_AUDIO_BYTES);
        assert_eq!(VoiceCapture::default().finish(), Err(RecordingError::Empty));
    }

    #[test]
    fn synthetic_stream_drains_into_capture() {
        let (stream, feeder) = AudioInputStream::open_synthetic(AudioInputConfig::new(16_000, 1)).expect("synthetic");
        feeder.push_samples(&[0.1f32, -0.2, 0.3]);
        let mut buf = vec![0.0f32; 16];
        let read = stream.try_read_samples(&mut buf);
        assert_eq!(read, 3);
        let mut capture = VoiceCapture::default();
        capture.append(&buf[..read]);
        assert_eq!(capture.finish().expect("wav").wav.len(), 44 + 6);
        stream.stop();
    }

    #[test]
    fn insert_transcript_separates_and_skips_empty() {
        assert_eq!(insert_transcript("", "hello"), "hello");
        assert_eq!(insert_transcript("draft", "hello"), "draft hello");
        assert_eq!(insert_transcript("draft ", "hello"), "draft hello");
        assert_eq!(insert_transcript("draft", "  "), "draft");
        assert_eq!(insert_transcript("", ""), "");
    }
}

/// Composer microphone state: permission snapshot, live capture, and
/// the last capture outcome shown inline.
#[derive(Clone, Debug)]
pub struct VoiceState {
    /// Permission last read from the framework recorder.
    pub permission: MicPermission,
    /// Whether capture is in progress.
    pub recording: bool,
    /// Retained samples for the in-progress capture.
    pub capture: VoiceCapture,
    /// Last finished WAV, awaiting transcription.
    pub finished: Option<CapturedAudio>,
    /// Last typed capture/transcribe error kind.
    pub error: Option<RecordingError>,
    /// In-flight speech/transcribe request id, when one is pending.
    pub speech_request: Option<u64>,
    /// Session the pending transcription was started from; the transcript only lands there.
    pub speech_session: Option<String>,
    /// Live input stream while recording.
    pub(super) stream: Option<AudioInputStream>,
}

impl Default for VoiceState {
    fn default() -> Self {
        Self { permission: current_permission(), recording: false, capture: VoiceCapture::default(), finished: None, error: None, speech_request: None, speech_session: None, stream: None }
    }
}

/// Insert a transcript into the composer draft text (never submits it).
/// An empty transcript leaves the draft untouched; a non-empty draft that
/// does not end in whitespace gains one separating space first.
pub fn insert_transcript(draft: &str, transcript: &str) -> String {
    let text = transcript.trim();
    if text.is_empty() {
        return draft.to_string();
    }
    if draft.is_empty() || draft.ends_with(char::is_whitespace) {
        format!("{draft}{text}")
    } else {
        format!("{draft} {text}")
    }
}

/// Current microphone permission on this platform.
///
/// The pinned framework reports Restricted outside macOS from its file
/// Recorder backend, which has no Linux or Windows port yet. Live PCM
/// capture runs through AudioInputStream instead, whose Linux backend
/// grants on open (PipeWire/PulseAudio), so this client maps:
/// - macOS: the Recorder TCC state verbatim.
/// - Windows and other platforms: Undetermined until open proves it.
/// - Linux: Granted once a stream opens; before that, Undetermined.
///
/// Headless scenes and tests override the field directly.
pub fn current_permission() -> MicPermission {
    if crate::entry::is_headless_run() {
        return MicPermission::Undetermined;
    }
    #[cfg(target_os = "macos")]
    {
        return rune_media::Recorder::permission();
    }
    #[allow(unreachable_code)]
    MicPermission::Undetermined
}

/// Platform note for the audit and the denied copy: where capture is
/// granted. Linux grants on open through PipeWire/PulseAudio; macOS
/// uses TCC through the framework Recorder; Windows has no pinned
/// Recorder backend, so capture is unsupported there today.
#[allow(dead_code)]
pub const PLATFORM_NOTE: &str = "linux grants on open; macos uses system permission; windows unsupported in the pinned backend";

