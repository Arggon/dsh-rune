//! Session header inside the content card.

use rune::{Cursor, El, el, row};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay, RuntimePhase, SettingsTab};
use crate::model::RunStatus;
use crate::theme::{FONT_SMALL, FONT_UI_MED, HEADER_H, Theme};

/// Header band: title, workspace, route, and status.
pub fn view(app: &App, t: &Theme, show_toggle: bool, narrow: bool) -> El {
    let mut left = row().min_w(0.0).center_y().gap(8.0);
    if show_toggle {
        left = left.child(icon_button(t, &icons::SIDEBAR, "Show sidebar", "toggle-sidebar", |app| {
            app.sidebar_open = !app.sidebar_open;
        }));
    }
    let title = if app.session.title.is_empty() {
        "New session".to_string()
    } else {
        app.session.title.clone()
    };
    left = left
        .child(
            rune::text(title)
                .font(FONT_UI_MED)
                .color(t.text)
                .single_line()
                .truncate()
                .max_w(if narrow { 190.0 } else { 380.0 }),
        )
        .child(rune::text("/").font(FONT_SMALL).color(t.text_faint).max_w(10.0))
        .child(
            rune::text(app.session.workspace_label())
                .font(FONT_SMALL)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .max_w(if narrow { 88.0 } else { 240.0 }),
        )
        .child(el().grow(1.0));

    let dot = el()
        .size(7.0, 7.0)
        .radius(3.5)
        .fill(match (&app.phase, app.session.status) {
            (RuntimePhase::Failed { .. }, _) => t.danger,
            (_, RunStatus::Running) => t.accent,
            (RuntimePhase::Starting, _) => t.warning,
            _ => t.success,
        });
    let status = rune::text(match (&app.phase, app.session.status) {
        (RuntimePhase::Failed { .. }, _) => "Offline",
        (RuntimePhase::Starting, _) => "Starting",
        (RuntimePhase::Idle, _) => "Preview",
        (_, RunStatus::Running) => "Working",
        _ => "Ready",
    })
    .font(FONT_SMALL)
    .color(t.text_tertiary);
    let route = app
        .session
        .route
        .as_ref()
        .map(|route| route.label())
        .unwrap_or_else(|| crate::model::session::model_label(&app.config.model));
    let chip = row()
        .key("model-chip")
        .h(26.0)
        .px(8.0)
        .center_y()
        .gap(6.0)
        .radius(6.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label("Choose model")
        .on_press(|app: &mut App| app.overlay = Overlay::Model)
        .child(rune::icon(&icons::MODELS, 14.0).color(t.text_tertiary))
        .child(
            rune::text(route)
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .single_line()
                .truncate()
                .max_w(if narrow { 74.0 } else { 180.0 }),
        )
        .child(rune::icon(&icons::CHEVRON_DOWN, 12.0).color(t.text_faint));
    let settings = icon_button(t, &icons::SETTINGS_GEAR, "Settings", "open-settings", |app| {
        app.open_settings(SettingsTab::General);
    });
    let mut right = row().center_y().gap(if narrow { 6.0 } else { 10.0 }).child(dot);
    if !narrow {
        right = right.child(status);
    }
    let changes = app.session.review.hunk_count();
    if changes > 0 {
        right = right.child(
            row()
                .key("changes-chip")
                .h(26.0)
                .px(8.0)
                .center_y()
                .gap(6.0)
                .radius(6.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Review changes")
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.open_review())
                .child(rune::icon(&icons::UNIFIED, 14.0).color(t.text_tertiary))
                .child(
                    rune::text(format!("{changes} change(s)"))
                        .font(FONT_SMALL)
                        .color(t.text_secondary),
                ),
        );
    }
    let right = right.child(chip).child(settings);
    row()
        .key("header")
        .w_full()
        .h(HEADER_H)
        .px(16.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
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
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true).press_on_return()
        .on_press(action)
        .child(rune::icon(icon, 16.0).color(t.text_tertiary))
}
