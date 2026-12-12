//! Bundle detail inside Extensions > Installed.
//!
//! Shows the reported bundle row (live by name, so an install refresh
//! flips its state), its composed-profile member plugins, and the
//! primary install/select action. Core bundles show their state and
//! members with no action.

use rune::{Cursor, El, col, el, row, text};

use crate::app::App;
use crate::dsh_state::PluginState;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_H2, FONT_SMALL, Theme};
use crate::ui::dialogs::button;
use crate::ui::panel;

pub(super) fn view(app: &App, t: &Theme) -> El {
    let Some(detail) = &app.extensions_bundle else {
        return el();
    };
    let bundle = app.live_bundle(detail);
    let kind = crate::app::bundles::bundle_kind(&bundle);
    let busy = app.bundle_busy.as_deref() == Some(bundle.name.as_str());
    let mut page = col().w_full().gap(12.0);
    page = page.child(row().w_full().child(
        button(t, crate::t!("extensions.detail.back"), false, false).on_press(|app: &mut App| {
            app.close_bundle_detail();
        }),
    ));
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(super::detail::initial_box(t, &bundle.name))
            .child(
                text(bundle.name.clone())
                    .font(FONT_H2)
                    .color(t.text)
                    .single_line()
                    .truncate(),
            )
            .child(
                text(bundle.version.clone().unwrap_or_default())
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            )
            .child(if bundle.optional {
                panel::badge(t, crate::t!("extensions.installed.optional"), t.text_faint)
            } else {
                el()
            })
            .child(if kind == crate::app::bundles::BundleKind::Core {
                panel::badge(t, crate::t!("extensions.installed.core"), t.text_faint)
            } else {
                el()
            }),
    );
    let (state_label, color) = if bundle.installed {
        (
            crate::t!("extensions.installed.installed"),
            if bundle.enabled {
                t.success
            } else {
                t.text_faint
            },
        )
    } else {
        (
            crate::t!("extensions.installed.not_installed"),
            t.text_faint,
        )
    };
    page = page.child(
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(el().size(6.0, 6.0).radius(3.0).fill(color))
            .child(text(state_label).font(FONT_CAPTION).color(color)),
    );
    if let Some(description) = &bundle.description
        && !description.is_empty()
    {
        page = page.child(
            text(description.clone())
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    }
    if let Some(error) = &app.bundle_error {
        page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    let action = crate::app::bundles::bundle_action(&bundle);
    let action_label = match action {
        crate::app::bundles::BundleAction::None => "",
        crate::app::bundles::BundleAction::Toggle { enabled: true } => {
            crate::t!("extensions.installed.enable_bundle_label")
        }
        crate::app::bundles::BundleAction::Toggle { enabled: false } => {
            crate::t!("extensions.installed.disable_bundle_label")
        }
        crate::app::bundles::BundleAction::InstallDialog => {
            crate::t!("extensions.bundle_detail.install_label")
        }
    };
    if !action_label.is_empty() || bundle.removable {
        let install_name = bundle.name.clone();
        let remove_name = bundle.name.clone();
        let mut actions = row().w_full().gap(8.0);
        if !action_label.is_empty() {
            actions = actions.child(
                button(
                    t,
                    if busy {
                        crate::t!("dialogs.install_plugin.working")
                    } else {
                        action_label
                    },
                    true,
                    busy,
                )
                .disabled(busy)
                .on_press(move |app: &mut App| {
                    app.install_bundle(&install_name);
                }),
            );
        }
        if bundle.removable {
            actions = actions.child(
                button(
                    t,
                    crate::t!("dialogs.install_plugin.remove_button"),
                    false,
                    false,
                )
                .on_press(move |app: &mut App| {
                    app.open_bundle_remove_dialog(&remove_name);
                }),
            );
        }
        page = page.child(actions);
    }
    if kind == crate::app::bundles::BundleKind::Core {
        page = page.child(
            text(crate::t!("extensions.bundle_detail.core_note"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    }
    page = page.child(panel::group_label(
        t,
        crate::t!("extensions.bundle_detail.members"),
    ));
    let members: Vec<&crate::dsh_state::PluginRow> = match &app.profile {
        Some(profile) => crate::app::bundles::bundle_members(profile, &bundle.name),
        None => Vec::new(),
    };
    if members.is_empty() {
        page = page.child(
            text(crate::t!("extensions.bundle_detail.members_unavailable"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    } else {
        let mut list = col().w_full().gap(4.0);
        for member in members {
            list = list.child(member_row(t, member));
        }
        page = page.child(list);
    }
    page
}

fn member_row(t: &Theme, member: &crate::dsh_state::PluginRow) -> El {
    let (label, color) = match member.state {
        PluginState::Enabled => (crate::t!("extensions.state.enabled"), t.success),
        PluginState::Disabled => (crate::t!("extensions.state.disabled"), t.text_faint),
        PluginState::Conditional => (crate::t!("extensions.state.conditional"), t.warning),
    };
    let id = member.id.clone();
    let package = member.package.clone();
    let configure_id = member.id.clone();
    let configure_package = member.package.clone();
    row()
        .key(format!("bundle-member-{}", member.id))
        .w_full()
        .min_h(38.0)
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(member.package.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.open_plugin_config(&id, &package);
        })
        .child(super::detail::initial_box(t, &member.id))
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(1.0)
                .grow(1.0)
                .child(
                    text(member.package.clone())
                        .font(FONT_CODE)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(member.id.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
        .child(el().size(6.0, 6.0).radius(3.0).fill(color))
        .child(text(label).font(FONT_CAPTION).color(color))
        .child(
            rune::el()
                .key(format!("bundle-member-configure-{}", member.id))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.installed.configure_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    app.open_plugin_config(&configure_id, &configure_package);
                })
                .child(
                    text(crate::t!("extensions.installed.configure"))
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        )
}
