use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay, RuntimePhase};
use crate::model::RunStatus;
use crate::theme::{
    CHIP_H, COMPOSER_MAX_H, DOCK_W, FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD,
    RADIUS_XL, Theme,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerTier {
    Full,
    Reduced,
    Narrow,
    Minimal,
}

impl ComposerTier {
    pub fn for_main_width(main_width: f32) -> Self {
        let inner = (main_width.min(DOCK_W) - 48.0).max(0.0);
        if inner >= 600.0 {
            ComposerTier::Full
        } else if inner >= 560.0 {
            ComposerTier::Reduced
        } else if inner >= 440.0 {
            ComposerTier::Narrow
        } else {
            ComposerTier::Minimal
        }
    }

    fn model_max_w(self) -> f32 {
        match self {
            ComposerTier::Full => 200.0,
            ComposerTier::Reduced => 160.0,
            ComposerTier::Narrow => 130.0,
            ComposerTier::Minimal => 90.0,
        }
    }

    fn secondary_icon_only(self) -> bool {
        self != ComposerTier::Full
    }

    fn plan_max_w(self) -> f32 {
        match self {
            ComposerTier::Full => 120.0,
            ComposerTier::Reduced => 80.0,
            ComposerTier::Narrow => 56.0,
            ComposerTier::Minimal => 40.0,
        }
    }
}

mod band;
mod menus;
mod waveform;

use self::band::band_view;
use self::menus::{
    attachment_chip, command_menu, element_comment_box, quote_pills, reference_menu,
};
use self::waveform::capture_waveform;

fn composer_input_disabled(phase: &RuntimePhase) -> bool {
    matches!(phase, RuntimePhase::Failed { .. })
}

pub fn view(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let mut dock = col()
        .w_full()
        .px(12.0)
        .pt(6.0)
        .pb(10.0)
        .gap(8.0)
        .items_center();
    if let Some((message, _)) = &app.toast
        && !message.trim().is_empty()
    {
        dock = dock.child(toast(t, message));
    }
    if let RuntimePhase::Failed { message } = &app.phase {
        dock = dock.child(failure_banner(t, message));
    }
    if let Some(line) = mic_error_line(app, t) {
        dock = dock.child(line);
    }
    let offline = composer_input_disabled(&app.phase);
    let editor = rune::text_input(&app.draft, crate::theme::FONT_PROMPT)
        .key("composer")
        .label(crate::t!("composer.message_label"))
        .placeholder(
            if offline {
                crate::t!("composer.placeholder_offline")
            } else {
                crate::t!("composer.placeholder")
            },
            t.text_faint,
        )
        .color(if offline { t.text_faint } else { t.text })
        .disabled(offline)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .autofocus()
        .w_full()
        .on_edit(|app: &mut App| &mut app.draft)
        .on_input_change(|app: &mut App, _tx: &mut Tx| app.on_composer_changed())
        .on_input_paste(
            |app: &mut App, content: &rune::ClipboardContent, tx: &mut Tx| {
                app.accept_pasted_content(content, tx)
            },
        )
        .on_submit(|app: &mut App, tx: &mut Tx| app.send(tx));
    let field = rune::auto_grow(editor, 1, 7).max_h(COMPOSER_MAX_H - 48.0);
    let preset_present = app
        .sdk_presets
        .as_ref()
        .is_some_and(|presets| !presets.is_empty());
    let bar = row()
        .key("composer-bar")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(add_button(t))
        .child(model_chip(app, t, tier))
        .child(agent_team_chip(app, t, tier))
        .child(preset_chip(app, t, tier))
        .child(permission_chip(app, t, tier))
        .child(environment_chip(app, t, tier))
        .child(plan_chip(app, t, tier))
        .child(compact_chip(app, t, tier))
        .child(mic_control(app, t, tier))
        .child(mic_setup_chip(app, t, tier))
        .child(if tier == ComposerTier::Full && !preset_present {
            spacer_hint(t)
        } else {
            el()
        })
        .child(el().grow(1.0).min_w(0.0))
        .child(context_meter(app, t, tier, !preset_present))
        .child(send_or_stop(app, t));
    let commands = command_menu(app, t).or_else(|| reference_menu(app, t));
    let mut card = col()
        .key("composer-card")
        .w_full()
        .max_w(DOCK_W)
        .padding(12.0).px(14.0)
        .pb(10.0)
        .gap(8.0)
        .fill(t.raised)
        .radius(RADIUS_XL)
        .border(crate::theme::HAIRLINE, t.hairline)
        .transition(
            rune::Transition::offset(0.0, 6.0)
                .combined(rune::Transition::opacity()),
        )
        .transition_motion(
            crate::theme::spring_composer(),
            crate::theme::spring_settle(),
        )
        .on_drop_files(|app: &mut App, paths: &[std::path::PathBuf], tx: &mut Tx| {
            app.accept_dropped_paths(paths, tx)
        });
    if let Some(menu) = commands {
        card = card.child(menu.key("composer-menu"));
    }
    if app.band.visible() {
        dock = dock.child(band_view(app, t));
    }
    if let Some(box_el) = element_comment_box(app, t) {
        card = card.child(box_el);
    }
    card = card
        .child(quote_pills(app, t, tier))
        .child(el().key("composer-field").w_full().child(field))
        .child(attachment_chip(app, t, tier))
        .child(bar);
    dock.child(card)
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        crate::t!(
            "composer.size_mib",
            value = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0))
        )
    } else if bytes >= 1024 {
        crate::t!("composer.size_kib", kib = bytes / 1024)
    } else {
        crate::t!("composer.size_b", bytes = bytes)
    }
}

fn add_button(t: &Theme) -> El {
    el().key("composer-attach")
        .size(CHIP_H, CHIP_H)
        .shrink_by(0.0)
        .center()
        .radius(crate::theme::RADIUS_MD)
        .border(crate::theme::HAIRLINE, t.hairline)
        .fill(t.panel)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("composer.attach_label"))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App| app.open_attach_chooser())
        .child(rune::icon(&icons::PLUS, 13.0).color(t.text_tertiary))
}

fn model_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let label = app
        .session
        .route
        .as_ref()
        .map(|route| route.label())
        .unwrap_or_else(|| crate::model::session::model_label(&app.config.model));
    let mut chip_el = chip(t, crate::t!("composer.choose_model"))
        .key("composer-model")
        .min_w(0.0)
        .on_press(|app: &mut App| app.overlay = Overlay::Model)
        .child(rune::icon(&icons::MODELS, 14.0).color(t.text_faint))
        .child(
            text(label)
                .font(FONT_UI)
                .color(t.text_secondary)
                .min_w(0.0)
                .single_line()
                .truncate()
                .max_w(tier.model_max_w()),
        );
    if tier != ComposerTier::Minimal {
        chip_el = chip_el.child(rune::icon(&icons::CHEVRON_DOWN, 11.0).color(t.text_faint));
    }
    chip_el
}

fn agent_team_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    if app.session.id.is_empty() {
        return el();
    }
    let enabled = app.agent_team_enabled.unwrap_or(false);
    let pending = app.agent_team_request.is_some();
    let label = if enabled {
        crate::t!("composer.agent_teamwork_on").to_string()
    } else {
        crate::t!("composer.agent_teamwork_off").to_string()
    };
    let session_id = app.session.id.clone();
    let next = !enabled;
    let mut chip_el = chip(t, crate::t!("composer.agent_teamwork_label"))
        .key("composer-agent-team")
        .min_w(0.0)
        .on_press(move |app: &mut App| {
            if !app.session.id.is_empty() && app.agent_team_request.is_none() {
                app.agent_team_enabled = Some(next);
                if let Some(bridge) = &app.bridge {
                    app.agent_team_request =
                        Some(bridge.agent_team_set_enabled(&session_id, next));
                }
            }
        })
        .child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint));
    if !tier.secondary_icon_only() {
        chip_el = chip_el.child(
            text(label)
                .font(FONT_UI)
                .color(t.text_secondary)
                .min_w(0.0)
                .single_line()
                .truncate(),
        );
    }
    if pending {
        chip_el = chip_el.child(rune::icon(&icons::OUTLINE_ROTATE_CLOCKWISE, 12.0).color(t.text_faint));
    }
    chip_el
}

fn preset_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let Some(presets) = &app.sdk_presets else {
        return el();
    };
    if presets.is_empty() {
        return el();
    }
    let blank = app.session.turns.is_empty();
    let effective = app
        .staged_preset
        .clone()
        .or_else(|| app.session.preset.clone())
        .or_else(|| {
            if blank {
                presets
                    .iter()
                    .find(|preset| preset.is_default)
                    .map(|preset| preset.id.clone())
            } else {
                None
            }
        });
    let label = effective
        .as_deref()
        .map(crate::host_state::preset_label)
        .unwrap_or_else(|| {
            if blank {
                crate::t!("composer.preset_fallback").to_string()
            } else {
                crate::t!("composer.host_plane").to_string()
            }
        });
    if blank {
        let mut chip_el = chip(t, crate::t!("composer.choose_preset"))
            .key("composer-preset")
            .on_press(|app: &mut App| app.overlay = Overlay::Preset)
            .child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint));
        if !tier.secondary_icon_only() {
            chip_el = chip_el
                .child(
                    text(label)
                        .font(FONT_UI)
                        .color(t.text_secondary)
                        .min_w(0.0)
                        .max_w(170.0)
                        .single_line()
                        .truncate(),
                )
                .child(rune::icon(&icons::CHEVRON_DOWN, 11.0).color(t.text_faint));
        }
        chip_el
    } else {
        let row_el = row()
            .key("composer-preset")
            .min_w(0.0)
            .shrink()
            .h(CHIP_H)
            .px(10.0)
            .center_y()
            .gap(6.0)
            .radius(RADIUS_MD)
            .border(crate::theme::HAIRLINE, t.hairline)
            .label(crate::t!(
                "composer.agent_preset_label",
                preset = label.clone()
            ));
        let row_el = row_el.child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint));
        if tier.secondary_icon_only() {
            row_el
        } else {
            row_el.child(
                text(label)
                    .font(FONT_UI)
                    .color(t.text_secondary)
                    .min_w(0.0)
                    .max_w(170.0)
                    .single_line()
                    .truncate(),
            )
        }
    }
}

fn plan_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    if !app.session.plan {
        return el();
    }
    chip(t, crate::t!("composer.plan_label"))
        .key("composer-plan")
        .on_press(|app: &mut App, tx: &mut Tx| app.run_slash_command("/plan off", tx))
        .child(
            text(crate::t!("composer.plan_chip"))
                .font(FONT_UI)
                .color(t.accent_text)
                .min_w(0.0)
                .max_w(tier.plan_max_w())
                .single_line()
                .truncate(),
        )
}

fn compact_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    if app.session.turns.is_empty() || tier == ComposerTier::Minimal {
        return el();
    }
    let chip_el = chip(t, crate::t!("composer.compact_label"))
        .key("composer-compact")
        .on_press(|app: &mut App, tx: &mut Tx| app.run_slash_command("/compact", tx));
    if tier.secondary_icon_only() {
        chip_el.child(rune::icon(&icons::COLLAPSE, 14.0).color(t.text_secondary))
    } else {
        chip_el.child(
            text(crate::t!("composer.compact_chip"))
                .font(FONT_UI)
                .color(t.text_secondary)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
    }
}

fn context_meter(app: &App, t: &Theme, tier: ComposerTier, show_detail: bool) -> El {
    if tier == ComposerTier::Narrow || tier == ComposerTier::Minimal {
        return el();
    }
    let Some((percent, used, window)) = app
        .session
        .context_pressure
        .and_then(|pressure| pressure.occupancy())
    else {
        return el();
    };
    let color = if percent >= 90 {
        t.danger
    } else if percent >= 75 {
        t.warning
    } else {
        t.accent_text
    };
    let mut meter = row()
        .key("composer-context-meter")
        .min_w(0.0)
        .shrink()
        .h(CHIP_H)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .border(crate::theme::HAIRLINE, t.hairline)
        .label(crate::t!(
            "composer.context_meter_label",
            percent = percent,
            used = crate::ui::activity::compact(used),
            window = crate::ui::activity::compact(window)
        ))
        .child(
            text(crate::t!(
                "composer.context_meter_percent",
                percent = percent
            ))
            .font(FONT_UI)
            .color(color)
            .min_w(0.0)
            .single_line()
            .truncate(),
        );
    if tier == ComposerTier::Full && show_detail {
        meter = meter.child(
            text(format!(
                "~{} / {}",
                crate::ui::activity::compact(used),
                crate::ui::activity::compact(window)
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .min_w(0.0)
            .single_line()
            .truncate(),
        );
    }
    meter
}

fn permission_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let label = app
        .session
        .permission
        .clone()
        .or_else(|| app.session.sandbox.clone())
        .unwrap_or_else(|| "ask".to_string());
    let focus_key = if crate::settings_form::SHIPPED_PERMISSION_PRESETS.contains(&label.as_str()) {
        format!("permission-preset-{label}")
    } else {
        "composer-permission".to_string()
    };
    chip(t, crate::t!("composer.permission_label"))
        .key("composer-permission")
        .expanded(matches!(app.overlay, Overlay::PermissionMenu))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            if matches!(app.overlay, Overlay::PermissionMenu) {
                app.close_permission_menu();
            } else {
                app.open_permission_menu();
                tx.focus(&focus_key, true);
            }
        })
        .child(rune::icon(&icons::SHIELD, 14.0).color(t.text_faint))
        .child(
            text(crate::i18n::permission_preset_label(&label))
                .font(FONT_UI)
                .color(t.text_secondary)
                .min_w(0.0)
                .max_w(match tier {
                    ComposerTier::Full => 150.0,
                    ComposerTier::Reduced => 130.0,
                    ComposerTier::Narrow => 110.0,
                    ComposerTier::Minimal => 75.0,
                })
                .single_line()
                .truncate(),
        )
}

fn environment_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    if !app.environment_chip_visible() {
        return el();
    }
    let label = app.environment_chip_label();
    let mut chip_el = chip(t, crate::t!("composer.environment_label"))
        .key("composer-environment")
        .expanded(matches!(app.overlay, Overlay::EnvironmentMenu))
        .on_press(|app: &mut App, tx: &mut Tx| {
            if matches!(app.overlay, Overlay::EnvironmentMenu) {
                app.close_environment_menu();
            } else {
                app.open_environment_menu(tx);
                tx.focus("environment-cwd", true);
            }
        })
        .child(rune::icon(&icons::TERMINAL, 14.0).color(t.text_faint));
    if !tier.secondary_icon_only() {
        chip_el = chip_el.child(
            text(label)
                .font(FONT_UI)
                .color(t.text_secondary)
                .min_w(0.0)
                .max_w(match tier {
                    ComposerTier::Full => 150.0,
                    ComposerTier::Reduced => 130.0,
                    ComposerTier::Narrow => 110.0,
                    ComposerTier::Minimal => 75.0,
                })
                .single_line()
                .truncate(),
        );
    }
    chip_el
}

fn chip(t: &Theme, label: &str) -> El {
    row()
        .min_w(0.0)
        .shrink()
        .h(CHIP_H)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
}

fn spacer_hint(t: &Theme) -> El {
    text(crate::t!("composer.spacer_hint"))
        .font(FONT_CAPTION)
        .color(t.text_faint)
        .min_w(0.0)
        .shrink()
        .single_line()
        .truncate()
}

fn send_or_stop(app: &App, t: &Theme) -> El {
    if app.session.status == RunStatus::Running {
        return el()
            .key("stop")
            .size(28.0, 28.0)
            .shrink_by(0.0)
            .center()
            .radius(crate::theme::RADIUS_MD)
            .fill(t.danger)
            .hover(t.danger.alpha(0.85))
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("composer.stop_label"))
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App, tx: &mut Tx| app.stop(tx))
            .child(rune::icon(&icons::STOP, 12.0).color(t.on_accent));
    }
    let empty = app.draft.text.trim().is_empty();
    let ready = app.phase.is_ready() && !empty;
    el().key("send")
        .size(28.0, 28.0)
        .shrink_by(0.0)
        .center()
        .radius(crate::theme::RADIUS_MD)
        .fill(if ready { t.accent } else { t.selected })
        .hover(if ready { t.accent_hover } else { t.selected })
        .cursor(if ready {
            Cursor::Pointer
        } else {
            Cursor::Default
        })
        .role("button")
        .label(crate::t!("composer.send_label"))
        .focusable(true)
        .press_on_return()
        .disabled(!ready)
        .on_press(|app: &mut App, tx: &mut Tx| app.send(tx))
        .child(rune::icon(&icons::ARROW_UP, 16.0).color(if ready {
            t.on_accent
        } else {
            t.text_faint
        }))
}

pub(super) fn toast(t: &Theme, message: &str) -> El {
    row()
        .key("composer-toast")
        .max_w(DOCK_W)
        .padding(8.0)
        .px(12.0)
        .radius(RADIUS_MD)
        .fill(t.selected)
        .border(crate::theme::HAIRLINE, t.hairline)
        .child(
            text(message.to_string())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .single_line()
                .truncate(),
        )
}

fn failure_banner(t: &Theme, message: &str) -> El {
    row()
        .key("composer-failure")
        .w_full()
        .max_w(DOCK_W)
        .padding(10.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(t.danger_bg)
        .border(1.0, t.danger.alpha(0.25))
        .child(rune::icon(&icons::CIRCLE_EXCLAMATION, 14.0).color(t.danger))
        .child(
            text(crate::t!("composer.runtime_offline", message = message))
                .font(FONT_SMALL)
                .color(t.danger)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
        .child(
            el().h(24.0)
                .px(8.0)
                .center()
                .radius(crate::theme::RADIUS_MD)
                .fill(t.panel)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("composer.reconnect"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App, tx: &mut Tx| app.restart_runtime(tx))
                .child(
                    text(crate::t!("composer.reconnect"))
                        .font(FONT_UI_MED)
                        .color(t.danger),
                ),
        )
}
fn mic_control(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let recording = app.voice.recording;
    let has_finished = app.voice.finished.is_some();
    let label = if recording {
        crate::t!("composer.mic_recording").to_string()
    } else if has_finished {
        format!(
            "{} · {}",
            crate::t!("composer.mic_transcribe"),
            app.voice
                .finished
                .as_ref()
                .map(|f| f.wav.len())
                .unwrap_or(0)
        )
    } else {
        crate::t!("composer.mic_label").to_string()
    };
    let mut control = chip(t, &label)
        .key("composer-mic")
        .on_press(|app: &mut App, tx: &mut Tx| {
            if app.voice.recording || app.voice.finished.is_some() {
                if app.voice.recording {
                    app.finish_recording(tx);
                } else {
                    app.transcribe_finished(tx);
                }
            } else {
                app.toggle_mic(tx);
            }
        })
        .child(if tier.secondary_icon_only() {
            rune::icon(&icons::WAVEFORM, 14.0).color(if recording {
                t.danger
            } else if has_finished {
                t.accent_text
            } else {
                t.text_secondary
            })
        } else {
            text(label)
                .font(FONT_UI)
                .color(if recording {
                    t.danger
                } else {
                    t.text_secondary
                })
                .min_w(0.0)
                .single_line()
                .truncate()
        });
    if recording {
        control = control.child(capture_waveform(app, t));
        control = control.child(
            text(format!(
                "{:.1}",
                app.voice.capture.samples.len() as f64 / crate::voice::SAMPLE_RATE as f64
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint),
        );
    }
    control
}

fn mic_setup_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let needs_prepare = app
        .voice
        .speech_catalog
        .as_ref()
        .and_then(|catalog| catalog.auto_provider_needs_prepare())
        .is_some();
    let chip_el = chip(t, crate::t!("composer.mic_setup_label"))
        .key("composer-mic-setup")
        .expanded(matches!(app.overlay, Overlay::VoiceSetup))
        .on_press(|app: &mut App, tx: &mut Tx| app.open_voice_setup(tx))
        .child(
            rune::icon(&icons::SETTINGS_GEAR, 14.0).color(if needs_prepare {
                t.warning
            } else {
                t.text_faint
            }),
        );
    if tier.secondary_icon_only() {
        chip_el
    } else {
        chip_el.child(
            text(crate::t!("composer.mic_setup_chip"))
                .font(FONT_UI)
                .color(t.text_secondary)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
    }
}

fn mic_error_line(app: &App, t: &Theme) -> Option<El> {
    let denied = matches!(
        app.voice.permission,
        rune_media::MicPermission::Denied | rune_media::MicPermission::Restricted
    );
    let kind = app.voice.error?;
    let message = match kind {
        crate::voice::RecordingError::Permission => crate::t!("composer.mic_denied").to_string(),
        crate::voice::RecordingError::DeviceMissing => {
            crate::t!("composer.mic_device_missing").to_string()
        }
        crate::voice::RecordingError::Empty => crate::t!("composer.mic_empty").to_string(),
        crate::voice::RecordingError::Unavailable => {
            crate::t!("composer.mic_unavailable").to_string()
        }
        crate::voice::RecordingError::Cancelled => crate::t!("composer.mic_no_audio").to_string(),
    };
    let _ = denied;
    Some(
        text(message)
            .font(FONT_CAPTION)
            .color(t.danger)
            .wrap()
            .key("composer-mic-error"),
    )
}

#[cfg(test)]
mod tests;
