use super::*;

fn status_fixture(state: &str) -> Value {
    serde_json::json!({
        "state": state,
        "synthesis": { "voices": ["stella", "tide"], "voice": "stella", "sampleRate": 24000 },
    })
}

#[test]
fn parse_status_mirrors_the_protocol_types() {
    let (state, synthesis) = parse_read_aloud_status(&status_fixture("ready"));
    assert_eq!(state, ReadAloudStatusState::Ready);
    let facts = synthesis.expect("synthesis");
    assert_eq!(facts.voices, ["stella", "tide"]);
    assert_eq!(facts.voice, "stella");
    assert_eq!(facts.sample_rate, 24_000);
    let (state, _) = parse_read_aloud_status(&status_fixture("sign-in-required"));
    assert_eq!(state, ReadAloudStatusState::SignInRequired);
    let (state, synthesis) =
        parse_read_aloud_status(&serde_json::json!({ "state": "unavailable" }));
    assert_eq!(state, ReadAloudStatusState::Unavailable);
    assert_eq!(synthesis, None);
    // Unknown states never claim readiness.
    assert_eq!(
        parse_read_aloud_status(&serde_json::json!({ "state": "future" })).0,
        ReadAloudStatusState::Unavailable
    );
    assert_eq!(
        parse_read_aloud_status(&serde_json::json!({})).0,
        ReadAloudStatusState::Unavailable
    );
}

fn plan_fixture() -> Value {
    serde_json::json!({
        "seq": 42,
        "segments": [{ "start": 0, "end": 120 }, { "start": 120, "end": 300 }],
        "dispatchBelowMs": 15000,
        "sampleRate": 24000,
        "voice": "stella",
    })
}

#[test]
fn parse_plan_mirrors_the_protocol_types() {
    let plan = parse_reading_plan(&plan_fixture()).expect("plan");
    assert_eq!(plan.seq, 42);
    assert_eq!(
        plan.segments,
        [
            ReadingSegment { start: 0, end: 120 },
            ReadingSegment {
                start: 120,
                end: 300
            },
        ]
    );
    assert_eq!(plan.dispatch_below_ms, 15_000);
    assert_eq!(plan.sample_rate, 24_000);
    assert_eq!(plan.voice, "stella");
    // A message with no readable text is an empty-segment plan, not a refusal.
    let empty = parse_reading_plan(&serde_json::json!({
        "seq": 1, "segments": [], "dispatchBelowMs": 15000, "sampleRate": 24000, "voice": "tide",
    }))
    .expect("empty plan");
    assert!(empty.segments.is_empty());
    assert_eq!(parse_reading_plan(&serde_json::json!({})), None);
    assert_eq!(
        parse_reading_plan(&serde_json::json!({ "seq": 1, "sampleRate": 0 })),
        None,
        "the player needs a real rate"
    );
}

#[test]
fn parse_audio_frame_decodes_base64_le_pcm() {
    // i16 LE samples [1, -2, 300] = 01 00 FE FF 2C 01 -> "AQD+/ywB".
    let frame = serde_json::json!({ "pcm": "AQD+/ywB" });
    assert_eq!(parse_audio_frame(&frame), Some(vec![1, -2, 300]));
    assert_eq!(
        parse_audio_frame(&serde_json::json!({ "pcm": "" })),
        Some(Vec::new())
    );
    assert_eq!(parse_audio_frame(&serde_json::json!({})), None);
    assert_eq!(
        parse_audio_frame(&serde_json::json!({ "pcm": "AA==" })),
        None,
        "an odd byte count is not whole samples"
    );
    assert_eq!(
        parse_audio_frame(&serde_json::json!({ "pcm": "not base64!" })),
        None
    );
    assert_eq!(
        base64_decode("AQD+/ywB"),
        Some(vec![1, 0, 0xFE, 0xFF, 0x2C, 1])
    );
    assert_eq!(base64_decode(""), Some(Vec::new()));
    assert_eq!(base64_decode("AQI="), Some(vec![1, 2]));
    assert_eq!(base64_decode("AQID"), Some(vec![1, 2, 3]));
    assert_eq!(base64_decode("A==="), None, "padding cannot lead the tail");
}

#[test]
fn pacing_dispatches_segment_zero_then_below_threshold() {
    assert!(should_dispatch_segment(0, 999_999.0, 15_000));
    assert!(!should_dispatch_segment(1, 15_001.0, 15_000));
    assert!(should_dispatch_segment(1, 15_000.0, 15_000));
    assert!(should_dispatch_segment(1, 0.0, 15_000));
    assert!(should_dispatch_segment(2, 14_999.0, 15_000));
    // A zero threshold still dispatches segment zero and drained runs.
    assert!(should_dispatch_segment(0, 0.0, 0));
    assert!(should_dispatch_segment(1, 0.0, 0));
    assert!(!should_dispatch_segment(1, 1.0, 0));
}

#[test]
fn notices_classify_remote_errors_and_passing() {
    assert_eq!(
        reading_notice_of(Some("readAloud/message-not-found"), None),
        ReadingNotice::MessageNotFound
    );
    assert_eq!(
        reading_notice_of(Some("readAloud/stale-plan"), None),
        ReadingNotice::StalePlan
    );
    assert_eq!(
        reading_notice_of(Some("readAloud/synthesis-failed"), Some("quota-exceeded")),
        ReadingNotice::Synthesis("quota-exceeded".to_string())
    );
    assert_eq!(
        reading_notice_of(Some("readAloud/synthesis-failed"), None),
        ReadingNotice::Synthesis("failed".to_string())
    );
    assert_eq!(reading_notice_of(None, None), ReadingNotice::Failed);
    assert!(ReadingNotice::Synthesis("rate-limited".into()).passing());
    assert!(ReadingNotice::Synthesis("failed".into()).passing());
    assert!(ReadingNotice::Failed.passing());
    assert!(!ReadingNotice::Synthesis("quota-exceeded".into()).passing());
    assert!(!ReadingNotice::MessageNotFound.passing());
    assert!(!ReadingNotice::StalePlan.passing());
    assert!(!ReadingNotice::NoText.passing());
}

#[test]
fn buffered_ms_math() {
    assert_eq!(buffered_ms(2_400, 24_000), 100.0);
    assert_eq!(buffered_ms(0, 24_000), 0.0);
    assert_eq!(buffered_ms(2_400, 0), 0.0);
}

#[test]
fn push_output_queues_and_drains() {
    // Silent output keeps the test off the host audio device; push mode
    // mirrors the Web player's enqueue/bufferedSeconds/close shape.
    let mut state = ReadAloudState {
        plan: Some(ReadingPlan {
            seq: 1,
            segments: vec![ReadingSegment { start: 0, end: 10 }],
            dispatch_below_ms: 15_000,
            sample_rate: 16_000,
            voice: "stella".to_string(),
        }),
        ..Default::default()
    };
    let spec = AudioOutputSpec::new(SampleFormat::I16, 16_000, 1);
    let output = AudioOutput::open_silent(spec).expect("silent output");
    output.play();
    state.output = Some(output);
    state.enqueue(&[100, -100, 200]);
    assert!(state.audible);
    assert!(state.buffered_ms() > 0.0);
    assert!(
        state.pending.is_empty(),
        "the default ring accepts a short frame"
    );
    state.close();
    assert!(!state.audible);
    assert!(state.output.is_none());
}

#[test]
fn status_fold_caches_facts_and_keeps_them_across_gated_items() {
    let mut state = ReadAloudState::default();
    assert!(!state.status_known);
    assert_eq!(state.status_state, ReadAloudStatusState::Unavailable);
    state.fold_status(&status_fixture("ready"));
    assert!(state.status_known);
    assert_eq!(state.status_state, ReadAloudStatusState::Ready);
    assert_eq!(state.voices, ["stella", "tide"]);
    assert_eq!(state.current_voice(), "stella");
    assert_eq!(state.current_sample_rate(), 24_000);
    // A gated item without synthesis keeps the last facts.
    state.fold_status(&serde_json::json!({ "state": "sign-in-required" }));
    assert_eq!(state.status_state, ReadAloudStatusState::SignInRequired);
    assert_eq!(state.voices, ["stella", "tide"]);
    assert_eq!(state.current_voice(), "stella");
}

#[test]
fn sample_failures_classify_credential_vs_unavailable() {
    assert!(sample_failure_is_credential(&ReadingNotice::Synthesis(
        "quota-exceeded".to_string()
    )));
    assert!(sample_failure_is_credential(&ReadingNotice::Synthesis(
        "sign-in-required".to_string()
    )));
    assert!(sample_failure_is_credential(&ReadingNotice::Synthesis(
        "api-key-invalid".to_string()
    )));
    assert!(!sample_failure_is_credential(&ReadingNotice::Synthesis(
        "rate-limited".to_string()
    )));
    assert!(!sample_failure_is_credential(&ReadingNotice::Failed));
}

#[test]
fn sample_enqueue_flips_phase_and_close_clears_it() {
    let mut state = ReadAloudState {
        sample: Some(("stella".to_string(), false)),
        sample_rate: 16_000,
        ..Default::default()
    };
    let spec = AudioOutputSpec::new(SampleFormat::I16, 16_000, 1);
    let output = AudioOutput::open_silent(spec).expect("silent output");
    output.play();
    state.output = Some(output);
    state.enqueue_sample(&[100, -100, 200]);
    assert_eq!(state.sample, Some(("stella".to_string(), true)));
    assert!(
        state.pending.is_empty(),
        "the default ring accepts a short frame"
    );
    assert!(state.buffered_ms() > 0.0);
    state.close();
    assert_eq!(state.sample, None);
    assert!(state.drained());
}
