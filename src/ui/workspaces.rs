//! Host workspace registry: directories sessions can run in.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::theme::{FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

/// Panel body.
pub fn view(app: &App, t: &Theme) -> El {
    let mut header_actions = vec![panel::refresh_action(t)];
    header_actions.push(panel::action_tx(
        t,
        &icons::PLUS,
        crate::t!("workspaces.add"),
        |app: &mut App, tx: &mut rune::Tx| {
            app.add_workspace(tx);
        },
    ));
    header_actions.push(panel::action(
        t,
        &icons::PLUS,
        crate::t!("session.new_session"),
        |app: &mut App| {
            app.new_session();
            app.view = crate::app::View::Session;
        },
    ));
    let count = app.workspaces.len();
    let subtitle = if app.panel_busy {
        crate::t!("workspaces.reading_registry").to_string()
    } else {
        if count == 1 {
            crate::t!("workspaces.subtitle_one", count = count)
        } else {
            crate::t!("workspaces.subtitle_many", count = count)
        }
    };
    let removed_rows: Vec<crate::session_state::RemovedWorktree> = app
        .session_state
        .removed_worktrees
        .iter()
        .filter(|record| {
            app.workspaces
                .iter()
                .any(|row| std::path::Path::new(&row.path).starts_with(&record.repo_root))
        })
        .cloned()
        .collect();
    let mut body = if app.workspaces.is_empty() && removed_rows.is_empty() {
        panel::empty(
            t,
            &icons::FOLDER,
            crate::t!("workspaces.empty_title"),
            crate::t!("workspaces.empty_body"),
            vec![panel::action(
                t,
                &icons::REFRESH,
                crate::t!("panel.refresh"),
                |app: &mut App| app.refresh_panels(),
            )],
        )
    } else {
        let mut list = col().w_full().gap(8.0);
        for (index, workspace) in app.workspaces.iter().enumerate() {
            list = list.child(workspace_row(t, app, workspace, index));
        }
        list
    };
    if !removed_rows.is_empty() {
        let mut section = col().w_full().gap(8.0).child(
            text(crate::t!("workspaces.removed_title"))
                .font(FONT_UI_MED)
                .color(t.text),
        );
        for record in removed_rows {
            section = section.child(removed_row(t, &record));
        }
        body = body.child(section);
    }
    panel::page(
        t,
        crate::app::View::Workspaces.title(),
        &subtitle,
        header_actions,
        body,
    )
}

fn removed_row(t: &Theme, record: &crate::session_state::RemovedWorktree) -> El {
    let restore = record.clone();
    panel::card(t)
        .key(format!("removed-worktree-{}", record.branch))
        .padding(12.0)
        .hover(t.hover)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(rune::icon(&icons::BRANCH, 18.0).color(t.text_tertiary))
                .child(
                    col()
                        .w_full()
                        .min_w(0.0)
                        .gap(3.0)
                        .grow(1.0)
                        .child(text(record.branch.clone()).font(FONT_UI_MED).color(t.text))
                        .child(
                            text(record.path.display().to_string())
                                .font(FONT_CODE)
                                .color(t.text_faint)
                                .single_line()
                                .truncate(),
                        ),
                )
                .child(panel::action_tx(
                    t,
                    &icons::REFRESH,
                    crate::t!("workspaces.restore_worktree"),
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.restore_worktree_path(&restore, tx);
                    },
                )),
        )
}

fn workspace_row(
    t: &Theme,
    app: &App,
    workspace: &crate::dsh_state::Workspace,
    index: usize,
) -> El {
    let rename_id = workspace.id.clone();
    let rename_title = workspace.title.clone();
    let delete_id = workspace.id.clone();
    let delete_title = workspace.title.clone();
    let workspace_path = workspace.path.clone();
    // Pool membership via the shared pure helper (first component
    // below `<root>/.agents/worktrees/`); also the Enter name.
    let pool_name = crate::app::pool_relative_name(std::path::Path::new(&workspace.path));
    let is_pool_worktree = pool_name.is_some();
    // The active session is inside this row when its workspace path
    // is this row's path or nested below it and this row is a pool
    // checkout — the Exit gate.
    let session_inside_row = is_pool_worktree
        && !app.session.workspace.is_empty()
        && std::path::Path::new(&app.session.workspace).starts_with(&workspace.path);
    let remove_path = workspace.path.clone();
    let remove_branch = workspace.title.clone();
    let mut title_row = row().gap(8.0).center_y();
    title_row = title_row
        .child(
            text(workspace.title.clone())
                .font(FONT_UI_MED)
                .color(t.text),
        )
        .child(if workspace.is_default {
            panel::badge(t, crate::t!("workspaces.default_badge"), t.accent)
        } else {
            el()
        });
    let sessions = if workspace.session_ids.len() == 1 {
        crate::t!("workspaces.sessions_one").to_string()
    } else {
        crate::t!(
            "workspaces.sessions_many",
            count = workspace.session_ids.len()
        )
    };
    panel::card(t)
        .key(format!("workspace-{index}"))
        .padding(12.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("workspaces.start_label", title = workspace.title))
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
                .child(panel::action_tx(
                    t,
                    &icons::BRANCH,
                    crate::t!("workspaces.add_worktree"),
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.create_worktree_for(&workspace_path, tx);
                    },
                ))
                .child(match &pool_name {
                    Some(name) => {
                        let name = name.clone();
                        panel::action_tx(
                            t,
                            &icons::ENTER,
                            crate::t!("workspaces.enter_worktree"),
                            move |app: &mut App, tx: &mut rune::Tx| {
                                app.enter_worktree_named(&name, tx);
                            },
                        )
                    }
                    None => el(),
                })
                .child(if session_inside_row {
                    panel::action_tx(
                        t,
                        &icons::OUTLINE_UNDO,
                        crate::t!("workspaces.exit_worktree"),
                        move |app: &mut App, tx: &mut rune::Tx| {
                            app.exit_worktree(tx);
                        },
                    )
                } else {
                    el()
                })
                .child(if is_pool_worktree {
                    panel::action_tx(
                        t,
                        &icons::TRASH,
                        crate::t!("workspaces.remove_worktree"),
                        move |app: &mut App, tx: &mut rune::Tx| {
                            app.remove_worktree_path(
                                std::path::Path::new(&remove_path),
                                &remove_branch,
                                tx,
                            );
                        },
                    )
                } else {
                    el()
                })
                .child(panel::action_tx(
                    t,
                    &icons::PENCIL_LINE,
                    crate::t!("workspaces.rename"),
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_workspace_rename(&rename_id, &rename_title, tx);
                    },
                ))
                .child(panel::action(
                    t,
                    &icons::TRASH,
                    crate::t!("extensions.common.remove"),
                    move |app: &mut App| {
                        app.overlay = Overlay::DeleteWorkspace {
                            id: delete_id.clone(),
                            title: delete_title.clone(),
                        };
                    },
                ))
                .child(
                    row()
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .gap(5.0)
                        .radius(RADIUS_MD)
                        .border(1.0, t.hairline_weak)
                        .child(rune::icon(&icons::PROMPT, 13.0).color(t.text_faint))
                        .child(
                            text(crate::t!("session.new_session"))
                                .font(FONT_UI)
                                .color(t.text_secondary),
                        ),
                ),
        )
}
