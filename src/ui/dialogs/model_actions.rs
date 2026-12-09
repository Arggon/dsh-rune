//! Model picker, plugin install, and composer actions dialogs.

use rune::{Cursor, El, col, el, row, text};
use rune_kit::Dialog;
use rune_theme_opencode::icons;
use crate::app::{App, Overlay, SettingsTab};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, RADIUS_MD, Theme};

use super::button;

pub(super) fn model(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let routes = match &app.profile {
        Some(profile) if !profile.routes.is_empty() => profile.routes.clone(),
        _ => vec![crate::dsh_state::ProviderRoute {
            provider: "deepseek-official".into(),
            label: "DeepSeek API".into(),
            models: vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
        }],
    };
    let efforts = app
        .profile
        .as_ref()
        .map(|profile| profile.efforts.clone())
        .unwrap_or_default();
    let mut body = col().w_full().padding(16.0).gap(4.0);
    body = body.child(
        row()
            .w_full()
            .px(4.0)
            .pb(6.0)
            .child(
                text(format!(
                    "Current · {} · {}",
                    app.config.provider,
                    crate::model::session::model_label(&app.config.model)
                ))
                .font(FONT_SMALL)
                .color(t.text_faint),
            ),
    );
    for route in &routes {
        body = body.child(
            row()
                .w_full()
                .pt(8.0)
                .pb(2.0)
                .px(4.0)
                .gap(8.0)
                .child(text(route.label.clone()).font(FONT_CAPTION).color(t.text_faint))
                .child(
                    text(route.provider.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint.alpha(0.7)),
                ),
        );
        if route.models.is_empty() {
            body = body.child(
                text("No catalog for this provider. Set the model in the runtime profile.")
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .px(4.0),
            );
            continue;
        }
        for model_id in &route.models {
            let current = app.config.provider == route.provider && app.config.model == *model_id;
            let provider = route.provider.clone();
            let model_id = model_id.clone();
            let model_for_click = model_id.clone();
            let label = crate::model::session::model_label(&model_id);
            let effort = app.config.effort.clone();
            body = body.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .radius(RADIUS_MD)
                    .fill(if current { t.selected } else { t.raised })
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(label.clone())
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.apply_route(provider.clone(), model_for_click.clone(), effort.clone(), tx);
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .gap(1.0)
                            .child(
                                text(label).font(FONT_UI).color(t.text),
                            )
                            .child(text(model_id).font(FONT_SMALL).color(t.text_faint)),
                    )
                    .child(if current {
                        rune::icon(&icons::CHECK, 14.0).color(t.accent)
                    } else {
                        el().size(14.0, 14.0)
                    }),
            );
        }
    }
    if !efforts.is_empty() {
        body = body.child(
            row()
                .w_full()
                .pt(12.0)
                .px(4.0)
                .gap(6.0)
                .center_y()
                .child(text("Reasoning").font(FONT_CAPTION).color(t.text_faint))
                .children(efforts.iter().map(|effort| {
                    let value = effort.clone();
                    let current = app.config.effort.as_deref() == Some(effort.as_str())
                        || (app.config.effort.is_none() && effort == "off");
                    el()
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(if current { t.selected } else { t.raised })
                        .border(1.0, if current { t.hairline_strong } else { t.hairline_weak })
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(format!("Reasoning {effort}"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            let provider = app.config.provider.clone();
                            let model = app.config.model.clone();
                            app.apply_route(provider, model, Some(value.clone()), tx);
                        })
                        .child(
                            text(effort.clone())
                                .font(FONT_CAPTION)
                                .color(if current { t.text } else { t.text_tertiary }),
                        )
                })),
        );
    }
    body = body.child(
        text("Changing the route restarts the runtime. The current session resumes on the new route.")
            .font(FONT_SMALL)
            .color(t.text_faint)
            .pt(8.0)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("model-dialog", "Model")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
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
        .label("Plugin package")
        .placeholder("Package, e.g. @scope/dsh-plugin", t.text_faint)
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
            .child(mode_button(t, "Install", crate::dsh_state::PluginAction::Add, add))
            .child(mode_button(t, "Remove", crate::dsh_state::PluginAction::Remove, !add)),
    );
    body = body.child(
        row()
            .w_full()
            .padding(10.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(el().w_full().child(field)),
    );
    body = body.child(
        text("The package is installed into the sdk profile with pnpm. The runtime restarts when the command finishes, and the session resumes.")
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    );
    let package = app.plugin_field.text.trim().to_string();
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, if add { "Install" } else { "Remove" }, true, package.is_empty())
                .disabled(package.is_empty())
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    let package = app.plugin_field.text.trim().to_string();
                    app.change_plugin(action, package, tx);
                }),
        );
    Dialog::new("plugin-dialog", if add { "Install a plugin" } else { "Remove a plugin" })
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn actions(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let mut body = col().w_full().padding(8.0).gap(2.0);
    body = body
        .child(action_row(
            t,
            &icons::MODELS,
            "Model",
            "Choose a provider, model, and reasoning effort",
            |app: &mut App, _tx: &mut rune::Tx| app.overlay = Overlay::Model,
        ))
        .child(action_row(
            t,
            &icons::UNIFIED,
            "Inspector",
            "Open goals and timeline reports in Environment, plus files and the terminal",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.inspector_open = true;
                app.inspector_tab = crate::app::InspectorTab::Environment;
                app.refresh_inspector();
            },
        ))
        .child(action_row(
            t,
            &icons::PROMPT,
            "Goal",
            "Set or view the goal for a long-running task",
            |app: &mut App, tx: &mut rune::Tx| app.compose_command("/goal ", tx),
        ))
        .child(action_row(
            t,
            &icons::TERMINAL,
            "Plan",
            "Enter plan mode",
            |app: &mut App, tx: &mut rune::Tx| app.run_command("/plan", tx),
        ))
        .child(action_row(
            t,
            &icons::OUTLINE_ROTATE_CLOCKWISE,
            "Compact",
            "Compact older conversation history",
            |app: &mut App, tx: &mut rune::Tx| app.run_command("/compact", tx),
        ))
        .child(action_row(
            t,
            &icons::CHECK,
            "Permission",
            "Switch the permission preset from the command line",
            |app: &mut App, tx: &mut rune::Tx| app.compose_command("/permission ", tx),
        ))
        .child(action_row(
            t,
            &icons::SETTINGS_GEAR,
            "Settings",
            "Appearance, model routes, plugins, and runtime details",
            |app: &mut App, _tx: &mut rune::Tx| app.open_settings(SettingsTab::General),
        ))
        .child(action_row(
            t,
            &icons::TERMINAL,
            "Terminal",
            "Open an interactive shell in the inspector",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.inspector_open = true;
                app.set_inspector_tab(crate::app::InspectorTab::Terminal);
            },
        ))
        .child(action_row(
            t,
            &icons::CLOUD_UPLOAD,
            "Attach image",
            "Stage a PNG, JPEG, WebP, or GIF for the next prompt",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.attachment_error = None;
                app.overlay = Overlay::AttachImage;
            },
        ))
        .child(action_row(
            t,
            &icons::CLOUD_UPLOAD,
            "Attach file",
            "Upload a non-image file for the next prompt",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.attach_file_error = None;
                app.overlay = Overlay::AttachFile;
            },
        ))
        .child(action_row(
            t,
            &icons::EXTENSIONS,
            "Connectors",
            "Open the configured MCP connectors in Extensions",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.open_extensions(crate::app::ExtensionsTab::Connectors);
                app.overlay = Overlay::None;
            },
        ));
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    let _ = app;
    Dialog::new("actions-dialog", "Actions")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn action_row(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &str,
    detail: &str,
    action: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    row()
        .w_full()
        .padding(9.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(action)
        .child(
            row()
                .size(26.0, 26.0)
                .center()
                .radius(6.0)
                .fill(t.code_bg)
                .child(rune::icon(icon, 14.0).color(t.text_tertiary)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(1.0)
                .child(text(label.to_string()).font(FONT_UI).color(t.text))
                .child(
                    text(detail.to_string())
                        .font(FONT_SMALL)
                        .color(t.text_faint),
                ),
        )
        .child(rune::icon(&icons::CHEVRON_RIGHT, 12.0).color(t.text_faint))
}

fn mode_button(
    t: &Theme,
    label: &str,
    action: crate::dsh_state::PluginAction,
    active: bool,
) -> El {
    let text_label = label.to_string();
    el()
        .h(24.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if active { t.selected } else { t.raised })
        .border(1.0, if active { t.hairline_strong } else { t.hairline_weak })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(text_label.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.overlay = Overlay::InstallPlugin { action };
        })
        .child(
            text(text_label)
                .font(FONT_UI)
                .color(if active { t.text } else { t.text_tertiary }),
        )
}
