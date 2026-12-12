//! General settings.

use crate::app::{App, Overlay};
use crate::model::ColorScheme;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_UI, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use rune::{Cursor, El, col, el, row, text};

use super::shared::detail_row;

pub(super) fn settings_general(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text(crate::t!("settings.general.appearance"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(scheme_button(t, app.scheme, ColorScheme::Auto))
            .child(scheme_button(t, app.scheme, ColorScheme::Light))
            .child(scheme_button(t, app.scheme, ColorScheme::Dark)),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text(crate::t!("language.title"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(language_button(
                t,
                crate::i18n::current_locale_id(),
                "en",
                crate::t!("language.en"),
            ))
            .child(language_button(
                t,
                crate::i18n::current_locale_id(),
                "zh",
                crate::t!("language.zh"),
            )),
    );
    let mut accents = row().w_full().gap(8.0).center_y().child(
        text(crate::t!("settings.general.accent"))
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
    for role in [
        crate::session_state::FontRole::Text,
        crate::session_state::FontRole::Code,
        crate::session_state::FontRole::Terminal,
    ] {
        page = page.child(font_role_row(app, t, role));
    }
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text(crate::t!("settings.general.session_rail"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    if app.sidebar_open {
                        crate::t!("settings.general.hide")
                    } else {
                        crate::t!("settings.general.show")
                    },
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
                text(crate::t!("settings.general.notifications"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    if app.session_state.notifications {
                        crate::t!("settings.general.on")
                    } else {
                        crate::t!("settings.general.off")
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
                text(crate::t!("settings.general.notification_sounds"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    if app.session_state.sounds {
                        crate::t!("settings.general.on")
                    } else {
                        crate::t!("settings.general.off")
                    },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.toggle_sounds()),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text(crate::t!("settings.general.test_sound"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    crate::t!("settings.general.play_test_sound"),
                    false,
                    false,
                )
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.play_test_sound(tx)),
            ),
    );
    page = page.child(read_aloud_voice_row(app, t));
    page = page
        .child(general_toggle_row(
            app,
            t,
            crate::t!("settings.general.developer_tools"),
            crate::settings_form::DEVELOPER_TOOLS_NS,
            app.developer_tools_enabled(),
        ))
        .child(general_toggle_row(
            app,
            t,
            crate::t!("settings.general.action_cards"),
            crate::settings_form::ACTION_CARDS_NS,
            app.action_cards_enabled(),
        ))
        .child(general_cycle_row(
            app,
            t,
            crate::t!("settings.general.transcript_view"),
            crate::settings_form::CHAT_NS,
            "transcriptView",
            &app.transcript_view(),
            &crate::settings_form::TRANSCRIPT_VIEWS,
        ))
        .child(general_cycle_row(
            app,
            t,
            crate::t!("settings.general.performance_usage"),
            crate::settings_form::CHAT_NS,
            "performanceUsage",
            &app.performance_usage(),
            &crate::settings_form::PERFORMANCE_USAGES,
        ))
        .child(general_cycle_row(
            app,
            t,
            crate::t!("settings.general.link_opening"),
            crate::settings_form::CHAT_NS,
            "linkOpening",
            &app.link_opening(),
            &crate::settings_form::LINK_OPENINGS,
        ))
        .child(general_cycle_row(
            app,
            t,
            crate::t!("settings.general.busy_enter_label"),
            crate::settings_form::CONVERSATION_NS,
            "busyEnter",
            &app.busy_enter(),
            &crate::settings_form::BUSY_ENTERS,
        ));
    page = page
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    text(crate::t!("settings.general.workspace"))
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    button(t, crate::t!("settings.general.open"), false, false).on_press(
                        |app: &mut App, tx: &mut rune::Tx| {
                            app.open_workspace(tx);
                        },
                    ),
                ),
        )
        .child(detail_row(
            t,
            crate::t!("settings.general.workspace_path"),
            &app.config.workspace.display().to_string(),
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.general.repository"),
            &app.config.repo_root.display().to_string(),
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.general.harness_home"),
            &crate::history::home()
                .map(|home| home.display().to_string())
                .unwrap_or_else(|| crate::t!("settings.general.unavailable").to_string()),
            true,
        ));
    page = page.child(
        row().w_full().gap(8.0).center_y().child(
            col()
                .gap(1.0)
                .grow(1.0)
                .child(
                    text(crate::t!("settings.general.terminal"))
                        .font(FONT_UI_MED)
                        .color(t.text),
                )
                .child(
                    text(crate::t!(
                        "settings.general.terminal_info",
                        shell = if app.session_state.terminal_shell.is_empty() {
                            crate::t!("settings.general.shell_default")
                        } else {
                            app.session_state.terminal_shell.as_str()
                        },
                        lines = app.session_state.terminal_scrollback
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
                    .label(crate::t!("settings.general.terminal_shell_label"))
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .grow(1.0)
                    .h(30.0)
                    .placeholder(
                        crate::t!("settings.general.shell_placeholder"),
                        t.text_faint,
                    )
                    .on_edit(|app: &mut App| &mut app.terminal_shell_draft),
            )
            .child(
                rune::text_input(&app.terminal_scrollback_draft, FONT_CODE)
                    .key("terminal-scrollback")
                    .label(crate::t!("settings.general.terminal_scrollback_label"))
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .w(100.0)
                    .h(30.0)
                    .placeholder(
                        crate::t!("settings.general.lines_placeholder"),
                        t.text_faint,
                    )
                    .on_edit(|app: &mut App| &mut app.terminal_scrollback_draft),
            )
            .child(
                button(t, crate::t!("settings.general.save"), false, false).on_press(
                    |app: &mut App, tx: &mut rune::Tx| {
                        app.save_terminal_settings(tx);
                    },
                ),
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
                    .child(
                        text(crate::t!("settings.general.cli_command"))
                            .font(FONT_UI_MED)
                            .color(t.text),
                    )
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
                    if cli_installed {
                        crate::t!("settings.general.repair")
                    } else {
                        crate::t!("settings.general.install")
                    },
                    false,
                    false,
                )
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.install_cli_command(tx)),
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
                    .child(
                        text(crate::t!("settings.general.deep_links"))
                            .font(FONT_UI_MED)
                            .color(t.text),
                    )
                    .child(
                        text(if handler_installed {
                            crate::t!("settings.general.handler_registered").to_string()
                        } else {
                            crate::t!("settings.general.handler_missing").to_string()
                        })
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                    ),
            )
            .child(
                button(
                    t,
                    if handler_installed {
                        crate::t!("settings.general.repair")
                    } else {
                        crate::t!("settings.general.register")
                    },
                    false,
                    false,
                )
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.register_deep_links(tx)),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                text(crate::t!("settings.general.about"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(
                    t,
                    crate::t!("settings.general.about_dsh_rune"),
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.overlay = Overlay::About),
            ),
    );
    page.child(detail_row(
        t,
        crate::t!("settings.general.active_profile"),
        "sdk",
        false,
    ))
}

fn general_toggle_row(app: &App, t: &Theme, label: &str, ns: &'static str, enabled: bool) -> El {
    let served = app
        .settings_namespaces
        .as_deref()
        .is_some_and(|rows| crate::settings_form::general_namespace(rows, ns).is_some());
    let row_el = row().w_full().gap(8.0).child(
        text(label.to_string())
            .font(FONT_UI_MED)
            .color(t.text)
            .grow(1.0),
    );
    if !served {
        return row_el.child(
            text(crate::t!("settings.general.not_served"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    row_el.child(
        button(
            t,
            if enabled {
                crate::t!("settings.general.on")
            } else {
                crate::t!("settings.general.off")
            },
            false,
            false,
        )
        .label(format!(
            "{}: {}",
            label,
            if enabled {
                crate::t!("settings.general.on")
            } else {
                crate::t!("settings.general.off")
            }
        ))
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.set_general_pref(ns, "enabled", serde_json::json!(!enabled), tx);
        }),
    )
}

fn general_cycle_row(
    app: &App,
    t: &Theme,
    label: &str,
    ns: &'static str,
    field: &'static str,
    current: &str,
    choices: &'static [&'static str],
) -> El {
    let served = app
        .settings_namespaces
        .as_deref()
        .is_some_and(|rows| crate::settings_form::general_namespace(rows, ns).is_some());
    let row_el = row().w_full().gap(8.0).child(
        text(label.to_string())
            .font(FONT_UI_MED)
            .color(t.text)
            .grow(1.0),
    );
    if !served {
        return row_el.child(
            text(crate::t!("settings.general.not_served"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    let next = crate::settings_form::next_choice(current, choices);
    let shown = crate::i18n::setting_value_label(current);
    row_el.child(button(t, &shown, false, false).on_press(
        move |app: &mut App, tx: &mut rune::Tx| {
            app.set_general_pref(ns, field, serde_json::json!(next), tx);
        },
    ))
}

/// One per-role font row: size stepper and family cycle.
fn font_role_row(app: &App, t: &Theme, role: crate::session_state::FontRole) -> El {
    let size = app.session_state.font_size(role);
    let size_text = if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        format!("{size:.1}")
    };
    let size_label = crate::t!("settings.general.font_size", size = size_text);
    let role_label = match role {
        crate::session_state::FontRole::Text => crate::t!("settings.general.font_text"),
        crate::session_state::FontRole::Code => crate::t!("settings.general.font_code"),
        crate::session_state::FontRole::Terminal => crate::t!("settings.general.font_terminal"),
    };
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text(role_label).font(FONT_UI_MED).color(t.text).grow(1.0))
        .child(text(size_label).font(FONT_CAPTION).color(t.text_faint))
        .child(
            button(t, "-", false, false)
                .label(crate::t!(
                    "settings.general.font_size_decrease",
                    role = role_label
                ))
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.bump_font_size(role, -1.0, tx)
                }),
        )
        .child(
            button(t, "+", false, false)
                .label(crate::t!(
                    "settings.general.font_size_increase",
                    role = role_label
                ))
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.bump_font_size(role, 1.0, tx)
                }),
        )
        .child(
            button(
                t,
                match app.session_state.font_family_label(role) {
                    "Default" => crate::t!("settings.general.font_default"),
                    other => other,
                },
                false,
                false,
            )
            .on_press(move |app: &mut App, tx: &mut rune::Tx| app.cycle_font_family(role, tx)),
        )
}

fn accent_button(t: &Theme, current: u8, index: u8, color: rune::Color) -> El {
    let selected = current == index;
    rune::el()
        .size(22.0, 22.0)
        .center()
        .radius(11.0)
        .fill(color)
        .border(
            selected as u8 as f32 * 2.0 + 1.0,
            if selected { t.text } else { t.hairline_weak },
        )
        .hover(t.hover)
        .cursor(rune::Cursor::Pointer)
        .role("button")
        .label(match index {
            0 => crate::t!("settings.general.accent_default"),
            1 => crate::t!("settings.general.accent_violet"),
            2 => crate::t!("settings.general.accent_emerald"),
            _ => crate::t!("settings.general.accent_amber"),
        })
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| app.set_accent(index, tx))
}

fn scheme_key_label(scheme: ColorScheme) -> &'static str {
    match scheme {
        ColorScheme::Auto => crate::t!("settings.general.scheme_auto"),
        ColorScheme::Light => crate::t!("settings.general.scheme_light"),
        ColorScheme::Dark => crate::t!("settings.general.scheme_dark"),
    }
}

fn language_button(t: &Theme, current: &str, id: &'static str, label: &'static str) -> El {
    let active = current == id;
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
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| app.set_language(id, tx))
        .child(
            text(label)
                .font(FONT_UI)
                .color(if active { t.text } else { t.text_tertiary }),
        )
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
        .label(scheme_key_label(scheme))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.scheme = scheme;
            tx.set_color_scheme(match scheme {
                ColorScheme::Auto => rune::ColorScheme::System,
                ColorScheme::Light => rune::ColorScheme::Light,
                ColorScheme::Dark => rune::ColorScheme::Dark,
            });
        })
        .child(
            text(scheme_key_label(scheme))
                .font(FONT_UI)
                .color(if active { t.text } else { t.text_tertiary }),
        )
}

/// Settings > General read-aloud voice row, mirroring the web settings'
/// voice preference: every known voice with the configured one marked,
/// select to save via `readAloud/configure`, Listen/Stop for the sample
/// audition, and the sign-in/unavailable line while the host status gates
/// audio. Until a `readAloud/follow` status item has folded, the row shows
/// the last plan's voice with a working sample and no notice (row 121).
pub(crate) fn read_aloud_voice_row(app: &App, t: &Theme) -> El {
    let mut block = col().w_full().gap(4.0);
    if app.read_aloud.status_known {
        let notice = match app.read_aloud.status_state {
            crate::voice::read_aloud::ReadAloudStatusState::SignInRequired => {
                Some(crate::t!("settings.general.voice_sign_in_required"))
            }
            crate::voice::read_aloud::ReadAloudStatusState::Unavailable => {
                Some(crate::t!("settings.general.voice_unavailable"))
            }
            crate::voice::read_aloud::ReadAloudStatusState::Ready => None,
        };
        if let Some(notice) = notice {
            block = block.child(text(notice).font(FONT_CAPTION).color(t.text_faint).wrap());
        }
    }
    let current = app.read_aloud.current_voice().to_string();
    let mut voices = app.read_aloud.voices.clone();
    if !current.is_empty() && !voices.iter().any(|voice| voice == &current) {
        voices.insert(0, current.clone());
    }
    let auditioning = app.read_aloud.sample.is_some();
    let can_sample = !current.is_empty()
        && app.read_aloud.current_sample_rate() > 0
        && !(app.read_aloud.status_known
            && app.read_aloud.status_state
                != crate::voice::read_aloud::ReadAloudStatusState::Ready);
    let mut row_el = row().w_full().gap(8.0).center_y().child(
        text(crate::t!("timeline.read_aloud"))
            .font(FONT_UI_MED)
            .color(t.text)
            .grow(1.0),
    );
    if voices.is_empty() {
        row_el = row_el.child(
            text(current.clone())
                .font(FONT_UI)
                .color(t.text_tertiary)
                .single_line()
                .truncate(),
        );
    } else {
        for voice in &voices {
            let selected = voice == &current;
            let id = voice.clone();
            row_el = row_el.child(
                button(t, &voice_display_name(voice), false, false)
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.configure_read_aloud_voice(&id, tx)
                    })
                    .child(
                        text(if selected {
                            format!("{voice} \u{2713}")
                        } else {
                            voice_display_name(voice).to_string()
                        })
                        .font(FONT_UI)
                        .color(if selected {
                            t.text
                        } else {
                            t.text_tertiary
                        }),
                    ),
            );
        }
    }
    row_el = row_el.child(
        button(
            t,
            if auditioning {
                crate::t!("settings.general.voice_sample_stop")
            } else {
                crate::t!("settings.general.voice_sample")
            },
            false,
            !can_sample && !auditioning,
        )
        .on_press(|app: &mut App, tx: &mut rune::Tx| app.toggle_read_aloud_sample(tx)),
    );
    block = block.child(row_el);
    if app.read_aloud.configure_failed {
        block = block.child(
            text(crate::t!("notify.read_aloud.failed"))
                .font(FONT_CAPTION)
                .color(t.danger)
                .wrap(),
        );
    }
    block
}

/// Display name of one voice id; unknown ids show as written (the web
/// settings' `VOICE_NAMES` map keys the same two known ids).
fn voice_display_name(voice: &str) -> String {
    match voice {
        "stella" => crate::t!("settings.general.voice_stella").to_string(),
        "tide" => crate::t!("settings.general.voice_tide").to_string(),
        other => other.to_string(),
    }
}
