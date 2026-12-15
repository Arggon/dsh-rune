//! Page frame: sidebar on the page, one inset content card, and the modal layer.

use rune::{Cursor, El, Phase, col, el, row, text};

use crate::app::{App, SessionTab, View};
use crate::theme::{PAGE_GUTTER, RADIUS_XL, SIDEBAR_W, Theme};
use crate::ui::{
    activity, automation, browser, composer, dialogs, empty, extensions, header, panel, review,
    session_tabs, sidebar, timeline, workspaces,
};

/// Minimum window width that fits the docked inspector beside the transcript.
pub const INSPECTOR_DOCK_MIN_W: f32 = 1_100.0;

/// How the inspector presents at one window width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectorPresentation {
    /// Docked beside the transcript, with the resize handle.
    Docked,
    /// Floating over the transcript with a scrim.
    Overlay,
    /// Not rendered.
    Hidden,
}

/// Pick the inspector presentation for one width and open state.
///
/// Mirrors the Web panel visibility rule: docked only when the window fits
/// it and the panel is open; an open panel overlays at narrower widths;
/// a closed panel is hidden.
pub fn inspector_presentation(width: f32, open: bool) -> InspectorPresentation {
    if !open {
        InspectorPresentation::Hidden
    } else if width >= INSPECTOR_DOCK_MIN_W {
        InspectorPresentation::Docked
    } else {
        InspectorPresentation::Overlay
    }
}

/// Minimum window width that docks the sidebar in flow beside the
/// content card. Below it an open sidebar presents as a drawer overlay
/// instead of pushing the content column (and its composer) narrower.
pub const SIDEBAR_DOCK_MIN_W: f32 = 760.0;

/// How the sidebar presents at one window width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarPresentation {
    /// In flow beside the content card, pushing it narrower.
    Docked,
    /// Floating over the content with a scrim (compact widths only).
    Drawer,
    /// Not rendered.
    Hidden,
}

/// Pick the sidebar presentation for one width and open state.
///
/// At or above [`SIDEBAR_DOCK_MIN_W`] an open sidebar stays in flow, so
/// resizing below the wide docked threshold narrows the content instead
/// of covering the composer with a drawer. Only compact widths overlay.
pub fn sidebar_presentation(width: f32, open: bool) -> SidebarPresentation {
    if !open {
        SidebarPresentation::Hidden
    } else if width >= SIDEBAR_DOCK_MIN_W {
        SidebarPresentation::Docked
    } else {
        SidebarPresentation::Drawer
    }
}

/// Minimum main-column width beside a docked inspector. Below it the
/// inspector overlays instead, so the composer bar keeps a legible width
/// even when a wide inspector width persists from a larger window.
pub const DOCK_MIN_MAIN_W: f32 = 460.0;

/// Whether a docked inspector of this width fits beside the main column.
pub fn dock_fits(window_width: f32, show_sidebar: bool, inspector_width: f32) -> bool {
    main_column_width(window_width, show_sidebar, Some(inspector_width), SIDEBAR_W)
        >= DOCK_MIN_MAIN_W
}

/// Main-column width inside the page gutter, minus the sidebar when it
/// is docked and the inspector (plus its resize handle) when docked.
fn main_column_width(
    window_width: f32,
    show_sidebar: bool,
    docked_inspector: Option<f32>,
    sidebar_width: f32,
) -> f32 {
    let sidebar = if show_sidebar { sidebar_width } else { 0.0 };
    let inspector = docked_inspector.map_or(0.0, |w| w + 5.0);
    window_width - 2.0 * PAGE_GUTTER - sidebar - inspector
}

fn app_toast_message(view: View, toast: &Option<(String, f64)>) -> Option<&str> {
    if view == View::Session {
        return None;
    }
    toast
        .as_ref()
        .map(|(message, _)| message.as_str())
        .filter(|message| !message.trim().is_empty())
}

/// Build the root view for `app`. `reduced_motion` is the runtime preference
/// from the view's `Cx`; the home whale refuses to play under it.
#[allow(clippy::too_many_arguments)]
pub fn view(
    app: &App,
    t: &Theme,
    width: f32,
    show_sidebar: bool,
    scale: f32,
    reduced_motion: bool,
) -> El {
    let compact = width < SIDEBAR_DOCK_MIN_W;
    let presentation_sidebar = sidebar_presentation(width, app.sidebar_open);
    let show_sidebar = show_sidebar || presentation_sidebar == SidebarPresentation::Docked;
    let mut presentation = inspector_presentation(width, app.inspector_open);
    if presentation == InspectorPresentation::Docked
        && !dock_fits(width, show_sidebar, app.inspector_width)
    {
        presentation = InspectorPresentation::Overlay;
    }
    let tier = composer::ComposerTier::for_main_width(main_column_width(
        width,
        show_sidebar,
        (presentation == InspectorPresentation::Docked).then_some(app.inspector_width),
        app.session_state.sidebar_width(),
    ));
    let content = content_card(
        app,
        t,
        show_sidebar,
        compact,
        presentation,
        tier,
        scale,
        reduced_motion,
    );
    let mut page = row()
        .key("app-root")
        .w_full()
        .h_full()
        .fill(t.page)
        .padding(PAGE_GUTTER);
    if show_sidebar {
        page = page.child(sidebar::view(app, t));
        if presentation_sidebar == SidebarPresentation::Docked {
            page = page.child(sidebar_drag_handle(app, t));
        }
    }
    let body = col()
        .w_full()
        .h_full()
        .fill(t.page)
        .child(page.child(content));

    let mut layer = Vec::new();
    if let Some(message) = app_toast_message(app.view, &app.toast) {
        layer.push(
            col()
                .key("app-toast-layer")
                .pin(Some(0.0), None, Some(0.0), Some(24.0))
                .w_full()
                .items_center()
                .child(composer::toast(t, message)),
        );
    }
    if presentation_sidebar == SidebarPresentation::Drawer {
        layer.push(sidebar_drawer(app, t));
    }
    if presentation == InspectorPresentation::Overlay {
        layer.push(inspector_overlay(app, t));
    }
    dialogs::mount(app, t, &mut layer);
    if app.element_picker.active {
        layer.push(element_picker_layer(app, t));
    }
    rune_kit::root(body, layer)
}

/// Transparent full-window layer while element-pick mode is on: a click
/// there picks the topmost interactive element under the pointer (within
/// `app-root`) and references it in the chat draft. Moving the pointer
/// frames the same element the click would reference. The banner strip is
/// a child of the layer, so clicks on it still hit the layer's press.
fn element_picker_layer(app: &App, t: &Theme) -> El {
    let mut layer = col()
        .key("element-picker-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .w_full()
        .h_full()
        .cursor(Cursor::Crosshair)
        .on_pointer_move_local(|_app: &mut App, pointer, tx: &mut rune::Tx| {
            let (x, y) = (pointer.window_x, pointer.window_y);
            tx.element_at_in_with::<App>(
                "app-root",
                x,
                y,
                rune::Pick::new().interactive(true),
                |_app: &mut App, picked, tx: &mut rune::Tx| {
                    tx.read_elements::<App>(move |app: &mut App, elements, tx: &mut rune::Tx| {
                        if app.update_picker_hover(picked, elements) {
                            tx.instant();
                        }
                    });
                },
            );
        })
        .on_hover_change(|app: &mut App, inside, tx: &mut rune::Tx| {
            if !inside && app.clear_picker_hover() {
                tx.instant();
            }
        })
        .on_background_press(|_app: &mut App, tx: &mut rune::Tx| {
            let Some(point) = tx.press_point() else { return };
            tx.element_at_in_with::<App>(
                "app-root",
                point.window_x,
                point.window_y,
                rune::Pick::new().interactive(true),
                |_app: &mut App, picked, tx: &mut rune::Tx| {
                    tx.read_elements::<App>(move |app: &mut App, elements, tx: &mut rune::Tx| {
                        app.insert_picked_element(picked, elements, tx);
                    });
                },
            );
        })
        .child(
            row()
                .key("element-picker-banner")
                .w_full()
                .h(32.0)
                .px(12.0)
                .center_y()
                .fill(t.raised)
                .child(
                    text(picker_banner_text(app))
                        .font(crate::theme::FONT_SMALL)
                        .color(t.text_secondary),
                )
        );
    if let Some(target) = &app.element_picker.hover {
        layer = layer.child(element_picker_hover_frame(t, target.rect));
        if !target.caption.is_empty() {
            layer = layer.child(element_picker_hover_caption(t, target.rect, &target.caption));
        }
    }
    layer
}

/// Banner copy naming the effective toggle binding when one is bound.
fn picker_banner_text(app: &App) -> String {
    match app.session_state.shortcut_binding("toggle-element-picker") {
        Some(binding) => crate::t!(
            "element_picker.banner_key",
            binding = binding.display()
        )
        .to_string(),
        None => crate::t!("element_picker.banner").to_string(),
    }
}

/// Inert frame around the hovered pick target, pinned at its window rect.
/// Inert so it never becomes a hit target or swallows the press. Takes the
/// rect by value because the target type lives in a private module.
fn element_picker_hover_frame(t: &Theme, rect: [f32; 4]) -> El {
    el()
        .key("element-picker-hover")
        .pin(Some(rect[0]), Some(rect[1]), None, None)
        .w(rect[2])
        .h(rect[3])
        .border(2.0, t.accent)
        .radius(4.0)
        .fill(t.accent.alpha(0.12))
        .inert()
}

/// Inert caption chip above the hover frame naming the picked element.
fn element_picker_hover_caption(t: &Theme, rect: [f32; 4], caption: &str) -> El {
    let top = (rect[1] - 22.0).max(0.0);
    row()
        .key("element-picker-hover-caption")
        .pin(Some(rect[0]), Some(top), None, None)
        .h(18.0)
        .px(6.0)
        .center_y()
        .fill(t.raised)
        .border(1.0, t.hairline)
        .radius(4.0)
        .inert()
        .child(
            text(caption.to_string())
                .font(crate::theme::FONT_CAPTION)
                .color(t.accent_text)
                .single_line()
                .truncate(),
        )
}

/// Drag handle on the docked sidebar's right edge, mirroring the inspector
/// resize drag; persists `sidebar_width` clamped 200-420 on release.
fn sidebar_drag_handle(app: &App, t: &Theme) -> El {
    let _ = app;
    el().key("sidebar-drag")
        .w(5.0)
        .h_full()
        .fill(t.hairline_weak)
        .cursor(Cursor::ResizeEw)
        .on_drag(
            |app: &mut App, drag: &mut rune::Drag, tx: &mut rune::Tx| match drag.phase {
                Phase::Down => drag.data = app.session_state.sidebar_width(),
                Phase::Move => {
                    app.session_state.sidebar_width =
                        Some((drag.data + drag.dx).clamp(200.0, 420.0));
                    tx.instant();
                }
                Phase::Up => {
                    app.session_state.save();
                }
            },
        )
}

/// Scrim-backed inspector panel for widths that cannot dock it.
fn inspector_overlay(app: &App, t: &Theme) -> El {
    row()
        .key("inspector-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .w_full()
        .h_full()
        .child(
            el().key("inspector-overlay-scrim")
                .grow(1.0)
                .h_full()
                .fill(t.scrim)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("inspector.close_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.inspector_open = false;
                    tx.focus("inspector-toggle", true);
                }),
        )
        .child(
            el().fill(t.panel)
                .w(app.inspector_width)
                .child(panel::dock_area(app, t, true)),
        )
}

/// Scrim-backed sidebar drawer for widths below the docked sidebar minimum.
fn sidebar_drawer(app: &App, t: &Theme) -> El {
    row()
        .key("sidebar-drawer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .w_full()
        .h_full()
        .child(el().fill(t.page).child(sidebar::view(app, t)))
        .child(
            el().key("sidebar-drawer-scrim")
                .grow(1.0)
                .h_full()
                .fill(t.scrim)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("shell.close_sidebar_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.sidebar_open = false;
                    tx.focus("toggle-sidebar", true);
                }),
        )
}

#[allow(clippy::too_many_arguments)]
fn content_card(
    app: &App,
    t: &Theme,
    show_sidebar: bool,
    compact: bool,
    presentation: InspectorPresentation,
    tier: composer::ComposerTier,
    scale: f32,
    reduced_motion: bool,
) -> El {
    let inner = match app.view {
        View::Session => session_card(
            app,
            t,
            show_sidebar,
            compact,
            presentation,
            tier,
            reduced_motion,
        ),
        View::Workspaces => workspaces::view(app, t),
        View::Automation => automation::view(app, t),
        View::Extensions => extensions::view(app, t),
        View::Review => review::view(app, t),
        View::Browser => browser::view(app, t, scale),
    };
    col()
        .key("content-card")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(t.panel)
        .radius(RADIUS_XL)
        .border(1.0, t.hairline)
        .clip_rounded(RADIUS_XL)
        .child(inner)
}

#[allow(clippy::too_many_arguments)]
fn session_card(
    app: &App,
    t: &Theme,
    show_sidebar: bool,
    compact: bool,
    presentation: InspectorPresentation,
    tier: composer::ComposerTier,
    reduced_motion: bool,
) -> El {
    let empty = app.session.turns.is_empty() && app.session.queued.is_none();
    let body = match app.session_tab {
        SessionTab::Chat if empty => empty::view(app, t, reduced_motion),
        SessionTab::Chat => timeline::view(app, t),
        SessionTab::Activity => activity::view(app, t),
    };
    if !matches!(app.session_tab, SessionTab::Chat) || !empty {
        crate::ui::home_whale::note_view(false, reduced_motion);
    }
    let main = col()
        .key("session-card")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(header::view(
            app,
            t,
            !show_sidebar,
            compact || presentation == InspectorPresentation::Docked,
        ))
        .child(session_tabs::view(app, t))
        .child(body.key("session-body"))
        .child(goal_bar(app, t))
        .child(todo_bar(app, t))
        .child(composer::view(app, t, tier));
    if presentation == InspectorPresentation::Docked {
        let single_pane = {
            let layout = app.session_state.dock_by_session.get(&app.session.id);
            layout.is_none_or(|l| l.nodes.len() == 1 && l.floats.is_empty())
        };
        let mut dock_row = row().w_full().h_full().min_h(0.0).child(main);
        if single_pane {
            dock_row = dock_row.child(
                el().w(5.0)
                    .h_full()
                    .fill(t.hairline_weak)
                    .cursor(Cursor::ResizeEw)
                    .on_drag(
                        |app: &mut App, drag: &mut rune::Drag, tx: &mut rune::Tx| match drag.phase {
                            Phase::Down => drag.data = app.inspector_width,
                            Phase::Move => {
                                app.inspector_width = (drag.data - drag.dx).clamp(280.0, 560.0);
                                tx.instant();
                            }
                            Phase::Up => {
                                app.session_state.inspector_width = app.inspector_width;
                                app.session_state.save();
                            }
                        },
                    ),
            );
        }
        dock_row.child(
            el().w(app.inspector_width)
                .h_full()
                .min_h(0.0)
                .child(panel::dock_area(app, t, false)),
        )
    } else {
        main
    }
}

fn goal_bar(app: &App, t: &Theme) -> El {
    let Some(goal) = crate::app::current_goal(&app.session) else {
        return el();
    };
    let phase = goal.phase.clone();
    let label = crate::t!("shell.goal_label", phase = capitalize(&phase));
    let resume_command = if phase == "active" {
        "/goal pause"
    } else {
        "/goal resume"
    };
    let resume_label = if phase == "active" {
        crate::t!("shell.pause")
    } else {
        crate::t!("shell.resume")
    };
    let mut bar = col()
        .key("goal-bar")
        .w_full()
        .px(18.0)
        .py(6.0)
        .gap(3.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(label)
                        .font(crate::theme::FONT_CAPTION)
                        .color(t.accent_text),
                )
                .child(
                    text(goal.objective.clone())
                        .font(crate::theme::FONT_CAPTION)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                )
                .child(goal_button(
                    t,
                    crate::t!("extensions.common.edit"),
                    |app: &mut App, tx: &mut rune::Tx| {
                        app.edit_current_goal();
                        tx.focus("composer", true);
                    },
                ))
                .child(goal_button(
                    t,
                    crate::t!("shell.clear"),
                    |app: &mut App, tx: &mut rune::Tx| {
                        app.run_slash_command("/goal clear", tx);
                    },
                ))
                .child(goal_button(
                    t,
                    resume_label,
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.run_slash_command(resume_command, tx);
                    },
                )),
        );
    if let Some(reason) = &goal.blocked_reason {
        bar = bar.child(
            text(crate::t!("shell.blocked", reason = reason))
                .font(crate::theme::FONT_CAPTION)
                .color(t.warning)
                .single_line()
                .truncate(),
        );
    }
    bar
}

fn goal_button(t: &Theme, label: &str, on_press: impl Fn(&mut App, &mut rune::Tx) + 'static) -> El {
    el().h(22.0)
        .px(7.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(crate::theme::FONT_CAPTION)
                .color(t.text_secondary),
        )
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn todo_bar(app: &App, t: &Theme) -> El {
    if app.session.todos.is_empty() {
        return el();
    }
    let total = app.session.todos.len();
    let done = app
        .session
        .todos
        .iter()
        .filter(|todo| todo.status == crate::model::TodoStatus::Completed)
        .count();
    let mut rows = col().w_full().gap(2.0);
    for todo in app.session.todos.iter().take(6) {
        let (marker, color) = match todo.status {
            crate::model::TodoStatus::Completed => ("✓", t.text_faint),
            crate::model::TodoStatus::InProgress => ("●", t.accent),
            crate::model::TodoStatus::Pending => ("○", t.text_secondary),
        };
        rows = rows.child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    text(marker)
                        .font(crate::theme::FONT_CAPTION)
                        .color(color)
                        .w(14.0),
                )
                .child(
                    text(todo.content.clone())
                        .font(crate::theme::FONT_CAPTION)
                        .color(color)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    if total > 6 {
        rows = rows.child(
            text(crate::t!("shell.and_more", count = total - 6))
                .font(crate::theme::FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    col()
        .w_full()
        .px(18.0)
        .py(6.0)
        .gap(3.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(
            text(crate::t!("shell.plan_progress", done = done, total = total))
                .font(crate::theme::FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(rows)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspector_presentation_docks_only_when_open_and_wide() {
        assert_eq!(
            inspector_presentation(1_280.0, true),
            InspectorPresentation::Docked
        );
        assert_eq!(
            inspector_presentation(INSPECTOR_DOCK_MIN_W, true),
            InspectorPresentation::Docked
        );
        assert_eq!(
            inspector_presentation(1_000.0, true),
            InspectorPresentation::Overlay
        );
        assert_eq!(
            inspector_presentation(700.0, true),
            InspectorPresentation::Overlay
        );
        assert_eq!(
            inspector_presentation(480.0, true),
            InspectorPresentation::Overlay
        );
        assert_eq!(
            inspector_presentation(1_280.0, false),
            InspectorPresentation::Hidden
        );
        assert_eq!(
            inspector_presentation(700.0, false),
            InspectorPresentation::Hidden
        );
    }

    #[test]
    fn sidebar_docks_in_flow_until_compact_widths() {
        // Resizing from wide to 900 keeps the sidebar in flow beside a
        // narrower content card instead of covering the composer.
        assert_eq!(
            sidebar_presentation(1_280.0, true),
            SidebarPresentation::Docked
        );
        assert_eq!(
            sidebar_presentation(940.0, true),
            SidebarPresentation::Docked
        );
        assert_eq!(
            sidebar_presentation(900.0, true),
            SidebarPresentation::Docked
        );
        assert_eq!(
            sidebar_presentation(SIDEBAR_DOCK_MIN_W, true),
            SidebarPresentation::Docked
        );
        assert_eq!(
            sidebar_presentation(700.0, true),
            SidebarPresentation::Drawer
        );
        assert_eq!(
            sidebar_presentation(900.0, false),
            SidebarPresentation::Hidden
        );
        assert_eq!(
            sidebar_presentation(700.0, false),
            SidebarPresentation::Hidden
        );
    }

    #[test]
    fn dock_fits_requires_a_legible_main_column() {
        // 1100 - 24 gutters - 256 sidebar - (560 inspector + 5 handle) = 255.
        assert!(!dock_fits(1_100.0, true, 560.0));
        // 1280 - 24 - 256 - 285 = 715.
        assert!(dock_fits(1_280.0, true, 280.0));
        // Without the sidebar the same window fits more.
        assert!(dock_fits(1_100.0, false, 560.0));
    }

    #[test]
    fn app_toast_message_renders_outside_the_session_view_only() {
        let toast = Some(("visible feedback".to_string(), 999.0));
        for view in [
            View::Workspaces,
            View::Automation,
            View::Extensions,
            View::Review,
            View::Browser,
        ] {
            assert_eq!(
                app_toast_message(view, &toast),
                Some("visible feedback"),
                "{view:?} must surface the toast"
            );
        }
        assert_eq!(
            app_toast_message(View::Session, &toast),
            None,
            "session keeps its composer toast only"
        );
        assert_eq!(app_toast_message(View::Extensions, &None), None);
        assert_eq!(
            app_toast_message(View::Extensions, &Some(("  ".to_string(), 999.0))),
            None
        );
    }

    #[test]
    fn main_column_width_subtracts_docked_chrome() {
        assert_eq!(
            main_column_width(1_280.0, true, Some(280.0), SIDEBAR_W),
            715.0
        );
        assert_eq!(main_column_width(900.0, false, None, SIDEBAR_W), 876.0);
        assert_eq!(main_column_width(1_280.0, true, Some(280.0), 300.0), 671.0);
    }
}
