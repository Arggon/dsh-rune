//! Scrolling capture waveform (Web `Waveform.tsx`): the last 80 RMS
//! samples folded by the poll sync, drawn as thin centered bars with
//! the Web opacity ramp (faint oldest → solid newest). Silence draws
//! the minimal 2 pt baseline segment. Split from `composer.rs` so the
//! parent module stays under the line cap.

use rune::{El, el, row};

use crate::theme::Theme;

/// Half-height scale: Web viewBox height 40 maps to 18 pt here, so
/// the trace keeps the composer chip's 26 pt height with margin.
const HEIGHT_SCALE: f32 = 0.5;

/// The capture-waveform gate: the trace renders only while recording.
pub(super) fn capture_waveform_visible(recording: bool) -> bool {
    recording
}

/// Scrolling 80-bar capture trace beside the mic control. Hidden (an
/// empty element) outside an active capture, so the mic chip is
/// untouched while idle or after a finish.
pub(super) fn capture_waveform(app: &crate::app::App, t: &Theme) -> El {
    if !capture_waveform_visible(app.voice.recording) {
        return el();
    }
    let mut bars = row()
        .key("composer-mic-waveform")
        .grow(1.0)
        .min_w(24.0)
        .h(26.0)
        .center_y()
        .gap(1.0)
        .role("img")
        .label(crate::t!("dialogs.voice_setup.input_level").to_string());
    for (index, level) in app.voice.capture_waveform.iter().enumerate() {
        let height = 2.0 * crate::voice::capture_waveform_half_height(*level) * HEIGHT_SCALE;
        let color = t.text_secondary.alpha(0.25 + index as f32 / 120.0);
        bars = bars.child(el().size(2.0, height).radius(1.0).fill(color));
    }
    bars
}
