use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_UI, FONT_UI_MED, RADIUS_LG, RADIUS_MD, Theme};

pub fn dock_area(app: &App, t: &Theme, overlay: bool) -> El {
    use crate::ui::dock_surface as dock;

    let session_id = app.session.id.clone();
    let layout = app
        .session_state
        .dock_by_session
        .get(&session_id)
        .cloned()
        .unwrap_or_else(|| dock::seed_inspector_layout(app.inspector_tab));
    if layout_is_single_seed(&layout) && overlay {
        return crate::ui::inspector::view(app, t);
    }
    let mut canvas = col()
        .key("dock-canvas")
        .w_full()
        .h_full()
        .min_h(0.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak);
    let area = dock_node(app, t, &layout, &layout.root_id.clone(), 0);
    canvas = canvas.child(area);
    for float_id in layout.floats.clone() {
        if let Ok(pane) = crate::dockkit::get_pane_by_id(&layout, &float_id)
            && let Some(rect) = pane.rect
        {
            canvas = canvas.child(dock_float(app, t, &layout, &pane, rect));
        }
    }
    if dock::can_undo(&app.session_state, &session_id)
        || dock::can_redo(&app.session_state, &session_id)
    {
        canvas = canvas.child(dock_history_bar(app, t, &layout));
    }
    canvas
}

thread_local! {
    static DRAG_BASES: std::cell::RefCell<std::collections::HashMap<String, crate::dockkit::LayoutState>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn drag_base_put(key: &str, layout: crate::dockkit::LayoutState) {
    DRAG_BASES.with(|bases| {
        bases.borrow_mut().insert(key.to_string(), layout);
    });
}

fn drag_base_take(key: &str) -> Option<crate::dockkit::LayoutState> {
    DRAG_BASES.with(|bases| bases.borrow_mut().remove(key))
}

fn dock_float(
    app: &App,
    t: &Theme,
    layout: &crate::dockkit::LayoutState,
    pane: &crate::dockkit::types::PaneNode,
    rect: crate::dockkit::types::FloatRect,
) -> El {
    use crate::ui::dock_surface as dock;

    let body = dock_pane_view(app, t, layout, pane, true);
    let pane_id = pane.id.clone();
    let resize_id = pane.id.clone();
    let float_key = format!("float:{}", pane.id.0);
    let resize_key = format!("float-resize:{}", pane.id.0);
    let drag = move |app: &mut App, drag: &mut rune::Drag, tx: &mut rune::Tx| {
        let session_id = app.session.id.clone();
        match drag.phase {
            rune::Phase::Down => {
                let base = dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                drag_base_put(&float_key, base);
            }
            rune::Phase::Move => {
                let base = DRAG_BASES.with(|bases| bases.borrow().get(&float_key).cloned());
                if let Some(base) = base
                    && let Some(op) =
                        dock::move_float_op(&base, &pane_id, drag.dx as f64, drag.dy as f64)
                    && let Some(next) =
                        crate::dockkit::replay(&base, std::slice::from_ref(&op)).ok()
                {
                    dock::apply_preview(&mut app.session_state, &session_id, &next);
                }

                tx.instant();
            }
            rune::Phase::Up => {
                let Some(base) = drag_base_take(&float_key) else {
                    return;
                };
                if drag.cancelled() {
                    dock::apply_preview(&mut app.session_state, &session_id, &base);
                    return;
                }
                if let Some(op) =
                    dock::move_float_op(&base, &pane_id, drag.dx as f64, drag.dy as f64)
                {
                    let _ = dock::apply_recorded(
                        &mut app.session_state,
                        &session_id,
                        &base,
                        std::slice::from_ref(&op),
                    );
                } else {
                    dock::apply_preview(&mut app.session_state, &session_id, &base);
                }
            }
        }
    };
    let resize = move |app: &mut App, drag: &mut rune::Drag, tx: &mut rune::Tx| {
        let session_id = app.session.id.clone();
        match drag.phase {
            rune::Phase::Down => {
                let base = dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                drag_base_put(&resize_key, base);
            }
            rune::Phase::Move => {
                let base = DRAG_BASES.with(|bases| bases.borrow().get(&resize_key).cloned());
                if let Some(base) = base
                    && let Some(op) =
                        dock::resize_float_op(&base, &resize_id, drag.dx as f64, drag.dy as f64)
                    && let Some(next) =
                        crate::dockkit::replay(&base, std::slice::from_ref(&op)).ok()
                {
                    dock::apply_preview(&mut app.session_state, &session_id, &next);
                }
                tx.instant();
            }
            rune::Phase::Up => {
                let Some(base) = drag_base_take(&resize_key) else {
                    return;
                };
                if drag.cancelled() {
                    dock::apply_preview(&mut app.session_state, &session_id, &base);
                    return;
                }
                if let Some(op) =
                    dock::resize_float_op(&base, &resize_id, drag.dx as f64, drag.dy as f64)
                {
                    let _ = dock::apply_recorded(
                        &mut app.session_state,
                        &session_id,
                        &base,
                        std::slice::from_ref(&op),
                    );
                } else {
                    dock::apply_preview(&mut app.session_state, &session_id, &base);
                }
            }
        }
    };
    col()
        .key(format!("dock-float-{}", pane.id.0))
        .absolute(rect.x.max(0.0) as f32, rect.y.max(0.0) as f32)
        .w(rect.width.max(220.0) as f32)
        .h(rect.height.max(140.0) as f32)
        .fill(t.raised)
        .radius(RADIUS_LG)
        .border(crate::theme::HAIRLINE, t.hairline)
        .clip_rounded(RADIUS_LG)
        .on_drag(drag)
        .child(body)
        .child(
            el().key(format!("dock-float-resize-{}", pane.id.0))
                .absolute(
                    rect.width.max(220.0) as f32 - 16.0,
                    rect.height.max(140.0) as f32 - 16.0,
                )
                .size(16.0, 16.0)
                .cursor(Cursor::ResizeNwse)
                .role("button")
                .label(crate::t!("shell.float_resize"))
                .on_drag(resize),
        )
}

fn dock_history_bar(app: &App, t: &Theme, layout: &crate::dockkit::LayoutState) -> El {
    use crate::ui::dock_surface as dock;

    let session_id = app.session.id.clone();
    let mut bar = row()
        .key("dock-history")
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(2.0)
        .center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak);
    if dock::can_undo(&app.session_state, &session_id) {
        let layout_for_undo = layout.clone();
        bar = bar.child(
            el().key("dock-undo")
                .size(28.0, 28.0)
                .center()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("shell.dock_undo"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    let session_id = app.session.id.clone();
                    if let Some(next) =
                        dock::undo(&mut app.session_state, &session_id, &layout_for_undo)
                    {
                        dock::sync_inspector_tab(app, &next);
                    }
                })
                .child(rune::icon(&icons::OUTLINE_UNDO, 13.0).color(t.text_faint)),
        );
    }
    if dock::can_redo(&app.session_state, &session_id) {
        let layout_for_redo = layout.clone();
        bar = bar.child(
            el().key("dock-redo")
                .size(28.0, 28.0)
                .center()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("shell.dock_redo"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    let session_id = app.session.id.clone();
                    if let Some(next) =
                        dock::redo(&mut app.session_state, &session_id, &layout_for_redo)
                    {
                        dock::sync_inspector_tab(app, &next);
                    }
                })
                .child(rune::icon(&icons::OUTLINE_ROTATE_CLOCKWISE, 13.0).color(t.text_faint)),
        );
    }
    bar
}

fn layout_is_single_seed(layout: &crate::dockkit::LayoutState) -> bool {
    layout.nodes.len() == 1 && layout.floats.is_empty()
}

thread_local! {
    static SPLIT_SPANS: std::cell::RefCell<std::collections::HashMap<String, [f32; 2]>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn record_split_span(split_id: &str, w: f32, h: f32) {
    SPLIT_SPANS.with(|spans| {
        spans.borrow_mut().insert(split_id.to_string(), [w, h]);
    });
}

fn split_span(split_id: &str) -> Option<[f32; 2]> {
    SPLIT_SPANS.with(|spans| spans.borrow().get(split_id).copied())
}

fn dock_node(
    app: &App,
    t: &Theme,
    layout: &crate::dockkit::LayoutState,
    node_id: &crate::dockkit::NodeId,
    depth: usize,
) -> El {
    use crate::dockkit::{LayoutNode, SplitAxis};

    if depth > 8 {
        return el();
    }
    let Some(node) = layout.nodes.get(node_id) else {
        return el();
    };
    match node {
        LayoutNode::Pane(pane) => dock_pane_view(app, t, layout, pane, false),
        LayoutNode::Split(split) => {
            let row_axis = split.axis == SplitAxis::Row;
            let layout_split_id = split.id.0.clone();
            let mut container = if row_axis {
                row().w_full().h_full().min_h(0.0)
            } else {
                col().w_full().h_full().min_h(0.0)
            };
            container = container.on_layout(move |_app: &mut App, rect: [f32; 4]| {
                record_split_span(&layout_split_id, rect[2], rect[3]);
            });
            let total: f64 = split.sizes.iter().sum();
            for (index, child_id) in split.children.iter().enumerate() {
                let share = if total > 0.0 {
                    (split.sizes.get(index).copied().unwrap_or(0.0) / total).max(0.01) as f32
                } else {
                    1.0
                };
                let child = dock_node(app, t, layout, child_id, depth + 1);
                let child = child.grow(share).min_w(0.0).min_h(0.0);
                container = container.child(child);
                if index + 1 < split.children.len() {
                    container = container.child(dock_divider(
                        app,
                        t,
                        split.id.clone(),
                        split.sizes.clone(),
                        index,
                        row_axis,
                    ));
                }
            }
            container
        }
    }
}

fn dock_divider(
    _app: &App,
    t: &Theme,
    split_id: crate::dockkit::SplitId,
    sizes: Vec<f64>,
    index: usize,
    row_axis: bool,
) -> El {
    use crate::ui::dock_surface as dock;

    let axis_sizes = sizes.clone();
    let drag_split = split_id.clone();
    let base_key = format!("split:{}", split_id.0);
    let drag = move |app: &mut App, drag: &mut rune::Drag, tx: &mut rune::Tx| {
        let session_id = app.session.id.clone();
        match drag.phase {
            rune::Phase::Down => {
                drag.data = sizes.get(index).copied().unwrap_or(0.5) as f32;
                let base = dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                drag_base_put(&base_key, base);
            }
            rune::Phase::Move => {
                let Some(base) = DRAG_BASES.with(|bases| bases.borrow().get(&base_key).cloned())
                else {
                    return;
                };
                let stored = split_span(&drag_split.0);
                let span = match stored {
                    Some([w, h]) => {
                        if row_axis {
                            w
                        } else {
                            h
                        }
                    }
                    None => {
                        if row_axis {
                            drag.w
                        } else {
                            drag.h
                        }
                    }
                };
                if span <= 0.0 || axis_sizes.len() < 2 {
                    return;
                }
                let delta = (if row_axis { drag.dx } else { drag.dy }) / span;
                let mut next = axis_sizes.clone();
                let before = next[index];
                let after = next[index + 1];
                let pair = before + after;
                let moved = (before + delta as f64).clamp(0.12 * pair, 0.88 * pair);
                next[index] = moved;
                next[index + 1] = pair - moved;
                let ops = crate::dockkit::plan_resize_split(&drag_split, &next, None);
                if let Ok(preview) = crate::dockkit::replay(&base, &ops) {
                    dock::apply_preview(&mut app.session_state, &session_id, &preview);
                }
                tx.instant();
            }
            rune::Phase::Up => {
                let Some(base) = drag_base_take(&base_key) else {
                    return;
                };
                if drag.cancelled() {
                    dock::apply_preview(&mut app.session_state, &session_id, &base);
                    return;
                }
                let stored = split_span(&drag_split.0);
                let span = match stored {
                    Some([w, h]) => {
                        if row_axis {
                            w
                        } else {
                            h
                        }
                    }
                    None => {
                        if row_axis {
                            drag.w
                        } else {
                            drag.h
                        }
                    }
                };
                if span > 0.0 && axis_sizes.len() >= 2 {
                    let delta = (if row_axis { drag.dx } else { drag.dy }) / span;
                    let mut next = axis_sizes.clone();
                    let before = next[index];
                    let after = next[index + 1];
                    let pair = before + after;
                    let moved = (before + delta as f64).clamp(0.12 * pair, 0.88 * pair);
                    next[index] = moved;
                    next[index + 1] = pair - moved;
                    let ops = crate::dockkit::plan_resize_split(&drag_split, &next, None);
                    if dock::apply_recorded(&mut app.session_state, &session_id, &base, &ops)
                        .is_none()
                    {
                        dock::apply_preview(&mut app.session_state, &session_id, &base);
                    }
                } else {
                    dock::apply_preview(&mut app.session_state, &session_id, &base);
                }
            }
        }
    };
    let (w, h, cursor) = if row_axis {
        (5.0, f32::INFINITY, Cursor::ResizeEw)
    } else {
        (f32::INFINITY, 5.0, Cursor::ResizeNs)
    };
    let mut el = el()
        .key(format!("dock-divider-{}-{index}", split_id.0))
        .focusable(true)
        .role("separator")
        .label(crate::t!("shell.resize_pane"))
        .cursor(cursor)
        .on_drag(drag);
    if row_axis {
        el = el.w(w).h_full().fill(t.hairline_weak);
    } else {
        el = el.h(h).w_full().fill(t.hairline_weak);
    }
    el
}

fn dock_pane_view(
    app: &App,
    t: &Theme,
    layout: &crate::dockkit::LayoutState,
    pane: &crate::dockkit::types::PaneNode,
    floating: bool,
) -> El {
    use crate::ui::dock_surface as dock;

    let is_active_pane = layout.active_pane_id == pane.id;
    let body_kind = pane
        .active_tab_id
        .as_ref()
        .and_then(|id| dock::inspector_tab_kind(layout, id))
        .unwrap_or(app.inspector_tab);
    let body = crate::ui::inspector::tab_body(app, t, body_kind);
    let mut strip = row()
        .focus_group()
        .role(if floating { "button" } else { "group" })
        .label(if floating {
            crate::t!("shell.float_drag").to_string()
        } else {
            String::new()
        })
        .w_full()
        .h(32.0)
        .px(6.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab_id in &pane.tabs {
        let Some(record) = layout.tabs.get(tab_id) else {
            continue;
        };
        let selected = pane.active_tab_id.as_ref() == Some(tab_id);
        let tab_id = tab_id.clone();
        let pane_id = pane.id.clone();
        let title = record.title.clone();
        let close_id = tab_id.clone();
        let layout_for_close = layout.clone();
        let tab_kind_id = tab_id.clone();
        let focus_tab_id = tab_id.clone();
        strip = strip.child(
            el().key(format!("dock-tab-{}", tab_id.0))
                .h(28.0)
                .px(10.0)
                .center()
                .radius(RADIUS_MD)
                .fill(if selected {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(title.clone())
                .focusable(true)
                .focus_selected(selected)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    let session_id = app.session.id.clone();
                    let _ = &pane_id;
                    let _ = &tab_kind_id;
                    let current =
                        dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                    let ops = vec![crate::dockkit::LayoutOp::FocusTab {
                        tab_id: focus_tab_id.clone(),
                    }];
                    if let Some(next) =
                        dock::apply_recorded(&mut app.session_state, &session_id, &current, &ops)
                    {
                        dock::sync_inspector_tab(app, &next);
                    }
                })
                .child(
                    text(title)
                        .font(if selected { FONT_UI_MED } else { FONT_UI })
                        .color(if selected { t.text } else { t.text_tertiary }),
                ),
        );
        let close_tab = tab_id.clone();
        let _close_lookup = tab_id.clone();
        let close_pane = pane.id.clone();
        strip = strip.child(
            el().key(format!("dock-tab-close-{}", close_id.0))
                .size(24.0, 24.0)
                .center()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("inspector.close_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    let session_id = app.session.id.clone();
                    let current =
                        dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                    let _ = &layout_for_close;
                    let _ = &close_pane;
                    let next_pane = dock::focus_after_close(&current, &close_tab);
                    if let Some(mut ops) = dock::close_tab_batch(&current, &close_tab) {
                        let after_batch = crate::dockkit::replay(&current, &ops).ok();
                        if let Some(focus_pane) = next_pane
                            && after_batch
                                .as_ref()
                                .is_some_and(|next| {
                                    crate::dockkit::get_pane_by_id(next, &focus_pane).is_ok()
                                })
                        {
                            ops.push(crate::dockkit::LayoutOp::FocusPane {
                                pane_id: focus_pane,
                            });
                        }
                        if let Some(next) = dock::apply_recorded(
                            &mut app.session_state,
                            &session_id,
                            &current,
                            &ops,
                        ) {
                            dock::sync_inspector_tab(app, &next);
                            dock::sync_inspector_open(app, &next);
                            tx.focus("composer", true);
                        }
                    }
                })
                .child(rune::icon(&icons::CLOSE, 11.0).color(t.text_faint)),
        );
    }
    let split_target = pane.id.clone();
    let layout_for_split = layout.clone();
    strip = strip.child(
        el().key(format!("dock-split-{}", pane.id.0))
            .size(28.0, 28.0)
            .center()
            .radius(RADIUS_MD)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("shell.split_pane"))
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App| {
                let _ = &layout_for_split;
                let target = split_target.0.clone();
                app.dock_split_picker =
                    if app.dock_split_picker.as_deref() == Some(target.as_str()) {
                        None
                    } else {
                        Some(target)
                    };
            })
            .child(rune::icon(&icons::PLUS, 13.0).color(t.text_faint)),
    );
    if !floating && let Some(active) = pane.active_tab_id.clone() {
        let float_target = active;
        let layout_for_float = layout.clone();
        strip = strip.child(
            el().key(format!("dock-float-{}", pane.id.0))
                .size(28.0, 28.0)
                .center()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("shell.float_pane"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    let session_id = app.session.id.clone();
                    let current =
                        dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                    let _ = &layout_for_float;
                    if let Some(ops) = dock::float_tab_batch(&current, &float_target) {
                        let _ = dock::apply_recorded(
                            &mut app.session_state,
                            &session_id,
                            &current,
                            &ops,
                        );
                    }
                })
                .child(rune::icon(&icons::EXPAND, 13.0).color(t.text_faint)),
        );
    }
    if floating {
        let unfloat_target = pane.id.clone();
        let layout_for_unfloat = layout.clone();
        strip = strip.child(
            el().key(format!("dock-unfloat-{}", pane.id.0))
                .size(28.0, 28.0)
                .center()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("shell.dock_back"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    let session_id = app.session.id.clone();
                    let current =
                        dock::current_layout(&app.session_state, &session_id, app.inspector_tab);
                    let _ = &layout_for_unfloat;
                    if let Some(ops) = dock::unfloat_pane_batch(&current, &unfloat_target)
                        && let Some(next) = dock::apply_recorded(
                            &mut app.session_state,
                            &session_id,
                            &current,
                            &ops,
                        )
                    {
                        dock::sync_inspector_tab(app, &next);
                    }
                })
                .child(rune::icon(&icons::LAYOUT_LEFT, 13.0).color(t.text_faint)),
        );
    }
    if pane.id == layout.active_pane_id {
        strip = strip.child(
            el().key(format!("dock-pane-close-{}", pane.id.0))
                .size(28.0, 28.0)
                .center()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("inspector.close_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.inspector_open = false;
                    tx.focus("inspector-toggle", true);
                })
                .child(rune::icon(&icons::CLOSE, 13.0).color(t.text_faint)),
        );
    }
    let picker_open = app.dock_split_picker.as_deref() == Some(pane.id.0.as_str());
    let mut column = col()
        .key(format!("dock-pane-{}", pane.id.0))
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(if is_active_pane {
            t.panel
        } else {
            rune::Color::TRANSPARENT
        })
        .child(strip);
    if picker_open {
        column = column.child(dock_split_picker(app, t, &pane.id));
    }
    column.child(body)
}

fn dock_split_picker(_app: &App, t: &Theme, target: &crate::dockkit::PaneId) -> El {
    use crate::ui::dock_surface as dock;

    let mut picker = col()
        .key(format!("dock-split-picker-{}", target.0))
        .w_full()
        .px(6.0)
        .py(4.0)
        .gap(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for kind in dock::INSPECTOR_KINDS {
        let target_for_kind = target.clone();
        let kind_label = kind.label().to_string();
        picker = picker.child(
            el()
                .key(format!(
                    "dock-split-pick-{}-{}",
                    target.0,
                    kind_suffix(kind)
                ))
                .w_full()
                .h(28.0)
                .px(10.0)
                .center_y()
                .radius(RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(kind_label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    let session_id = app.session.id.clone();
                    let current =
                        dock::current_layout(&app.session_state, &session_id, kind);
                    app.dock_split_picker = None;
                    if let Some(ops) =
                        dock::split_pane_batch_with(&current, &target_for_kind, kind)
                        && let Some(next) = dock::apply_recorded(
                            &mut app.session_state,
                            &session_id,
                            &current,
                            &ops,
                        )
                    {
                        dock::sync_inspector_tab(app, &next);
                    }
                })
                .child(text(kind_label).font(FONT_UI).color(t.text)),
        );
    }
    picker
}

fn kind_suffix(kind: crate::app::InspectorTab) -> &'static str {
    use crate::app::InspectorTab;
    match kind {
        InspectorTab::Files => "files",
        InspectorTab::Environment => "environment",
        InspectorTab::Terminal => "terminal",
    }
}
