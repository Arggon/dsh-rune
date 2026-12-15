use rune::{Cursor, El, el, row};
use rune_theme_opencode::icons;

use crate::app::{App, SettingsTab, View, runtime_presentation};
use crate::theme::{CHIP_H, FONT_SMALL, FONT_UI_MED, HEADER_H, RADIUS_MD, Theme};

pub fn view(app: &App, t: &Theme, show_toggle: bool, narrow: bool) -> El {
    let mut left = row().min_w(0.0).grow(1.0).center_y().gap(8.0);
    if show_toggle {
        left = left.child(icon_button(
            t,
            &icons::SIDEBAR,
            crate::t!("header.show_sidebar"),
            "toggle-sidebar",
            |app| {
                app.sidebar_open = !app.sidebar_open;
            },
        ));
    }
    let title = if app.session.title.is_empty() {
        crate::t!("session.new_session").to_string()
    } else {
        app.session.title.clone()
    };
    let workspace_label = app.session.workspace_label();
    left = left
        .child(
            rune::text(title)
                .font(FONT_UI_MED)
                .color(t.text)
                .single_line()
                .truncate()
                .min_w(0.0)
                .max_w(if narrow { 190.0 } else { 380.0 }),
        )
        .child(
            rune::text("/")
                .font(FONT_SMALL)
                .color(t.text_faint)
                .max_w(10.0),
        )
        .child(
            row()
                .key("header-workspace")
                .h(CHIP_H)
                .px(10.0)
                .center_y()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!(
                    "header.workspaces_label",
                    workspace = workspace_label
                ))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.view = View::Workspaces)
                .child(
                    rune::text(workspace_label)
                        .font(FONT_SMALL)
                        .color(t.text_faint)
                        .single_line()
                        .truncate()
                        .min_w(0.0)
                        .max_w(if narrow { 88.0 } else { 240.0 }),
                ),
        )
        .child(el().grow(1.0));

    let presentation = runtime_presentation(Some(&app.phase), app.session.status, t);
    let dot = el()
        .size(7.0, 7.0)
        .radius(3.5)
        .fill(presentation.dot.unwrap_or(t.success));
    let status = rune::text(presentation.label)
        .font(FONT_SMALL)
        .color(t.text_tertiary);
    let route = app
        .session
        .route
        .as_ref()
        .map(|route| route.label())
        .unwrap_or_else(|| crate::model::session::model_label(&app.config.model));
    let chip = row()
        .key("header-route")
        .h(CHIP_H)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(crate::theme::HAIRLINE, t.hairline)
        .child(rune::icon(&icons::MODELS, 14.0).color(t.text_tertiary))
        .child(
            rune::text(route)
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .single_line()
                .truncate()
                .min_w(0.0)
                .max_w(if narrow { 74.0 } else { 180.0 }),
        );
    let settings = icon_button(
        t,
        &icons::SETTINGS_GEAR,
        crate::t!("header.settings_label"),
        "open-settings",
        |app| {
            app.open_settings(SettingsTab::General);
        },
    );
    let inspector_toggle = if narrow {
        icon_button(
            t,
            &icons::SIDEBAR,
            crate::t!("header.toggle_inspector"),
            "header-inspector-toggle",
            |app| {
                app.toggle_inspector();
            },
        )
    } else {
        rune::el()
    };
    let mut right = row()
        .center_y()
        .gap(if narrow { 6.0 } else { 10.0 })
        .child(dot);
    if !narrow {
        right = right.child(status);
    }
    let changes = app.session.review.hunk_count();
    if changes > 0 {
        right = right.child(
            row()
                .key("changes-chip")
                .h(CHIP_H)
                .px(10.0)
                .center_y()
                .gap(6.0)
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("header.review_changes_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.open_review())
                .child(rune::icon(&icons::UNIFIED, 14.0).color(t.text_tertiary))
                .child(
                    rune::text(crate::t!("header.changes_count", count = changes))
                        .font(FONT_SMALL)
                        .color(t.text_secondary),
                ),
        );
    }
    let picker_toggle = toggle_button(
        t,
        &icons::SELECT_ELEMENT,
        crate::t!("header.toggle_element_picker"),
        "element-picker-toggle",
        app.element_picker.active,
        |app| {
            app.toggle_element_picker();
        },
    );
    let right = right
        .child(chip)
        .child(inspector_toggle)
        .child(picker_toggle)
        .child(settings);
    row()
        .key("header")
        .w_full()
        .h(HEADER_H)
        .px(16.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, crate::theme::HAIRLINE, 0.0], t.hairline)
        .child(left)
        .child(right)
}

fn icon_button(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &'static str,
    key: &'static str,
    action: impl Fn(&mut App) + 'static,
) -> El {
    rune::el()
        .key(key)
        .size(CHIP_H, CHIP_H)
        .center()
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(action)
        .child(rune::icon(icon, 16.0).color(t.text_tertiary))
}

fn toggle_button(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &'static str,
    key: &'static str,
    active: bool,
    action: impl Fn(&mut App) + 'static,
) -> El {
    rune::el()
        .key(key)
        .size(CHIP_H, CHIP_H)
        .center()
        .radius(RADIUS_MD)
        .fill(if active {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(action)
        .child(rune::icon(icon, 16.0).color(if active { t.text } else { t.text_tertiary }))
}
