pub mod account;
pub mod general;
pub mod models;
pub mod provider_detail;
pub mod runtime;
pub mod shared;
pub mod shortcuts;

use crate::app::{App, Overlay};
use crate::theme::{FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use rune::{Cursor, El, col, el, row, text};

use self::account::settings_account;
use self::general::settings_general;
use self::models::settings_models;
use self::runtime::settings_runtime;
use self::shortcuts::settings_shortcuts;

pub fn dialog(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let mut tabs = col()
        .focus_group()
        .w(200.0)
        .shrink_by(0.0)
        .gap(2.0)
        .pr(12.0)
        .pt(4.0);
    for tab in [
        crate::app::SettingsTab::General,
        crate::app::SettingsTab::Models,
        crate::app::SettingsTab::Account,
        crate::app::SettingsTab::Runtime,
        crate::app::SettingsTab::Shortcuts,
    ] {
        tabs = tabs.child(settings_tab_button(t, app.settings_tab, tab));
    }
    let page = match app.settings_tab {
        crate::app::SettingsTab::General => settings_general(app, t),
        crate::app::SettingsTab::Models => settings_models(app, t),
        crate::app::SettingsTab::Account => settings_account(app, t),
        crate::app::SettingsTab::Runtime => settings_runtime(app, t),
        crate::app::SettingsTab::Shortcuts => settings_shortcuts(app, t),
    };
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(
                t,
                crate::t!("settings.common.reconnect_runtime"),
                false,
                false,
            )
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.restart_runtime(tx)),
        )
        .child(
            button(t, crate::t!("settings.common.close"), true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    let body = col()
        .key("settings-body")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .max_h(560.0)
        .scroll(rune::ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(
            col()
                .w_full()
                .px(20.0)
                .pt(12.0)
                .pb(16.0)
                .child(page.key(format!("settings-page-{}", app.settings_tab.stable_name()))),
        );
    let main = row()
        .w_full()
        .min_h(0.0)
        .px(16.0)
        .pt(16.0)
        .pb(4.0)
        .child(tabs)
        .child(
            el().w(crate::theme::HAIRLINE)
                .h_full()
                .fill(t.hairline),
        )
        .child(body.grow(1.0));
    crate::ui::dialogs::modal("settings-dialog", crate::t!("settings.common.title"), 920.0)
        .body_scrollable(false)
        .child(main)
        .footer(footer)
        .build(t.kit(), layer);
}

fn settings_tab_button(
    t: &Theme,
    current: crate::app::SettingsTab,
    tab: crate::app::SettingsTab,
) -> El {
    let active = current == tab;
    el().key(format!("settings-tab-{}", tab.stable_name()))
        .w_full()
        .h(32.0)
        .px(10.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if active {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("tab")
        .label(tab.label())
        .focusable(true)
        .focus_selected(active)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.settings_tab = tab;
            if tab == crate::app::SettingsTab::General {
                app.request_settings();
            }
            if tab == crate::app::SettingsTab::Account {
                app.request_account();
            }
        })
        .child(
            text(tab.label())
                .font(if active { FONT_UI_MED } else { FONT_UI })
                .color(if active { t.text } else { t.text_tertiary }),
        )
}
