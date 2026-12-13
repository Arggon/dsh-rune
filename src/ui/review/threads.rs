//! Remote review threads inside one pull/merge-request row: the
//! thread list at each thread's path/line anchor, per-thread reply
//! composers, a resolve toggle, and a two-step submit-review control.
//!
//! Precedence: when a Remote read has landed for the request, this
//! section is the thread surface (reply/resolve/submit go through the
//! wire). When no read has landed or the host answered unavailable
//! (no namespace, cold snapshot), the row states that plainly and the
//! existing CLI comment composer below remains the fallback — it is
//! never consulted for replies while threads are shown.

use rune::{El, col, row, text};

use crate::app::App;
use crate::forge::threads::ReviewThread;
use crate::theme::{FONT_CAPTION, FONT_UI, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use crate::ui::panel;

use super::{disarm, is_armed, toggle_arm};

/// Threads section under one PR/MR row header: loads lazily on first
/// expand and caches per request number. A cold host (no warm
/// snapshot, no shared namespace) shows the typed unavailable note;
/// the CLI comment composer in the row stays available either way.
pub(super) fn pr_threads_section(app: &App, t: &Theme, number: u64) -> El {
    let open_key = format!("forge-threads-open:{number}");
    if !app.expanded.contains(&open_key) {
        let toggle_key = open_key.clone();
        return row().w_full().gap(8.0).child(
            button(t, crate::t!("review.thread_section_title"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    let first = !app.expanded.contains(&toggle_key);
                    app.expanded.insert(toggle_key.clone());
                    if first {
                        app.load_forge_threads(number, false, tx);
                    }
                },
            ),
        );
    }
    let card = col().w_full().gap(6.0);
    let entry = app.forge_thread_entry(number);
    match entry.and_then(|entry| entry.data.as_ref()) {
        Some(data) => {
            let mut card = card
                .child(
                    text(crate::t!("review.thread_section_title"))
                        .font(FONT_UI_MED)
                        .color(t.text),
                )
                .child(thread_rows(app, t, number, data));
            if data.viewer_can_review {
                card = card.child(submit_review_row(app, t, number, data));
            }
            card
        }
        None => {
            if entry.is_some_and(|entry| entry.loading) {
                card.child(
                    text(crate::t!("review.thread_loading"))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
            } else if entry.is_some_and(|entry| entry.unavailable) {
                card.child(
                    text(crate::t!("review.thread_unavailable_note"))
                        .font(FONT_CAPTION)
                        .color(t.warning),
                )
            } else {
                card.child(
                    text(crate::t!("review.thread_unavailable_note"))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
            }
        }
    }
}

/// One row per thread: anchor, resolved state, comments, then the
/// per-thread reply composer and resolve toggle when the host allows.
fn thread_rows(app: &App, t: &Theme, number: u64, data: &crate::forge::threads::ReviewData) -> El {
    let mut rows = col().w_full().gap(6.0);
    if data.threads.is_empty() {
        rows = rows.child(
            text(crate::t!("review.no_changes"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
        return rows;
    }
    for thread in &data.threads {
        rows = rows.child(thread_card(app, t, number, thread));
    }
    rows
}

fn anchor_with_subject(thread: &ReviewThread) -> String {
    if thread.subject == "file" {
        crate::t!("review.thread_file_level").to_string()
    } else {
        thread.anchor_label()
    }
}

fn thread_card(app: &App, t: &Theme, number: u64, thread: &ReviewThread) -> El {
    let mut header = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(format!("{} · {}", anchor_with_subject(thread), thread.path))
                .font(FONT_UI_MED)
                .color(t.text)
                .grow(1.0),
        )
        .child(panel::badge(
            t,
            if thread.resolved {
                crate::t!("review.thread_resolved_badge")
            } else {
                crate::t!("review.thread_open_badge")
            },
            if thread.resolved {
                t.success
            } else {
                t.warning
            },
        ));
    if thread.viewer_can_resolve {
        let thread_id = thread.id.clone();
        let resolved = thread.resolved;
        header = header.child(
            button(
                t,
                if resolved {
                    crate::t!("review.thread_unresolve")
                } else {
                    crate::t!("review.thread_resolve")
                },
                false,
                false,
            )
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.forge_thread_resolve(number, &thread_id, !resolved, tx);
            }),
        );
    }
    let mut card = col().w_full().gap(4.0).child(header);
    for comment in &thread.comments {
        let author = comment.author_login.as_deref().unwrap_or("?").to_string();
        card = card.child(
            col()
                .w_full()
                .gap(1.0)
                .child(
                    text(format!("{} · {}", author, comment.created_at))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(
                    text(comment.body.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_secondary),
                ),
        );
    }
    if thread.viewer_can_reply {
        card = card.child(thread_reply_row(app, t, number, thread));
    }
    card
}

/// Per-thread reply composer (two-step send arms, mirroring the
/// row comment composer): first tap arms with the confirm label,
/// second tap dispatches the wire reply.
fn thread_reply_row(app: &App, t: &Theme, number: u64, thread: &ReviewThread) -> El {
    let open_key = format!("forge-reply-open:{}", thread.id);
    if !app.expanded.contains(&open_key) {
        let toggle_key = open_key.clone();
        return row().w_full().gap(8.0).child(
            button(t, crate::t!("review.thread_reply"), false, false).on_press(
                move |app: &mut App| {
                    app.expanded.insert(toggle_key.clone());
                },
            ),
        );
    }
    let send_key = super::arm_key("thread-reply", &thread.id);
    let armed = is_armed(app, &send_key);
    let armed_key = send_key.clone();
    let cancel_armed_key = send_key.clone();
    let close_key = open_key.clone();
    let cancel_close_key = open_key.clone();
    let thread_id = thread.id.clone();
    let edit_thread_id = thread.id.clone();
    let pending_note = app
        .forge_thread_entry(number)
        .and_then(|entry| entry.data.as_ref())
        .is_some_and(|data| data.pending_review.is_some());
    let mut composer = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            rune::text_input(&reply_draft(app, &thread.id), FONT_UI)
                .key(format!("forge-reply-body-{}", thread.id))
                .grow(1.0)
                .h(32.0)
                .color(t.text)
                .caret(t.accent, t.selected)
                .placeholder(crate::t!("review.thread_reply_placeholder"), t.text_faint)
                .on_edit(move |app: &mut App| {
                    app.forge_reply_bodies
                        .entry(edit_thread_id.clone())
                        .or_insert_with(|| rune::TextEdit::new(""))
                }),
        )
        .child(
            button(t, crate::t!("review.thread_reply_send"), armed, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    if is_armed(app, &armed_key) {
                        disarm(app, &armed_key);
                        let body = app
                            .forge_reply_bodies
                            .get(&thread_id)
                            .map(|draft| draft.text.clone())
                            .unwrap_or_default();
                        app.forge_reply_bodies
                            .insert(thread_id.clone(), rune::TextEdit::new(""));
                        app.expanded.remove(&close_key);
                        app.forge_thread_reply(number, &thread_id, body, tx);
                    } else {
                        toggle_arm(app, &armed_key);
                    }
                },
            ),
        )
        .child(
            button(t, crate::t!("dialogs.common.cancel"), false, false).on_press(
                move |app: &mut App| {
                    app.expanded.remove(&cancel_close_key);
                    disarm(app, &cancel_armed_key);
                },
            ),
        );
    if pending_note {
        composer = composer.child(
            text(crate::t!("review.thread_reply_pending_note"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    composer
}

/// Live reply draft for one thread (pointer passed to `text_input` by
/// value copy of the current edit; edits write back through the
/// `on_edit` closure).
fn reply_draft(app: &App, thread_id: &str) -> rune::TextEdit {
    app.forge_reply_bodies
        .get(thread_id)
        .cloned()
        .unwrap_or_else(|| rune::TextEdit::new(""))
}

/// Two-step submit-review control (comment/approve/request-changes
/// with the shared `pr_review_body` summary draft): first tap arms,
/// second tap dispatches `forgePanel/reviewSubmit`. Only offered when
/// the cached read says the viewer may review.
fn submit_review_row(
    app: &App,
    t: &Theme,
    number: u64,
    data: &crate::forge::threads::ReviewData,
) -> El {
    let events: Vec<&str> = data.review_events.iter().map(String::as_str).collect();
    let mut row_el = row().w_full().gap(8.0).center_y().child(
        rune::text_input(&app.pr_review_body, FONT_UI)
            .key(format!("forge-submit-body-{number}"))
            .grow(1.0)
            .h(32.0)
            .color(t.text)
            .caret(t.accent, t.selected)
            .placeholder(
                crate::t!("dialogs.pr_review.body_placeholder"),
                t.text_faint,
            )
            .on_edit(|app: &mut App| &mut app.pr_review_body),
    );
    for event in events {
        let key = super::arm_key("submit-review", &format!("{number}:{event}"));
        let armed = is_armed(app, &key);
        let armed_key = key.clone();
        let event_owned = event.to_string();
        let label = if armed {
            crate::t!("review.thread_submit_confirm")
        } else {
            match event {
                "approve" => crate::t!("review.thread_approve"),
                "request-changes" => crate::t!("review.thread_request_changes"),
                _ => crate::t!("review.thread_comment_only"),
            }
        };
        row_el = row_el.child(button(t, label, armed, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                if is_armed(app, &armed_key) {
                    disarm(app, &armed_key);
                    let body = app.pr_review_body.text.clone();
                    app.forge_submit_review(number, &event_owned, body, tx);
                } else {
                    toggle_arm(app, &armed_key);
                }
            },
        ));
    }
    row_el
}
