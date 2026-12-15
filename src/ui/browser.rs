use browser_pane::{BrowserHost, EngineStatus};
use rune::{Cursor, El, col, el, row, text};

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, RADIUS_MD, Theme};

fn host(app: &mut App) -> &mut BrowserHost {
    app.browser
        .as_mut()
        .expect("browser host exists while the surface renders")
}

fn pressed(app: &mut App, tab: u64) {
    app.browser_tab = Some(tab);
}

pub fn view(app: &App, t: &Theme, scale: f32) -> El {
    let Some(browser) = &app.browser else {
        return col()
            .w_full()
            .h_full()
            .padding(20.0)
            .child(text(crate::t!("browser.not_running")));
    };
    let mut tabs = row().w_full().h(32.0).gap(4.0).padding(4.0);
    for tab in browser.tabs() {
        let id = tab.id;
        let active = app.browser_tab == Some(id);
        tabs = tabs.child(
            row()
                .key(format!("browser-tab-{}", id))
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(crate::theme::RADIUS_SM)
                .fill(if active { t.selected } else { t.raised })
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("browser.tab_label", title = tab.title))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| app.select_browser_tab(id, tx))
                .child(
                    text(if tab.title.is_empty() {
                        tab.url.clone()
                    } else {
                        tab.title.clone()
                    })
                    .font(FONT_CAPTION)
                    .color(if active { t.text } else { t.text_secondary })
                    .single_line()
                    .truncate(),
                )
                .child(
                    el().key(format!("browser-tab-close-{}", id))
                        .w(24.0)
                        .h(24.0)
                        .center()
                        .radius(crate::theme::RADIUS_LG)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("browser.close_tab_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            app.close_browser_tab(id, tx);
                        })
                        .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    let host_url =
        std::env::var("DSH_WEB_URL").unwrap_or_else(|_| "http://127.0.0.1:3080".to_string());
    tabs = tabs.child(
        el().key("browser-host-ui")
            .h(28.0)
            .px(8.0)
            .center()
            .radius(crate::theme::RADIUS_SM)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("browser.host_ui_label"))
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.open_browser_url(&host_url, tx);
            })
            .child(
                text(crate::t!("browser.host_ui"))
                    .font(FONT_CAPTION)
                    .color(t.text_secondary),
            ),
    );
    tabs = tabs.child(
        el().key("browser-new-tab")
            .h(28.0)
            .px(8.0)
            .center()
            .radius(crate::theme::RADIUS_SM)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("browser.new_tab_label"))
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.new_browser_tab(tx))
            .child(text("+").font(FONT_UI).color(t.text_secondary)),
    );
    let tab = app.browser_tab.and_then(|id| browser.tab(id));
    let mut nav = row().w_full().h(36.0).gap(6.0).padding(6.0).center_y();
    let tab_id = app.browser_tab;
    if let (Some(id), Some(tab)) = (tab_id, tab) {
        if tab.can_go_back {
            nav = nav.child(nav_button(
                t,
                "←",
                crate::t!("browser.back"),
                move |app: &mut App| {
                    if let Some(host) = app.browser.as_mut() {
                        host.back(id);
                    }
                },
            ));
        }
        if tab.can_go_forward {
            nav = nav.child(nav_button(
                t,
                "→",
                crate::t!("browser.forward"),
                move |app: &mut App| {
                    if let Some(host) = app.browser.as_mut() {
                        host.forward(id);
                    }
                },
            ));
        }
        nav = nav.child(nav_button(
            t,
            "↻",
            crate::t!("browser.reload"),
            move |app: &mut App| {
                if let Some(host) = app.browser.as_mut() {
                    host.reload(id);
                }
            },
        ));
    }
    nav = nav.child(
        rune::text_input(&app.browser_url, FONT_UI)
            .key("browser-url")
            .label(crate::t!("browser.address_label"))
            .placeholder(crate::t!("browser.url_placeholder"), t.text_faint)
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(6.0)
            .grow(1.0)
            .on_edit(|app: &mut App| &mut app.browser_url)
            .on_submit(|app: &mut App, tx: &mut rune::Tx| app.navigate_browser(tx)),
    );
    nav = nav.child(
        el().key("browser-go")
            .h(28.0)
            .px(10.0)
            .center()
            .radius(RADIUS_MD)
            .fill(t.raised)
            .border(crate::theme::HAIRLINE, t.hairline)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("browser.go"))
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.navigate_browser(tx))
            .child(
                text(crate::t!("browser.go"))
                    .font(FONT_CAPTION)
                    .color(t.text_secondary),
            ),
    );
    let status = match browser.status() {
        EngineStatus::Ready => crate::t!("browser.engine_ready").to_string(),
        EngineStatus::Connecting => crate::t!("browser.connecting").to_string(),
        EngineStatus::Unchecked => crate::t!("browser.engine_checking").to_string(),
        EngineStatus::Downloading {
            downloaded_bytes,
            total_bytes,
        } => match total_bytes {
            Some(total) if total > 0 => crate::t!(
                "browser.engine_downloading",
                percent = (downloaded_bytes.saturating_mul(100) / total).min(100)
            ),
            _ => crate::t!("browser.engine_downloading_bytes").to_string(),
        },
        EngineStatus::Verifying => crate::t!("browser.engine_verifying").to_string(),
        EngineStatus::Paused(_) => crate::t!("browser.engine_paused").to_string(),
        EngineStatus::Installed => crate::t!("browser.engine_installed").to_string(),
        EngineStatus::Failed(failure) => match failure.fault {
            browser_pane::installer::Fault::NotPublished => {
                crate::t!("browser.engine_unavailable").to_string()
            }
            browser_pane::installer::Fault::Stopped { .. }
            | browser_pane::installer::Fault::Exited(_) => {
                crate::t!("browser.engine_stopped").to_string()
            }
            _ => crate::t!("browser.engine_failed").to_string(),
        },
        EngineStatus::NotInstalled | EngineStatus::Unsupported => {
            crate::t!("browser.engine_unavailable").to_string()
        }
    };
    let mut body = col().w_full().grow(1.0).min_h(0.0);
    if let Some(id) = app.browser_tab {
        let surface = browser
            .surface_el("browser-surface", id, scale, 1.0, host, pressed)
            .grow(1.0);
        body = body.child(
            col()
                .key("browser-surface-stack")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(surface),
        );
    } else {
        body = body.child(
            col().w_full().grow(1.0).padding(20.0).child(
                text(crate::t!("browser.open_page_hint"))
                    .font(FONT_SMALL)
                    .color(t.text_secondary),
            ),
        );
    }
    col()
        .key("browser-page")
        .w_full()
        .h_full()
        .child(tabs)
        .child(nav)
        .child(
            row().w_full().h(28.0).px(8.0).center_y().child(
                text(status)
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .single_line()
                    .truncate(),
            ),
        )
        .child(body)
}

fn nav_button(
    t: &Theme,
    glyph: &'static str,
    label: &'static str,
    action: impl Fn(&mut App) + 'static,
) -> El {
    el().h(28.0)
        .w(28.0)
        .center()
        .radius(crate::theme::RADIUS_SM)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(action)
        .child(text(glyph).font(FONT_UI).color(t.text_secondary))
}
