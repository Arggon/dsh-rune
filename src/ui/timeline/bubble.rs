//! User and queued bubbles: reference chips plus per-credential reveal.
//!
//! Display-only: masked text is drawn here, while the stored message (and any
//! copy action) keeps the original. A secret counts as revealed while the raw
//! value held in [`App::revealed_secrets`] still equals its current raw text,
//! so edited text re-masks, mirroring Web's `SecretText`.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::model::references::Segment as RefSegment;
use crate::secret_mask::{MaskSegment, mask_segments};
use crate::theme::{
    BUBBLE_MAX_W, FONT_CAPTION, FONT_SMALL, RADIUS_XL, Theme,
};

type SecretKey = (String, u32, usize);

/// One credential as an inline run: its drawn text plus an eye toggle. The
/// button carries `checked(revealed)`, Rune's aria-pressed for buttons, and a
/// localized label naming the action it performs next.
fn secret_run(app: &App, t: &Theme, key: &SecretKey, masked: &str, raw: &str) -> El {
    let revealed = app.secret_revealed(key, raw);
    let key = key.clone();
    let raw = raw.to_string();
    row()
        .gap(2.0)
        .center_y()
        .child(
            text(if revealed { raw.clone() } else { masked.to_string() })
                .font(t.text_font)
                .color(t.text)
                .wrap_anywhere()
                .shrink()
                .min_w(0.0),
        )
        .child(
            el().key("secret-toggle")
                .size(20.0, 20.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .checked(revealed)
                .label(if revealed {
                    crate::t!("secret.hide")
                } else {
                    crate::t!("secret.reveal")
                })
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.toggle_secret(key.clone(), &raw);
                    tx.instant();
                })
                .child(
                    rune::icon(
                        if revealed {
                            &icons::OUTLINE_EYE_SLASH
                        } else {
                            &icons::EYE
                        },
                        14.0,
                    )
                    .color(t.text_faint),
                ),
        )
}

/// A text run as an inline child of a wrapping row: segments flow and wrap
/// like one paragraph, instead of each segment taking its own line.
fn plain_run(t: &Theme, value: &str) -> El {
    text(value.to_string())
        .font(t.text_font)
        .color(t.text)
        .wrap_anywhere()
        .shrink()
        .min_w(0.0)
}

/// Expands one text source into inline segment runs. `ordinal` numbers the
/// secrets across the whole bubble, so reference boundaries cannot collide.
#[allow(clippy::too_many_arguments)]
fn text_runs(
    app: &App,
    t: &Theme,
    session_id: &str,
    turn_index: u32,
    ordinal: &mut usize,
    source: &str,
) -> Vec<El> {
    let mut runs = Vec::new();
    for segment in mask_segments(source) {
        match segment {
            MaskSegment::Plain(value) => runs.push(plain_run(t, &value)),
            MaskSegment::Secret { masked, raw } => {
                let key = (session_id.to_string(), turn_index, *ordinal);
                *ordinal += 1;
                runs.push(secret_run(app, t, &key, &masked, &raw));
            }
        }
    }
    runs
}

pub(crate) fn user_bubble(app: &App, t: &Theme, id: &str, prompt: &str, turn_index: u32) -> El {
    let mut known = app.recent_reference_paths();
    for file in &app.files {
        if !file.dir && !known.iter().any(|path| path == &file.relative) {
            known.push(file.relative.clone());
        }
    }
    let segments = crate::model::references::reference_segments(prompt, &known);
    let bubble = col()
        .max_w(BUBBLE_MAX_W)
        .fill(t.bubble)
        .radius(RADIUS_XL)
        .padding(12.0);
    if segments.len() == 1 {
        let mut ordinal = 0;
        let mut body = row().flex_wrap();
        for run in text_runs(app, t, &app.session.id, turn_index, &mut ordinal, prompt) {
            body = body.child(run);
        }
        return row()
            .key(format!("user-{id}"))
            .w_full()
            .justify_end()
            .child(bubble.child(body));
    }
    let mut body = bubble.gap(6.0);
    let mut ordinal = 0;
    for segment in &segments {
        match segment {
            RefSegment::Text(body_text) => {
                let mut line = row().flex_wrap();
                for run in text_runs(
                    app,
                    t,
                    &app.session.id,
                    turn_index,
                    &mut ordinal,
                    body_text,
                ) {
                    line = line.child(run);
                }
                body = body.child(line);
            }
            RefSegment::Reference(path) => {
                let owned = path.clone();
                body = body.child(
                    el().key(format!("user-reference-{path}"))
                        .h(24.0)
                        .px(7.0)
                        .center()
                        .radius(5.0)
                        .fill(t.selected)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("tool_card.open_file_label", path = path))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App| {
                            app.inspector_open = true;
                            app.open_file(&owned);
                        })
                        .child(
                            text(crate::t!("timeline.reference_chip", path = path))
                                .font(FONT_SMALL)
                                .color(t.accent_text),
                        ),
                );
            }
        }
    }
    row()
        .key(format!("user-{id}"))
        .w_full()
        .justify_end()
        .child(body)
}

pub(crate) fn queued_bubble(app: &App, t: &Theme, prompt: &str) -> El {
    let mut footer = row().w_full().justify_end().gap(6.0).child(
        text(crate::t!("timeline.queued"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    if app.queued_id.is_some() {
        footer = footer
            .child(
                el().h(20.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("timeline.edit_queued_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.open_edit_queued(tx))
                    .child(
                        text(crate::t!("extensions.common.edit"))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            )
            .child(
                el().h(20.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("timeline.steer_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.steer_queued(tx))
                    .child(
                        text(crate::t!("timeline.steer"))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            )
            .child(
                el().h(20.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("timeline.remove_queued_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.remove_queued(tx))
                    .child(
                        text(crate::t!("extensions.common.remove"))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            );
    }
    // The queued prompt has no turn yet; its session id plus the sentinel
    // turn index keeps its reveals apart from committed turns.
    let mut ordinal = 0;
    let mut body = row().flex_wrap();
    for run in text_runs(app, t, &app.session.id, u32::MAX, &mut ordinal, prompt) {
        body = body.child(run);
    }
    col()
        .w_full()
        .gap(6.0)
        .child(
            row().w_full().justify_end().child(
                col()
                    .max_w(BUBBLE_MAX_W)
                    .fill(t.bubble)
                    .radius(RADIUS_XL)
                    .padding(12.0)
                    .opacity(0.6)
                    .child(body),
            ),
        )
        .child(footer)
}
