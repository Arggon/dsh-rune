//! Settings dialog pages: general, models, permissions, plugins, and runtime.

use crate::app::{App, Overlay};
use crate::model::ColorScheme;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use rune::{Cursor, El, ScrollSpec, TextEdit, col, el, row, text};
use rune_kit::Dialog;

/// Mount the Settings dialog into the root layer.
pub fn dialog(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let app = app;
    let mut body = col().w_full().padding(16.0).gap(12.0);
    let mut tabs = row()
        .w_full()
        .gap(2.0)
        .pb(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [
        crate::app::SettingsTab::General,
        crate::app::SettingsTab::Models,
        crate::app::SettingsTab::Permissions,
        crate::app::SettingsTab::Plugins,
        crate::app::SettingsTab::Config,
        crate::app::SettingsTab::Account,
        crate::app::SettingsTab::Runtime,
        crate::app::SettingsTab::Profile,
    ] {
        tabs = tabs.child(settings_tab_button(t, app.settings_tab, tab));
    }
    body = body.child(tabs);
    let page = match app.settings_tab {
        crate::app::SettingsTab::General => settings_general(app, t),
        crate::app::SettingsTab::Models => settings_models(app, t),
        crate::app::SettingsTab::Permissions => settings_permissions(app, t),
        crate::app::SettingsTab::Plugins => settings_plugins(app, t),
        crate::app::SettingsTab::Config => settings_config(app, t),
        crate::app::SettingsTab::Account => settings_account(app, t),
        crate::app::SettingsTab::Runtime => settings_runtime(app, t),
        crate::app::SettingsTab::Profile => settings_profile(app, t),
    };
    body = body.child(page.key(format!("settings-page-{}", app.settings_tab.label())));
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, "Reconnect runtime", false, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.restart_runtime(tx)),
        )
        .child(
            button(t, "Close", true, false).on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("settings-dialog", "Settings")
        .open(true)
        .modal(true)
        .width(760.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn settings_tab_button(
    t: &Theme,
    current: crate::app::SettingsTab,
    tab: crate::app::SettingsTab,
) -> El {
    let active = current == tab;
    el().key(format!("settings-tab-{}", tab.label()))
        .h(26.0)
        .px(9.0)
        .center()
        .radius(5.0)
        .fill(if active {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("tab")
        .label(tab.label())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.settings_tab = tab;
            if tab == crate::app::SettingsTab::Config {
                app.request_settings();
            }
            if tab == crate::app::SettingsTab::Account {
                app.request_account();
            }
        })
        .child(
            text(tab.label())
                .font(if active { FONT_UI_MED } else { FONT_UI })
                .color(if active { t.text } else { t.text_tertiary }),
        )
}

fn settings_general(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(text("Appearance").font(FONT_UI_MED).color(t.text).grow(1.0))
            .child(scheme_button(t, app.scheme, ColorScheme::Auto))
            .child(scheme_button(t, app.scheme, ColorScheme::Light))
            .child(scheme_button(t, app.scheme, ColorScheme::Dark)),
    );
    let mut accents = row().w_full().gap(8.0).center_y().child(
        text("Accent")
            .font(FONT_UI_MED)
            .color(t.text)
            .grow(1.0),
    );
    for (index, color) in [
        (0, t.accent),
        (1, rune::color::hex("#8b5cf6").unwrap_or(t.accent)),
        (2, rune::color::hex("#10b981").unwrap_or(t.accent)),
        (3, rune::color::hex("#f59e0b").unwrap_or(t.accent)),
    ] {
        accents = accents.child(accent_button(t, app.session_state.accent, index, color));
    }
    page = page.child(accents);
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text("Session rail")
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    if app.sidebar_open { "Hide" } else { "Show" },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.sidebar_open = !app.sidebar_open),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text("Desktop notifications")
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    if app.session_state.notifications {
                        "On"
                    } else {
                        "Off"
                    },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.toggle_notifications()),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text("Notification sounds")
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    if app.session_state.sounds { "On" } else { "Off" },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.toggle_sounds()),
            ),
    );
    page = page
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    text("Workspace")
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    button(t, "Browse…", false, false)
                        .on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                            app.browse_workspace(tx);
                        }),
                )
                .child(
                    button(t, "Open", false, false)
                        .on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                            app.open_workspace(tx);
                        }),
                ),
        )
        .child(detail_row(
            t,
            "Workspace path",
            &app.config.workspace.display().to_string(),
            true,
        ))
        .child(detail_row(
            t,
            "Repository",
            &app.config.repo_root.display().to_string(),
            true,
        ))
        .child(detail_row(
            t,
            "Harness home",
            &crate::history::home()
                .map(|home| home.display().to_string())
                .unwrap_or_else(|| "unavailable".into()),
            true,
        ));
    if let Some(files) = &app.profile_files {
        page = page.child(detail_row(
            t,
            "Profile",
            &files.dir.display().to_string(),
            true,
        ));
        if let Some(patch) = &files.patch {
            page = page.child(detail_row(t, "Patch", &patch.display().to_string(), true));
        }
    }
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                col()
                    .gap(1.0)
                    .grow(1.0)
                    .child(text("Terminal").font(FONT_UI_MED).color(t.text))
                    .child(
                        text(format!(
                            "Shell: {} · scrollback: {} lines",
                            if app.session_state.terminal_shell.is_empty() {
                                "$SHELL"
                            } else {
                                &app.session_state.terminal_shell
                            },
                            app.session_state.terminal_scrollback
                        ))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                    ),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                rune::text_input(&app.terminal_shell_draft, FONT_CODE)
                    .key("terminal-shell")
                    .grow(1.0)
                    .h(30.0)
                    .placeholder("Shell path (empty = $SHELL)", t.text_faint),
            )
            .child(
                rune::text_input(&app.terminal_scrollback_draft, FONT_CODE)
                    .key("terminal-scrollback")
                    .w(100.0)
                    .h(30.0)
                    .placeholder("Lines", t.text_faint),
            )
            .child(
                button(t, "Save", false, false)
                    .on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                        app.save_terminal_settings(tx);
                    }),
            ),
    );
    let cli_path = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .map(|home| home.join(".local/bin/dsh"))
        .unwrap_or_default();
    let cli_installed = std::fs::read_to_string(&cli_path)
        .map(|text| text.contains("apps/cli/src/bin.ts"))
        .unwrap_or(false);
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                col()
                    .gap(1.0)
                    .grow(1.0)
                    .child(text("CLI command").font(FONT_UI_MED).color(t.text))
                    .child(
                        text(cli_path.display().to_string())
                            .font(FONT_CAPTION)
                            .color(t.text_faint)
                            .single_line()
                            .truncate(),
                    ),
            )
            .child(
                button(
                    t,
                    if cli_installed { "Repair" } else { "Install" },
                    false,
                    false,
                )
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.install_cli_command(tx)),
            ),
    );
    let handler_path = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .map(|home| home.join(".local/share/applications/dsh-rune.desktop"))
        .unwrap_or_default();
    let handler_installed = handler_path.exists();
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                col()
                    .gap(1.0)
                    .grow(1.0)
                    .child(text("dsh:// links").font(FONT_UI_MED).color(t.text))
                    .child(
                        text(if handler_installed {
                            "Registered desktop handler".to_string()
                        } else {
                            "No desktop handler registered".to_string()
                        })
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                    ),
            )
            .child(
                button(
                    t,
                    if handler_installed { "Repair" } else { "Register" },
                    false,
                    false,
                )
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.register_deep_links(tx)),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(text("About").font(FONT_UI_MED).color(t.text).grow(1.0))
            .child(
                button(t, "About DSH Rune", false, false)
                    .on_press(|app: &mut App| app.overlay = Overlay::About),
            ),
    );
    page.child(detail_row(t, "Active profile", "sdk", false))
}

fn settings_models(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(8.0);
    page = page.child(
        col()
            .w_full()
            .padding(10.0)
            .gap(3.0)
            .radius(RADIUS_MD)
            .fill(t.raised)
            .border(1.0, t.hairline_weak)
            .child(
                row()
                    .w_full()
                    .child(text("Current route").font(FONT_CAPTION).color(t.text_faint))
                    .child(el().grow(1.0))
                    .child(
                        button(t, "Change model…", false, false)
                            .on_press(|app: &mut App| app.overlay = Overlay::Model),
                    ),
            )
            .child(
                text(format!("{} · {}", app.config.provider, app.config.model))
                    .font(FONT_UI_MED)
                    .color(t.text),
            )
            .child(
                text(format!(
                    "Reasoning: {}",
                    app.config.effort.as_deref().unwrap_or("provider default")
                ))
                .font(FONT_SMALL)
                .color(t.text_faint),
            ),
    );
    if let Some(profile) = &app.profile {
        for route in &profile.routes {
            page = page.child(
                row()
                    .key(format!("settings-route-{}", route.label))
                    .w_full()
                    .padding(8.0)
                    .gap(8.0)
                    .radius(RADIUS_MD)
                    .border(1.0, t.hairline_weak)
                    .child(
                        text(route.label.clone())
                            .font(FONT_UI)
                            .color(t.text)
                            .grow(1.0),
                    )
                    .child(
                        text(route.provider.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(
                        text(format!("{} model(s)", route.models.len()))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            );
        }
    } else {
        page = page.child(
            text("The composed profile is not loaded. Refresh the Plugins panel.")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page = page.child(
        text("Agent presets")
            .font(FONT_UI_MED)
            .color(t.text)
            .pt(6.0),
    );
    if let Some(presets) = &app.sdk_presets {
        if presets.is_empty() {
            page = page.child(
                text("The runtime reports no presets.")
                    .font(FONT_SMALL)
                    .color(t.text_faint),
            );
        }
        for preset in presets {
            let label = preset.name.clone().unwrap_or_else(|| {
                match preset.id.as_str() {
                    "standard" => "Standard",
                    "ptc" => "Programmatic tool calling",
                    "minimal" => "Minimal",
                    "cordis" => "Cordis",
                    _ => preset.id.as_str(),
                }
                .to_string()
            });
            let mut row_el = row()
                .key(format!("settings-preset-{}", preset.id))
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .radius(RADIUS_MD)
                .border(1.0, t.hairline_weak)
                .child(
                    text(label)
                        .font(FONT_UI)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(text(preset.id.clone()).font(FONT_CODE).color(t.text_faint));
            if preset.is_default {
                row_el = row_el.child(text("Default").font(FONT_CAPTION).color(t.success));
            }
            if let Some(broken) = &preset.broken {
                row_el = row_el.child(text(broken.clone()).font(FONT_CAPTION).color(t.danger));
            }
            page = page.child(row_el);
        }
    } else {
        page = page.child(
            text("Loading presets…")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page.child(
        text("Applying a route restarts the runtime and resumes the active session.")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}

fn settings_permissions(app: &App, t: &Theme) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(detail_row(
            t,
            "Permission",
            app.session.permission.as_deref().unwrap_or("ask"),
            false,
        ))
        .child(detail_row(
            t,
            "Sandbox",
            app.session.sandbox.as_deref().unwrap_or("workspace-write"),
            false,
        ))
        .child(detail_row(
            t,
            "Plan mode",
            if app.session.plan { "on" } else { "off" },
            false,
        ))
        .child(
            text("Change the permission preset from the composer with /permission, or use the Actions menu.")
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        )
        .child(
            button(t, "Prefill /permission", false, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.compose_command("/permission ", tx)),
        )
}

fn settings_plugins(app: &App, t: &Theme) -> El {
    let (enabled, disabled) = app
        .profile
        .as_ref()
        .map(|profile| {
            let enabled = profile
                .plugins
                .iter()
                .filter(|plugin| plugin.state == crate::dsh_state::PluginState::Enabled)
                .count();
            (enabled, profile.plugins.len() - enabled)
        })
        .unwrap_or((0, 0));
    let mut page = col()
        .w_full()
        .gap(10.0)
        .child(detail_row(t, "Enabled", &enabled.to_string(), false))
        .child(detail_row(t, "Disabled", &disabled.to_string(), false))
        .child(detail_row(
            t,
            "Connectors",
            &app.connectors.len().to_string(),
            false,
        ));
    if let Some(files) = &app.profile_files {
        if let Some(patch) = &files.patch {
            page = page.child(detail_row(t, "Patch", &patch.display().to_string(), true));
        }
    }
    page.child(
        button(t, "Manage plugins", false, false).on_press(|app: &mut App| {
            app.view = crate::app::View::Plugins;
            app.overlay = Overlay::None;
        }),
    )
}

fn settings_config(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    if let Some(error) = &app.settings_error {
        page = page.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .wrap(),
        );
    }
    let Some(rows) = &app.settings_namespaces else {
        return page.child(
            text(if app.settings_loading() {
                "Loading plugin settings…"
            } else {
                "Open this page after the runtime is ready."
            })
            .font(FONT_SMALL)
            .color(t.text_faint),
        );
    };
    if rows.is_empty() {
        return page.child(
            text("No plugin entries expose configurable volatile fields.")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    let refs = crate::settings_form::credential_refs(rows);
    if !refs.is_empty() {
        page = page.child(
            text("API keys")
                .font(FONT_UI_MED)
                .color(t.text),
        );
        for reference in refs {
            let status = app
                .credential_info
                .as_ref()
                .and_then(|info| info.get(&reference));
            let configured = status.is_some_and(|status| status.configured);
            let mut line = row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(reference.clone())
                        .font(FONT_CODE)
                        .color(t.text_secondary)
                        .grow(1.0),
                )
                .child(
                    text(match status {
                        Some(status) if status.configured => status
                            .masked
                            .clone()
                            .unwrap_or_else(|| "Configured".into()),
                        Some(_) => "Not set".into(),
                        None => "Unknown".into(),
                    })
                    .font(FONT_CAPTION)
                    .color(if configured { t.success } else { t.text_faint }),
                )
                .child(
                    button(t, if configured { "Replace" } else { "Set" }, false, false)
                        .on_press_tx({
                            let reference = reference.clone();
                            move |app: &mut App, tx: &mut rune::Tx| {
                                app.open_credential(&reference, tx);
                            }
                        }),
                );
            if configured {
                let reference = reference.clone();
                line = line.child(
                    button(t, "Remove", false, false)
                        .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                            app.remove_credential(&reference, tx);
                        }),
                );
            }
            page = page.child(line);
        }
        page = page.child(
            text("Values are write-only; the Host reports only presence and a masked preview.")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    let index = app.settings_selected.min(rows.len() - 1);
    let namespace = &rows[index];
    let count = rows.len();
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                button(t, "Previous", false, false)
                    .disabled(index == 0)
                    .on_press(move |app: &mut App| {
                        app.select_settings(index.saturating_sub(1));
                    }),
            )
            .child(
                text(namespace.ns.clone())
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                text(format!("{} of {count}", index + 1))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            )
            .child(
                button(t, "Next", false, false)
                    .disabled(index + 1 >= count)
                    .on_press(move |app: &mut App| {
                        app.select_settings((index + 1).min(count - 1));
                    }),
            ),
    );
    page = page.child(
        text(format!(
            "Revision {} · values are the redacted effective configuration",
            namespace.revision
        ))
        .font(FONT_CAPTION)
        .color(t.text_faint),
    );
    let fields = crate::settings_form::fields(namespace);
    let mut form = col()
        .w_full()
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .max_h(440.0);
    for field in &fields {
        form = form.child(settings_field_row(app, t, field));
    }
    if fields.is_empty() {
        form = form.child(
            text("This entry has no editable fields.")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page = page.child(form);
    page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                button(t, "Reload", false, false)
                    .on_press(|app: &mut App| {
                        app.settings_namespaces = None;
                        app.request_settings();
                    }),
            )
            .child(
                button(t, "Save changes", true, app.settings_busy)
                    .disabled(app.settings_busy)
                    .on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                        app.save_settings(tx);
                    }),
            ),
    )
}

fn settings_field_row(
    app: &App,
    t: &Theme,
    field: &crate::settings_form::SettingsField,
) -> El {
    let key = field.key.clone();
    let Some(edit) = app.settings_edits.get(&key) else {
        return el();
    };
    let draft = edit.text.clone();
    let mut body = col().w_full().gap(4.0);
    let mut heading = row().w_full().gap(6.0).center_y().child(
        text(field.label.clone())
            .font(FONT_UI)
            .color(t.text)
            .grow(1.0),
    );
    if field.required {
        heading = heading.child(text("Required").font(FONT_CAPTION).color(t.warning));
    }
    if field.secret {
        heading = heading.child(
            text(if field.secret_set { "Stored" } else { "Not set" })
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    body = body.child(heading);
    if let Some(description) = &field.description {
        body = body.child(
            text(description.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    }
    let control: El = match &field.kind {
        crate::settings_form::FieldKind::Boolean => {
            let on = draft == "true";
            let toggle_key = key.clone();
            row().w_full().child(
                button(t, if on { "On" } else { "Off" }, on, false).on_press(
                    move |app: &mut App| {
                        if let Some(edit) = app.settings_edits.get_mut(&toggle_key) {
                            *edit = TextEdit::new(if on { "false" } else { "true" });
                        }
                    },
                ),
            )
        }
        crate::settings_form::FieldKind::Enum(options) => {
            let mut choices = row().w_full().gap(4.0);
            for option in options {
                let selected = &draft == option;
                let option_key = key.clone();
                let value = option.clone();
                choices = choices.child(
                    button(t, option, selected, false).on_press(move |app: &mut App| {
                        if let Some(edit) = app.settings_edits.get_mut(&option_key) {
                            *edit = TextEdit::new(&value);
                        }
                    }),
                );
            }
            choices
        }
        _ => {
            let input_key = key.clone();
            let placeholder = if field.secret {
                if field.secret_set {
                    "Leave blank to keep the stored value"
                } else {
                    "Enter a value"
                }
            } else if matches!(field.kind, crate::settings_form::FieldKind::Json) {
                "JSON value"
            } else {
                ""
            };
            rune::text_input(edit, FONT_UI)
                .key(format!("settings-field-{key}"))
                .label(field.label.clone())
                .placeholder(placeholder, t.text_faint)
                .color(t.text)
                .caret(t.accent, t.selected)
                .padding(8.0)
                .w_full()
                .on_edit(move |app: &mut App| {
                    app.settings_edits
                        .get_mut(&input_key)
                        .expect("seeded settings field")
                })
        }
    };
    body = body.child(control);
    body
}

fn settings_account(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    if let Some(error) = &app.account_error {
        page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    let Some(state) = &app.account_state else {
        return page.child(
            text(if app.account_busy {
                "Reading DeepSeek account…"
            } else {
                "Open this page after the runtime is ready."
            })
            .font(FONT_SMALL)
            .color(t.text_faint),
        );
    };
    let (label, color) = match state.status.as_str() {
        "credential-stored" => ("Signed in", t.success),
        _ => ("Signed out", t.text_faint),
    };
    page = page.child(detail_row(t, "Status", label, false));
    if let Some(attempt) = &state.attempt {
        page = page.child(detail_row(t, "Sign-in", attempt, false));
    }
    if let Some(profile) = &app.account_profile {
        if let Some(name) = &profile.name {
            page = page.child(detail_row(t, "Name", name, false));
        }
        if let Some(contact) = &profile.contact {
            page = page.child(detail_row(t, "Contact", contact, false));
        }
    }
    if let Some(balance) = &app.account_balance {
        if !balance.wallets.is_empty() {
            page = page.child(detail_row(t, "Balance", &balance.wallets.join(" · "), false));
        }
        if !balance.bonus.is_empty() {
            page = page.child(detail_row(t, "Bonus", &balance.bonus.join(" · "), false));
        }
    }
    page = page.child(
        text(format!(
            "Account state is shared with DSH Web/Desktop. Sign-in opens the DeepSeek browser flow through the loopback callback."
        ))
        .font(FONT_CAPTION)
        .color(t.text_faint)
        .wrap(),
    );
    let usage = state.usage_url.clone();
    let top_up = state.top_up_url.clone();
    let mut actions = row()
        .w_full()
        .gap(8.0)
        .child(button(t, "Refresh", false, app.account_busy).on_press(|app: &mut App| {
            app.request_account();
        }));
    if let Some(url) = &state.attempt_url {
        let url = url.clone();
        actions = actions
            .child(button(t, "Open sign-in page", true, false).on_press_tx(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_url(&url, tx);
                },
            ))
            .child(
                button(t, "Cancel sign-in", false, false)
                    .on_press(|app: &mut App| app.cancel_account_signin()),
            );
    } else if state.status != "credential-stored" {
        actions = actions.child(
            button(t, "Sign in", true, app.account_busy)
                .disabled(app.account_busy)
                .on_press(|app: &mut App| app.sign_in_account()),
        );
    }
    if state.status == "credential-stored" {
        actions = actions
            .child(
                button(t, "Usage", false, false)
                    .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_url(&usage, tx);
                    }),
            )
            .child(
                button(t, "Top up", false, false)
                    .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_url(&top_up, tx);
                    }),
            )
            .child(
                button(t, "Sign out", false, false)
                    .on_press(|app: &mut App| app.overlay = Overlay::SignOutAccount),
            );
    }
    page = page.child(actions);
    if !app.account_notifications.is_empty() {
        page = page.child(text("Notifications").font(FONT_UI_MED).color(t.text).pt(6.0));
        for notification in &app.account_notifications {
            let mut card = col()
                .key(format!("account-notification-{}", notification.id))
                .w_full()
                .padding(10.0)
                .gap(4.0)
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .child(
                    text(notification.title.clone())
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .wrap(),
                )
                .child(
                    text(notification.body.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .wrap(),
                );
            let mut row_actions = row().w_full().gap(6.0).pt(4.0);
            for action in &notification.actions {
                let id = notification.id.clone();
                let target = action.target.clone();
                let primary = action.target != "dismiss";
                row_actions = row_actions.child(
                    button(t, &action.label, primary, false)
                        .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                            app.act_account_notification(&id, &target, tx);
                        }),
                );
            }
            let dismiss_id = notification.id.clone();
            row_actions = row_actions.child(
                button(t, "Dismiss", false, false)
                    .on_press(move |app: &mut App| {
                        app.dismiss_account_notification(&dismiss_id);
                    }),
            );
            card = card.child(row_actions);
            page = page.child(card);
        }
    }
    page = page.child(
        row()
            .w_full()
            .gap(6.0)
            .child(el().size(6.0, 6.0).radius(3.0).fill(color))
            .child(text(label).font(FONT_CAPTION).color(color)),
    );
    page
}

fn settings_runtime(app: &App, t: &Theme) -> El {
    let phase = match &app.phase {
        crate::app::RuntimePhase::Idle => "idle",
        crate::app::RuntimePhase::Starting => "starting",
        crate::app::RuntimePhase::Ready => "ready",
        crate::app::RuntimePhase::Failed { .. } => "failed",
    };
    let mut page = col()
        .w_full()
        .gap(6.0)
        .child(detail_row(t, "Phase", phase, false))
        .child(detail_row(t, "Provider", &app.config.provider, true))
        .child(detail_row(t, "Model", &app.config.model, true))
        .child(detail_row(
            t,
            "Effort",
            app.config.effort.as_deref().unwrap_or("default"),
            false,
        ))
        .child(detail_row(
            t,
            "Repository",
            &app.config.repo_root.display().to_string(),
            true,
        ));
    if let crate::app::RuntimePhase::Failed { message } = &app.phase {
        page = page.child(
            text(message.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    if !app.stderr_tail.is_empty() {
        page = page.child(detail_row(t, "stderr", &app.stderr_tail, true));
    }
    let update_text = match &app.update_check {
        Some((local, latest)) if local == latest => {
            format!("Up to date · {local}")
        }
        Some((local, latest)) => format!("Local {local} · registry {latest}"),
        None => "Version not checked".to_string(),
    };
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                col()
                    .gap(1.0)
                    .grow(1.0)
                    .child(text("Update check").font(FONT_UI_MED).color(t.text))
                    .child(
                        text(update_text)
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            )
            .child(
                button(
                    t,
                    if app.update_busy { "Checking…" } else { "Check" },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.check_update()),
            ),
    );
    if let Some(error) = &app.update_error {
        page = page.child(text(error.clone()).font(FONT_CAPTION).color(t.danger));
    }
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Diagnostics")
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(t, "Copy report", false, false)
                    .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.copy_diagnostics(tx)),
            ),
    );
    page.child(
        text("DSH Rune · a DeepSeek Harness client built on Rune")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}

fn settings_profile(app: &App, t: &Theme) -> El {
    let patch = app
        .profile_files
        .as_ref()
        .and_then(|files| files.patch.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "~/.dsh/profiles/sdk/cordis.patch.yml".into());
    let config = app
        .profile_files
        .as_ref()
        .and_then(|files| files.config.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "~/.dsh/profiles/sdk/cordis.yml".into());
    col()
        .w_full()
        .gap(8.0)
        .child(detail_row(t, "Patch", &patch, true))
        .child(detail_row(t, "Config", &config, true))
        .child(detail_row(t, "Connectors", &app.connectors.len().to_string(), false))
        .child(
            text("Saving validates the composed profile with dsh --dump-config. A .bak copy is kept, and the runtime restarts on success.")
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    button(t, "Edit patch", true, false)
                        .on_press(|app: &mut App| app.open_profile_editor()),
                )
                .child(
                    button(t, "Add connector", false, false)
                        .on_press(|app: &mut App| app.open_connector_form()),
                ),
        )
        .child(if app.profile_busy {
            text("Working…").font(FONT_SMALL).color(t.warning)
        } else if let Some(error) = &app.profile_error {
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap()
        } else {
            rune::el()
        })
}


fn accent_button(t: &Theme, current: u8, index: u8, color: rune::Color) -> El {
    let selected = current == index;
    rune::el()
        .size(22.0, 22.0)
        .center()
        .radius(11.0)
        .fill(color)
        .border(selected as u8 as f32 * 2.0 + 1.0, if selected { t.text } else { t.hairline_weak })
        .hover(t.hover)
        .cursor(rune::Cursor::Pointer)
        .role("button")
        .label(format!("Accent {index}"))
        .focusable(true)
        .press_on_return()
        .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| app.set_accent(index, tx))
}

fn scheme_button(t: &Theme, current: ColorScheme, scheme: ColorScheme) -> El {
    let active = current == scheme;
    el().h(24.0)
        .px(8.0)
        .center()
        .radius(6.0)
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
        .label(scheme.label())
        .focusable(true)
        .press_on_return()
        .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
            app.scheme = scheme;
            tx.set_color_scheme(match scheme {
                ColorScheme::Auto => rune::ColorScheme::System,
                ColorScheme::Light => rune::ColorScheme::Light,
                ColorScheme::Dark => rune::ColorScheme::Dark,
            });
        })
        .child(text(scheme.label()).font(FONT_UI).color(if active {
            t.text
        } else {
            t.text_tertiary
        }))
}

fn detail_row(t: &Theme, label: &str, value: &str, mono: bool) -> El {
    row()
        .key(format!("detail-row-{label}"))
        .w_full()
        .gap(12.0)
        .child(text(label).font(FONT_SMALL).color(t.text_faint).w(84.0))
        .child(
            text(value.to_string())
                .font(if mono { FONT_CODE } else { FONT_UI })
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}
