//! Composer execution-environment dropdown: hosts, a typed cwd field,
//! a minimal `listDirectories` browser, and the local-machine clear.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_kit::{Placement, Popover};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::app::environment_selection::{ENVIRONMENT_COMPOSER_ANCHOR, EnvironmentStatus};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

use super::button;

/// Mount the environment dropdown popover anchored at the mount that
/// opened it (composer chip, new-session hero, or inspector panel row).
pub(super) fn environment_menu(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let anchor = if app.environment_store.menu_anchor.is_empty() {
        ENVIRONMENT_COMPOSER_ANCHOR
    } else {
        app.environment_store.menu_anchor.as_str()
    };
    Popover::new("environment-menu")
        .anchor_key(anchor)
        .label(crate::t!("composer.environment_label"))
        .placement(Placement::TopStart)
        .width(320.0)
        .padding(4.0)
        .open(true)
        .on_close(|app: &mut App| app.close_environment_menu())
        .child(body(app, t))
        .build_overlay(t.kit(), layer);
}

fn body(app: &App, t: &Theme) -> El {
    let mut menu = col().w_full().focus_group().gap(2.0);
    menu = menu.child(
        text(crate::t!("dialogs.environment.title"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .px(8.0)
            .pt(6.0)
            .pb(2.0)
            .single_line()
            .truncate(),
    );
    // A hero-queued pick for the next session shows here too: the
    // committed selection is still empty until the first prompt lands.
    let effective = app.environment_effective_selection();
    if let Some(selection) = &effective
        && app.environment_store.pending_for_next.is_some()
    {
        let host = app
            .environment_store
            .state
            .as_ref()
            .and_then(|state| {
                state
                    .hosts
                    .iter()
                    .find(|host| host.handle == selection.host)
                    .map(|host| host.display_name.clone())
            })
            .unwrap_or_else(|| selection.host.clone());
        menu = menu.child(
            text(format!("{} · {}", host, selection.cwd))
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .px(8.0)
                .pb(2.0)
                .single_line()
                .truncate(),
        );
    }
    match app.environment_store.status {
        EnvironmentStatus::Unavailable => {
            menu = menu.child(
                text(crate::t!("dialogs.environment.unavailable"))
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .px(8.0)
                    .py(4.0)
                    .wrap(),
            );
        }
        EnvironmentStatus::Unknown | EnvironmentStatus::Loading => {
            menu = menu.child(
                text(crate::t!("dialogs.environment.loading"))
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .px(8.0)
                    .py(4.0)
                    .wrap(),
            );
        }
        EnvironmentStatus::Ready => {
            menu = hosts_section(app, t, menu);
        }
    }
    if let Some(error) = &app.environment_store.error {
        menu = menu.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .px(8.0)
                .pt(4.0)
                .wrap(),
        );
    }
    menu
}

fn hosts_section(app: &App, t: &Theme, mut menu: El) -> El {
    let Some(state) = &app.environment_store.state else {
        return menu.child(
            text(crate::t!("dialogs.environment.unavailable"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .px(8.0)
                .py(4.0)
                .wrap(),
        );
    };
    if state.hosts.is_empty()
        && state.selection.is_none()
        && app.environment_store.pending_for_next.is_none()
    {
        menu = menu.child(
            text(crate::t!("dialogs.environment.no_hosts"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .px(8.0)
                .py(4.0)
                .wrap(),
        );
        return menu;
    }
    let selected_handle = app
        .environment_store
        .selected_handle
        .clone()
        .filter(|handle| state.hosts.iter().any(|host| &host.handle == handle))
        .or_else(|| state.selection.as_ref().map(|sel| sel.host.clone()))
        .or_else(|| {
            app.environment_store
                .pending_for_next
                .as_ref()
                .filter(|pending| state.hosts.iter().any(|host| host.handle == pending.host))
                .map(|pending| pending.host.clone())
        })
        .or_else(|| state.hosts.first().map(|host| host.handle.clone()));
    for host in &state.hosts {
        let selected = selected_handle.as_deref() == Some(host.handle.as_str());
        let committed = state
            .selection
            .as_ref()
            .is_some_and(|sel| sel.host == host.handle);
        let queued_for_next = app
            .environment_store
            .pending_for_next
            .as_ref()
            .is_some_and(|pending| pending.host == host.handle);
        let handle = host.handle.clone();
        menu = menu.child(host_row(
            t,
            &host.handle,
            &host.display_name,
            committed || queued_for_next,
            selected,
            move |app: &mut App, tx: &mut Tx| {
                app.environment_store.selected_handle = Some(handle.clone());
                let start = app
                    .environment_store
                    .state
                    .as_ref()
                    .map(|s| s.start_directory.clone())
                    .unwrap_or_default();
                let cwd = if start.is_empty() {
                    "/".to_string()
                } else {
                    start
                };
                app.list_environment_directories(&handle, &cwd, tx);
            },
        ));
    }
    if let Some(handle) = selected_handle {
        menu = menu.child(separator(t)).child(cwd_section(app, t, &handle));
    }
    if state.selection.is_some()
        || app.environment_store.pending_for_next.is_some()
        || app.environment_store.pending_apply.is_some()
    {
        menu = menu.child(separator(t)).child(
            row()
                .key("environment-clear-local")
                .w_full()
                .h(32.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(RADIUS_MD)
                .fill(rune::Color::TRANSPARENT)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("dialogs.environment.use_local"))
                .focusable(true)
                .press_on_return()
                .disabled(app.environment_store.busy)
                .on_press(|app: &mut App, tx: &mut Tx| app.clear_environment_selection(tx))
                .child(rune::icon(&icons::FOLDER, 14.0).color(t.text_faint))
                .child(
                    text(crate::t!("dialogs.environment.use_local"))
                        .font(FONT_UI_MED)
                        .color(t.text),
                ),
        );
    }
    menu
}

fn cwd_section(app: &App, t: &Theme, handle: &str) -> El {
    let mut section = col().w_full().gap(4.0);
    let field = rune::text_input(&app.environment_store.cwd_draft, FONT_UI)
        .key("environment-cwd")
        .label(crate::t!("dialogs.environment.cwd_label"))
        .placeholder(
            crate::t!("dialogs.environment.cwd_placeholder"),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.environment_store.cwd_draft);
    section = section.child(field).child(
        row()
            .w_full()
            .gap(8.0)
            .px(8.0)
            .pt(2.0)
            .child(
                text(crate::t!("dialogs.environment.cwd_hint"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .grow(1.0)
                    .wrap(),
            )
            .child(up_button(app, t))
            .child(
                button(
                    t,
                    crate::t!("dialogs.environment.apply"),
                    true,
                    app.environment_store.busy,
                )
                .key("environment-apply")
                .disabled(app.environment_store.busy)
                .on_press({
                    let handle = handle.to_string();
                    move |app: &mut App, tx: &mut Tx| {
                        let cwd = app.environment_store.cwd_draft.text.clone();
                        app.select_environment(&handle, &cwd, tx);
                    }
                }),
            ),
    );
    if let Some(listing) = &app.environment_store.listing {
        section = section.child(listing_rows(app, t, listing));
    }
    section
}

/// Up affordance after a `not-a-directory` list failure: enabled only
/// when the error named a parent, disabled at the environment root, and
/// absent otherwise. Lives in the cwd section so it also appears when
/// the very first listing failed (no stale listing to host it).
fn up_button(app: &App, t: &Theme) -> El {
    match &app.environment_store.list_error_parent {
        Some(parent) => {
            let can_up = parent.is_some();
            button(t, crate::t!("dialogs.environment.up"), false, !can_up)
                .key("environment-up")
                .disabled(!can_up || app.environment_store.list_request.is_some())
                .on_press(|app: &mut App, tx: &mut Tx| app.navigate_environment_up(tx))
        }
        None => el().size(0.0, 0.0),
    }
}

fn listing_rows(
    app: &App,
    t: &Theme,
    listing: &crate::app::environment_selection::EnvironmentListing,
) -> El {
    let mut section = col().w_full().gap(2.0);
    section = section.child(crumb_row(t, listing));
    let busy = app.environment_store.list_request.is_some() || app.environment_store.busy;
    section = section.child(
        row()
            .w_full()
            .gap(8.0)
            .px(8.0)
            .pt(2.0)
            .child(
                text(listing.path.clone())
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .grow(1.0)
                    .single_line()
                    .truncate(),
            )
            .child(
                button(
                    t,
                    crate::t!("dialogs.environment.use_directory"),
                    true,
                    busy,
                )
                .key("environment-use-directory")
                .disabled(busy)
                .on_press(|app: &mut App, tx: &mut Tx| app.use_current_environment_directory(tx)),
            ),
    );
    for dir in &listing.directories {
        let path = dir.path.clone();
        let name = dir.name.clone();
        section = section.child(
            row()
                .key(format!("environment-dir-{path}"))
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(RADIUS_MD)
                .fill(rune::Color::TRANSPARENT)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(name.clone())
                .focusable(true)
                .press_on_return()
                .on_press({
                    let path = path.clone();
                    move |app: &mut App, tx: &mut Tx| {
                        app.navigate_environment_to(&path, tx);
                    }
                })
                .child(rune::icon(&icons::FOLDER, 14.0).color(t.text_faint))
                .child(
                    text(name)
                        .font(FONT_UI)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate(),
                ),
        );
    }
    if listing.truncated {
        section = section.child(
            text(crate::t!("dialogs.environment.truncated"))
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .px(8.0)
                .pt(2.0)
                .wrap(),
        );
    }
    section
}

/// Breadcrumb trail from the listing's crumbs (root to the listed level,
/// inclusive): each crumb navigates to its own path, mirroring the Web
/// browser dialog's crumb buttons. The Up affordance appears only after a
/// `not-a-directory` failure named a parent; at the root it disables.
fn crumb_row(t: &Theme, listing: &crate::app::environment_selection::EnvironmentListing) -> El {
    let mut crumbs = row().w_full().gap(4.0).px(8.0).pt(4.0).center_y();
    for crumb in &listing.crumbs {
        let path = crumb.path.clone();
        let label = crumb.name.clone();
        crumbs = crumbs.child(
            row()
                .key(format!("environment-crumb-{path}"))
                .h(24.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(RADIUS_MD)
                .fill(rune::Color::TRANSPARENT)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press({
                    let path = path.clone();
                    move |app: &mut App, tx: &mut Tx| {
                        app.navigate_environment_to(&path, tx);
                    }
                })
                .child(
                    text(label)
                        .font(FONT_CAPTION)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate(),
                ),
        );
    }
    crumbs
}

fn host_row(
    t: &Theme,
    handle: &str,
    display_name: &str,
    committed: bool,
    selected: bool,
    on_select: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    row()
        .key(format!("environment-host-{handle}"))
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if selected {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("option")
        .label(display_name.to_string())
        .checked(committed)
        .focusable(true)
        .press_on_return()
        .on_press(on_select)
        .child(rune::icon(&icons::TERMINAL, 14.0).color(t.text_faint))
        .child(
            text(display_name.to_string())
                .font(FONT_UI_MED)
                .color(t.text),
        )
        .child(el().grow(1.0))
        .child(if committed {
            rune::icon(&icons::CHECK, 14.0).color(t.accent)
        } else {
            el().size(14.0, 14.0)
        })
}

fn separator(t: &Theme) -> El {
    el().w_full().h(1.0).fill(t.hairline_weak)
}
