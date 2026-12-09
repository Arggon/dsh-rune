//! Host workspace registry: directories sessions can run in.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

/// Panel body.
pub fn view(app: &App, t: &Theme) -> El {
    let mut header_actions = vec![panel::refresh_action(t)];
    header_actions.push(panel::action_tx(t, &icons::PLUS, "Add workspace", |app: &mut App, tx: &mut rune::Tx| {
        app.add_workspace(tx);
    }));
    header_actions.push(panel::action(t, &icons::PLUS, "New session", |app: &mut App| {
        app.new_session();
        app.view = crate::app::View::Session;
    }));
    let count = app.workspaces.len();
    let subtitle = if app.panel_busy {
        "Reading the Host workspace registry…".to_string()
    } else {
        format!(
            "{} {} · sessions run in a directory",
            count,
            if count == 1 { "workspace" } else { "workspaces" }
        )
    };
    let body = if app.workspaces.is_empty() {
        panel::empty(
            t,
            &icons::FOLDER,
            "No workspaces yet",
            "Start a session in a directory from the Session view; the Host registers it here, and every later session can reuse it.",
            vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| app.refresh_panels())],
        )
    } else {
        let mut list = col().w_full().gap(8.0);
        for (index, workspace) in app.workspaces.iter().enumerate() {
            list = list.child(workspace_row(t, workspace, index));
        }
        list
    };
    panel::page(t, "Workspaces", &subtitle, header_actions, body)
}

fn workspace_row(t: &Theme, workspace: &crate::dsh_state::Workspace, index: usize) -> El {
    let rename_id = workspace.id.clone();
    let rename_title = workspace.title.clone();
    let delete_id = workspace.id.clone();
    let mut title_row = row().gap(8.0).center_y();
    title_row = title_row
        .child(text(workspace.title.clone()).font(FONT_UI_MED).color(t.text))
        .child(if workspace.is_default {
            panel::badge(t, "Default", t.accent)
        } else {
            el()
        });
    let sessions = if workspace.session_ids.len() == 1 {
        "1 session".to_string()
    } else {
        format!("{} sessions", workspace.session_ids.len())
    };
    panel::card(t)
        .key(format!("workspace-{index}"))
        .padding(12.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(format!("Start a session in {}", workspace.title))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.start_in_workspace(index))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(rune::icon(&icons::FOLDER, 18.0).color(t.text_tertiary))
                .child(
                    col()
                        .w_full()
                        .min_w(0.0)
                        .gap(3.0)
                        .grow(1.0)
                        .child(title_row)
                        .child(
                            text(workspace.path.clone())
                                .font(FONT_CODE)
                                .color(t.text_faint)
                                .single_line()
                                .truncate(),
                        ),
                )
                .child(text(sessions).font(FONT_SMALL).color(t.text_faint))
                .child(
                    panel::action_tx(t, &icons::PENCIL_LINE, "Rename", move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_workspace_rename(&rename_id, &rename_title, tx);
                    }),
                )
                .child(
                    panel::action_tx(t, &icons::TRASH, "Remove", move |app: &mut App, tx: &mut rune::Tx| {
                        app.delete_workspace(&delete_id, tx);
                    }),
                )
                .child(
                    row()
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .gap(5.0)
                        .radius(RADIUS_MD)
                        .border(1.0, t.hairline_weak)
                        .child(rune::icon(&icons::PROMPT, 13.0).color(t.text_faint))
                        .child(text("New session").font(FONT_UI).color(t.text_secondary)),
                ),
        )
}
