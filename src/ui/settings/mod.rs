//! Settings dialog pages: general, models, permissions, config, account, and runtime.

pub mod account;
pub mod config;
pub mod general;
pub mod models;
pub mod permissions;
pub mod runtime;
pub mod shortcuts;
pub mod shared;

use crate::app::{App, Overlay};
use crate::theme::{FONT_UI, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use rune::{Cursor, El, col, el, row, text};
use rune_kit::Dialog;

use self::account::settings_account;
use self::config::settings_config;
use self::general::settings_general;
use self::models::settings_models;
use self::permissions::settings_permissions;
use self::runtime::settings_runtime;
use self::shortcuts::settings_shortcuts;

/// Mount the Settings dialog into the root layer.
pub fn dialog(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let mut body = col().w_full().padding(16.0).gap(12.0);
    let mut tabs = row()
        .focus_group()
        .w_full()
        .gap(2.0)
        .pb(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [
        crate::app::SettingsTab::General,
        crate::app::SettingsTab::Models,
        crate::app::SettingsTab::Permissions,
        crate::app::SettingsTab::Config,
        crate::app::SettingsTab::Account,
        crate::app::SettingsTab::Runtime,
        crate::app::SettingsTab::Shortcuts,
    ] {
        tabs = tabs.child(settings_tab_button(t, app.settings_tab, tab));
    }
    body = body.child(tabs);
    let page = match app.settings_tab {
        crate::app::SettingsTab::General => settings_general(app, t),
        crate::app::SettingsTab::Models => settings_models(app, t),
        crate::app::SettingsTab::Permissions => settings_permissions(app, t),
        crate::app::SettingsTab::Config => settings_config(app, t),
        crate::app::SettingsTab::Account => settings_account(app, t),
        crate::app::SettingsTab::Runtime => settings_runtime(app, t),
        crate::app::SettingsTab::Shortcuts => settings_shortcuts(app, t),
    };
    body = body.child(page.key(format!("settings-page-{}", app.settings_tab.stable_name())));
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, crate::t!("settings.common.reconnect_runtime"), false, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.restart_runtime(tx)),
        )
        .child(
            button(t, crate::t!("settings.common.close"), true, false).on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("settings-dialog", crate::t!("settings.common.title"))
        .open(true)
        .modal(true)
        .width(760.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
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
        .h(26.0)
        .px(9.0)
        .center()
        .radius(5.0)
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
            if tab == crate::app::SettingsTab::General
                || tab == crate::app::SettingsTab::Config
                || tab == crate::app::SettingsTab::Permissions
            {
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
