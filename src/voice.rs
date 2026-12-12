//! Microphone capture: permission mapping, 16 kHz mono WAV encoding,
//! bounded recording state, and transcript draft insertion. Read-aloud
//! playback state and wire shapes live in `read_aloud`.

#[cfg(test)]
use rune_media::AudioInputConfig;
use rune_media::{AudioInputStream, MicPermission};

pub mod read_aloud;
use serde_json::Value;

/// Sample rate the Host speech intake accepts.
pub const SAMPLE_RATE: u32 = 16_000;
/// Host intake duration cap in seconds.
pub const MAX_SECONDS: f64 = 120.0;

/// One provider preparation step on the speech catalog wire.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeechPreparationStep {
    /// Ordered operation kind (`check`, `model`, `vad`, `verify`, `load`).
    pub kind: String,
    /// Step status (`pending`, `running`, `complete`, `failed`, `cancelled`).
    pub status: String,
    /// Step start in Unix epoch milliseconds, when it has started.
    pub started_at: Option<u64>,
}

/// One provider readiness state on the speech catalog wire; fields beyond
/// `phase` appear only for the phases that carry them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeechPreparation {
    /// Readiness phase (`ready`, `unprepared`, `unavailable`, `downloading`, `loading`, peers).
    pub phase: String,
    /// Why an `unavailable` provider cannot record yet.
    pub reason: Option<String>,
    /// Failure message for a `failed` provider.
    pub message: Option<String>,
    /// Resource being downloaded for a `downloading` provider.
    pub resource: Option<String>,
    /// Downloaded bytes so far for a `downloading` provider.
    pub completed_bytes: Option<u64>,
    /// Total resource bytes for a `downloading` provider, when known.
    pub total_bytes: Option<u64>,
    /// Preparation start in Unix epoch milliseconds for in-progress phases.
    pub started_at: Option<u64>,
    /// Current ordered step kind for in-progress phases.
    pub step: Option<String>,
    /// Ordered preparation steps for in-progress phases.
    pub steps: Vec<SpeechPreparationStep>,
}

impl SpeechPreparation {
    /// The provider can transcribe now.
    #[allow(dead_code)] // catalog state read by tests; no UI branch yet
    pub fn is_ready(&self) -> bool {
        self.phase == "ready"
    }

    /// Preparation is under way: an in-progress phase, or any running step.
    pub fn is_in_progress(&self) -> bool {
        matches!(self.phase.as_str(), "downloading" | "loading")
            || self.steps.iter().any(|step| step.status == "running")
    }

    /// The provider has never been prepared; recording reaches it only after
    /// a `speech/prepare` dispatch (the first-use model download).
    pub fn needs_prepare(&self) -> bool {
        self.phase == "unprepared"
    }
}

/// One registered speech provider beside its current readiness.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeechProvider {
    /// Registered provider identity.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Where recognition runs (`host-local` or `cloud`).
    pub location: String,
    /// Accepted language hints; always includes `auto`.
    pub languages: Vec<String>,
    /// Current resource readiness.
    pub preparation: SpeechPreparation,
}

/// `speech/catalog` result: provider roster, resolved selection, and limits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeechCatalog {
    /// Registered providers in registration order.
    pub providers: Vec<SpeechProvider>,
    /// Selection mode (`auto` or explicit, as the Host reports it).
    pub selection_mode: String,
    /// Resolved default provider a recording without an explicit provider uses.
    pub selection_provider_id: String,
    /// Resolved default language hint.
    pub selection_language: String,
    /// Maximum decoded WAV bytes per transcription request.
    pub max_audio_bytes: u64,
    /// Maximum PCM recording duration in seconds.
    pub max_duration_seconds: f64,
}

impl SpeechCatalog {
    /// The provider the resolved selection points at.
    pub fn selected_provider(&self) -> Option<&SpeechProvider> {
        self.providers
            .iter()
            .find(|provider| provider.id == self.selection_provider_id)
    }

    /// The resolved provider id when that provider still needs preparation
    /// (the mic-open trigger): `ready`, in-progress, unavailable, and failed
    /// providers return `None` so capture and transcription are never
    /// silently re-routed or re-prepared.
    pub fn auto_provider_needs_prepare(&self) -> Option<String> {
        let provider = self.selected_provider()?;
        provider
            .preparation
            .needs_prepare()
            .then(|| provider.id.clone())
    }
}

/// One provider row of the voice-setup dialog, derived purely from a
/// catalog snapshot plus the in-flight prepare markers. The dialog
/// localizes `phase`; every other field is catalog data as reported.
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
        self.samples
            .extend_from_slice(&chunk[..chunk.len().min(room)]);
    }

    /// Finish into WAV bytes, or Empty when nothing was captured.
    pub fn finish(&self) -> Result<CapturedAudio, RecordingError> {
        if self.samples.is_empty() {
            return Err(RecordingError::Empty);
        }
        let rate = if self.source_rate == 0 {
            SAMPLE_RATE
        } else {
            self.source_rate
        };
        let mono = resample_16k(&self.samples, rate);
        Ok(CapturedAudio {
            wav: encode_wave(&mono),
            source_rate: rate,
        })
    }
}

mod setup;

pub use self::setup::{
    MicDeviceRow, VoiceSetupGate, VoiceSetupRow, effective_mic_device_id, level_bars,
    mic_device_rows, parse_speech_catalog, voice_setup_gate, voice_setup_rows,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_wave_golden_header_and_clamping() {
        let wav = encode_wave(&[0.0, 0.5, -0.5, 1.0, -1.0, 2.0]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()),
            (wav.len() - 8) as u32
        );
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
        assert_eq!(
            permission_error(MicPermission::Denied),
            Some(RecordingError::Permission)
        );
        assert_eq!(
            permission_error(MicPermission::Restricted),
            Some(RecordingError::Permission)
        );
    }

    #[test]
    fn capture_caps_duration_and_resamples() {
        let mut capture = VoiceCapture {
            samples: Vec::new(),
            source_rate: 32_000,
        };
        capture.append(&vec![0.25f32; 4_000_000]);
        assert!(capture.samples.len() <= (MAX_SECONDS * 32_000.0) as usize);
        assert!(!capture.samples.is_empty());
        let done = capture.finish().expect("capture");
        assert!(!done.wav.is_empty());
        assert!(done.wav.len() <= 4 * 1024 * 1024);
        assert_eq!(VoiceCapture::default().finish(), Err(RecordingError::Empty));
    }

    #[test]
    fn synthetic_stream_drains_into_capture() {
        let (stream, feeder) =
            AudioInputStream::open_synthetic(AudioInputConfig::new(16_000, 1)).expect("synthetic");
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

    fn catalog_fixture(phase: &str) -> serde_json::Value {
        serde_json::json!({
            "providers": [
                {
                    "id": "sensevoice-local",
                    "name": "SenseVoice Local",
                    "location": "host-local",
                    "languages": ["auto", "zh", "en"],
                    "preparation": { "phase": phase },
                },
                {
                    "id": "deepseek-asr",
                    "name": "DeepSeek ASR",
                    "location": "cloud",
                    "languages": ["auto"],
                    "preparation": { "phase": "unavailable", "reason": "sign-in-required" },
                },
            ],
            "selection": { "mode": "auto", "providerId": "sensevoice-local", "language": "auto" },
            "maxAudioBytes": 4194304,
            "maxDurationSeconds": 120,
        })
    }

    #[test]
    fn parse_speech_catalog_mirrors_the_protocol_types() {
        let catalog = parse_speech_catalog(&catalog_fixture("unprepared")).expect("catalog");
        assert_eq!(catalog.providers.len(), 2);
        let selected = catalog.selected_provider().expect("selected");
        assert_eq!(selected.id, "sensevoice-local");
        assert_eq!(selected.location, "host-local");
        assert_eq!(selected.languages, ["auto", "zh", "en"]);
        assert!(selected.preparation.needs_prepare());
        assert!(!selected.preparation.is_ready());
        assert_eq!(catalog.selection_mode, "auto");
        assert_eq!(catalog.selection_language, "auto");
        assert_eq!(catalog.max_audio_bytes, 4_194_304);
        assert_eq!(catalog.max_duration_seconds, 120.0);
        assert_eq!(
            catalog.auto_provider_needs_prepare().as_deref(),
            Some("sensevoice-local")
        );
        // A known-busy downloading state rides the optional fields.
        let downloading = serde_json::json!({
            "providers": [{
                "id": "sensevoice-local",
                "name": "SenseVoice Local",
                "location": "host-local",
                "languages": ["auto"],
                "preparation": {
                    "phase": "downloading",
                    "resource": "sensevoice-model.onnx",
                    "completedBytes": 1024,
                    "totalBytes": 4096,
                    "startedAt": 1720000000000u64,
                    "step": "model",
                    "steps": [
                        { "kind": "check", "status": "complete" },
                        { "kind": "model", "status": "running", "startedAt": 1720000000001u64 },
                    ],
                },
            }],
            "selection": { "mode": "auto", "providerId": "sensevoice-local", "language": "auto" },
            "maxAudioBytes": 4194304,
            "maxDurationSeconds": 120,
        });
        let catalog = parse_speech_catalog(&downloading).expect("catalog");
        let state = &catalog.selected_provider().expect("selected").preparation;
        assert!(state.is_in_progress());
        assert!(!state.needs_prepare());
        assert_eq!(state.resource.as_deref(), Some("sensevoice-model.onnx"));
        assert_eq!(state.completed_bytes, Some(1024));
        assert_eq!(state.total_bytes, Some(4096));
        assert_eq!(state.step.as_deref(), Some("model"));
        assert_eq!(state.steps.len(), 2);
        assert_eq!(state.steps[1].status, "running");
        assert_eq!(catalog.auto_provider_needs_prepare(), None);
    }

    #[test]
    fn parse_speech_catalog_ready_and_malformed() {
        let ready = parse_speech_catalog(&catalog_fixture("ready")).expect("catalog");
        assert!(
            ready
                .selected_provider()
                .expect("selected")
                .preparation
                .is_ready()
        );
        assert_eq!(ready.auto_provider_needs_prepare(), None);
        assert_eq!(parse_speech_catalog(&serde_json::json!({})), None);
        assert_eq!(
            parse_speech_catalog(&serde_json::json!({ "providers": [] })),
            None,
            "missing selection is malformed"
        );
        // Unknown phases parse as-is and never trigger a prepare dispatch.
        let future = parse_speech_catalog(&catalog_fixture("verifying")).expect("catalog");
        assert_eq!(future.auto_provider_needs_prepare(), None);
    }

    #[test]
    fn voice_setup_rows_derive_selection_and_actions() {
        let catalog = parse_speech_catalog(&catalog_fixture("unprepared")).expect("catalog");
        let rows = voice_setup_rows(&catalog, None, false);
        assert_eq!(rows.len(), 2);
        let local = &rows[0];
        assert_eq!(local.id, "sensevoice-local");
        assert_eq!(local.name, "SenseVoice Local");
        assert_eq!(local.location, "host-local");
        assert_eq!(local.languages, ["auto", "zh", "en"]);
        assert!(local.selected);
        assert_eq!(local.phase, "unprepared");
        assert!(local.can_prepare);
        assert!(!local.can_cancel);
        let cloud = &rows[1];
        assert!(!cloud.selected);
        assert_eq!(cloud.phase, "unavailable");
        assert_eq!(cloud.reason.as_deref(), Some("sign-in-required"));
        assert!(!cloud.can_prepare, "unavailable providers never prepare");
        // A prepare in flight owns the slot: no second dispatch, and the
        // triggered provider offers cancellation instead.
        let busy = voice_setup_rows(&catalog, Some("sensevoice-local"), true);
        assert!(!busy[0].can_prepare);
        assert!(busy[0].can_cancel);
        assert!(!busy[1].can_prepare);
        // Ready and failed phases gate preparation the Web way.
        let ready = parse_speech_catalog(&catalog_fixture("ready")).expect("catalog");
        assert!(!voice_setup_rows(&ready, None, false)[0].can_prepare);
        let failed = parse_speech_catalog(&catalog_fixture("failed")).expect("catalog");
        assert!(voice_setup_rows(&failed, None, false)[0].can_prepare);
    }

    #[test]
    fn voice_setup_rows_carry_downloading_detail_and_steps() {
        let downloading = serde_json::json!({
            "providers": [{
                "id": "sensevoice-local",
                "name": "SenseVoice Local",
                "location": "host-local",
                "languages": ["auto"],
                "preparation": {
                    "phase": "downloading",
                    "resource": "sensevoice-model.onnx",
                    "completedBytes": 1024,
                    "totalBytes": 4096,
                    "step": "model",
                    "steps": [
                        { "kind": "check", "status": "complete" },
                        { "kind": "model", "status": "running" },
                    ],
                },
            }],
            "selection": { "mode": "auto", "providerId": "sensevoice-local", "language": "auto" },
            "maxAudioBytes": 4194304,
            "maxDurationSeconds": 120,
        });
        let catalog = parse_speech_catalog(&downloading).expect("catalog");
        let rows = voice_setup_rows(&catalog, None, false);
        let row = &rows[0];
        assert!(!row.can_prepare);
        assert!(row.can_cancel, "downloading offers cancellation");
        assert_eq!(row.resource.as_deref(), Some("sensevoice-model.onnx"));
        assert_eq!(row.completed_bytes, Some(1024));
        assert_eq!(row.total_bytes, Some(4096));
        assert_eq!(row.step.as_deref(), Some("model"));
        assert_eq!(row.steps.len(), 2);
        assert_eq!(row.steps[1].status, "running");
    }

    #[test]
    fn voice_setup_gate_covers_bridge_loading_empty_and_ready() {
        let catalog = parse_speech_catalog(&catalog_fixture("ready")).expect("catalog");
        assert_eq!(
            voice_setup_gate(false, Some(&catalog), false, false),
            VoiceSetupGate::Unavailable,
            "no bridge is unavailable even with a stale catalog"
        );
        assert_eq!(
            voice_setup_gate(true, None, true, false),
            VoiceSetupGate::Loading
        );
        assert_eq!(
            voice_setup_gate(true, None, false, true),
            VoiceSetupGate::Unavailable,
            "a failed fetch is unavailable, not an endless spinner"
        );
        assert_eq!(
            voice_setup_gate(true, None, false, false),
            VoiceSetupGate::Loading
        );
        let empty = SpeechCatalog {
            selection_provider_id: "sensevoice-local".to_string(),
            ..SpeechCatalog::default()
        };
        assert_eq!(
            voice_setup_gate(true, Some(&empty), false, false),
            VoiceSetupGate::Empty
        );
        assert_eq!(
            voice_setup_gate(true, Some(&catalog), false, false),
            VoiceSetupGate::Ready
        );
    }

    fn device(id: &str, name: &str, is_default: bool) -> rune_media::AudioInputDevice {
        rune_media::AudioInputDevice::new(id, name, is_default, 1, 48_000)
    }

    #[test]
    fn mic_rows_mark_default_and_select_the_stored_device() {
        let devices = vec![
            device("mic-usb", "USB Microphone", false),
            device("mic-builtin", "Built-in Microphone", true),
        ];
        let rows = mic_device_rows(&devices, Some("mic-usb"));
        assert_eq!(rows.len(), 3, "system-default row prepends");
        assert_eq!(rows[0].id, "");
        assert!(rows[0].is_default);
        assert!(!rows[0].selected);
        assert_eq!(rows[1].id, "mic-usb");
        assert!(rows[1].selected);
        assert!(!rows[1].is_default);
        assert_eq!(rows[2].id, "mic-builtin");
        assert!(rows[2].is_default);
        assert_eq!(
            effective_mic_device_id(&rows).as_deref(),
            Some("mic-usb"),
            "the stored selection carries into capture config"
        );
    }

    #[test]
    fn mic_rows_unknown_stored_id_falls_back_to_system_default() {
        let devices = vec![device("mic-a", "Mic A", true)];
        let rows = mic_device_rows(&devices, Some("mic-gone"));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "", "unknown stored id selects the system row");
        assert!(rows[0].selected);
        assert_eq!(
            effective_mic_device_id(&rows),
            None,
            "system default carries no device id"
        );
        // No stored selection behaves the same.
        let rows = mic_device_rows(&devices, None);
        assert!(rows[0].selected);
        // An empty stored id also means system default (Web `''`).
        let rows = mic_device_rows(&devices, Some(""));
        assert!(rows[0].selected);
    }

    #[test]
    fn mic_rows_empty_enumeration_is_the_system_row_only() {
        let rows = mic_device_rows(&[], Some("mic-gone"));
        assert_eq!(rows.len(), 1, "headless still yields the honest system row");
        assert_eq!(rows[0].id, "");
        assert!(rows[0].selected);
        assert_eq!(effective_mic_device_id(&rows), None);
    }

    #[test]
    fn mic_rows_dedupe_and_single_default_mark() {
        let devices = vec![
            device("mic-a", "Mic A", true),
            device("mic-a", "Mic A duplicate", false),
            device("", "Nameless", true),
            device("mic-b", "Mic B", true),
        ];
        let rows = mic_device_rows(&devices, Some("mic-b"));
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            ["", "mic-a", "mic-b"],
            "empty ids dropped, dupes merged, system row first"
        );
        assert_eq!(
            rows.iter().filter(|row| row.is_default).count(),
            2,
            "system row plus the first real default; later defaults unmarked"
        );
        assert!(rows[0].is_default && rows[1].is_default);
        assert!(!rows[2].is_default);
        assert!(!rows[0].selected && !rows[1].selected);
        assert!(rows[2].selected);
        assert_eq!(rows[1].name, "Mic A", "first enumeration name wins");
    }

    #[test]
    fn level_bars_follow_the_web_db_scale() {
        // dB edges: silence and -60 dBFS light nothing, -30 dB lights
        // half the meter, 0 dBFS lights all eight.
        assert_eq!(level_bars(0.0), 0);
        assert_eq!(level_bars(1e-5), 0, "-100 dB floor below the window");
        assert_eq!(level_bars(1e-3), 0, "-60 dBFS is the window floor");
        assert_eq!(level_bars(0.01), 3, "-40 dBFS");
        assert_eq!(level_bars(0.031_622_78), 4, "-30 dBFS");
        assert_eq!(level_bars(0.1), 6, "-20 dBFS");
        assert_eq!(level_bars(0.316_227_77), 7, "-10 dBFS");
        assert_eq!(level_bars(0.5), 8, "-6 dBFS rounds up to full");
        assert_eq!(level_bars(1.0), 8, "0 dBFS");
        assert_eq!(level_bars(2.0), 8, "over-range clamps");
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
    /// Last parsed `speech/catalog` roster (mic-open fetch), when one landed.
    pub speech_catalog: Option<SpeechCatalog>,
    /// In-flight `speech/catalog` request id, when one is pending.
    pub speech_catalog_request: Option<u64>,
    /// The last catalog fetch failed (malformed or wire error); the
    /// voice-setup dialog reads unavailable instead of loading forever.
    pub catalog_failed: bool,
    /// In-flight `speech/prepare` request id and the provider it admitted.
    pub speech_prepare_request: Option<(u64, String)>,
    /// In-flight `speech/configure` request id, when one is pending.
    pub speech_configure_request: Option<u64>,
    /// In-flight `speech/cancel-preparation` request id, when one is pending.
    pub speech_cancel_request: Option<u64>,
    /// The mic-open prepare trigger already dispatched and still awaiting one
    /// catalog refetch; a second toggle never re-dispatches it. Cleared when
    /// a refetched catalog reports the provider no longer unprepared, or when
    /// the pending preparation is cancelled.
    pub preparing_provider: Option<String>,
    /// Enumerated input devices from the last voice-setup open; empty
    /// until then (headless/no devices reads as the honest empty section).
    pub mic_devices: Vec<rune_media::AudioInputDevice>,
    /// Live preview stream while the voice-setup dialog is open; stopped
    /// on close or selection change, never while recording.
    pub(super) preview_stream: Option<AudioInputStream>,
    /// Device the preview stream was opened for (`""` = system default),
    /// so a poll tick can tell a stale preview from a current one.
    pub preview_device_id: String,
    /// Latest preview RMS amplitude read in poll (`0.0` = silent/idle);
    /// the dialog maps it to bars purely.
    pub preview_level: f32,
    /// Latest capture RMS amplitude read in poll while recording
    /// (`0.0` = silent/idle); the composer mic control maps it to bars
    /// purely. Separate from `preview_level`: the voice-setup preview
    /// and a live capture never run together (opening the setup dialog
    /// stops preview on close, and the modal blocks the composer), but
    /// keeping the folds distinct stops a stale preview level from
    /// painting as live capture (or the reverse).
    pub capture_level: f32,
    /// Scrolling capture-amplitude history (Web `Waveform.tsx`): the
    /// last [`CAPTURE_WAVEFORM_BARS`] RMS samples taken ≥50 ms apart
    /// while recording, oldest first; all zeros at capture start.
    pub capture_waveform: [f32; CAPTURE_WAVEFORM_BARS],
    /// Poll time of the last waveform sample; `None` until the first
    /// sample of a capture, so the first poll tick always samples.
    pub capture_waveform_at: Option<f64>,
    /// Opening the preview failed typed (permission/device/unsupported);
    /// the dialog shows the failure text and no meter.
    pub preview_failed: bool,
    /// Live input stream while recording.
    pub(super) stream: Option<AudioInputStream>,
}

impl Default for VoiceState {
    fn default() -> Self {
        Self {
            permission: current_permission(),
            recording: false,
            capture: VoiceCapture::default(),
            finished: None,
            error: None,
            speech_request: None,
            speech_session: None,
            speech_catalog: None,
            speech_catalog_request: None,
            catalog_failed: false,
            speech_prepare_request: None,
            speech_configure_request: None,
            speech_cancel_request: None,
            preparing_provider: None,
            mic_devices: Vec::new(),
            preview_stream: None,
            preview_device_id: String::new(),
            preview_level: 0.0,
            capture_level: 0.0,
            capture_waveform: [0.0; CAPTURE_WAVEFORM_BARS],
            capture_waveform_at: None,
            preview_failed: false,
            stream: None,
        }
    }
}

/// Bars in the Web capture waveform (`Waveform.tsx` renders 80 lines).
pub const CAPTURE_WAVEFORM_BARS: usize = 80;

/// Poll cadence of the waveform (`Waveform.tsx` samples every ≥50 ms).
pub const CAPTURE_WAVEFORM_INTERVAL_SECS: f64 = 0.05;

/// Shift one RMS sample into the waveform history, newest last (the
/// Web draw loop shifts every bar's level one position per tick).
pub fn push_capture_level(history: &mut [f32; CAPTURE_WAVEFORM_BARS], level: f32) {
    history.rotate_left(1);
    let last = CAPTURE_WAVEFORM_BARS - 1;
    history[last] = level.max(0.0);
}

/// Bar half-height in Web viewBox units (40 tall, centered): silent
/// `1` (a 2-unit dotted baseline), full `18` at RMS ≥ 0.2.
pub fn capture_waveform_half_height(level: f32) -> f32 {
    // `clamp` propagates NaN; a NaN sample must read as the baseline.
    let level = if level.is_nan() { 0.0 } else { level };
    1.0 + level.clamp(0.0, 1.0 / 5.0) * 5.0 * 17.0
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
