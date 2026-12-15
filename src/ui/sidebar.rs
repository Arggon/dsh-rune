use rune::{Cursor, El, ScrollSpec, col, el, row};
use rune_theme_opencode::icons;

use crate::app::{App, SettingsTab, View, runtime_presentation};
use crate::theme::{CTRL_H, FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

type RecentSessions<'a> = Vec<(usize, &'a crate::history::SessionSummary)>;

pub fn view(app: &App, t: &Theme) -> El {
    let mut rows = col().w_full().gap(2.0);
    rows = rows.child(session_row(app, t, None, true));
    let query = app.session_query.text.trim().to_lowercase();
    let mut archived_saved: Vec<usize> = Vec::new();
    for (index, session) in app.saved.iter().enumerate() {
        if app.session_state.archived.contains(&session.id) {
            archived_saved.push(index);
            continue;
        }
        if !matches_query(&query, &session.title, &session.workspace, &session.id) {
            continue;
        }
        rows = rows.child(session_row(app, t, Some(index), false));
    }
    let recent: RecentSessions = app
        .history
        .iter()
        .enumerate()
        .filter(|(_, summary)| {
            summary.id != app.session.id
                && !app.saved.iter().any(|session| session.id == summary.id)
        })
        .filter(|(_, summary)| {
            matches_query(&query, &summary.title, &summary.workspace, &summary.id)
        })
        .collect();
    let (recent, archived_recent): (RecentSessions, RecentSessions) = recent
        .into_iter()
        .partition(|(_, summary)| !app.session_state.archived.contains(&summary.id));
    let (pinned, recent): (Vec<_>, Vec<_>) = recent
        .into_iter()
        .partition(|(_, summary)| app.session_state.pinned.contains(&summary.id));
    if !pinned.is_empty() {
        rows = rows.child(section_label(t, crate::t!("sidebar.pinned")));
        for (index, summary) in pinned {
            rows = rows.child(history_row(app, t, index, summary));
        }
    }
    if !recent.is_empty() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        let mut group = "";
        for (index, summary) in recent {
            let next = history_group(summary.created_at, now);
            if next != group {
                group = next;
                rows = rows.child(section_label(t, group));
            }
            rows = rows.child(history_row(app, t, index, summary));
        }
    }
    if !archived_saved.is_empty() || !archived_recent.is_empty() {
        rows = rows.child(section_label(t, crate::t!("sidebar.archived")));
        for index in archived_saved {
            rows = rows.child(session_row(app, t, Some(index), false));
        }
        for (index, summary) in archived_recent {
            rows = rows.child(history_row(app, t, index, summary));
        }
    }

    let brand = row()
        .w_full()
        .h(44.0)
        .px(8.0)
        .center_y()
        .justify_between()
        .child(crate::brand::wordmark(t, 18.0))
        .child(
            rune::el()
                .size(28.0, 28.0)
                .center()
                .radius(crate::theme::RADIUS_MD)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("sidebar.hide_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.sidebar_open = false)
                .child(rune::icon(&icons::SIDEBAR, 16.0).color(t.text_faint)),
        );

    let new_session = row()
        .key("new-session")
        .w_full()
        .h(CTRL_H)
        .px(10.0)
        .center_y()
        .gap(8.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("session.new_session"))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App| app.new_session())
        .child(rune::icon(&icons::PLUS, 16.0).color(t.accent_text))
        .child(
            rune::text(crate::t!("session.new_session"))
                .font(FONT_UI)
                .color(t.text_secondary)
                .grow(1.0),
        )
        .child(
            rune::text(crate::t!("sidebar.ctrl_n_keycap"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );

    let search = rune::text_input(&app.session_query, FONT_UI)
        .key("session-search")
        .label(crate::t!("sidebar.search_label"))
        .placeholder(crate::t!("sidebar.search_label"), t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(6.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.session_query);

    let automation_count = app
        .automation
        .iter()
        .filter(|task| task.status == "active")
        .count();
    let nav = col()
        .w_full()
        .gap(2.0)
        .pt(4.0)
        .child(nav_row(
            app,
            t,
            View::Session,
            &icons::COMMENT,
            crate::t!("sidebar.nav_sessions"),
            None,
        ))
        .child(nav_row(
            app,
            t,
            View::Workspaces,
            &icons::FOLDER,
            crate::t!("sidebar.nav_workspaces"),
            (!app.workspaces.is_empty()).then_some(app.workspaces.len()),
        ))
        .child(nav_row(
            app,
            t,
            View::Automation,
            &icons::OUTLINE_ROTATE_CLOCKWISE,
            crate::t!("sidebar.nav_automation"),
            (automation_count > 0).then_some(automation_count),
        ))
        .child(nav_row(
            app,
            t,
            View::Extensions,
            &icons::EXTENSIONS,
            crate::t!("extensions.title"),
            app.profile.as_ref().map(|profile| profile.plugins.len()),
        ))
        .child(nav_row(
            app,
            t,
            View::Browser,
            &icons::WINDOW_ANALYTICS,
            crate::t!("sidebar.nav_browser"),
            app.browser.as_ref().map(|browser| browser.tabs().len()),
        ))
        .child(nav_row(
            app,
            t,
            View::Settings,
            &icons::SETTINGS_GEAR,
            crate::t!("settings.common.title"),
            None,
        ));

    let footer = col()
        .w_full()
        .gap(4.0)
        .pt(8.0)
        .child(footer_row(
            t,
            &icons::FOLDER,
            &app.session.workspace_label(),
        ))
        .child(runtime_row(app, t));

    col()
        .key("sidebar")
        .w(app.session_state.sidebar_width())
        .h_full()
        .min_h(0.0)
        .pr(12.0)
        .gap(8.0)
        .child(brand)
        .child(new_session)
        .child(search)
        .child(nav)
        .child(
            col()
                .role("list")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
        .child(footer)
}

fn nav_row(
    app: &App,
    t: &Theme,
    view: View,
    icon: &'static rune::Icon,
    label: &str,
    count: Option<usize>,
) -> El {
    let active = app.view == view;
    let mut row_el = row()
        .key(format!("nav-{}", view.stable_name()))
        .w_full()
        .h(CTRL_H)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            if view == View::Extensions {
                let tab = app.extensions_tab;
                app.track_sidebar_click("plugin");
                app.open_extensions(tab);
            } else if view == View::Automation {
                app.track_sidebar_click("cron");
                app.view = view;
            } else if view == View::Browser {
                app.open_browser(tx);
            } else {
                app.view = view;
            }
        });
    if active {
        row_el = row_el.fill(t.selected);
    }
    let mut row_el = row_el
        .child(rune::icon(icon, 16.0).color(if active { t.accent_text } else { t.text_tertiary }))
        .child(
            rune::text(label.to_string())
                .font(if active { FONT_UI_MED } else { FONT_UI })
                .color(if active { t.text } else { t.text_secondary })
                .grow(1.0),
        );
    if let Some(count) = count {
        row_el = row_el.child(
            rune::text(count.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    row_el
}

fn session_row(app: &App, t: &Theme, index: Option<usize>, current: bool) -> El {
    let (title, workspace, status) = match index {
        Some(index) => {
            let Some(session) = app.saved.get(index) else {
                return rune::el();
            };
            (
                if session.title.is_empty() {
                    crate::t!("session.new_session").to_string()
                } else {
                    session.title.clone()
                },
                session.workspace_label(),
                session.status,
            )
        }
        None => (
            if app.session.title.is_empty() {
                crate::t!("session.new_session").to_string()
            } else {
                app.session.title.clone()
            },
            app.session.workspace_label(),
            app.session.status,
        ),
    };
    let selected = current;
    let menu_id = match index {
        Some(index) => app.saved.get(index).map(|session| session.id.clone()),
        None => Some(app.session.id.clone()),
    }
    .unwrap_or_default();
    let menu_title = title.clone();
    let mut row_el = row()
        .key(match index {
            Some(index) => format!("session-{index}"),
            None => "session-current".to_string(),
        })
        .w_full()
        .min_h(40.0)
        .px(8.0)
        .py(5.0)
        .gap(8.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(title.clone())
        .focusable(true)
        .tab_always(true)
        .focus_on_press()
        .press_on_return()
        .on_press(move |app: &mut App| {
            if let Some(index) = index {
                app.open_saved(index);
            }
            app.view = View::Session;
        })
        .on_secondary_press(move |app: &mut App, _, _| {
            app.overlay = crate::app::Overlay::SessionMenu {
                id: menu_id.clone(),
                title: menu_title.clone(),
            };
        })
        .on_key_preview(
            move |app: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx| {
                crate::entry::keyboard::session_row_key(app, index, event, tx)
            },
        );
    if selected {
        row_el = row_el.fill(t.selected);
    }
    let text_col = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(
            rune::el()
                .key(match index {
                    Some(index) => format!("session-open-{index}"),
                    None => "session-open-current".to_string(),
                })
                .w_full()
                .cursor(Cursor::Pointer)
                .role("button")
                .label(title.clone())
                .focusable(true)
                .tab_always(true)
                .focus_on_press()
                .press_on_return()
                .on_press(move |app: &mut App| {
                    if let Some(index) = index {
                        app.open_saved(index);
                    }
                    app.view = View::Session;
                })
                .child(
                    rune::text(title)
                        .font(if selected { FONT_UI_MED } else { FONT_UI })
                        .color(if selected { t.text } else { t.text_secondary })
                        .w_full()
                        .single_line()
                        .truncate(),
                ),
        )
        .child(
            rune::text(workspace)
                .font(FONT_SMALL)
                .color(t.text_faint)
                .w_full()
                .single_line()
                .truncate(),
        );
    let (session_id, updated_at) = match index {
        Some(index) => app
            .saved
            .get(index)
            .map(|session| (session.id.clone(), session.updated_at))
            .unwrap_or_default(),
        None => (app.session.id.clone(), app.session.updated_at),
    };
    let unread = app.session_state.is_unread(&session_id, updated_at);
    let dot_color = match crate::session_state::row_dot(status, unread) {
        crate::session_state::RowDot::Failed => Some(t.danger),
        crate::session_state::RowDot::Running => Some(
            runtime_presentation(None, status, t)
                .dot
                .unwrap_or(t.accent),
        ),
        crate::session_state::RowDot::Unread => Some(t.accent),
        crate::session_state::RowDot::None => None,
    };
    let mut el = row_el;
    if selected {
        el = el.child(
            rune::el()
                .w(3.0)
                .h(24.0)
                .radius(1.5)
                .fill(t.accent),
        );
    }
    el = el.child(text_col);
    if let Some(color) = dot_color {
        el = el.child(rune::el().size(6.0, 6.0).radius(3.0).fill(color));
    }
    el
}

fn footer_row(t: &Theme, icon: &'static rune::Icon, label: &str) -> El {
    row()
        .key("sidebar-workspace")
        .w_full()
        .h(28.0)
        .px(8.0)
        .center_y()
        .gap(8.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("sidebar.workspaces_label", workspace = label))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App| app.view = View::Workspaces)
        .child(rune::icon(icon, 14.0).color(t.text_faint))
        .child(
            rune::text(label)
                .font(FONT_SMALL)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .grow(1.0),
        )
}

fn section_label(t: &Theme, label: &str) -> El {
    row()
        .w_full()
        .h(28.0)
        .px(8.0)
        .center_y()
        .child(rune::text(label).font(FONT_CAPTION).color(t.text_faint))
}

fn history_row(app: &App, t: &Theme, index: usize, summary: &crate::history::SessionSummary) -> El {
    let title = if summary.title.is_empty() {
        crate::t!("sidebar.untitled").to_string()
    } else {
        summary.title.clone()
    };
    let workspace = if app.held_sessions.contains(&summary.id) {
        crate::t!(
            "sidebar.held_workspace",
            workspace = workspace_label(&summary.workspace)
        )
    } else {
        workspace_label(&summary.workspace)
    };
    let active = summary.id == app.session.id;
    let unread = app
        .session_state
        .is_unread(&summary.id, summary.modified_at);
    let menu_id = summary.id.clone();
    let menu_title = title.clone();
    row()
        .key(format!("history-{index}"))
        .w_full()
        .min_h(40.0)
        .px(8.0)
        .py(5.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(title.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.open_history(index);
            app.view = View::Session;
        })
        .on_secondary_press(move |app: &mut App, _, _| {
            app.overlay = crate::app::Overlay::SessionMenu {
                id: menu_id.clone(),
                title: menu_title.clone(),
            };
        })
        .child(if unread {
            el().size(6.0, 6.0).radius(3.0).fill(t.accent)
        } else {
            el()
        })
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    rune::text(title)
                        .font(if active { FONT_UI_MED } else { FONT_UI })
                        .color(if active { t.text } else { t.text_secondary })
                        .w_full()
                        .single_line()
                        .truncate(),
                )
                .child(
                    rune::text(workspace)
                        .font(FONT_SMALL)
                        .color(t.text_faint)
                        .w_full()
                        .single_line()
                        .truncate(),
                ),
        )
}

fn workspace_label(path: &str) -> String {
    let parts: Vec<&str> = path
        .trim_end_matches('/')
        .rsplit('/')
        .filter(|part| !part.is_empty())
        .take(2)
        .collect();
    match parts.as_slice() {
        [a, b] => format!("{b}/{a}"),
        [a] => (*a).to_string(),
        _ => crate::t!("sidebar.no_workspace").to_string(),
    }
}

fn matches_query(query: &str, title: &str, workspace: &str, id: &str) -> bool {
    query.is_empty()
        || title.to_lowercase().contains(query)
        || workspace.to_lowercase().contains(query)
        || id.to_lowercase().contains(query)
}

fn history_group(created_at: u64, now: u64) -> &'static str {
    if created_at == 0 {
        return crate::t!("sidebar.group_older");
    }
    let days = now.saturating_sub(created_at) / 86_400_000;
    match days {
        0 => crate::t!("sidebar.group_today"),
        1 => crate::t!("sidebar.group_yesterday"),
        2..=6 => crate::t!("sidebar.group_earlier_week"),
        _ => crate::t!("sidebar.group_older"),
    }
}

fn runtime_row(app: &App, t: &Theme) -> El {
    let presentation = runtime_presentation(Some(&app.phase), app.session.status, t);
    let color = presentation.dot.unwrap_or(t.success);
    let label = presentation.label;
    row()
        .key("runtime-status")
        .w_full()
        .h(28.0)
        .px(8.0)
        .center_y()
        .gap(8.0)
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("sidebar.runtime_settings_label"))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App| app.open_settings(SettingsTab::Runtime))
        .child(rune::el().size(6.0, 6.0).radius(3.0).fill(color))
        .child(rune::text(label).font(FONT_SMALL).color(t.text_faint))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_on_title_workspace_and_id() {
        assert!(matches_query("", "Any", "/w", "id"));
        assert!(matches_query("fix", "Fix reconnect", "/w", "id"));
        assert!(matches_query("lumen", "Fix reconnect", "/work/lumen", "id"));
        assert!(matches_query("abc", "Fix reconnect", "/work/lumen", "abc"));
        assert!(!matches_query(
            "missing",
            "Fix reconnect",
            "/work/lumen",
            "abc"
        ));
    }

    #[test]
    fn groups_recent_days() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let now = 10 * 86_400_000;
        assert_eq!(history_group(now, now), "Today");
        assert_eq!(history_group(now - 86_400_000, now), "Yesterday");
        assert_eq!(
            history_group(now - 3 * 86_400_000, now),
            "Earlier this week"
        );
        assert_eq!(history_group(0, now), "Older");
        crate::i18n::set_locale("");
    }
}
