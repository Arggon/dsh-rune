//! Composer dock: prompt field, route chips, send/stop.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay, RuntimePhase};
use crate::model::RunStatus;
use crate::theme::{
    COMPOSER_MAX_H, DOCK_W, FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, RADIUS_XL,
    Theme,
};

/// Width tier for the composer bar, derived from the real main-column
/// width the shell hands down (window minus sidebar and docked
/// inspector). Priority items (attach, model, permission, send) render
/// at every tier and send never wraps off the first row: secondary
/// chips degrade from full label to icon-only, then hidden at
/// Minimal when the action stays reachable by typing its slash
/// command (compact), and the plan chip label truncates instead of
/// hiding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerTier {
    Full,
    Reduced,
    Narrow,
    Minimal,
}

impl ComposerTier {
    /// Tier for one main-column width. The dock caps at DOCK_W, less
    /// the dock padding and card padding, so inner width saturates.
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

/// Whether the composer input is disabled. Only the offline phase
/// disables it: Idle is the preview phase and Starting is transient,
/// so both keep the input enabled.
fn composer_input_disabled(phase: &RuntimePhase) -> bool {
    matches!(phase, RuntimePhase::Failed { .. })
}

/// The bottom dock. It stays a sibling below the transcript so it never covers rows.
pub fn view(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let mut dock = col().w_full().px(12.0).pt(6.0).pb(10.0).gap(8.0).items_center();
    if let Some((message, _)) = &app.toast && !message.trim().is_empty() {
        dock = dock.child(toast(t, message));
    }
    if let RuntimePhase::Failed { message } = &app.phase {
        dock = dock.child(failure_banner(t, message));
    }
    if let Some(line) = mic_error_line(app, t) { dock = dock.child(line); }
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
        .on_input_paste(|app: &mut App, content: &rune::ClipboardContent, tx: &mut Tx| {
            app.accept_pasted_content(content, tx)
        })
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
        .child(preset_chip(app, t, tier))
        .child(permission_chip(app, t, tier))
        .child(plan_chip(app, t, tier))
        .child(compact_chip(app, t, tier))
        .child(mic_control(app, t, tier))
        .child(if tier == ComposerTier::Full && !preset_present { spacer_hint(t) } else { el() })
        .child(el().grow(1.0).min_w(0.0))
        .child(context_meter(app, t, tier, !preset_present))
        .child(send_or_stop(app, t));
    let commands = command_menu(app, t).or_else(|| reference_menu(app, t));
    let mut card = col()
            .key("composer-card")
            .w_full()
            .max_w(DOCK_W)
            .padding(12.0)
            .pb(8.0)
            .gap(6.0)
            .fill(t.raised)
            .radius(RADIUS_XL)
            .border(1.0, t.hairline_weak)
            .on_drop_files(|app: &mut App, paths: &[std::path::PathBuf], tx: &mut Tx| {
                app.accept_dropped_paths(paths, tx)
            });
    if let Some(menu) = commands {
        card = card.child(menu.key("composer-menu"));
    }
    dock.child(
        card.child(el().key("composer-field").w_full().child(field))
            .child(attachment_chip(app, t, tier))
            .child(bar),
    )
}

fn command_menu(app: &App, t: &Theme) -> Option<El> {
    let matches = app.matching_commands();
    if matches.is_empty() {
        return None;
    }
    let mut menu = col().w_full().gap(1.0);
    for command in matches {
        let name = command.name.clone();
        let hint = command
            .hint
            .clone()
            .map(|hint| format!(" {hint}"))
            .unwrap_or_default();
        menu = menu.child(
            row()
                .key(format!("command-{}", command.name))
                .w_full()
                .min_h(30.0)
                .px(8.0)
                .gap(8.0)
                .radius(5.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("option")
                .label(format!("/{}{}", command.name, hint))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut Tx| {
                    app.complete_command(&name, tx);
                })
                .child(
                    text(format!("/{}", command.name))
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(hint)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        );
    }
    Some(
        col()
            .w_full()
            .padding(4.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(menu),
    )
}

fn reference_menu(app: &App, t: &Theme) -> Option<El> {
    let matches = app.matching_files();
    if matches.is_empty() {
        return None;
    }
    let mut menu = col().w_full().gap(1.0);
    for file in matches {
        let relative = file.relative.clone();
        let preview_path = file.relative.clone();
        let label = format!("@{}", file.relative);
        menu = menu.child(
            row()
                .key(format!("reference-{}", file.relative))
                .w_full()
                .min_h(30.0)
                .px(8.0)
                .gap(8.0)
                .radius(5.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("option")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut Tx| {
                    app.complete_reference(&relative, tx);
                })
                .child(text(label).font(FONT_UI_MED).color(t.text).min_w(0.0).single_line().truncate())
                .child(
                    text(crate::t!("composer.size_b", bytes = file.bytes))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(el().grow(1.0))
                .child(
                    el()
                        .key(format!("reference-preview-{}", file.relative))
                        .h(22.0)
                        .px(7.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("composer.preview_label", path = file.relative))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App| {
                            app.inspector_open = true;
                            app.open_file(&preview_path);
                        })
                        .child(text(crate::t!("composer.preview")).font(FONT_CAPTION).color(t.accent_text)),
                ),
        );
    }
    Some(
        col()
            .w_full()
            .padding(4.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(menu),
    )
}

fn attachment_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    if app.attachments.is_empty() {
        return el().key("composer-attachments");
    }
    let mut bar = row().key("composer-attachments").w_full().gap(4.0).center_y().flex_wrap();
    for (index, staged) in app.attachments.iter().enumerate() {
        let (name, bytes) = match staged {
            crate::app::StagedAttachment::Image(image) => (image.name.clone(), None),
            crate::app::StagedAttachment::File(file) => (file.name.clone(), Some(file.bytes)),
        };
        bar = bar.child(
            row()
                .key(format!("composer-attachment-{index}"))
                .h(24.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(6.0)
                .border(1.0, t.hairline_weak)
                .fill(t.panel)
                .child(rune::icon(&icons::CLOUD_UPLOAD, 12.0).color(t.accent))
                .child(text(name).font(FONT_CAPTION).color(t.text_secondary).min_w(0.0).max_w(match tier { ComposerTier::Full => 140.0, ComposerTier::Reduced => 110.0, ComposerTier::Narrow => 80.0, ComposerTier::Minimal => 56.0 }).single_line().truncate())
                .child(text(bytes.map(|bytes| format!(" · {}", size_label(bytes))).unwrap_or_default()).font(FONT_CAPTION).color(t.text_faint))
                .child(
                    el()
                        .key(format!("composer-attachment-remove-{index}"))
                        .size(16.0, 16.0)
                        .center()
                        .radius(3.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("composer.remove_attachment_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut Tx| app.remove_attachment(index, tx))
                        .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    bar
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        crate::t!("composer.size_mib", value = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0)))
    } else if bytes >= 1024 {
        crate::t!("composer.size_kib", kib = bytes / 1024)
    } else {
        crate::t!("composer.size_b", bytes = bytes)
    }
}

fn add_button(t: &Theme) -> El {
    el()
        .key("composer-attach")
        .size(24.0, 24.0)
        .shrink_by(0.0)
        .center()
        .radius(6.0)
        .border(1.0, t.hairline_weak)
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
                presets.iter().find(|preset| preset.is_default).map(|preset| preset.id.clone())
            } else {
                None
            }
        });
    let label = effective
        .as_deref()
        .map(crate::host_state::preset_label)
        .unwrap_or_else(|| if blank { crate::t!("composer.preset_fallback").to_string() } else { crate::t!("composer.host_plane").to_string() });
    if blank {
        let mut chip_el = chip(t, crate::t!("composer.choose_preset"))
            .key("composer-preset")
            .on_press(|app: &mut App| app.overlay = Overlay::Preset)
            .child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint));
        if !tier.secondary_icon_only() {
            chip_el = chip_el
                .child(text(label).font(FONT_UI).color(t.text_secondary).min_w(0.0).max_w(170.0).single_line().truncate())
                .child(rune::icon(&icons::CHEVRON_DOWN, 11.0).color(t.text_faint));
        }
        chip_el
    } else {
        let row_el = row()
            .key("composer-preset")
            .min_w(0.0)
            .shrink()
            .h(26.0)
            .px(8.0)
            .center_y()
            .gap(6.0)
            .radius(RADIUS_MD)
            .border(1.0, t.hairline_weak)
            .label(crate::t!("composer.agent_preset_label", preset = label.clone()));
        let row_el = row_el.child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint));
        if tier.secondary_icon_only() {
            row_el
        } else {
            row_el.child(text(label).font(FONT_UI).color(t.text_secondary).min_w(0.0).max_w(170.0).single_line().truncate())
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
        .h(26.0)
        .px(8.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .label(crate::t!(
            "composer.context_meter_label",
            percent = percent,
            used = crate::ui::activity::compact(used),
            window = crate::ui::activity::compact(window)
        ))
        .child(
            text(crate::t!("composer.context_meter_percent", percent = percent))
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

fn chip(t: &Theme, label: &str) -> El {
    row()
        .min_w(0.0)
        .shrink()
        .h(26.0)
        .px(8.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true).press_on_return()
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
            .radius(6.0)
            .fill(t.danger)
            .hover(t.danger.alpha(0.85))
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("composer.stop_label"))
            .focusable(true).press_on_return()
            .on_press(|app: &mut App, tx: &mut Tx| app.stop(tx))
            .child(rune::icon(&icons::STOP, 12.0).color(t.on_accent));
    }
    let empty = app.draft.text.trim().is_empty();
    let ready = app.phase.is_ready() && !empty;
    el()
        .key("send")
        .size(28.0, 28.0)
        .shrink_by(0.0)
        .center()
        .radius(6.0)
        .fill(if ready { t.accent } else { t.selected })
        .hover(if ready { t.accent_hover } else { t.selected })
        .cursor(if ready { Cursor::Pointer } else { Cursor::Default })
        .role("button")
        .label(crate::t!("composer.send_label"))
        .focusable(true).press_on_return()
        .disabled(!ready)
        .on_press(|app: &mut App, tx: &mut Tx| app.send(tx))
        .child(
            rune::icon(&icons::ARROW_UP, 16.0)
                .color(if ready { t.on_accent } else { t.text_faint }),
        )
}

pub(super) fn toast(t: &Theme, message: &str) -> El {
    row()
        .key("composer-toast")
        .max_w(DOCK_W)
        .padding(8.0)
        .px(12.0)
        .radius(RADIUS_MD)
        .fill(t.selected)
        .border(1.0, t.hairline_weak)
        .child(text(message.to_string()).font(FONT_SMALL).color(t.text_secondary).single_line().truncate())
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
            el()
                .h(24.0)
                .px(8.0)
                .center()
                .radius(6.0)
                .fill(t.panel)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("composer.reconnect"))
                .focusable(true).press_on_return()
                .on_press(|app: &mut App, tx: &mut Tx| app.restart_runtime(tx))
                .child(text(crate::t!("composer.reconnect")).font(FONT_UI_MED).color(t.danger)),
        )
}
fn mic_control(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let recording = app.voice.recording;
    let has_finished = app.voice.finished.is_some();
    let label = if recording { crate::t!("composer.mic_recording").to_string() } else if has_finished { format!("{} · {}", crate::t!("composer.mic_transcribe"), app.voice.finished.as_ref().map(|f| f.wav.len()).unwrap_or(0)) } else { crate::t!("composer.mic_label").to_string() };
    let mut control = chip(t, &label)
        .key("composer-mic")
        .on_press(|app: &mut App, tx: &mut Tx| {
            if app.voice.recording || app.voice.finished.is_some() {
                if app.voice.recording { app.finish_recording(tx); } else { app.transcribe_finished(tx); }
            } else {
                app.toggle_mic(tx);
            }
        })
        .child(if tier.secondary_icon_only() {
            rune::icon(&icons::WAVEFORM, 14.0).color(if recording { t.danger } else if has_finished { t.accent_text } else { t.text_secondary })
        } else {
            text(label)
                .font(FONT_UI)
                .color(if recording { t.danger } else { t.text_secondary })
                .min_w(0.0)
                .single_line()
                .truncate()
        });
    if recording {
        control = control.child(text(format!("{:.1}", app.voice.capture.samples.len() as f64 / crate::voice::SAMPLE_RATE as f64)).font(FONT_CAPTION).color(t.text_faint));
    }
    control
}

fn mic_error_line(app: &App, t: &Theme) -> Option<El> {
    let denied = matches!(app.voice.permission, rune_media::MicPermission::Denied | rune_media::MicPermission::Restricted);
    let kind = app.voice.error?;
    let message = match kind {
        crate::voice::RecordingError::Permission => crate::t!("composer.mic_denied").to_string(),
        crate::voice::RecordingError::DeviceMissing => crate::t!("composer.mic_device_missing").to_string(),
        crate::voice::RecordingError::Empty => crate::t!("composer.mic_empty").to_string(),
        crate::voice::RecordingError::Unavailable => crate::t!("composer.mic_unavailable").to_string(),
        crate::voice::RecordingError::Cancelled | crate::voice::RecordingError::Interrupted => crate::t!("composer.mic_no_audio").to_string(),
    };
    let _ = denied;
    Some(text(message).font(FONT_CAPTION).color(t.danger).wrap().key("composer-mic-error"))
}

#[cfg(test)]
mod tests {
    use super::{ComposerTier, composer_input_disabled};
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
}
