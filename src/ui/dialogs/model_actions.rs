use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, RADIUS_MD, Theme};
use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use super::{button, modal};

pub(super) fn preset(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let presets = app.sdk_presets.clone().unwrap_or_default();
    let current = app
        .staged_preset
        .clone()
        .or_else(|| app.session.preset.clone())
        .or_else(|| {
            presets
                .iter()
                .find(|preset| preset.is_default)
                .map(|preset| preset.id.clone())
        });
    let mut body = col().w_full().padding(16.0).gap(4.0);
    body = body.child(
        text(crate::t!("dialogs.preset.applies_note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .px(4.0)
            .pb(6.0),
    );
    let mut any_usable = false;
    for preset in &presets {
        if preset.broken.is_some() {
            continue;
        }
        any_usable = true;
        let selected = current.as_deref() == Some(preset.id.as_str());
        let label = preset
            .name
            .clone()
            .unwrap_or_else(|| crate::host_state::preset_label(&preset.id));
        let id = preset.id.clone();
        let click_id = id.clone();
        let description = preset.description.clone();
        let is_default = preset.is_default;
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(10.0)
                .radius(RADIUS_MD)
                .fill(if selected { t.selected } else { t.raised })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.choose_preset(click_id.clone(), tx);
                })
                .child(
                    col()
                        .grow(1.0)
                        .gap(1.0)
                        .child(text(label).font(FONT_UI).color(t.text))
                        .child(
                            text(description.unwrap_or_else(|| id.clone()))
                                .font(FONT_SMALL)
                                .color(t.text_faint),
                        ),
                )
                .child(
                    text(if is_default {
                        crate::t!("dialogs.preset.default_label")
                    } else {
                        ""
                    })
                    .font(FONT_CAPTION)
                    .color(t.success),
                )
                .child(if selected {
                    rune::icon(&icons::CHECK, 14.0).color(t.accent)
                } else {
                    el().size(14.0, 14.0)
                }),
        );
    }
    if !any_usable {
        body = body.child(
            text(crate::t!("dialogs.preset.no_usable"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .px(4.0),
        );
    }
    let footer = row().w_full().padding(12.0).justify_end().child(
        button(t, crate::t!("dialogs.common.close"), false, false)
            .on_press(|app: &mut App| app.overlay = Overlay::None),
    );
    modal("preset-dialog", crate::t!("dialogs.preset.title"), 460.0)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
pub(super) fn install_plugin(
    app: &App,
    t: &Theme,
    action: crate::dsh_state::PluginAction,
    layer: &mut Vec<El>,
) {
    let add = action == crate::dsh_state::PluginAction::Add;
    let field = rune::text_input(&app.plugin_field, crate::theme::FONT_PROMPT)
        .key("plugin-package")
        .autofocus()
        .label(crate::t!("dialogs.install_plugin.package_label"))
        .placeholder(
            crate::t!("dialogs.install_plugin.package_placeholder"),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.plugin_field);
    let mut body = col().w_full().padding(20.0).gap(12.0);
    body = body.child(
        row()
            .w_full()
            .gap(6.0)
            .child(mode_button(
                t,
                crate::t!("dialogs.install_plugin.install_mode"),
                crate::dsh_state::PluginAction::Add,
                add,
            ))
            .child(mode_button(
                t,
                crate::t!("dialogs.install_plugin.remove_mode"),
                crate::dsh_state::PluginAction::Remove,
                !add,
            )),
    );
    body = body.child(
        row()
            .w_full()
            .padding(10.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(crate::theme::HAIRLINE, t.hairline)
            .child(el().w_full().child(field)),
    );
    body = body.child(
        text(crate::t!("dialogs.install_plugin.install_note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    );
    if add {
        body = body.child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(crate::t!("dialogs.install_plugin.enabled_after_install"))
                        .font(FONT_SMALL)
                        .color(t.text_secondary),
                )
                .child(
                    button(
                        t,
                        if app.plugin_enabled_choice {
                            crate::t!("settings.general.on")
                        } else {
                            crate::t!("settings.general.off")
                        },
                        app.plugin_enabled_choice,
                        false,
                    )
                    .on_press(|app: &mut App| {
                        app.plugin_enabled_choice = !app.plugin_enabled_choice;
                    }),
                ),
        );
    }
    if add
        && let Some(inspection) = &app.plugin_install_ui.inspection
        && inspection.accepted
        && inspection.spec == app.plugin_field.text.trim()
    {
        body = body.child(
            text(crate::t!(
                "dialogs.install_plugin.inspection_accepted",
                name = inspection.name.as_deref().unwrap_or(&inspection.spec),
                version = inspection.version.as_deref().unwrap_or_default(),
            ))
            .font(FONT_SMALL)
            .color(t.text_secondary)
            .wrap(),
        );
    }
    if app.plugin_install_ui.inspect_request.is_some() {
        body = body.child(
            text(crate::t!("dialogs.install_plugin.inspecting"))
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    if app.plugin_busy.is_some()
        && let Some(phase) = &app.plugin_install_ui.progress_phase
    {
        let mut progress = col().gap(2.0).child(
            text(match phase.as_str() {
                "applying" => crate::t!("dialogs.install_plugin.progress_applying"),
                "cancelling" => crate::t!("dialogs.install_plugin.progress_cancelling"),
                _ => crate::t!("dialogs.install_plugin.progress_installing"),
            })
            .font(FONT_SMALL)
            .color(t.text_secondary),
        );
        if let Some((index, total)) = app.plugin_install_ui.progress_attempt {
            progress = progress.child(
                text(crate::t!(
                    "dialogs.install_plugin.progress_attempt",
                    index = index,
                    total = total
                ))
                .font(FONT_SMALL)
                .color(t.text_faint),
            );
        }
        body = body.child(progress);
    }
    if !app.plugin_install_ui.pending_builds.is_empty() {
        let pending = app.plugin_install_ui.pending_builds.join(", ");
        body = body.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(crate::theme::HAIRLINE, t.hairline)
                .child(
                    text(crate::t!("dialogs.install_plugin.pending_builds_title"))
                        .font(FONT_SMALL)
                        .color(t.warning),
                )
                .child(
                    text(pending)
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(
                    button(
                        t,
                        crate::t!("dialogs.install_plugin.approve_builds"),
                        true,
                        false,
                    )
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.plugin_install_ui.approved_builds =
                            app.plugin_install_ui.pending_builds.clone();
                        app.plugin_install_ui.pending_builds.clear();
                        app.retry_plugin_change(action, tx);
                    }),
                ),
        );
    }
    if !add && app.plugin_confirm_remove {
        body = body.child(
            text(crate::t!("dialogs.install_plugin.remove_confirm_note"))
                .font(FONT_SMALL)
                .color(t.warning)
                .wrap(),
        );
    }
    if let Some(failure) = &app.plugin_failure {
        body = body.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(crate::theme::HAIRLINE, t.hairline)
                .child(
                    text(if add {
                        crate::t!("dialogs.install_plugin.install_failed")
                    } else {
                        crate::t!("dialogs.install_plugin.remove_failed")
                    })
                    .font(FONT_SMALL)
                    .color(t.danger),
                )
                .child(
                    text(failure.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .wrap()
                        .max_lines(6),
                )
                .child(
                    button(
                        t,
                        crate::t!("dialogs.install_plugin.dismiss_failure"),
                        false,
                        false,
                    )
                    .on_press(|app: &mut App| app.plugin_failure = None),
                ),
        );
    }
    let package = app.plugin_field.text.trim().to_string();
    let busy = app.plugin_busy.is_some();
    let pending_builds = !app.plugin_install_ui.pending_builds.is_empty();
    let mut footer = row().w_full().padding(12.0).justify_end().gap(8.0).child(
        button(t, crate::t!("dialogs.common.cancel"), false, false).on_press(|app: &mut App| {
            app.plugin_confirm_remove = false;
            app.overlay = Overlay::None;
        }),
    );
    if busy && app.plugin_install_ui.active_request_id.is_some() {
        footer = footer.child(
            button(
                t,
                crate::t!("dialogs.install_plugin.cancel_install"),
                false,
                false,
            )
            .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                if let Some(request_id) = app.plugin_install_ui.active_request_id.clone()
                    && let Some(bridge) = &app.bridge
                {
                    app.plugin_install_ui.cancel_request = Some(bridge.cancel_install(&request_id));
                }
            }),
        );
    } else if busy && app.plugin_install_ui.inspect_request.is_some() {
        footer = footer.child(
            button(
                t,
                crate::t!("dialogs.install_plugin.cancel_install"),
                false,
                false,
            )
            .on_press(|app: &mut App| {
                app.cancel_plugin_inspection();
            }),
        );
    }
    footer = footer.child(
        button(
            t,
            if busy {
                crate::t!("dialogs.install_plugin.working")
            } else if app.plugin_failure.is_some() {
                crate::t!("dialogs.install_plugin.retry")
            } else if !add && app.plugin_confirm_remove {
                crate::t!("dialogs.install_plugin.confirm_remove")
            } else if add && app.plugin_install_is_bundle {
                crate::t!("extensions.bundle_detail.install_label")
            } else if add {
                crate::t!("dialogs.install_plugin.install_button")
            } else {
                crate::t!("dialogs.install_plugin.remove_button")
            },
            true,
            package.is_empty() || busy || pending_builds,
        )
        .disabled(package.is_empty() || busy || pending_builds)
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            if app.plugin_failure.is_some() {
                app.retry_plugin_change(action, tx);
            } else {
                app.submit_plugin_dialog(action, tx);
            }
        }),
    );
    modal(
        "plugin-dialog",
        if add && app.plugin_install_is_bundle {
            crate::t!("dialogs.install_plugin.install_bundle_title")
        } else if add {
            crate::t!("dialogs.install_plugin.install_title")
        } else {
            crate::t!("dialogs.install_plugin.remove_title")
        },
        520.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

fn mode_button(t: &Theme, label: &str, action: crate::dsh_state::PluginAction, active: bool) -> El {
    let text_label = label.to_string();
    el().h(24.0)
        .px(10.0)
        .center()
        .radius(crate::theme::RADIUS_MD)
        .fill(if active { t.selected } else { t.raised })
        .border(
            1.0,
            if active {
                t.hairline_strong
            } else {
                t.hairline_weak
            },
        )
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(text_label.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.plugin_confirm_remove = false;
            app.plugin_failure = None;
            app.overlay = Overlay::InstallPlugin { action };
        })
        .child(
            text(text_label)
                .font(FONT_UI)
                .color(if active { t.text } else { t.text_tertiary }),
        )
}
