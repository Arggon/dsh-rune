//! Discover tab: plugin market indexes and their search results.

use rune::{Cursor, El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;
use crate::ui::dialogs::button;

/// Header subtitle for the Discover tab.
pub(super) fn subtitle(app: &App) -> String {
    match &app.market_page {
        Some(page) => format!("{} · {} {}", page.title, page.total, if page.total == 1 { "plugin" } else { "plugins" }),
        None if app.market_busy => "Reading market indexes…".to_string(),
        None => "Configure an index to browse plugins".to_string(),
    }
}

/// Header actions for the Discover tab.
pub(super) fn actions(_app: &App, t: &Theme) -> Vec<El> {
    vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
        app.request_market_indexes()
    })]
}

/// Discover tab body.
pub(super) fn body(app: &App, t: &Theme) -> El {
    let body = match &app.market_indexes {
        None => panel::empty(
            t,
            &icons::GLOBE,
            "No market indexes",
            "Add a JSON index URL or a git+ source to browse its plugins.",
            vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
                app.request_market_indexes()
            })],
        ),
        Some(indexes) => {
            let mut page = col().w_full().gap(12.0);
            page = page.child(index_rows(app, t, indexes));
            page = page.child(add_index_row(app, t));
            if indexes.is_empty() {
                page = page.child(
                    text("No indexes configured yet. Paste an https:// index URL above.")
                        .font(FONT_SMALL)
                        .color(t.text_faint),
                );
            } else {
                page = page.child(search_row(app, t));
                if let Some(results) = &app.market_page {
                    if !results.categories.is_empty() {
                        page = page.child(category_row(app, t, &results.categories));
                    }
                }
            }
            if let Some(error) = &app.market_error {
                page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
            }
            if let Some(results) = &app.market_page {
                if results.entries.is_empty() {
                    page = page.child(
                        text("No plugins match this search.")
                            .font(FONT_SMALL)
                            .color(t.text_faint),
                    );
                } else {
                    let mut list = col().w_full().gap(8.0);
                    for entry in &results.entries {
                        list = list.child(entry_row(t, entry));
                    }
                    page = page.child(list);
                }
            }
            page
        }
    };
    body
}

fn index_rows(app: &App, t: &Theme, indexes: &[crate::market::MarketIndex]) -> El {
    let mut rows = col().w_full().gap(6.0);
    for index in indexes {
        let selected = app.market_selected.as_deref() == Some(index.url.as_str());
        let url = index.url.clone();
        let mut row_el = row()
            .w_full()
            .padding(8.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_MD)
            .fill(if selected { t.selected } else { t.raised })
            .border(1.0, if selected { t.accent.alpha(0.4) } else { t.hairline_weak })
            .cursor(Cursor::Pointer)
            .hover(t.hover)
            .on_press(move |app: &mut App| app.select_market_index(&url))
            .child(
                text(index.title.clone())
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                text(index.url.clone())
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .single_line()
                    .truncate(),
            );
        if selected {
            let remove_url = index.url.clone();
            row_el = row_el.child(
                button(t, "Remove", false, false)
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.remove_market_index(&remove_url, tx);
                    }),
            );
        }
        if let Some(error) = &index.error {
            row_el = row_el.child(panel::badge(t, "Unavailable", t.danger));
            row_el = row_el.child(
                text(error.clone())
                    .font(FONT_CAPTION)
                    .color(t.danger)
                    .single_line()
                    .truncate(),
            );
        }
        rows = rows.child(row_el);
    }
    rows
}

fn add_index_row(app: &App, t: &Theme) -> El {
    let input = rune::text_input(&app.market_index_draft, FONT_CODE)
        .key("market-index-url")
        .h(32.0)
        .grow(1.0)
        .placeholder("https://example.com/index.json", t.text_faint);
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(input)
        .child(
            button(t, "Add index", false, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.add_market_index(tx)),
        )
}


fn category_row(app: &App, t: &Theme, categories: &[crate::market::MarketFilter]) -> El {
    let mut chips = row().w_full().gap(6.0);
    chips = chips.child(
        button(
            t,
            "All",
            app.market_category.is_none(),
            false,
        )
        .on_press(|app: &mut App| app.select_market_category(None)),
    );
    for category in categories {
        let id = category.id.clone();
        let selected = app.market_category.as_deref() == Some(category.id.as_str());
        chips = chips.child(
            button(t, &category.title, selected, false).on_press(move |app: &mut App| {
                app.select_market_category(Some(id.clone()));
            }),
        );
    }
    chips
}

fn search_row(app: &App, t: &Theme) -> El {
    let input = rune::text_input(&app.market_query, FONT_SMALL)
        .key("market-query")
        .h(32.0)
        .grow(1.0)
        .placeholder("Search plugins", t.text_faint);
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(input)
        .child(
            panel::action(t, &icons::REFRESH, "Search", |app: &mut App| {
                app.request_market_search()
            }),
        )
}

fn entry_row(t: &Theme, entry: &crate::market::MarketEntry) -> El {
    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak);
    let mut header = row().w_full().gap(8.0).center_y();
    header = header.child(
        text(if entry.title.is_empty() {
            entry.name.clone()
        } else {
            entry.title.clone()
        })
        .font(FONT_UI_MED)
        .color(t.text)
        .grow(1.0),
    );
    header = header.child(
        text(entry.name.clone())
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    if let Some(version) = &entry.version {
        header = header.child(panel::badge(t, version, t.info));
        let detail_name = entry.name.clone();
        let detail_version = version.clone();
        header = header.child(
            button(t, "Details", false, false)
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_market_detail(&detail_name, &detail_version, tx);
                }),
        );
    }
    header = header.child(panel::badge(t, &entry.status, t.text_faint));
    if let Some(spec) = &entry.install_spec {
        if entry.status != "provided" {
            let spec = spec.clone();
            header = header.child(
                button(t, "Install", false, false)
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.install_market_entry(&spec, tx);
                    }),
            );
        }
    }
    card = card.child(header);
    if !entry.description.is_empty() {
        card = card.child(
            text(entry.description.clone())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    if let Some(installed) = &entry.installed_version {
        card = card.child(
            text(format!("Installed {installed}"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    card
}
