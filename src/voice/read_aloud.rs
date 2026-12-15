use rune_media::{AudioOutput, AudioOutputSpec, SampleFormat};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadAloudStatusState {
    Ready,
    SignInRequired,
    #[default]
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SynthesisFacts {
    pub voices: Vec<String>,
    pub voice: String,
    pub sample_rate: u32,
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReadingSegment {
    pub start: u64,
    pub end: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadingPlan {
    pub seq: u64,
    pub segments: Vec<ReadingSegment>,
    pub dispatch_below_ms: u64,
    pub sample_rate: u32,
    pub voice: String,
}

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

pub fn buffered_ms(queued_frames: u64, sample_rate: u32) -> f64 {
    if sample_rate == 0 {
        return 0.0;
    }
    queued_frames as f64 * 1000.0 / f64::from(sample_rate)
}

pub fn should_dispatch_segment(
    segment_index: usize,
    buffered_ms_now: f64,
    dispatch_below_ms: u64,
) -> bool {
    segment_index == 0 || buffered_ms_now <= dispatch_below_ms as f64
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReadingNotice {
    NoText,
    MessageNotFound,
    StalePlan,
    Synthesis(String),
    Failed,
}

impl ReadingNotice {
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

pub fn sample_failure_is_credential(notice: &ReadingNotice) -> bool {
    matches!(
        notice,
        ReadingNotice::Synthesis(code)
            if matches!(code.as_str(), "sign-in-required" | "api-key-invalid" | "quota-exceeded")
    )
}

#[derive(Default)]
pub struct ReadAloudState {
    pub reading: Option<(String, String)>,
    pub audible: bool,
    pub closing: bool,
    pub plan: Option<ReadingPlan>,
    pub next_segment: usize,
    pub received_segment: Option<usize>,
    pub kept: Option<(String, String, ReadingPlan, usize)>,
    pub voice: String,
    pub sample_rate: u32,
    pub status_state: ReadAloudStatusState,
    pub status_known: bool,
    pub voices: Vec<String>,
    pub sample: Option<(String, bool)>,
    pub sample_request: Option<u64>,
    pub sample_cancel_request: Option<u64>,
    pub configure_request: Option<u64>,
    pub configure_pending: String,
    pub configure_failed: bool,
    pub sample_closing: bool,
    pub(super) output: Option<AudioOutput>,
    pub(super) pending: Vec<i16>,
    pub(super) queued_samples: u64,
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
            buffered += position.queued_frames() as f64;
        }
        buffered_ms(buffered as u64, sample_rate)
    }

    pub fn open_output(&mut self) -> Result<(), String> {
        let Some(plan) = &self.plan else {
            return Err("no reading plan".to_string());
        };
        self.open_output_at(plan.sample_rate, plan.dispatch_below_ms)
    }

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

    pub fn enqueue(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        self.audible = true;
        self.pending.extend_from_slice(samples);
        self.flush_pending();
    }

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
                    self.pending.clear();
                    break;
                }
            }
        }
    }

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

    pub fn current_sample_rate(&self) -> u32 {
        if let Some(plan) = &self.plan {
            return plan.sample_rate;
        }
        if let Some((_, _, plan, _)) = &self.kept {
            return plan.sample_rate;
        }
        self.sample_rate
    }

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
