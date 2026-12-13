//! Review changes: a file list and unified line diffs from write/edit metadata.

use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, ReviewTab, View};
use crate::review::{LineKind, ReviewFile};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::{button, button_danger};
use crate::ui::panel;

mod threads;

use threads::pr_threads_section;

/// Inline two-step confirm keys live in `app.expanded` (permission-dropdown
/// precedent): first tap arms, second tap executes; disarm happens on
/// proceed/cancel only, exactly like `permission_confirm_danger`.
const ARM_PREFIX: &str = "forge-arm:";

fn arm_key(kind: &str, target: &str) -> String {
    format!("{ARM_PREFIX}{kind}:{target}")
}

/// Arm (or toggle off) one inline two-step confirm.
fn toggle_arm(app: &mut App, key: &str) -> bool {
    if app.expanded.remove(key) {
        false
    } else {
        app.expanded.retain(|k| !k.starts_with(ARM_PREFIX));
        app.expanded.insert(key.to_string());
        true
    }
}

fn is_armed(app: &App, key: &str) -> bool {
    app.expanded.contains(key)
}

fn disarm(app: &mut App, key: &str) {
    app.expanded.remove(key);
}

/// Full-page review view.
pub fn view(app: &App, t: &Theme) -> El {
    let review = &app.session.review;
    let subtitle = if app.review_tab == ReviewTab::PullRequests {
        match &app.pull_requests {
            Some(prs) => crate::t!(
                "review.subtitle_prs",
                count = prs.len(),
                workspace = app.session.workspace
            ),
            None => crate::t!("review.subtitle_prs_none").to_string(),
        }
    } else if review.is_empty() {
        crate::t!("review.no_changes").to_string()
    } else {
        match (review.file_count() == 1, review.hunk_count() == 1) {
            (true, true) => crate::t!(
                "review.subtitle_1f_1h",
                files = review.file_count(),
                hunks = review.hunk_count(),
                title = app.session.title
            ),
            (true, false) => crate::t!(
                "review.subtitle_1f_mh",
                files = review.file_count(),
                hunks = review.hunk_count(),
                title = app.session.title
            ),
            (false, true) => crate::t!(
                "review.subtitle_mf_1h",
                files = review.file_count(),
                hunks = review.hunk_count(),
                title = app.session.title
            ),
            (false, false) => crate::t!(
                "review.subtitle_mf_mh",
                files = review.file_count(),
                hunks = review.hunk_count(),
                title = app.session.title
            ),
        }
    };
    let actions = vec![
        panel::action(
            t,
            &icons::ARROW_LEFT,
            crate::t!("review.back"),
            |app: &mut App| {
                app.view = View::Session;
            },
        ),
        panel::action(
            t,
            &icons::ARROW_UNDO_DOWN,
            crate::t!("review.ask_review"),
            |app| {
                app.new_session();
                app.draft = rune::TextEdit::new(
                    "Review the changes in this session: check correctness, edge cases, and tests. List findings by file with severity.",
                );
                app.view = View::Session;
            },
        ),
    ];
    let title = if app.review_tab == ReviewTab::PullRequests {
        crate::t!("review.title_prs")
    } else {
        crate::t!("header.review_changes_label")
    };
    let header = panel::header(t, title, &subtitle, actions);
    let tabs =
        row()
            .w_full()
            .gap(6.0)
            .padding(10.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
            .child(
                button(
                    t,
                    crate::t!("review.tab_changes"),
                    app.review_tab == ReviewTab::Changes,
                    false,
                )
                .on_press(|app: &mut App| app.review_tab = ReviewTab::Changes),
            )
            .child(
                button(
                    t,
                    crate::t!("review.title_prs"),
                    app.review_tab == ReviewTab::PullRequests,
                    false,
                )
                .on_press(|app: &mut App| {
                    app.review_tab = ReviewTab::PullRequests;
                    if app.pull_requests.is_none() {
                        app.load_pull_requests();
                    }
                    app.load_forge_readiness();
                }),
            )
            .child(if app.review_tab == ReviewTab::PullRequests {
                panel::action(
                    t,
                    &icons::REFRESH,
                    crate::t!("review.refresh_prs"),
                    |app: &mut App| {
                        app.load_pull_requests();
                        app.load_forge_readiness();
                    },
                )
            } else {
                el()
            })
            .child(if app.review_tab == ReviewTab::PullRequests {
                button(
                    t,
                    if app.forge_readiness.as_ref().is_some_and(|readiness| {
                        readiness.kind() == crate::forge::ForgeKind::GitLab
                    }) {
                        crate::t!("review.gitlab_sign_in")
                    } else {
                        crate::t!("review.github_sign_in")
                    },
                    false,
                    false,
                )
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.forge_sign_in(tx))
            } else {
                el()
            })
            .child(if app.review_tab == ReviewTab::PullRequests {
                match &app.forge_readiness {
                    Some(readiness) => panel::badge(
                        t,
                        &readiness.badge_label(),
                        match readiness {
                            crate::review::ForgeReadiness::Ready { .. } => t.success,
                            crate::review::ForgeReadiness::Unauthenticated { .. } => t.warning,
                            crate::review::ForgeReadiness::Unavailable { .. } => t.danger,
                        },
                    ),
                    None => el(),
                }
            } else {
                el()
            });
    let body = if app.review_tab == ReviewTab::PullRequests {
        pull_requests(app, t)
    } else if review.is_empty() {
        panel::empty(
            t,
            &icons::UNIFIED,
            crate::t!("review.nothing_title"),
            crate::t!("review.nothing_body"),
            Vec::new(),
        )
    } else {
        let selected = app.review_file.min(review.files.len().saturating_sub(1));
        let file = &review.files[selected];
        row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(file_list(app, t, selected))
            .child(el().w(1.0).h_full().fill(t.hairline_weak))
            .child(diff_pane(app, t, file))
    };
    col()
        .key("review-page")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(header)
        .child(tabs)
        .child(body.grow(1.0))
}

fn hunk_state_badge(t: &Theme, state: crate::hunk::HunkState) -> El {
    if state.label().is_empty() {
        el()
    } else {
        panel::badge(
            t,
            state.label(),
            match state {
                crate::hunk::HunkState::Applied => t.success,
                crate::hunk::HunkState::Reverted => t.warning,
                crate::hunk::HunkState::Pending => t.text_faint,
            },
        )
    }
}

fn hunk_op_button(t: &Theme, file: &ReviewFile, index: usize) -> El {
    let path = file.path.clone();
    if file.hunks[index].state == crate::hunk::HunkState::Reverted {
        button(t, crate::t!("hunk.op_apply"), false, false).on_press(move |app: &mut App| {
            app.open_hunk_op(path.clone(), Some(index), crate::hunk::HunkOp::Apply);
        })
    } else {
        button(t, crate::t!("hunk.op_revert"), false, false).on_press(move |app: &mut App| {
            app.open_hunk_op(path.clone(), Some(index), crate::hunk::HunkOp::Revert);
        })
    }
}

fn pull_requests(app: &App, t: &Theme) -> El {
    let gitlab = app
        .forge_readiness
        .as_ref()
        .is_some_and(|r| r.kind() == crate::forge::ForgeKind::GitLab);
    if app.prs_busy {
        return panel::empty(
            t,
            &icons::GITHUB,
            if gitlab {
                crate::t!("review.loading_mrs_title")
            } else {
                crate::t!("review.loading_prs_title")
            },
            if gitlab {
                crate::t!("review.loading_mrs_body")
            } else {
                crate::t!("review.loading_prs_body")
            },
            Vec::new(),
        );
    }
    if let Some(error) = &app.prs_error {
        return panel::empty(
            t,
            &icons::GITHUB,
            if gitlab {
                crate::t!("review.mrs_unavailable_title")
            } else {
                crate::t!("review.prs_unavailable_title")
            },
            error,
            vec![panel::action(
                t,
                &icons::REFRESH,
                crate::t!("extensions.common.retry"),
                |app: &mut App| app.load_pull_requests(),
            )],
        );
    }
    let Some(prs) = &app.pull_requests else {
        return panel::empty(
            t,
            &icons::GITHUB,
            crate::t!("review.title_prs"),
            if gitlab {
                crate::t!("review.mrs_load_body")
            } else {
                crate::t!("review.prs_load_body")
            },
            vec![panel::action(
                t,
                &icons::REFRESH,
                crate::t!("review.load"),
                |app: &mut App| app.load_pull_requests(),
            )],
        );
    };
    if prs.is_empty() {
        return panel::empty(
            t,
            &icons::GITHUB,
            if gitlab {
                crate::t!("review.no_mrs_title")
            } else {
                crate::t!("review.no_prs_title")
            },
            if gitlab {
                crate::t!("review.no_mrs_body")
            } else {
                crate::t!("review.no_prs_body")
            },
            Vec::new(),
        );
    }
    let mut rows = col().w_full().gap(8.0).padding(12.0);
    rows = rows.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(create_pr_button(app, t))
            .child(
                text(
                    if app
                        .forge_readiness
                        .as_ref()
                        .is_some_and(|r| r.kind() == crate::forge::ForgeKind::GitLab)
                    {
                        crate::t!("review.create_mr_note")
                    } else {
                        crate::t!("review.create_pr_note")
                    },
                )
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .grow(1.0),
            ),
    );
    for pr in prs {
        let mut header = row().w_full().gap(8.0).center_y().child(
            text(format!("#{} {}", pr.number, pr.title))
                .font(FONT_UI_MED)
                .color(t.text)
                .grow(1.0),
        );
        if pr.draft {
            header = header.child(panel::badge(
                t,
                crate::t!("review.draft_badge"),
                t.text_faint,
            ));
        }
        if let Some(review) = &pr.review {
            header = header.child(panel::badge(t, review, t.info));
        }
        let url = pr.url.clone();
        header = header.child(
            button(t, crate::t!("inspector.files.open"), false, false)
                .on_press(move |app: &mut App| app.open_pull_request(&url)),
        );
        let number = pr.number;
        let title = pr.title.clone();
        header = header.child(
            button(t, crate::t!("review.review_action"), false, false).on_press(
                move |app: &mut App| {
                    app.review_pull_request(number, &title);
                },
            ),
        );
        let diff_number = pr.number;
        header = header.child(
            button(t, crate::t!("tool_card.diff"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_pull_diff(diff_number, tx);
                },
            ),
        );
        let approve_number = pr.number;
        header = header.child(
            button(t, crate::t!("review.approve"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_pr_review(approve_number, true, tx);
                },
            ),
        );
        let comment_number = pr.number;
        header = header.child(
            button(t, crate::t!("review.comment"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_pr_review(comment_number, false, tx);
                },
            ),
        );
        let inline_number = pr.number;
        header = header.child(
            button(t, crate::t!("review.inline"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_pr_inline(inline_number, tx);
                },
            ),
        );
        rows = rows.child(
            col()
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .child(header)
                .child(
                    text(format!("{} · {}", pr.author, pr.head_ref))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(pr_comment_row(app, t, pr.number, &pr.head_ref))
                .child(pr_threads_section(app, t, pr.number)),
        );
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(rows)
}

/// Two-step create-PR/MR: first tap arms with a confirm label, second tap
/// creates from the current branch (title derived from the session title,
/// never the draft; body stays empty, editable via the repo afterwards).
fn create_pr_button(app: &App, t: &Theme) -> El {
    let gitlab = app
        .forge_readiness
        .as_ref()
        .is_some_and(|r| r.kind() == crate::forge::ForgeKind::GitLab);
    let key = arm_key("create-pr", "current");
    let armed = is_armed(app, &key);
    let armed_key = key.clone();
    let title = app.session.title.clone();
    let label = if armed {
        crate::t!("review.create_pr_confirm")
    } else if gitlab {
        crate::t!("review.create_mr")
    } else {
        crate::t!("review.create_pr")
    };
    let widget = if armed {
        button(t, label, true, false)
    } else {
        button(t, label, false, false)
    };
    widget.on_press(move |app: &mut App, tx: &mut rune::Tx| {
        if is_armed(app, &armed_key) {
            disarm(app, &armed_key);
            app.create_pull_request(title.clone(), String::new(), String::new(), tx);
        } else {
            toggle_arm(app, &armed_key);
        }
    })
}

/// Plain comment composer for one PR row. Reuses the review-dialog draft
/// field (`pr_review_body`); posting runs the comment builder, not the
/// review-submit path (which would send a review instead).
fn pr_comment_row(app: &App, t: &Theme, number: u64, _head_ref: &str) -> El {
    let open_key = format!("forge-comment-open:{number}");
    if !app.expanded.contains(&open_key) {
        let toggle_key = open_key.clone();
        return row().w_full().gap(8.0).child(
            button(t, crate::t!("review.comment"), false, false).on_press(move |app: &mut App| {
                app.expanded.insert(toggle_key.clone());
            }),
        );
    }
    let send_key = arm_key("comment", &number.to_string());
    let armed = is_armed(app, &send_key);
    let armed_key = send_key.clone();
    let close_key = open_key.clone();
    let send_label = if armed {
        crate::t!("review.comment_confirm")
    } else {
        crate::t!("review.comment_send")
    };
    let send = if armed {
        button(t, send_label, true, false)
    } else {
        button(t, send_label, false, false)
    };
    let send_close_key = close_key.clone();
    let send_armed_key = armed_key.clone();
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            rune::text_input(&app.pr_review_body, FONT_UI)
                .key(format!("forge-comment-body-{number}"))
                .grow(1.0)
                .h(32.0)
                .color(t.text)
                .caret(t.accent, t.selected)
                .placeholder(
                    crate::t!("dialogs.pr_review.body_placeholder"),
                    t.text_faint,
                )
                .on_edit(|app: &mut App| &mut app.pr_review_body),
        )
        .child(send.on_press(move |app: &mut App, tx: &mut rune::Tx| {
            if is_armed(app, &send_armed_key) {
                disarm(app, &send_armed_key);
                let body = app.pr_review_body.text.clone();
                app.pr_review_body = rune::TextEdit::new("");
                app.expanded.remove(&send_close_key);
                app.comment_pull_request(number, body, tx);
            } else {
                toggle_arm(app, &send_armed_key);
            }
        }))
        .child(
            button(t, crate::t!("dialogs.common.cancel"), false, false).on_press(
                move |app: &mut App| {
                    app.expanded.remove(&close_key);
                    disarm(app, &armed_key);
                },
            ),
        )
}

fn file_list(app: &App, t: &Theme, selected: usize) -> El {
    let mut rows = col().w_full().gap(2.0).padding(10.0);
    for (index, file) in app.session.review.files.iter().enumerate() {
        rows = rows.child(file_row(t, file, index, index == selected));
    }
    col()
        .key("review-files")
        .w(260.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(rows)
}

fn file_row(t: &Theme, file: &ReviewFile, index: usize, selected: bool) -> El {
    let path = file.path.clone();
    let (dir, name) = match path.rsplit_once('/') {
        Some((dir, name)) => (dir.to_string(), name.to_string()),
        None => (String::new(), path.clone()),
    };
    let hunks = if file.hunks.len() == 1 {
        crate::t!("review.hunks_one").to_string()
    } else {
        crate::t!("review.hunks_many", count = file.hunks.len())
    };
    let mut row_el = row()
        .key(format!("review-file-{index}"))
        .w_full()
        .padding(8.0)
        .gap(8.0)
        .radius(RADIUS_MD)
        .cursor(Cursor::Pointer)
        .hover(t.hover)
        .role("button")
        .label(crate::t!("review.file_label", path = path))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.review_file = index);
    if selected {
        row_el = row_el.fill(t.selected);
    }
    row_el
        .child(rune::icon(&icons::FILE_DOCUMENT, 14.0).color(t.text_faint))
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(1.0)
                .grow(1.0)
                .child(
                    text(name)
                        .font(if selected { FONT_UI_MED } else { FONT_UI })
                        .color(if selected { t.text } else { t.text_secondary })
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(dir)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
        .child(text(hunks).font(FONT_CAPTION).color(t.text_faint))
}

fn diff_line_text(prefix: &str, line: &str) -> String {
    format!("{prefix}{line}")
}

/// Two-step discard: first tap arms (label flips to the tap-to-confirm
/// string), second tap runs `git restore`. Danger styling throughout.
fn discard_button(app: &App, t: &Theme, path: &str) -> El {
    let key = arm_key("discard", path);
    let armed = is_armed(app, &key);
    let discard_path = path.to_string();
    let armed_key = key.clone();
    let widget = if armed {
        button_danger(t, crate::t!("review.discard_confirm"), false)
    } else {
        button(t, crate::t!("review.discard_file"), false, false)
    };
    widget.on_press(move |app: &mut App, tx: &mut rune::Tx| {
        if is_armed(app, &armed_key) {
            disarm(app, &armed_key);
            app.discard_review_file(&discard_path, tx);
        } else {
            toggle_arm(app, &armed_key);
        }
    })
}

fn diff_pane(app: &App, t: &Theme, file: &ReviewFile) -> El {
    let path = file.path.clone();
    let any_reverted = file
        .hunks
        .iter()
        .any(|hunk| hunk.state == crate::hunk::HunkState::Reverted);
    let any_live = file
        .hunks
        .iter()
        .any(|hunk| hunk.state != crate::hunk::HunkState::Reverted);
    let mut header = row()
        .w_full()
        .gap(8.0)
        .child(
            text(file.path.clone())
                .font(FONT_CODE)
                .color(t.text_secondary)
                .grow(1.0),
        )
        .child(
            text(if file.hunks.len() == 1 {
                crate::t!("review.hunks_count_one", count = file.hunks.len())
            } else {
                crate::t!("review.hunks_count_many", count = file.hunks.len())
            })
            .font(FONT_CAPTION)
            .color(t.text_faint),
        );
    if any_live {
        let revert_path = path.clone();
        header = header.child(
            button(t, crate::t!("review.revert_all"), false, false).on_press(
                move |app: &mut App| {
                    app.open_hunk_op(revert_path.clone(), None, crate::hunk::HunkOp::Revert);
                },
            ),
        );
    }
    if any_reverted {
        let apply_path = path.clone();
        header = header.child(
            button(t, crate::t!("review.apply_all"), false, false).on_press(
                move |app: &mut App| {
                    app.open_hunk_op(apply_path.clone(), None, crate::hunk::HunkOp::Apply);
                },
            ),
        );
    }
    let stage_path = path.clone();
    header = header.child(
        button(t, crate::t!("review.stage_file"), false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.stage_review_file(&stage_path, tx);
            },
        ),
    );
    let unstage_path = path.clone();
    header = header.child(
        button(t, crate::t!("review.unstage_file"), false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.unstage_review_file(&unstage_path, tx);
            },
        ),
    );
    header = header.child(discard_button(app, t, &path));
    let mut content = col()
        .w_full()
        .max_w(780.0)
        .self_center()
        .padding(20.0)
        .gap(14.0);
    content = content.child(header);
    for (index, hunk) in file.hunks.iter().enumerate() {
        let mut block = col()
            .w_full()
            .radius(RADIUS_MD)
            .border(1.0, t.hairline_weak)
            .child(
                row()
                    .w_full()
                    .padding(6.0)
                    .px(10.0)
                    .fill(t.raised)
                    .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
                    .child(
                        text(crate::t!("review.hunk_title", index = index + 1))
                            .font(FONT_CAPTION)
                            .color(t.text_faint)
                            .grow(1.0),
                    )
                    .child(hunk_state_badge(t, hunk.state))
                    .child(hunk_op_button(t, file, index)),
            );
        for line in crate::review::hunk_lines(hunk) {
            let (fill, ink) = match line.kind {
                LineKind::Added => (t.success.alpha(0.10), t.success),
                LineKind::Removed => (t.danger.alpha(0.10), t.danger),
                LineKind::Context => (rune::Color::TRANSPARENT, t.text_tertiary),
            };
            let prefix = match line.kind {
                LineKind::Added => "+",
                LineKind::Removed => "-",
                LineKind::Context => " ",
            };
            block = block.child(
                row().w_full().padding(1.0).px(10.0).fill(fill).child(
                    text(diff_line_text(prefix, &line.text))
                        .font(FONT_CODE)
                        .color(ink)
                        .wrap(),
                ),
            );
        }
        content = content.child(block);
    }
    col()
        .key("review-diff")
        .w_full()
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(content)
}
