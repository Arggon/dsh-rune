//! Voice setup dialog: provider rows from the speech catalog with
//! preparation state, explicit prepare/cancel, and configure-on-select.
//! Condensed from the Web `PreparationCard` / `VoicePreparation` /
//! `MicrophonePicker` surfaces: provider rows plus the microphone
//! device section with a live level preview while the dialog is open.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::voice::{
    MicDeviceRow, VoiceSetupGate, VoiceSetupRow, level_bars, mic_device_rows, voice_setup_gate,
    voice_setup_rows,
};

use super::{button, footer_row, modal};

/// Mount the voice-setup modal.
pub(super) fn voice_setup(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let gate = voice_setup_gate(
        app.bridge.is_some(),
        app.voice.speech_catalog.as_ref(),
        app.voice.speech_catalog_request.is_some(),
        app.voice.catalog_failed,
    );
    let mut body = col().w_full().padding(20.0).gap(10.0);
    body = body.child(mic_section(app, t));
    match gate {
        VoiceSetupGate::Unavailable => {
            body = body.child(
                text(crate::t!("dialogs.voice_setup.unavailable"))
                    .font(FONT_SMALL)
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
        VoiceSetupGate::Loading => {
            body = body.child(
                text(crate::t!("dialogs.voice_setup.loading"))
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .wrap(),
            );
        }
        VoiceSetupGate::Empty => {
            body = body.child(
                text(crate::t!("dialogs.voice_setup.empty"))
                    .font(FONT_SMALL)
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
        VoiceSetupGate::Ready => {
            let catalog = app.voice.speech_catalog.as_ref().expect("ready gate");
            let rows = voice_setup_rows(
                catalog,
                app.voice.preparing_provider.as_deref(),
                app.voice.speech_prepare_request.is_some(),
            );
            for row in &rows {
                body = body.child(provider_row(app, t, row));
            }
            body = body.child(
                text(crate::t!("dialogs.voice_setup.hint"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .wrap(),
            );
        }
    }
    let footer = footer_row(
        t,
        true,
        vec![
            button(t, crate::t!("dialogs.common.close"), true, false).on_press(|app: &mut App| {
                app.stop_mic_preview();
                app.overlay = Overlay::None;
            }),
        ],
    );
    modal(
        "voice-setup-dialog",
        crate::t!("dialogs.voice_setup.title"),
        520.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

/// Microphone section: enumerated devices with the system-default mark,
/// the selected check, and the live level meter under the selection.
/// An empty enumeration (headless/no devices) reads as the honest
/// "no microphones found" row with no preview; a failed preview open
/// shows typed failure text and no meter.
fn mic_section(app: &App, t: &Theme) -> El {
    let mut section = col().w_full().gap(6.0);
    section = section.child(
        text(crate::t!("dialogs.voice_setup.microphone"))
            .font(FONT_UI_MED)
            .color(t.text),
    );
    let rows = mic_device_rows(
        &app.voice.mic_devices,
        app.session_state.mic_device_id.as_deref(),
    );
    if rows.len() <= 1 {
        section = section.child(
            text(crate::t!("dialogs.voice_setup.no_microphones"))
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        );
        return section;
    }
    for device in &rows {
        section = section.child(mic_device_row(app, t, device));
    }
    if app.voice.preview_failed {
        section = section.child(
            text(crate::t!("dialogs.voice_setup.preview_failed"))
                .font(FONT_SMALL)
                .color(t.danger)
                .wrap(),
        );
    } else if app.voice.preview_stream.is_some() {
        section = section.child(level_meter(app, t));
    }
    section
}

fn mic_device_row(_app: &App, t: &Theme, device: &MicDeviceRow) -> El {
    let system_default = device.id.is_empty();
    let label = if system_default {
        crate::t!("dialogs.voice_setup.system_microphone").to_string()
    } else if device.name.is_empty() {
        device.id.clone()
    } else {
        device.name.clone()
    };
    let mut line = row()
        .w_full()
        .center_y()
        .gap(6.0)
        .px(8.0)
        .py(6.0)
        .radius(RADIUS_MD)
        .cursor(Cursor::Pointer)
        .hover(t.hover)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return();
    if device.selected {
        line = line.child(rune::icon(&icons::CHECK, 14.0).color(t.accent));
    }
    line = line.child(
        text(label)
            .font(FONT_SMALL)
            .color(t.text)
            .min_w(0.0)
            .single_line()
            .truncate(),
    );
    if device.is_default {
        line = line.child(
            text(crate::t!("dialogs.voice_setup.default_badge"))
                .font(FONT_CAPTION)
                .color(t.accent_text),
        );
    }
    let device_id = device.id.clone();
    line.on_press(move |app: &mut App, tx: &mut Tx| app.select_mic_device(&device_id, tx))
}

/// Eight-segment level meter: the active count comes from the pure
/// dB mapping over the poll-folded RMS amplitude; the dialog render
/// itself only reads state.
fn level_meter(app: &App, t: &Theme) -> El {
    let active = level_bars(app.voice.preview_level);
    let mut bars = row()
        .gap(3.0)
        .center_y()
        .role("img")
        .label(crate::t!("dialogs.voice_setup.input_level").to_string());
    for index in 0..8 {
        let fill = if index < active {
            t.accent
        } else {
            t.hairline_weak
        };
        bars = bars.child(el().size(18.0, 6.0).radius(3.0).fill(fill));
    }
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(crate::t!("dialogs.voice_setup.input_level"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(bars)
}

fn provider_row(_app: &App, t: &Theme, provider: &VoiceSetupRow) -> El {
    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.panel)
        .border(1.0, t.hairline_weak);
    let mut header = row().w_full().center_y().gap(6.0);
    if provider.selected {
        header = header.child(rune::icon(&icons::CHECK, 14.0).color(t.accent));
    }
    header = header.child(
        text(provider.name.clone())
            .font(FONT_UI_MED)
            .color(t.text)
            .min_w(0.0)
            .single_line()
            .truncate(),
    );
    if provider.selected {
        header = header.child(
            text(crate::t!("dialogs.voice_setup.current"))
                .font(FONT_CAPTION)
                .color(t.accent_text),
        );
    }
    card = card.child(header);
    let detail = detail_line(t, provider);
    card = card.child(detail);
    for step in &provider.steps {
        card = card.child(
            text(crate::t!(
                "dialogs.voice_setup.step_line",
                kind = step.kind.clone(),
                status = step.status.clone()
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
        );
    }
    let mut actions = row().w_full().gap(8.0);
    if !provider.selected {
        let id = provider.id.clone();
        actions = actions.child(
            button(
                t,
                crate::t!("dialogs.voice_setup.use_provider"),
                false,
                false,
            )
            .on_press(move |app: &mut App, tx: &mut Tx| app.select_speech_provider(&id, tx)),
        );
    }
    if provider.can_prepare {
        let id = provider.id.clone();
        actions = actions.child(
            button(t, crate::t!("dialogs.voice_setup.prepare"), false, false)
                .on_press(move |app: &mut App, tx: &mut Tx| app.prepare_speech_for(&id, tx)),
        );
    }
    if provider.can_cancel {
        let id = provider.id.clone();
        actions = actions.child(
            button(
                t,
                crate::t!("dialogs.voice_setup.cancel_prepare"),
                false,
                false,
            )
            .on_press(move |app: &mut App, tx: &mut Tx| app.cancel_speech_preparation_for(&id, tx)),
        );
    }
    card.child(actions)
}

fn detail_line(t: &Theme, row: &VoiceSetupRow) -> El {
    let color = |phase: &str| match phase {
        "ready" | "standby" => t.accent_text,
        "failed" => t.danger,
        "unprepared" | "cancelled" | "unavailable" => t.text_secondary,
        _ => t.warning,
    };
    let label: String = match row.phase.as_str() {
        "ready" => crate::t!("dialogs.voice_setup.phase_ready").to_string(),
        "standby" => crate::t!("dialogs.voice_setup.phase_standby").to_string(),
        "unprepared" => crate::t!("dialogs.voice_setup.phase_unprepared").to_string(),
        "cancelled" => crate::t!("dialogs.voice_setup.phase_cancelled").to_string(),
        "checking" => crate::t!("dialogs.voice_setup.phase_checking").to_string(),
        "loading" => {
            crate::t!("dialogs.voice_setup.phase_loading", name = row.name.clone()).to_string()
        }
        "waking" => crate::t!("dialogs.voice_setup.phase_waking").to_string(),
        "cancelling" => crate::t!("dialogs.voice_setup.phase_cancelling").to_string(),
        "downloading" => crate::t!("dialogs.voice_setup.phase_downloading").to_string(),
        "failed" => crate::t!("dialogs.voice_setup.phase_failed").to_string(),
        "unavailable" => crate::t!("dialogs.voice_setup.phase_unavailable").to_string(),
        other => other.to_string(),
    };
    let mut line = col()
        .w_full()
        .gap(2.0)
        .child(text(label).font(FONT_SMALL).color(color(&row.phase)).wrap());
    if row.phase == "failed"
        && let Some(message) = &row.message
        && !message.is_empty()
    {
        line = line.child(
            text(message.clone())
                .font(FONT_CAPTION)
                .color(t.danger)
                .wrap(),
        );
    }
    if row.phase == "unavailable"
        && let Some(reason) = &row.reason
        && !reason.is_empty()
    {
        line = line.child(
            text(crate::t!(
                "dialogs.voice_setup.unavailable_reason",
                reason = reason.clone()
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
        );
    }
    if row.phase == "downloading" {
        if let Some(resource) = &row.resource
            && !resource.is_empty()
        {
            line = line.child(
                text(resource.clone())
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .wrap(),
            );
        }
        if let (Some(completed), Some(total)) = (row.completed_bytes, row.total_bytes)
            && total > 0
        {
            line = line.child(
                text(crate::t!(
                    "dialogs.voice_setup.download_line",
                    completed = completed / 1_000_000,
                    total = total / 1_000_000,
                    percent = completed.saturating_mul(100) / total
                ))
                .font(FONT_CAPTION)
                .color(t.text_faint),
            );
        } else if let Some(completed) = row.completed_bytes {
            line = line.child(
                text(crate::t!(
                    "dialogs.voice_setup.downloaded_line",
                    completed = completed / 1_000_000
                ))
                .font(FONT_CAPTION)
                .color(t.text_faint),
            );
        }
    }
    if let Some(step) = &row.step
        && !step.is_empty()
    {
        line = line.child(
            text(crate::t!(
                "dialogs.voice_setup.step_now",
                step = step.clone()
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint),
        );
    }
    if !row.languages.is_empty() {
        line = line.child(
            text(crate::t!(
                "dialogs.voice_setup.languages_line",
                languages = row.languages.join(", ")
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
        );
    }
    line
}
