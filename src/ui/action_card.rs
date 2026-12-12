//! Action-card rendering: plugin recommendations with catalog details and
//! personalized-page cards with placement controls. Pure view code over
//! App state; card actions dispatch through App methods.

use rune::{El, col, row, text};
use serde_json::{Value, json};

use crate::action_card::ActionCard;
use crate::app::{App, ExtensionsTab};
use crate::host_state::RecommendationDetails;
use crate::model::session::CardDecision;
use crate::remote_profile::validate_origin;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;

/// Placement slots a personalized page card offers (wire value, label).
fn page_slots() -> [(&'static str, &'static str); 4] {
    [
        ("sidebar-right", crate::t!("action_card.slot_sidebar_right")),
        ("page", crate::t!("action_card.slot_page")),
        ("sidebar-left", crate::t!("action_card.slot_sidebar_left")),
        ("custom", crate::t!("action_card.slot_custom")),
    ]
}

/// Browser-pane target for an installed personalized page: the serving
/// Host's Web UI at the active remote origin root. The create result
/// carries application status only (no per-page path), so the origin root
/// is the target. Re-validates defensively; `None` in local mode or for a
/// malformed origin, so an arbitrary stored string is never opened.
pub(crate) fn page_view_url(origin: Option<&str>) -> Option<String> {
    let origin = validate_origin(origin?).ok()?;
    Some(format!("{origin}/"))
}

/// Human copy for one recorded card phase, with its failure code when present.
pub(crate) fn phase_copy(phase: &str, error: Option<&str>) -> String {
    match phase {
        "enabled" => crate::t!("extensions.state.enabled").to_string(),
        "already-enabled" => crate::t!("action_card.phase_already_enabled").to_string(),
        "failed" => error.map_or_else(
            || crate::t!("action_card.phase_failed").to_string(),
            |code| crate::t!("action_card.phase_failed_code", code = code),
        ),
        "unconfirmed" => crate::t!("action_card.phase_unconfirmed").to_string(),
        "dismissed" => crate::t!("action_card.phase_dismissed").to_string(),
        "creating" => crate::t!("action_card.phase_creating").to_string(),
        "installing" => crate::t!("action_card.phase_installing").to_string(),
        "cancelled" => crate::t!("action_card.phase_cancelled").to_string(),
        "installed" | "kept" => crate::t!("extensions.connectors.installed").to_string(),
        "removed" => crate::t!("action_card.phase_removed").to_string(),
        "interrupted" => crate::t!("action_card.phase_interrupted").to_string(),
        other => other.to_string(),
    }
}

/// Placement payload for create/dismiss on a personalized-page card.
/// A custom choice keeps the fallback slot and adds the trimmed custom text.
pub(crate) fn page_payload(chosen: &str, fallback_slot: &str, custom_text: &str) -> Value {
    if chosen == "custom" {
        let custom = custom_text.trim();
        if custom.is_empty() {
            return json!({"slot": fallback_slot});
        }
        return json!({"slot": fallback_slot, "customLocation": custom});
    }
    json!({"slot": chosen})
}

fn slot_label(slot: &str) -> &'static str {
    page_slots()
        .iter()
        .find(|(wire, _)| *wire == slot)
        .map_or(crate::t!("action_card.slot_page"), |(_, label)| label)
}

fn detail_string(card: &ActionCard, key: &str) -> Option<String> {
    card.details
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Render one action card under its assistant message.
pub(crate) fn render(
    app: &App,
    t: &Theme,
    card: &ActionCard,
    card_id: &str,
    decision: Option<&CardDecision>,
) -> El {
    if !app.action_cards_enabled() {
        // Host still projects a written card block, but offers no actions.
        return shell(t, &card.title, &card.brief);
    }
    match card.action.as_str() {
        "create_personalized_page" => page_card(app, t, card, card_id, decision),
        _ => plugin_card(app, t, card, card_id, decision),
    }
}

fn shell(t: &Theme, title: &str, brief: &str) -> El {
    col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .child(text(title.to_string()).font(FONT_UI_MED).color(t.text))
        .child(
            text(brief.to_string())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        )
}

fn phase_row(t: &Theme, decision: &CardDecision, settled: bool) -> El {
    let mut out = row().w_full().gap(6.0);
    out = out.child(
        text(phase_copy(&decision.phase, decision.error.as_deref()))
            .font(FONT_CAPTION)
            .color(if settled { t.success } else { t.danger }),
    );
    if !decision.pending_builds.is_empty() {
        out = out.child(
            text(crate::t!(
                "action_card.pending_scripts",
                scripts = decision.pending_builds.join(", ")
            ))
            .font(FONT_CAPTION)
            .color(t.warning),
        );
    }
    out
}

fn plugin_card(
    app: &App,
    t: &Theme,
    card: &ActionCard,
    card_id: &str,
    decision: Option<&CardDecision>,
) -> El {
    let described = app.card_details.get(card_id);
    let (title, brief) = match described {
        Some(RecommendationDetails::Available {
            title, description, ..
        })
        | Some(RecommendationDetails::Installable { title, description }) => {
            (title.clone(), description.clone())
        }
        _ => (card.title.clone(), card.brief.clone()),
    };
    let mut body = shell(t, &title, &brief);
    let settled = decision.is_some_and(|d| !matches!(d.phase.as_str(), "failed" | "unconfirmed"));
    if let Some(decision) = decision {
        body = body.child(phase_row(t, decision, settled));
    }
    if let Some(RecommendationDetails::Refused { reason }) = described {
        body = body.child(
            text(crate::t!(
                "action_card.catalog_unavailable",
                reason = reason
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint),
        );
    }
    if settled {
        return body;
    }
    let package = detail_string(card, "name");
    let connect = match described {
        Some(RecommendationDetails::Installable { .. }) => package.clone(),
        Some(RecommendationDetails::Available {
            connector: true,
            enabled: false,
            ..
        }) => package.clone(),
        _ => None,
    };
    let mut actions = row().w_full().justify_end().gap(6.0);
    let failed = decision.is_some_and(|d| d.phase == "failed");
    let pending = decision.is_some_and(|d| !d.pending_builds.is_empty());
    if card.action == "enable_official_plugin" && failed && pending {
        let id = card_id.to_string();
        actions = actions.child(
            button(t, crate::t!("action_card.approve_install"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| app.act_action_card(&id, "approve", tx),
            ),
        );
    }
    if card.action == "enable_official_plugin" {
        if let Some(name) = connect {
            let installed = app.sdk_bundles.as_ref().is_some_and(|bundles| {
                bundles
                    .iter()
                    .any(|bundle| bundle.name == name && bundle.installed)
            });
            actions = actions.child(
                button(t, crate::t!("action_card.connect"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        if installed {
                            app.toggle_bundle(&name, true);
                        } else {
                            app.install_market_entry(&name, tx);
                        }
                    },
                ),
            );
        } else {
            let id = card_id.to_string();
            actions = actions.child(
                button(
                    t,
                    crate::t!("extensions.installed.enable_label"),
                    false,
                    false,
                )
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.act_action_card(&id, "enable", tx)
                }),
            );
        }
        if matches!(
            described,
            Some(RecommendationDetails::Available {
                connector: true,
                ..
            })
        ) {
            actions = actions.child(
                button(t, crate::t!("action_card.view_in_extensions"), false, false)
                    .on_press(move |app: &mut App| app.open_extensions(ExtensionsTab::Connectors)),
            );
        }
    }
    let id = card_id.to_string();
    actions = actions.child(
        button(t, crate::t!("action_card.dismiss"), false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| app.act_action_card(&id, "dismiss", tx),
        ),
    );
    body.child(actions)
}

fn page_card(
    app: &App,
    t: &Theme,
    card: &ActionCard,
    card_id: &str,
    decision: Option<&CardDecision>,
) -> El {
    let detail_slot = detail_string(card, "slot").unwrap_or_else(|| "page".to_string());
    let mut body = shell(t, &card.title, &card.brief);
    if let Some(initial) = detail_string(card, "initialContent") {
        body = body.child(
            text(initial)
                .font(FONT_SMALL)
                .color(t.text_tertiary)
                .max_lines(2)
                .wrap(),
        );
    }
    let settled = decision.is_some_and(|d| !matches!(d.phase.as_str(), "failed" | "unconfirmed"));
    if let Some(decision) = decision {
        body = body.child(phase_row(t, decision, settled));
    }
    let offer = decision.is_none_or(|d| {
        matches!(
            d.phase.as_str(),
            "cancelled" | "failed" | "interrupted" | "unconfirmed"
        )
    });
    if !offer {
        let placement = decision
            .and_then(|d| d.custom_location.clone())
            .unwrap_or_else(|| {
                slot_label(
                    decision
                        .and_then(|d| d.slot.as_deref())
                        .unwrap_or(&detail_slot),
                )
                .to_string()
            });
        body = body.child(
            text(crate::t!(
                "action_card.location_value",
                placement = placement
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint),
        );
        if let Some(bundle) = decision.and_then(|d| d.bundle_name.as_deref()) {
            body = body.child(
                text(crate::t!("action_card.bundle_value", bundle = bundle))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            );
        }
        let phase = decision.map_or("", |d| d.phase.as_str());
        let mut actions = row().w_full().justify_end().gap(6.0);
        if phase == "creating" {
            let id = card_id.to_string();
            actions = actions.child(
                button(t, crate::t!("action_card.cancel_creation"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.act_action_card_payload(&id, "cancel", None, tx)
                    },
                ),
            );
        }
        if matches!(phase, "installed" | "kept") {
            actions = actions.child(
                button(t, crate::t!("action_card.view_page"), false, false)
                    .key("action-card-view-page")
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| app.view_installed_page(tx)),
            );
            let id = card_id.to_string();
            actions = actions.child(
                button(t, crate::t!("action_card.undo"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.act_action_card_payload(&id, "undo", None, tx)
                    },
                ),
            );
        }
        if phase == "removed" {
            let id = card_id.to_string();
            actions = actions.child(
                button(t, crate::t!("action_card.restore"), true, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.act_action_card_payload(&id, "restore", None, tx)
                    },
                ),
            );
        }
        body = body.child(actions);
        return body;
    }
    let fallback = decision
        .and_then(|d| d.slot.clone())
        .unwrap_or_else(|| detail_slot.clone());
    let chosen = app
        .page_card_slots
        .get(card_id)
        .cloned()
        .unwrap_or_else(|| fallback.clone());
    body = body.child(
        text(crate::t!("action_card.location"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    let mut slots = row().w_full().gap(6.0).wrap();
    for (wire, label) in page_slots() {
        let wire_s = (*wire).to_string();
        let id_s = card_id.to_string();
        let active = chosen == *wire;
        slots = slots.child(
            button(t, label, active, false).on_press(move |app: &mut App| {
                app.page_card_slots.insert(id_s.clone(), wire_s.clone());
            }),
        );
    }
    body = body.child(slots);
    if chosen == "custom" {
        body = body.child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(crate::t!("action_card.custom_placement"))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(
                    rune::text_input(&app.page_custom_location, FONT_SMALL)
                        .key("page-custom-location")
                        .label(crate::t!("action_card.custom_placement"))
                        .placeholder(crate::t!("action_card.custom_placeholder"), t.text_faint)
                        .color(t.text)
                        .caret(t.accent, t.selected)
                        .padding(0.0)
                        .w_full()
                        .on_edit(|app: &mut App| &mut app.page_custom_location),
                ),
        );
    }
    let custom_text = app.page_custom_location.text.clone();
    let payload = page_payload(&chosen, &fallback, &custom_text);
    let create_disabled = chosen == "custom" && custom_text.trim().is_empty();
    let create_label = if decision.is_none() {
        crate::t!("action_card.create_page")
    } else {
        crate::t!("action_card.retry_creation")
    };
    let mut actions = row().w_full().justify_end().gap(6.0);
    let dismiss_payload = payload.clone();
    let id = card_id.to_string();
    actions = actions.child(
        button(t, crate::t!("action_card.dismiss"), false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.act_action_card_payload(&id, "dismiss", Some(dismiss_payload.clone()), tx)
            },
        ),
    );
    let id = card_id.to_string();
    actions = actions.child(button(t, create_label, true, create_disabled).on_press(
        move |app: &mut App, tx: &mut rune::Tx| {
            app.act_action_card_payload(&id, "create", Some(payload.clone()), tx)
        },
    ));
    body.child(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_copy_covers_card_phases() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        assert_eq!(phase_copy("enabled", None), "Enabled");
        assert_eq!(phase_copy("already-enabled", None), "Already enabled");
        assert_eq!(
            phase_copy("failed", Some("install-failed")),
            "Failed · install-failed"
        );
        assert_eq!(phase_copy("failed", None), "Failed");
        assert_eq!(phase_copy("unconfirmed", None), "Unconfirmed - retry");
        assert_eq!(phase_copy("creating", None), "Creating…");
        assert_eq!(phase_copy("installed", None), "Installed");
        assert_eq!(phase_copy("removed", None), "Removed");
        assert_eq!(phase_copy("mystery", None), "mystery");
        crate::i18n::set_locale("");
    }

    #[test]
    fn page_payload_shapes() {
        assert_eq!(page_payload("page", "page", ""), json!({"slot": "page"}));
        assert_eq!(
            page_payload("sidebar-left", "page", "ignored"),
            json!({"slot": "sidebar-left"})
        );
        assert_eq!(
            page_payload("custom", "page", "  in the header  "),
            json!({"slot": "page", "customLocation": "in the header"})
        );
        assert_eq!(
            page_payload("custom", "sidebar-right", "  "),
            json!({"slot": "sidebar-right"})
        );
    }

    #[test]
    fn page_view_url_accepts_valid_origins_and_appends_root_slash() {
        assert_eq!(
            page_view_url(Some("http://127.0.0.1:8787")),
            Some("http://127.0.0.1:8787/".to_string())
        );
        assert_eq!(
            page_view_url(Some("http://127.0.0.2:8787/")),
            Some("http://127.0.0.2:8787/".to_string())
        );
        assert_eq!(
            page_view_url(Some("https://HOST.example:8443")),
            Some("https://host.example:8443/".to_string())
        );
        assert_eq!(
            page_view_url(Some("wss://host.example")),
            Some("https://host.example/".to_string())
        );
    }

    #[test]
    fn page_view_url_rejects_missing_or_malformed_origins() {
        assert_eq!(page_view_url(None), None);
        assert_eq!(page_view_url(Some("")), None);
        assert_eq!(page_view_url(Some("http://127.0.0.1:8/app")), None);
        assert_eq!(page_view_url(Some("http://user@127.0.0.1:8")), None);
        assert_eq!(page_view_url(Some("http://192.168.1.20:8787")), None);
        assert_eq!(page_view_url(Some("ftp://127.0.0.1")), None);
        assert_eq!(page_view_url(Some("127.0.0.1:8787")), None);
    }

    fn remote_app(origin: &str) -> App {
        let mut app = App::default();
        app.remote_doc
            .profiles
            .push(crate::remote_profile::RemoteProfile {
                id: "p1".to_string(),
                name: "host".to_string(),
                origin: origin.to_string(),
                cookie_pair: "rune_session=x".to_string(),
            });
        app.remote_doc.active_id = Some("p1".to_string());
        app.remote_origin = Some(origin.to_string());
        app
    }

    #[test]
    fn view_installed_page_opens_remote_origin_in_browser_pane() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = remote_app("http://127.0.0.1:8787");
        let mut tx = rune::Tx::default();
        app.view_installed_page(&mut tx);
        assert_eq!(app.view, crate::app::View::Browser);
        assert_eq!(app.browser_url.text, "http://127.0.0.1:8787/");
        let host = app.browser.as_ref().expect("browser host created");
        assert_eq!(host.tabs().len(), 1);
        assert_eq!(host.tabs()[0].url, "http://127.0.0.1:8787/");
        assert!(app.toast.is_none(), "no unavailable notice in remote mode");
        crate::i18n::set_locale("");
    }

    #[test]
    fn view_installed_page_in_local_mode_notifies_typed_unavailable() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = App::default();
        assert_eq!(app.remote_origin(), None);
        let mut tx = rune::Tx::default();
        app.view_installed_page(&mut tx);
        assert_eq!(app.view, crate::app::View::Session);
        assert!(app.browser.is_none(), "local mode never fabricates a URL");
        let (message, _) = app.toast.as_ref().expect("typed notice shown");
        assert_eq!(
            message,
            "Pages open in the Host Web UI, which needs a remote connection"
        );
        crate::i18n::set_locale("");
    }

    #[test]
    fn remote_origin_accessor_rejects_stale_attached_origin() {
        let mut app = remote_app("http://127.0.0.1:8787");
        assert_eq!(app.remote_origin(), Some("http://127.0.0.1:8787"));
        // Disconnect/switch clears the active marker before the restart
        // lands: the attached origin alone must not read as remote.
        app.remote_doc.active_id = None;
        assert_eq!(app.remote_origin(), None);
        let mut app = remote_app("http://127.0.0.1:8787");
        app.remote_doc.profiles[0].origin = "https://other.example".to_string();
        assert_eq!(app.remote_origin(), None);
    }

    #[test]
    fn installed_page_card_renders_without_panicking() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let app = App::default();
        let t = Theme::new(true);
        let card = ActionCard {
            action: "create_personalized_page".to_string(),
            title: "Page".to_string(),
            brief: "A page".to_string(),
            details: json!({"slot": "page"}),
        };
        let decision = CardDecision {
            phase: "installed".to_string(),
            ..CardDecision::default()
        };
        // Rendering the installed branch (View page beside Undo) must not
        // panic; the press behavior itself is covered by the
        // view_installed_page tests above.
        let _el = render(&app, &t, &card, "c1", Some(&decision));
        crate::i18n::set_locale("");
    }
}
