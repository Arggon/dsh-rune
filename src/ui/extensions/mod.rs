//! Extensions: installed plugins, market discovery, connectors, skills, IM bots, and profile.

pub mod bots;
pub mod bundle_detail;
pub mod connectors;
pub mod detail;
pub mod discover;
pub mod installed;
pub mod profile;
pub mod search;
pub mod skills;

use rune::{Cursor, El, ScrollSpec, col, el, row, text};

use crate::app::{App, ExtensionsTab};
use crate::theme::{FONT_UI, FONT_UI_MED, Theme};
use crate::ui::panel;

pub fn view(app: &App, t: &Theme) -> El {
    let (subtitle, actions, body) = match app.extensions_tab {
        ExtensionsTab::Installed => (
            installed::subtitle(app),
            installed::actions(app, t),
            installed::body(app, t),
        ),
        ExtensionsTab::Discover => (
            discover::subtitle(app),
            discover::actions(app, t),
            discover::body(app, t),
        ),
        ExtensionsTab::Connectors => (
            connectors::subtitle(app),
            connectors::actions(app, t),
            connectors::body(app, t),
        ),
        ExtensionsTab::Skills => (
            skills::subtitle(app),
            skills::actions(app, t),
            skills::body(app, t),
        ),
        ExtensionsTab::Bots => (
            bots::subtitle(app),
            bots::actions(app, t),
            bots::body(app, t),
        ),
        ExtensionsTab::Profile => (
            profile::subtitle(app),
            profile::actions(app, t),
            profile::body(app, t),
        ),
    };
    let body = if app.extensions_tab == ExtensionsTab::Installed && app.extensions_detail.is_some()
    {
        detail::view(app, t)
    } else if app.extensions_tab == ExtensionsTab::Installed && app.extensions_bundle.is_some() {
        bundle_detail::view(app, t)
    } else {
        body
    };
    let show_search = app.extensions_tab != ExtensionsTab::Profile
        && app.extensions_tab != ExtensionsTab::Bots
        && app.extensions_detail.is_none()
        && app.extensions_bundle.is_none()
        && app.skill_detail_name.is_none();
    let mut page = col()
        .key("extensions")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(panel::header(
            t,
            crate::app::View::Extensions.title(),
            &subtitle,
            actions,
        ))
        .child(tab_bar(app, t));
    if show_search {
        page = page.child(
            col().key("extensions-search-block").w_full().child(
                col()
                    .w_full()
                    .max_w(920.0)
                    .self_center()
                    .px(24.0)
                    .pt(16.0)
                    .child(search::search_row(app, t)),
            ),
        );
    }
    page.child(
        col()
            .key("extensions-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(16.0)
            .child(
                col()
                    .key(format!(
                        "extensions-body-inner-{}-{}-{}-{}",
                        app.extensions_tab.stable_name(),
                        app.extensions_detail.is_some(),
                        app.extensions_bundle.is_some(),
                        app.skill_detail_name.is_some()
                    ))
                    .w_full()
                    .max_w(920.0)
                    .self_center()
                    .padding(24.0)
                    .child(body),
            ),
    )
}

fn tab_bar(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .focus_group()
        .key("extensions-tabs")
        .w_full()
        .h(36.0)
        .px(16.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [
        ExtensionsTab::Installed,
        ExtensionsTab::Discover,
        ExtensionsTab::Connectors,
        ExtensionsTab::Skills,
        ExtensionsTab::Bots,
        ExtensionsTab::Profile,
    ] {
        bar = bar.child(tab_button(app, t, tab));
    }
    bar.child(el().grow(1.0))
}

fn tab_button(app: &App, t: &Theme, tab: ExtensionsTab) -> El {
    let selected = app.extensions_tab == tab;
    el().key(format!("extensions-tab-{}", tab.stable_name()))
        .h(26.0)
        .px(9.0)
        .center()
        .radius(5.0)
        .fill(if selected {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("tab")
        .label(tab.label())
        .focusable(true)
        .focus_selected(selected)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_extensions(tab))
        .child(
            text(tab.label())
                .font(if selected { FONT_UI_MED } else { FONT_UI })
                .color(if selected { t.text } else { t.text_tertiary }),
        )
}
