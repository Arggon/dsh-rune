//! Review changes: a file list and unified line diffs from write/edit metadata.

use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, ReviewTab, View};
use crate::review::{LineKind, ReviewFile};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use crate::ui::panel;

/// Full-page review view.
pub fn view(app: &App, t: &Theme) -> El {
    let review = &app.session.review;
    let subtitle = if app.review_tab == ReviewTab::PullRequests {
        match &app.pull_requests {
            Some(prs) => format!("{} open pull requests · {}", prs.len(), app.session.workspace),
            None => "Open GitHub pull requests".to_string(),
        }
    } else if review.is_empty() {
        "No file changes in this session".to_string()
    } else {
        format!(
            "{} {} · {} {} · {}",
            review.file_count(),
            if review.file_count() == 1 { "file" } else { "files" },
            review.hunk_count(),
            if review.hunk_count() == 1 { "hunk" } else { "hunks" },
            app.session.title
        )
    };
    let actions = vec![
        panel::action(t, &icons::ARROW_LEFT, "Back to session", |app: &mut App| {
            app.view = View::Session;
        }),
        panel::action(t, &icons::ARROW_UNDO_DOWN, "Ask for a review", |app| {
            app.new_session();
            app.draft = rune::TextEdit::new(
                "Review the changes in this session: check correctness, edge cases, and tests. List findings by file with severity.",
            );
            app.view = View::Session;
        }),
    ];
    let title = if app.review_tab == ReviewTab::PullRequests {
        "Pull requests"
    } else {
        "Review changes"
    };
    let header = panel::header(t, title, &subtitle, actions);
    let tabs = row()
        .w_full()
        .gap(6.0)
        .padding(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
        .child(
            button(
                t,
                "Changes",
                app.review_tab == ReviewTab::Changes,
                false,
            )
            .on_press(|app: &mut App| app.review_tab = ReviewTab::Changes),
        )
        .child(
            button(
                t,
                "Pull requests",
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
        .child(
            if app.review_tab == ReviewTab::PullRequests {
                panel::action(t, &icons::REFRESH, "Refresh PRs", |app: &mut App| {
                    app.load_pull_requests();
                    app.load_forge_readiness();
                })
            } else {
                el()
            },
        )
        .child(
            if app.review_tab == ReviewTab::PullRequests {
                button(t, "GitHub sign-in", false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.github_sign_in(tx))
            } else {
                el()
            },
        )
        .child(
            if app.review_tab == ReviewTab::PullRequests {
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
            },
        );
    let body = if app.review_tab == ReviewTab::PullRequests {
        pull_requests(app, t)
    } else if review.is_empty() {
        panel::empty(
            t,
            &icons::UNIFIED,
            "Nothing to review yet",
            "The review collects hunks attached by write, edit, and apply-patch tool results. Once the agent changes a file, its before/after text appears here.",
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
            .child(diff_pane(t, file))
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
        button(t, "Apply", false, false).on_press(move |app: &mut App| {
            app.open_hunk_op(path.clone(), Some(index), crate::hunk::HunkOp::Apply);
        })
    } else {
        button(t, "Revert", false, false).on_press(move |app: &mut App| {
            app.open_hunk_op(path.clone(), Some(index), crate::hunk::HunkOp::Revert);
        })
    }
}

fn pull_requests(app: &App, t: &Theme) -> El {
    if app.prs_busy {
        return panel::empty(
            t,
            &icons::GITHUB,
            "Loading pull requests",
            "Running gh pr list in the repository…",
            Vec::new(),
        );
    }
    if let Some(error) = &app.prs_error {
        return panel::empty(
            t,
            &icons::GITHUB,
            "Pull requests unavailable",
            error,
            vec![panel::action(t, &icons::REFRESH, "Retry", |app: &mut App| {
                app.load_pull_requests()
            })],
        );
    }
    let Some(prs) = &app.pull_requests else {
        return panel::empty(
            t,
            &icons::GITHUB,
            "Pull requests",
            "Load open GitHub pull requests for this repository.",
            vec![panel::action(t, &icons::REFRESH, "Load", |app: &mut App| {
                app.load_pull_requests()
            })],
        );
    };
    if prs.is_empty() {
        return panel::empty(
            t,
            &icons::GITHUB,
            "No open pull requests",
            "The repository has no open pull requests.",
            Vec::new(),
        );
    }
    let mut rows = col().w_full().gap(8.0).padding(12.0);
    for pr in prs {
        let mut header = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("#{} {}", pr.number, pr.title))
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            );
        if pr.draft {
            header = header.child(panel::badge(t, "Draft", t.text_faint));
        }
        if let Some(review) = &pr.review {
            header = header.child(panel::badge(t, review, t.info));
        }
        let url = pr.url.clone();
        header = header
            .child(
                button(t, "Open", false, false)
                    .on_press(move |app: &mut App| app.open_pull_request(&url)),
            );
        let number = pr.number;
        let title = pr.title.clone();
        header = header.child(
            button(t, "Review", false, false).on_press(move |app: &mut App| {
                app.review_pull_request(number, &title);
            }),
        );
        let diff_number = pr.number;
        header = header.child(
            button(t, "Diff", false, false).on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.open_pull_diff(diff_number, tx);
            }),
        );
        let approve_number = pr.number;
        header = header.child(
            button(t, "Approve", false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_pr_review(approve_number, true, tx);
                },
            ),
        );
        let comment_number = pr.number;
        header = header.child(
            button(t, "Comment", false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_pr_review(comment_number, false, tx);
                },
            ),
        );
        let inline_number = pr.number;
        header = header.child(
            button(t, "Inline", false, false).on_press(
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
                ),
        );
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(rows)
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
        "1 hunk".to_string()
    } else {
        format!("{} hunks", file.hunks.len())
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
        .label(format!("Review {path}"))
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

fn diff_pane(t: &Theme, file: &ReviewFile) -> El {
    let path = file.path.clone();
    let any_reverted = file.hunks.iter().any(|hunk| hunk.state == crate::hunk::HunkState::Reverted);
    let any_live = file.hunks.iter().any(|hunk| hunk.state != crate::hunk::HunkState::Reverted);
    let mut header = row()
        .w_full()
        .gap(8.0)
        .child(text(file.path.clone()).font(FONT_CODE).color(t.text_secondary).grow(1.0))
        .child(
            text(format!(
                "{} {}",
                file.hunks.len(),
                if file.hunks.len() == 1 { "hunk" } else { "hunks" }
            ))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    if any_live {
        let revert_path = path.clone();
        header = header.child(
            button(t, "Revert all hunks", false, false).on_press(move |app: &mut App| {
                app.open_hunk_op(revert_path.clone(), None, crate::hunk::HunkOp::Revert);
            }),
        );
    }
    if any_reverted {
        let apply_path = path.clone();
        header = header.child(
            button(t, "Apply all hunks", false, false).on_press(move |app: &mut App| {
                app.open_hunk_op(apply_path.clone(), None, crate::hunk::HunkOp::Apply);
            }),
        );
    }
    let mut content = col().w_full().max_w(780.0).self_center().padding(20.0).gap(14.0);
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
                        text(format!("Hunk {}", index + 1))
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
                row()
                    .w_full()
                    .padding(1.0)
                    .px(10.0)
                    .fill(fill)
                    .child(
                        text(format!("{prefix}{}", line.text))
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
