//! Read-aloud playback state, wire shapes, and pacing (pure + output).
//!
//! Mirrors the DSH Web Reader (`packages/experimental/client-ui-read-aloud/
//! src/client/reader.ts`): one reading at a time; segments are requested
//! one by one, each only when the queued audio remaining is at most the
//! plan's `dispatchBelowMs`, so a stop never submits later segments. The
//! host contract is pinned in `packages/experimental/read-aloud/src/types.ts`
//! (`ReadAloudStatus`, `VoiceSelection`, `ReadingTarget`, `ReadingSegment`,
//! `ReadingPlan`, `SegmentRequest`, `AudioFrame`) and `src/index.ts`
//! (namespace `readAloud`: `follow` stream, `configure` unary, `plan` unary,
//! `synthesize` stream, `sample` stream; errors `readAloud/message-not-found`,
//! `readAloud/stale-plan`, `readAloud/synthesis-failed`).
//!
//! Playback uses `rune_media::AudioOutput` in push mode — the streaming
//! twin of the Web `PcmPlayer` (`enqueue`/`bufferedSeconds`/`close`), which
//! the one-clip `AudioClipPlayer` cannot express without a player per clip
//! and a hard cut between segments. `from_pcm_i16` stays available for a
//! future queued-clip variant; both are free of the `audio-decode` feature
//! (`rune-media` runs here with `default-features = false`), so no feature
//! change is needed. Frames decoded here are raw 16-bit LE mono samples
//! at the plan's `sampleRate`, pushed straight into the output ring.

use rune_media::{AudioOutput, AudioOutputSpec, SampleFormat};
use serde_json::Value;

/// Host reads-aloud status (`ReadAloudStatus.state`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadAloudStatusState {
    /// A reading can start now.
    Ready,
    /// Neither a DeepSeek account sign-in nor an API key is available.
    SignInRequired,
    /// The configured provider is not registered or does not resolve.
    #[default]
    Unavailable,
}

/// Synthesis facts beside a ready status (`SynthesisFacts`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SynthesisFacts {
    /// Voice ids in menu order; never empty when the host reports them.
    pub voices: Vec<String>,
    /// Voice a reading started now uses; one of `voices`.
    pub voice: String,
    /// Samples per second of the 16-bit mono PCM streams.
    pub sample_rate: u32,
}

/// Parse one `readAloud/follow` status item. Unknown states parse as
/// `Unavailable` (the safest reading: the control never offers audio the
/// host did not confirm ready); the synthesis block is optional.
#[allow(dead_code)] // picker fold seam; `readAloud/follow` consumer pending (row 121)
pub fn parse_read_aloud_status(value: &Value) -> (ReadAloudStatusState, Option<SynthesisFacts>) {
    let state = match value.get("state").and_then(Value::as_str) {
        Some("ready") => ReadAloudStatusState::Ready,
        Some("sign-in-required") => ReadAloudStatusState::SignInRequired,
        _ => ReadAloudStatusState::Unavailable,
    };
    let synthesis = value.get("synthesis").map(|facts| SynthesisFacts {
        voices: facts
            .get("voices")
            .and_then(Value::as_array)
            .map(|voices| {
                voices
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        voice: facts
            .get("voice")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        sample_rate: facts.get("sampleRate").and_then(Value::as_u64).unwrap_or(0) as u32,
    });
    (state, synthesis)
}

/// One planned segment: a half-open UTF-16 code-unit range.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReadingSegment {
    /// Start offset in UTF-16 code units.
    pub start: u64,
    /// End offset (exclusive) in UTF-16 code units.
    pub end: u64,
}

/// One reading plan (`ReadingPlan`): where the message sits, how it is cut,
/// and the pacing/audio facts. `segments` is in reading order and empty when
/// the message holds no readable text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadingPlan {
    /// Session event sequence number of the message.
    pub seq: u64,
    /// Segments in reading order.
    pub segments: Vec<ReadingSegment>,
    /// Request the next segment once this many milliseconds (or fewer) of
    /// received audio remain unplayed.
    pub dispatch_below_ms: u64,
    /// Samples per second of the 16-bit mono PCM `synthesize` streams.
    pub sample_rate: u32,
    /// Voice that speaks every segment of this reading.
    pub voice: String,
}

/// Parse one `readAloud/plan` result. Returns `None` when the log position or
/// the audio facts the player needs are missing; every other field defaults.
pub fn parse_reading_plan(value: &Value) -> Option<ReadingPlan> {
    let seq = value.get("seq")?.as_u64()?;
    let sample_rate = u32::try_from(value.get("sampleRate")?.as_u64()?).ok()?;
    if sample_rate == 0 {
        return None;
    }
    Some(ReadingPlan {
        seq,
        segments: value
            .get("segments")
            .and_then(Value::as_array)
            .map(|segments| {
                segments
                    .iter()
                    .filter_map(|segment| {
                        Some(ReadingSegment {
                            start: segment.get("start")?.as_u64()?,
                            end: segment.get("end")?.as_u64()?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        dispatch_below_ms: value
            .get("dispatchBelowMs")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        sample_rate,
        voice: value
            .get("voice")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

/// Decode one `AudioFrame` (`{pcm: <base64>}`) into raw 16-bit LE samples.
/// Returns `None` for a missing or malformed `pcm` string, an odd byte
/// count, or invalid base64; an empty frame decodes to an empty run.
pub fn parse_audio_frame(value: &Value) -> Option<Vec<i16>> {
    let pcm = value.get("pcm")?.as_str()?;
    let bytes = base64_decode(pcm)?;
    if bytes.len() % 2 != 0 {
        return None;
    }
    Some(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect(),
    )
}

/// Minimal standard-alphabet base64 decoder (the encoder twin lives in
/// `crate::app::helpers::base64_encode`, which is app-private). Accepts
/// canonical padding and rejects anything else; whitespace is not skipped.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn sextet(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some(u32::from(byte - b'A')),
            b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let padding = bytes.iter().rev().take_while(|&&byte| byte == b'=').count();
    if padding > 2 {
        return None;
    }
    // `=` is only ever the tail; any earlier one is malformed. This also
    // rejects non-canonical inputs like "A===" before sextet decoding.
    if bytes[..bytes.len() - padding].contains(&b'=') {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let mut bits: u32 = 0;
        for &byte in chunk {
            let value = if byte == b'=' { 0 } else { sextet(byte)? };
            bits = (bits << 6) | value;
        }
        out.extend_from_slice(&bits.to_be_bytes()[1..]);
    }
    out.truncate(out.len() - padding);
    Some(out)
}

/// Milliseconds of queued-but-unplayed audio for `queued_frames` of mono
/// samples at `sample_rate`. Zero rate reads as zero (no audio can queue).
pub fn buffered_ms(queued_frames: u64, sample_rate: u32) -> f64 {
    if sample_rate == 0 {
        return 0.0;
    }
    queued_frames as f64 * 1000.0 / f64::from(sample_rate)
}

/// The pacing decision, mirroring the host contract and the Web Reader's
/// `playedDownTo(run, plan.dispatchBelowMs)`: request the next segment once
/// at most `dispatch_below_ms` of received audio remains unplayed. Segment
/// 0 always dispatches immediately (nothing is queued yet, and the values
/// agree: zero buffered is at most any threshold).
pub fn should_dispatch_segment(
    segment_index: usize,
    buffered_ms_now: f64,
    dispatch_below_ms: u64,
) -> bool {
    segment_index == 0 || buffered_ms_now <= dispatch_below_ms as f64
}

/// Why a reading ended without finishing. The first three map the
/// `readAloud/*` remote errors; `Synthesis` carries the classified
/// provider code (`SynthesisFailureCode`: `sign-in-required`,
/// `api-key-invalid`, `rate-limited`, `quota-exceeded`,
/// `service-unavailable`, `text-rejected`, `timeout`, `service-error`)
/// or `failed` when unclassified. A passing failure (rate-limited,
/// service-unavailable, timeout, service-error, unknown) keeps the plan
/// so the next Listen resumes at the failed segment, exactly like the Web
/// Reader's `kept` slot; a refusal (message-not-found, stale-plan,
/// credentials) drops it.
#[derive(Clone, Debug, PartialEq)]
pub enum ReadingNotice {
    /// The message holds no readable text.
    NoText,
    /// The session holds no assistant message with this id.
    MessageNotFound,
    /// The range is no longer a segment of the message, or the plan voice
    /// is no longer offered; a fresh plan resolves it.
    StalePlan,
    /// Synthesis did not complete; the payload is the provider code.
    Synthesis(String),
    /// Any other failure (lost connection, local typed refusal).
    Failed,
}

impl ReadingNotice {
    /// Whether a retry may resume the same plan at the failed segment.
    pub fn passing(&self) -> bool {
        match self {
            ReadingNotice::Synthesis(code) => matches!(
                code.as_str(),
                "rate-limited" | "service-unavailable" | "timeout" | "service-error" | "failed"
            ),
            ReadingNotice::Failed => true,
            ReadingNotice::NoText | ReadingNotice::MessageNotFound | ReadingNotice::StalePlan => {
                false
            }
        }
    }
}

/// Classify one remote failure into a reading notice. `remote_code` is the
/// gateway error code (`data.remoteCode` the backend preserves); a failure
/// outside the Remote face is a lost connection and passes, mirroring the
/// Web `failureOf`.
pub fn reading_notice_of(remote_code: Option<&str>, synthesis_code: Option<&str>) -> ReadingNotice {
    match remote_code {
        Some("readAloud/message-not-found") => ReadingNotice::MessageNotFound,
        Some("readAloud/stale-plan") => ReadingNotice::StalePlan,
        Some("readAloud/synthesis-failed") => {
            ReadingNotice::Synthesis(synthesis_code.unwrap_or("failed").to_string())
        }
        _ => ReadingNotice::Failed,
    }
}

/// Whether a sample failure is a credential class a sign-in, a new API key,
/// or a restored balance resolves. Mirrors the web settings' `CREDENTIAL`
/// set; every other audition failure reads as unavailable.
pub fn sample_failure_is_credential(notice: &ReadingNotice) -> bool {
    matches!(
        notice,
        ReadingNotice::Synthesis(code)
            if matches!(code.as_str(), "sign-in-required" | "api-key-invalid" | "quota-exceeded")
    )
}

/// Read-aloud playback state: the one reading in progress (or the plan a
/// passing failure kept for resume), plus the push output the poll loop
/// drains. Output calls are non-blocking and thread-safe by construction
/// in `rune-media`; the UI thread owns this struct.
#[derive(Default)]
pub struct ReadAloudState {
    /// The message being read, when a reading is in progress.
    pub reading: Option<(String, String)>,
    /// Whether any samples have been queued this run (playing vs loading).
    pub audible: bool,
    /// Set once nothing more will be queued, so running out of audio ends
    /// the run instead of waiting for a segment that will not come.
    pub closing: bool,
    /// The plan of the run in progress.
    pub plan: Option<ReadingPlan>,
    /// Index of the next segment to request.
    pub next_segment: usize,
    /// Segments fully received; advanced only on stream end, so a failure
    /// leaves `next_segment` at the failed segment for resume.
    pub received_segment: Option<usize>,
    /// The plan a passing failure kept for resume (session, message, plan,
    /// next index), mirroring the Web Reader's `kept` slot.
    pub kept: Option<(String, String, ReadingPlan, usize)>,
    /// The voice the next reading/audition uses, from the last status, a
    /// running or kept plan, or a saved configure answer.
    pub voice: String,
    /// Sample rate paired with `voice` when no plan is running.
    pub sample_rate: u32,
    /// Latest `readAloud/follow` status state; `Unavailable` until one lands.
    pub status_state: ReadAloudStatusState,
    /// Whether any status item has folded yet; until then the picker does
    /// not gate on the seeded `Unavailable` state.
    pub status_known: bool,
    /// Latest voice list from a status item, in menu order.
    pub voices: Vec<String>,
    /// The audition in progress (voice, phase audible), mirroring the web
    /// Reader's `sample` slot; cleared when the audition ends.
    pub sample: Option<(String, bool)>,
    /// In-flight `readAloud/sample` stream id, when an audition is open.
    pub sample_request: Option<u64>,
    /// In-flight `readAloud/sample` cancel ack id, when a stop is pending.
    pub sample_cancel_request: Option<u64>,
    /// In-flight `readAloud/configure` unary id, when a save is pending.
    pub configure_request: Option<u64>,
    /// Voice a pending configure will save, applied on its ok fold.
    pub configure_pending: String,
    /// Whether the last configure was refused (the unsaved line).
    pub configure_failed: bool,
    /// Set once the sample stream ended, so draining the queue ends the
    /// audition instead of waiting for a frame that will not come.
    pub sample_closing: bool,
    /// The live push output while a run plays.
    pub(super) output: Option<AudioOutput>,
    /// Samples received but not yet accepted by the output ring (the ring
    /// holds at most `buffer_duration`; the rest stays here between polls).
    pub(super) pending: Vec<i16>,
    /// Total samples queued into the output this run, for buffered-time math.
    pub(super) queued_samples: u64,
    /// Heard frames at the last poll, for the buffered-time math.
    pub(super) heard_at_last_poll: u64,
}

impl std::fmt::Debug for ReadAloudState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadAloudState")
            .field("reading", &self.reading)
            .field("audible", &self.audible)
            .field("closing", &self.closing)
            .field("plan", &self.plan)
            .field("next_segment", &self.next_segment)
            .field("voice", &self.voice)
            .field("sample", &self.sample)
            .finish_non_exhaustive()
    }
}

impl ReadAloudState {
    /// Buffered-but-unplayed milliseconds from the output's own clock:
    /// frames accepted by the device minus frames heard, plus samples this
    /// state still holds outside the ring. Zero before the first frame.
    pub fn buffered_ms(&self) -> f64 {
        let sample_rate = self
            .plan
            .as_ref()
            .map(|plan| plan.sample_rate)
            .filter(|rate| *rate > 0)
            .or_else(|| (self.sample.is_some()).then_some(self.sample_rate))
            .unwrap_or(0);
        if sample_rate == 0 {
            return 0.0;
        }
        let mut buffered = self.pending.len() as f64;
        if let Some(output) = &self.output {
            let position = output.position();
            let queued = position.accepted_frames() as f64 - position.heard_frames() as f64;
            buffered += queued.max(0.0);
            // `queued_frames` covers the push ring in push mode; accepted
            // covers device-buffered frames, so the sum is unplayed audio.
            buffered += position.queued_frames() as f64;
        }
        buffered_ms(buffered as u64, sample_rate)
    }

    /// Whether the run is audible (audio queued and not yet drained).
    #[allow(dead_code)] // audible-phase query; the chip reads `audible` directly
    pub fn is_playing_audio(&self) -> bool {
        self.audible && self.buffered_ms() > 0.0
    }

    /// Open the push output for the plan's rate and start playback. The
    /// ring is sized to the pacing window so `buffered_ms` stays honest:
    /// at most a couple of segments queue ahead, and this state retains
    /// the overflow between polls instead of dropping samples.
    pub fn open_output(&mut self) -> Result<(), String> {
        let Some(plan) = &self.plan else {
            return Err("no reading plan".to_string());
        };
        self.open_output_at(plan.sample_rate, plan.dispatch_below_ms)
    }

    /// Open the push output for one audition at `sample_rate`. A sample is
    /// short, so the ring matches the reading pacing window's floor and
    /// carries it whole.
    pub fn open_sample_output(&mut self, sample_rate: u32) -> Result<(), String> {
        self.open_output_at(sample_rate, 15_000)
    }

    fn open_output_at(&mut self, sample_rate: u32, dispatch_below_ms: u64) -> Result<(), String> {
        if sample_rate == 0 {
            return Err("plan has no sample rate".to_string());
        }
        let window_ms = dispatch_below_ms.saturating_mul(2).max(2_000);
        let spec = AudioOutputSpec::new(SampleFormat::I16, sample_rate, 1)
            .buffer_duration(std::time::Duration::from_millis(window_ms));
        let output = AudioOutput::open(spec).map_err(|error| error.to_string())?;
        output.play();
        self.output = Some(output);
        self.pending.clear();
        self.queued_samples = 0;
        self.heard_at_last_poll = 0;
        Ok(())
    }

    /// Queue one decoded frame into the output (retaining whatever the ring
    /// cannot take yet). The first frame marks the run audible.
    pub fn enqueue(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        self.audible = true;
        self.pending.extend_from_slice(samples);
        self.flush_pending();
    }

    /// Push retained samples into the ring as room allows. Called on every
    /// frame and every poll tick; a `Full` answer simply waits for the
    /// next tick (playback drains the ring in real time).
    pub fn flush_pending(&mut self) {
        let Some(output) = &self.output else {
            return;
        };
        loop {
            if self.pending.is_empty() {
                break;
            }
            match output.push_i16(&self.pending) {
                Ok(accepted) => {
                    self.queued_samples += accepted as u64;
                    let rest = self.pending.split_off(accepted);
                    self.pending = rest;
                    if accepted == 0 {
                        break;
                    }
                }
                Err(rune_media::AudioPushError::Full) => break,
                Err(_) => {
                    // Format/device failures are unreadable audio: drop the
                    // run's queue rather than spin; the poll loop surfaces
                    // the end through `closing` + drain.
                    self.pending.clear();
                    break;
                }
            }
        }
    }

    /// End the run's audio: silence the queue and release the device.
    /// Mirrors the Web `PcmPlayer.close`.
    pub fn close(&mut self) {
        if let Some(output) = self.output.take() {
            output.flush();
        }
        self.pending.clear();
        self.queued_samples = 0;
        self.heard_at_last_poll = 0;
        self.audible = false;
        self.sample = None;
        self.sample_closing = false;
    }

    /// The voice to show as current: the cached configured voice, else the
    /// voice of the running or kept plan.
    pub fn current_voice(&self) -> &str {
        if !self.voice.is_empty() {
            return &self.voice;
        }
        if let Some(plan) = &self.plan {
            return &plan.voice;
        }
        if let Some((_, _, plan, _)) = &self.kept {
            return &plan.voice;
        }
        ""
    }

    /// Effective sample rate: the running or kept plan's, else the cached one.
    pub fn current_sample_rate(&self) -> u32 {
        if let Some(plan) = &self.plan {
            return plan.sample_rate;
        }
        if let Some((_, _, plan, _)) = &self.kept {
            return plan.sample_rate;
        }
        self.sample_rate
    }

    /// Fold one `readAloud/follow` status item: caches the facts and mirrors
    /// the configured voice into the fields the picker and audition read. A
    /// non-ready item keeps the last facts (one snapshot behind, like the
    /// web's `synthesis` slot) but gates new auditions off via `status_state`.
    pub fn fold_status(&mut self, value: &Value) {
        let (state, facts) = parse_read_aloud_status(value);
        self.status_state = state;
        self.status_known = true;
        if let Some(facts) = facts {
            if facts.sample_rate > 0 {
                self.sample_rate = facts.sample_rate;
            }
            if !facts.voices.is_empty() {
                self.voices = facts.voices;
            }
            if !facts.voice.is_empty() {
                self.voice = facts.voice;
            }
        }
    }

    /// Fold one sample frame into the audition (the web `audition` receive
    /// loop): the first frame flips the phase to playing.
    pub fn enqueue_sample(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        if let Some(sample) = &mut self.sample {
            sample.1 = true;
        }
        self.pending.extend_from_slice(samples);
        self.flush_pending();
    }

    /// Poll-side bookkeeping: flush retained samples, refresh the heard
    /// watermark, and report whether the run just ran dry (no audio left
    /// while more was expected). Returns `true` when the phase flipped to
    /// loading, so the caller re-renders.
    pub fn drain(&mut self) -> bool {
        self.flush_pending();
        let Some(output) = &self.output else {
            return false;
        };
        let heard = output.position().heard_frames();
        self.heard_at_last_poll = heard;
        if self.closing {
            return false;
        }
        if self.buffered_ms() <= 0.0 {
            if self.audible {
                self.audible = false;
                return true;
            }
            if let Some(sample) = &mut self.sample
                && sample.1
            {
                sample.1 = false;
                return true;
            }
        }
        false
    }

    /// Whether all queued audio has played (the run's end condition once
    /// `closing`): nothing retained, nothing queued, nothing buffered.
    pub fn drained(&mut self) -> bool {
        self.flush_pending();
        if !self.pending.is_empty() {
            return false;
        }
        let Some(output) = &self.output else {
            return true;
        };
        self.heard_at_last_poll = output.position().heard_frames();
        self.buffered_ms() <= 0.0
    }
}

#[cfg(test)]
mod tests;
