use super::{ComposerTier, capture_meter_bars, composer_input_disabled};
use crate::app::{App, RuntimePhase};

#[test]
fn tier_thresholds_follow_main_width_boundaries() {
    // Inner width is min(main, DOCK_W) - 48: main 648 is the Full floor.
    assert_eq!(ComposerTier::for_main_width(2_000.0), ComposerTier::Full);
    assert_eq!(ComposerTier::for_main_width(648.0), ComposerTier::Full);
    assert_eq!(ComposerTier::for_main_width(647.0), ComposerTier::Reduced);
    assert_eq!(ComposerTier::for_main_width(608.0), ComposerTier::Reduced);
    assert_eq!(ComposerTier::for_main_width(607.0), ComposerTier::Narrow);
    assert_eq!(ComposerTier::for_main_width(488.0), ComposerTier::Narrow);
    assert_eq!(ComposerTier::for_main_width(487.0), ComposerTier::Minimal);
    assert_eq!(ComposerTier::for_main_width(200.0), ComposerTier::Minimal);
}

#[test]
fn capture_meter_hidden_until_recording_and_lit_from_level() {
    let mut app = App::default();
    // Not recording: no bars regardless of any folded level.
    app.voice.capture_level = 0.5;
    assert_eq!(capture_meter_bars(&app), 0, "meter hidden while idle");
    // Recording at ≈ -6 dBFS lights all eight segments.
    app.voice.recording = true;
    assert_eq!(capture_meter_bars(&app), 8);
    // Silent capture lights nothing (meter still renders, empty).
    app.voice.capture_level = 0.0;
    assert_eq!(capture_meter_bars(&app), 0);
    // The preview level never drives the capture meter.
    app.voice.preview_level = 0.5;
    assert_eq!(capture_meter_bars(&app), 0, "preview fold is not capture");
}

#[test]
fn composer_input_disabled_only_when_runtime_offline() {
    assert!(!composer_input_disabled(&RuntimePhase::Ready));
    assert!(!composer_input_disabled(&RuntimePhase::Idle));
    assert!(!composer_input_disabled(&RuntimePhase::Starting));
    assert!(composer_input_disabled(&RuntimePhase::Failed {
        message: "boom".into()
    }));
}

#[test]
fn draft_survives_offline_until_reconnect() {
    let mut app = App::default();
    app.draft = rune::TextEdit::new("draft typed before the drop");
    app.phase = RuntimePhase::Failed {
        message: "boom".into(),
    };
    assert!(composer_input_disabled(&app.phase));
    assert_eq!(app.draft.text, "draft typed before the drop");
    app.phase = RuntimePhase::Ready;
    assert!(!composer_input_disabled(&app.phase));
    assert_eq!(app.draft.text, "draft typed before the drop");
}

#[test]
fn secondary_chips_degrade_icon_only_below_full() {
    assert!(!ComposerTier::Full.secondary_icon_only());
    assert!(ComposerTier::Reduced.secondary_icon_only());
    assert!(ComposerTier::Narrow.secondary_icon_only());
    assert!(ComposerTier::Minimal.secondary_icon_only());
}

#[test]
fn plan_label_truncates_instead_of_hiding_at_narrow_tiers() {
    assert!(ComposerTier::Full.plan_max_w() > ComposerTier::Reduced.plan_max_w());
    assert!(ComposerTier::Reduced.plan_max_w() > ComposerTier::Narrow.plan_max_w());
    assert!(ComposerTier::Narrow.plan_max_w() > ComposerTier::Minimal.plan_max_w());
    assert!(ComposerTier::Minimal.plan_max_w() > 0.0);
}
