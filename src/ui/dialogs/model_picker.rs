//! Model picker dialog, its per-model reasoning submenu popover, the
//! manage-models visibility view, and the integrations shell entry point.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_kit::{Dialog, Placement, Popover};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::model_picker::{
    ModelEntry, PickerRow, PickerSection, model_key, reasoning_key, row_key,
};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

use super::button;

/// Mount the model picker dialog and, when open, its reasoning submenu.
pub(super) fn model(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let routes = app.model_picker_routes();
    let rows = app.model_picker_rows();
    let query = app.model_query.text.trim().to_string();
    let mut body = col().w_full().padding(16.0).gap(4.0);
    body = body.child(header(app, t));
    body = body.child(
        text(crate::t!("dialogs.model.current_route", provider = app.config.provider, model = crate::model::session::model_label(&app.config.model)))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .px(4.0)
            .pt(4.0),
    );
    let mut last_heading: Option<String> = None;
    for (index, picker_row) in rows.iter().enumerate() {
        let heading = heading_for(picker_row, &last_heading);
        if let Some(heading) = heading {
            body = body.child(section_heading(t, &heading.0, &heading.1));
            last_heading = Some(heading.2);
        }
        body = body.child(model_row(app, t, picker_row, index));
    }
    if query.is_empty() {
        for route in &routes {
            if route.models.is_empty() {
                body = body.child(section_heading(t, &route.label, &route.provider));
                body = body.child(
                    text(crate::t!("dialogs.model.no_catalog"))
                        .font(FONT_SMALL)
                        .color(t.text_faint)
                        .px(4.0),
                );
            }
        }
    }
    if rows.is_empty() {
        if query.is_empty() {
            body = body.child(
                col()
                    .w_full()
                    .gap(8.0)
                    .px(4.0)
                    .pt(8.0)
                    .child(
                        text(crate::t!("dialogs.model.all_hidden"))
                            .font(FONT_SMALL)
                            .color(t.text_faint)
                            .wrap(),
                    )
                    .child(
                        button(t, crate::t!("dialogs.model.manage_models"), false, false)
                            .key("model-manage-empty")
                            .on_press(|app: &mut App| app.open_manage_models()),
                    ),
            );
        } else {
            body = body.child(
                col()
                    .w_full()
                    .gap(8.0)
                    .px(4.0)
                    .pt(8.0)
                    .child(
                        text(crate::t!("dialogs.model.no_results", query = query))
                            .font(FONT_SMALL)
                            .color(t.text_faint)
                            .wrap(),
                    )
                    .child(
                        button(t, crate::t!("dialogs.model.add_provider"), false, false)
                            .key("model-add-provider-empty")
                            .on_press(|app: &mut App| app.open_integrations()),
                    ),
            );
        }
    }
    body = body.child(
        text(crate::t!("dialogs.model.route_change_note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .pt(8.0)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, crate::t!("dialogs.common.close"), false, false)
                .on_press(|app: &mut App| {
                    app.model_submenu = None;
                    app.overlay = Overlay::None;
                }),
        );
    Dialog::new("model-dialog", crate::t!("dialogs.model.title"))
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| {
            // The dialog receives Escape before the submenu popover, so
            // the first Escape only closes the submenu.
            if app.model_submenu.is_some() {
                app.model_submenu = None;
            } else {
                app.overlay = Overlay::None;
            }
        })
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
    if let Some(entry) = submenu_entry(app, &rows) {
        reasoning_submenu(app, t, layer, entry);
    }
}

/// The entry targeted by the open submenu, when it is still visible.
fn submenu_entry(app: &App, rows: &[PickerRow]) -> Option<ModelEntry> {
    let key = app.model_submenu.as_ref()?;
    rows.iter()
        .find(|row| &row.entry.key() == key)
        .map(|row| row.entry.clone())
}

fn heading_for(row: &PickerRow, last: &Option<String>) -> Option<(String, String, String)> {
    let (title, sub, identity) = match row.section {
        PickerSection::Favorites => (
            crate::t!("dialogs.model.favorites").to_string(),
            String::new(),
            "favorites".to_string(),
        ),
        PickerSection::Recent => (
            crate::t!("dialogs.model.recent").to_string(),
            String::new(),
            "recent".to_string(),
        ),
        PickerSection::Provider => (
            row.entry.provider_label.clone(),
            row.entry.provider.clone(),
            format!("{}|{}", row.entry.provider, row.entry.provider_label),
        ),
    };
    (last.as_deref() != Some(identity.as_str())).then_some((title, sub, identity))
}

fn section_heading(t: &Theme, title: &str, sub: &str) -> El {
    row()
        .w_full()
        .pt(8.0)
        .pb(2.0)
        .px(4.0)
        .gap(8.0)
        .child(text(title.to_string()).font(FONT_CAPTION).color(t.text_faint))
        .child(text(sub.to_string()).font(FONT_CAPTION).color(t.text_faint.alpha(0.7)))
}

fn header(app: &App, t: &Theme) -> El {
    let field = rune::text_input(&app.model_query, FONT_UI)
        .key("model-search")
        .autofocus()
        .label(crate::t!("dialogs.model.search_placeholder"))
        .placeholder(crate::t!("dialogs.model.search_placeholder"), t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_input_key(|app: &mut App, event: &rune::KeyEvent, tx: &mut Tx| {
            if !matches!(app.overlay, Overlay::Model) {
                return false;
            }
            match event.key {
                rune::Key::Down if app.move_model_selection(1, tx) => true,
                rune::Key::Up if app.move_model_selection(-1, tx) => true,
                _ => {
                    event.is_command('f')
                        && !event.mods.shift
                        && app.toggle_selected_model_favorite(tx)
                }
            }
        })
        .on_edit(|app: &mut App| &mut app.model_query);
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .padding(8.0)
                .gap(8.0)
                .center_y()
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .child(rune::icon(&icons::MAGNIFYING_GLASS, 14.0).color(t.text_faint))
                .child(el().w_full().child(field)),
        )
        .child(icon_button(
            t,
            crate::t!("dialogs.model.add_provider").to_string(),
            "model-add-provider",
            &icons::PLUS,
            |app: &mut App| app.open_integrations(),
        ))
        .child(icon_button(
            t,
            crate::t!("dialogs.model.manage_models").to_string(),
            "model-manage",
            &icons::SLIDERS,
            |app: &mut App| app.open_manage_models(),
        ))
}

fn model_row(app: &App, t: &Theme, picker_row: &PickerRow, index: usize) -> El {
    let entry = picker_row.entry.clone();
    let current = app.config.provider == entry.provider && app.config.model == entry.model;
    let label = entry.label();
    let stored = app
        .session_state
        .model_reasoning_level(&entry.key())
        .map(|level| level_label(&level));
    let provider_main = entry.provider.clone();
    let model_main = entry.model.clone();
    let provider_menu = entry.provider.clone();
    let model_menu = entry.model.clone();
    row()
        .w_full()
        .gap(2.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if current { t.selected } else { t.raised })
        .hover(t.hover)
        .child(
            row()
                .key(row_key(index))
                .grow(1.0)
                .padding(10.0)
                .gap(10.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut Tx| {
                    app.apply_model_choice(provider_main.clone(), model_main.clone(), tx);
                })
                .child(
                    col()
                        .grow(1.0)
                        .gap(1.0)
                        .child(text(label).font(FONT_UI).color(t.text))
                        .child(
                            text(format!("{} · {}", entry.provider_label, entry.model))
                                .font(FONT_SMALL)
                                .color(t.text_faint),
                        ),
                )
                .child(if current {
                    rune::icon(&icons::CHECK, 14.0).color(t.accent)
                } else {
                    el().size(14.0, 14.0)
                }),
        )
        .child(
            row()
                .key(reasoning_key(index))
                .h(28.0)
                .px(6.0)
                .gap(4.0)
                .center()
                .radius(6.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("dialogs.model.reasoning_for", model = entry.label()))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    app.toggle_model_submenu(&provider_menu, &model_menu);
                })
                .children(stored.into_iter().map(|level| {
                    text(level).font(FONT_SMALL).color(t.text_faint)
                }))
                .child(rune::icon(&icons::CHEVRON_RIGHT, 12.0).color(t.text_faint)),
        )
}

fn reasoning_submenu(app: &App, t: &Theme, layer: &mut Vec<El>, entry: ModelEntry) {
    let rows = app.model_picker_rows();
    let Some(index) = rows.iter().position(|row| row.entry.key() == entry.key()) else {
        return;
    };
    let effective = app.model_effective_level(&entry);
    let favorite = app.session_state.model_favorites.contains(&entry.key());
    let mut menu = col().w_full().focus_group().gap(2.0);
    for level in app.model_reasoning_levels() {
        let selected = level == effective;
        let provider = entry.provider.clone();
        let model = entry.model.clone();
        let value = level.clone();
        menu = menu.child(menu_row(
            t,
            format!("model-level-{level}"),
            level_label(&level),
            selected,
            None,
            selected,
            move |app: &mut App, tx: &mut Tx| {
                app.apply_model_reasoning(provider.clone(), model.clone(), &value.clone(), tx);
            },
        ));
    }
    menu = menu.child(el().w_full().h(1.0).fill(t.hairline_weak));
    let fav_provider = entry.provider.clone();
    let fav_model = entry.model.clone();
    let fav_key = reasoning_key(index);
    menu = menu.child(menu_row(
        t,
        "model-level-favorite".to_string(),
        if favorite {
            crate::t!("dialogs.model.unfavorite").to_string()
        } else {
            crate::t!("dialogs.model.favorite").to_string()
        },
        false,
        Some(crate::t!("dialogs.model.favorite_hint").to_string()),
        false,
        move |app: &mut App, tx: &mut Tx| {
            app.toggle_model_favorite(&fav_provider, &fav_model);
            app.model_submenu = None;
            tx.focus(fav_key.clone(), true);
        },
    ));
    menu = menu.child(
        text(format!("{} · {}", entry.provider_label, entry.provider))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .px(8.0)
            .pt(6.0)
            .pb(2.0),
    );
    Popover::new("model-reasoning-menu")
        .anchor_key(reasoning_key(index))
        .label(crate::t!("dialogs.model.reasoning_for", model = entry.label()))
        .placement(Placement::RightStart)
        .width(240.0)
        .padding(4.0)
        .open(true)
        .on_close(|app: &mut App| app.model_submenu = None)
        .child(menu)
        .build_overlay(t.kit(), layer);
}

fn menu_row(
    t: &Theme,
    key: String,
    label: String,
    selected: bool,
    hint: Option<String>,
    autofocus: bool,
    on_select: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    let mut menu_row = row()
        .key(key)
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if selected { t.selected } else { rune::Color::TRANSPARENT })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("option")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .on_press(on_select)
        .child(text(label).font(FONT_UI_MED).color(t.text))
        .child(el().grow(1.0))
        .children(hint.into_iter().map(|hint| {
            text(hint).font(FONT_SMALL).color(t.text_faint)
        }))
        .child(if selected {
            rune::icon(&icons::CHECK, 14.0).color(t.accent)
        } else {
            el().size(14.0, 14.0)
        });
    if autofocus {
        menu_row = menu_row.autofocus();
    }
    menu_row
}

/// Mount the manage-models visibility view.
pub(super) fn manage_models(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let routes = app.model_picker_routes();
    let mut body = col().w_full().padding(16.0).gap(4.0);
    body = body.child(back_row(t, "model-manage-back", |app: &mut App| {
        app.close_manage_models();
    }));
    for route in &routes {
        body = body.child(section_heading(t, &route.label, &route.provider));
        if route.models.is_empty() {
            body = body.child(
                text(crate::t!("dialogs.model.no_catalog"))
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .px(4.0),
            );
            continue;
        }
        for model_id in &route.models {
            let key = model_key(&route.provider, model_id);
            let hidden = app.session_state.model_hidden.contains(&key);
            let provider = route.provider.clone();
            let model = model_id.clone();
            let label = crate::model::session::model_label(model_id);
            body = body.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(RADIUS_MD)
                    .fill(t.raised)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(1.0)
                            .child(
                                text(label.clone())
                                    .font(FONT_UI)
                                    .color(if hidden { t.text_faint } else { t.text }),
                            )
                            .child(
                                text(model_id.clone())
                                    .font(FONT_SMALL)
                                    .color(t.text_faint),
                            ),
                    )
                    .child(icon_button(
                        t,
                        if hidden {
                            crate::t!("dialogs.model.show_model", model = label)
                        } else {
                            crate::t!("dialogs.model.hide_model", model = label)
                        },
                        format!("model-visibility-{}-{model_id}", route.provider),
                        if hidden { &icons::OUTLINE_EYE_SLASH } else { &icons::EYE },
                        move |app: &mut App| app.toggle_model_hidden(&provider, &model),
                    )),
            );
        }
    }
    Dialog::new("manage-models-dialog", crate::t!("dialogs.model.manage_models"))
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.close_manage_models())
        .child(body)
        .build(t.kit(), layer);
}

/// Mount the integrations add-provider shell.
///
/// Slice 3 wires only this entry point from the model picker; the
/// provider catalog itself lands in the next slice.
pub(super) fn integrations(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.integrations_query, FONT_UI)
        .key("integrations-search")
        .autofocus()
        .label(crate::t!("dialogs.integrations.search_placeholder"))
        .placeholder(crate::t!("dialogs.integrations.search_placeholder"), t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.integrations_query);
    let mut body = col().w_full().padding(16.0).gap(10.0);
    body = body.child(back_row(t, "integrations-back", |app: &mut App| {
        app.close_integrations();
    }));
    body = body.child(
        row()
            .w_full()
            .padding(8.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_MD)
            .fill(t.raised)
            .border(1.0, t.hairline_weak)
            .child(rune::icon(&icons::MAGNIFYING_GLASS, 14.0).color(t.text_faint))
            .child(el().w_full().child(field)),
    );
    Dialog::new("integrations-dialog", crate::t!("dialogs.integrations.title"))
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.close_integrations())
        .child(body)
        .build(t.kit(), layer);
}

fn back_row(t: &Theme, key: &'static str, action: impl Fn(&mut App) + 'static) -> El {
    row()
        .w_full()
        .child(
            el()
                .key(key)
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center()
                .radius(6.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("dialogs.common.back"))
                .focusable(true)
                .press_on_return()
                .on_press(action)
                .child(rune::icon(&icons::ARROW_LEFT, 14.0).color(t.text_faint))
                .child(
                    text(crate::t!("dialogs.common.back"))
                        .font(FONT_UI_MED)
                        .color(t.text_secondary),
                ),
        )
}

fn icon_button(
    t: &Theme,
    label: String,
    key: impl Into<String>,
    icon: &'static rune::Icon,
    action: impl Fn(&mut App) + 'static,
) -> El {
    el()
        .key(key.into())
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(action)
        .child(rune::icon(icon, 16.0).color(t.text_tertiary))
}

fn level_label(level: &str) -> String {
    match crate::model_picker::normalize_level(level).as_str() {
        "low" => crate::t!("dialogs.model.level.low").to_string(),
        "high" => crate::t!("dialogs.model.level.high").to_string(),
        "max" => crate::t!("dialogs.model.level.max").to_string(),
        _ => crate::t!("dialogs.model.level.default").to_string(),
    }
}