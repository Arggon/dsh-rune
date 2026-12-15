use crate::app::App;
use crate::theme::{CTRL_H, FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::{button, field_row};
use rune::{El, col, el, row, text};

use super::shared::detail_row;

pub(super) fn settings_runtime(app: &App, t: &Theme) -> El {
    let phase = match &app.phase {
        crate::app::RuntimePhase::Idle => crate::t!("settings.runtime.phase_idle"),
        crate::app::RuntimePhase::Starting => crate::t!("settings.runtime.phase_starting"),
        crate::app::RuntimePhase::Ready => crate::t!("settings.runtime.phase_ready"),
        crate::app::RuntimePhase::Failed { .. } => crate::t!("settings.runtime.phase_failed"),
    };
    let mut page = col()
        .w_full()
        .gap(6.0)
        .child(detail_row(
            t,
            crate::t!("settings.runtime.phase"),
            phase,
            false,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.version"),
            env!("CARGO_PKG_VERSION"),
            false,
        ))
        .child(connection_section(app, t))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.provider"),
            &app.config.provider,
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.model"),
            &app.config.model,
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.effort"),
            app.config
                .effort
                .as_deref()
                .unwrap_or(crate::t!("settings.runtime.effort_default")),
            false,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.repository"),
            &app.config.repo_root.display().to_string(),
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.dsh_home"),
            &crate::history::home()
                .map(|home| home.display().to_string())
                .unwrap_or_default(),
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.sdk_profile"),
            &app.config
                .repo_root
                .join(crate::runtime::launch::RUNE_PATCH)
                .display()
                .to_string(),
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("settings.runtime.browser_engine"),
            if app.browser.is_some() {
                crate::t!("settings.runtime.browser_embedded")
            } else {
                crate::t!("settings.runtime.browser_not_opened")
            },
            false,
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
    page = page.child(stderr_section(app, t));
    let update_text = match &app.update_check {
        Some((local, latest)) if local == latest => {
            crate::t!("settings.runtime.update_uptodate_at", version = local)
        }
        Some((local, latest)) => crate::t!(
            "settings.runtime.update_local_registry",
            local = local,
            latest = latest
        ),
        None => crate::t!("settings.runtime.update_not_checked").to_string(),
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
                    .child(
                        text(crate::t!("settings.runtime.update_check_heading"))
                            .font(FONT_UI_MED)
                            .color(t.text),
                    )
                    .child(text(update_text).font(FONT_CAPTION).color(t.text_faint)),
            )
            .child(
                button(
                    t,
                    if app.update_busy {
                        crate::t!("settings.runtime.update_checking")
                    } else {
                        crate::t!("settings.runtime.update_check_button")
                    },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.check_update()),
            ),
    );
    if let Some(error) = &app.update_error {
        page = page.child(text(error.clone()).font(FONT_CAPTION).color(t.danger));
    }
    page = page.child(binary_update_section(app, t));
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(crate::t!("settings.runtime.diagnostics"))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(t, crate::t!("settings.runtime.copy_stderr"), false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.copy_stderr(tx)),
            )
            .child(
                button(t, crate::t!("settings.runtime.copy_report"), false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.copy_diagnostics(tx)),
            ),
    );
    page.child(
        text(crate::t!("settings.runtime.about_rune"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}

fn connection_section(app: &App, t: &Theme) -> El {
    let connection = app
        .remote_status
        .clone()
        .unwrap_or_else(|| crate::t!("settings.runtime.local_runtime").to_string());
    let mut section = col()
        .w_full()
        .gap(4.0)
        .child(
            text(crate::t!("settings.runtime.remote_host"))
                .font(FONT_UI_MED)
                .color(t.text),
        )
        .child(detail_row(
            t,
            crate::t!("settings.runtime.connection"),
            &connection,
            false,
        ));
    if app.remote_env_override {
        section = section.child(
            text(crate::t!("settings.runtime.remote_env_note"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    if let Some(error) = &app.remote_doc_error {
        section = section.child(
            text(crate::t!(
                "settings.runtime.profile_store_error",
                error = error
            ))
            .font(FONT_CAPTION)
            .color(t.danger),
        );
    }
    for profile in &app.remote_doc.profiles {
        let active = app.remote_doc.active_id.as_deref() == Some(profile.id.as_str());
        let label = if active {
            crate::t!(
                "settings.runtime.profile_active_label",
                name = profile.name,
                origin = profile.origin
            )
        } else {
            crate::t!(
                "settings.runtime.profile_label",
                name = profile.name,
                origin = profile.origin
            )
        };
        let id = profile.id.clone();
        let mut profile_row = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(text(label).font(FONT_SMALL).color(t.text).grow(1.0));
        if !active {
            let set_id = id.clone();
            profile_row = profile_row.child(
                button(t, crate::t!("settings.runtime.set_active"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| app.set_active_remote(&set_id, tx),
                ),
            );
        }
        profile_row = profile_row.child(
            button(
                t,
                crate::t!("settings.runtime.remove_profile"),
                false,
                false,
            )
            .on_press(move |app: &mut App, tx: &mut rune::Tx| app.remove_remote(&id, tx)),
        );
        section = section.child(profile_row);
    }
    section = section.child(
        text(crate::t!("settings.runtime.pair_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
    );
    section = section.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(crate::t!("settings.runtime.host_url"))
                    .font(FONT_SMALL)
                    .color(t.text_secondary),
            )
            .child(field_row(
                t,
                rune::text_input(&app.remote_url_draft, FONT_SMALL)
                    .key("remote-url")
                    .label(crate::t!("settings.runtime.host_url"))
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .h(CTRL_H)
                    .grow(1.0)
                    .on_edit(|app: &mut App| &mut app.remote_url_draft),
            ))
            .child(
                button(t, crate::t!("settings.runtime.add_profile"), false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.add_remote_profile(tx)),
            ),
    );
    section.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                button(t, crate::t!("settings.runtime.repair_active"), false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.repair_remote_profile(tx)),
            )
            .child(
                button(t, crate::t!("settings.runtime.disconnect"), false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.disconnect_remote(tx)),
            )
            .child(
                text(crate::t!("settings.runtime.switching_restarts"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .grow(1.0),
            ),
    )
}
fn stderr_section(app: &App, t: &Theme) -> El {
    let mut section = col().w_full().gap(4.0).child(
        text(crate::t!("settings.runtime.stderr"))
            .font(FONT_UI_MED)
            .color(t.text),
    );
    let body = if app.stderr_tail.is_empty() {
        crate::t!("settings.runtime.empty_stderr").to_string()
    } else {
        crate::diagnostics::redact(&app.stderr_tail)
    };
    section = section.child(
        el()
            .w_full()
            .padding(10.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(crate::theme::HAIRLINE, t.hairline)
            .child(
                text(body)
                    .font(crate::theme::FONT_CODE)
                    .color(t.text_secondary)
                    .wrap(),
            ),
    );
    section.child(
        text(crate::t!("settings.runtime.diagnostics_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
    )
}

fn binary_update_section(app: &App, t: &Theme) -> El {
    let client = &app.update_client;
    let mut section = col().w_full().gap(4.0).child(
        text(crate::t!("settings.runtime.update_title"))
            .font(FONT_UI_MED)
            .color(t.text),
    );
    section = section.child(detail_row(
        t,
        crate::t!("settings.runtime.update_current"),
        env!("CARGO_PKG_VERSION"),
        false,
    ));
    section = section.child(detail_row(
        t,
        crate::t!("settings.runtime.update_channel"),
        &client.channel,
        false,
    ));
    match &client.state {
        crate::update_client::UpdateState::NotConfigured => {
            section = section.child(
                text(crate::t!("settings.runtime.update_not_configured"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .wrap(),
            );
        }
        crate::update_client::UpdateState::Idle | crate::update_client::UpdateState::Checked => {
            section = section.child(
                text(crate::t!("settings.runtime.update_uptodate"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            );
        }
        crate::update_client::UpdateState::Available { version, size } => {
            section = section.child(
                text(crate::t!(
                    "settings.runtime.update_available_detail",
                    label = crate::t!("settings.runtime.update_available"),
                    version = version,
                    size = size
                ))
                .font(FONT_CAPTION)
                .color(t.text),
            );
            section = section.child(
                button(t, crate::t!("settings.runtime.update_install"), true, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.install_available_update(tx)),
            );
        }
        crate::update_client::UpdateState::Downloading { fetched, total } => {
            section = section.child(
                text(crate::t!(
                    "settings.runtime.update_progress_detail",
                    label = crate::t!("settings.runtime.update_downloading"),
                    fetched = fetched,
                    total = total
                ))
                .font(FONT_CAPTION)
                .color(t.text),
            );
        }
        crate::update_client::UpdateState::Ready { version } => {
            section = section.child(
                text(crate::t!(
                    "settings.runtime.update_ready_detail",
                    label = crate::t!("settings.runtime.update_ready_restart"),
                    version = version
                ))
                .font(FONT_CAPTION)
                .color(t.text),
            );
        }
        crate::update_client::UpdateState::Mandatory { minimum } => {
            section = section.child(
                text(crate::t!(
                    "settings.runtime.update_mandatory_detail",
                    label = crate::t!("settings.runtime.update_mandatory"),
                    minimum = minimum
                ))
                .font(FONT_CAPTION)
                .color(t.danger)
                .wrap(),
            );
            section = section.child(
                button(t, crate::t!("settings.runtime.update_install"), true, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.install_available_update(tx)),
            );
        }
        crate::update_client::UpdateState::Failed { message } => {
            section = section.child(
                text(crate::t!("settings.runtime.update_failed"))
                    .font(FONT_CAPTION)
                    .color(t.danger),
            );
            section = section.child(
                text(message.clone())
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .wrap(),
            );
        }
    }
    if !client.origin.is_empty() {
        section = section.child(
            button(
                t,
                crate::t!("settings.runtime.update_check_binary"),
                false,
                false,
            )
            .on_press(|app: &mut App| app.check_binary_update()),
        );
    }
    section
}
