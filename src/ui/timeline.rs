//! Transcript: turns on a hairline spine, with prose, reasoning, and tool cards.

use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_kit::Markdown;
use rune_theme_opencode::icons;

use crate::app::App;
use crate::model::{Item, NoticeLevel, Turn, TurnStatus};
use crate::theme::{
    BUBBLE_MAX_W, CONTENT_W, FONT_CAPTION, FONT_SMALL, FONT_UI, PIPELINE_GUTTER, RADIUS_MD,
    RADIUS_XL, RHYTHM_L, RHYTHM_M, Theme,
};

mod cot;
mod duration;
mod feedback;
mod read_aloud;

use self::cot::cot_thought_block;
use self::duration::duration;
use self::feedback::feedback_row;
use self::read_aloud::read_aloud_button;

/// The scrollable transcript column.
pub fn view(app: &App, t: &Theme) -> El {
    let session = &app.session;
    let mut turns = col().w_full().gap(RHYTHM_L);
    for (index, turn) in session.turns.iter().enumerate() {
        turns = turns.child(turn_block(app, t, turn, index == 0, index));
    }
    if let Some(queued) = &session.queued {
        turns = turns.child(queued_bubble(app, t, queued));
    }
    let content = col()
        .w_full()
        .max_w(CONTENT_W)
        .self_center()
        .px(PIPELINE_GUTTER)
        .py(RHYTHM_L)
        .child(turns);
    col()
        .key("transcript")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: true })
        .scroll_edge_fade(20.0)
        .child(content)
}

fn turn_block(app: &App, t: &Theme, turn: &Turn, first: bool, position: usize) -> El {
    let mut items = col().w_full().gap(RHYTHM_M);
    for item in &turn.items {
        items = items.child(item_row(app, t, turn, item));
    }
    for item in &turn.items {
        if let Item::Tool {
            name, arguments, ..
        } = item
            && name == "exit_plan_mode"
            && let Some((title, markdown)) = crate::model::submitted_plan(arguments)
        {
            items = items.child(plan_card(t, &title, markdown));
        }
    }
    if !turn.is_running()
        && let Some(card) = crate::ui::deliverables::view(app, t, turn)
    {
        items = items.child(card);
    }
    if turn.is_running() {
        if let Some(live) = app.session.provisional.live_for_turn(turn.index)
            && let Some(row) = crate::ui::provisional::provisional_row(t, live)
        {
            items = items.child(row);
        }
        items = items.child(working_row(t));
    }
    if matches!(turn.status, TurnStatus::Error(_)) {
        items = items.child(
            row().w_full().child(
                rune::el()
                    .h(24.0)
                    .px(8.0)
                    .center()
                    .radius(5.0)
                    .border(1.0, t.hairline_weak)
                    .fill(t.raised)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("timeline.retry_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.retry_turn(tx))
                    .child(
                        text(crate::t!("extensions.common.retry"))
                            .font(FONT_CAPTION)
                            .color(t.text_secondary),
                    ),
            ),
        );
    }
    if !turn.is_running() && turn.prompt.is_some() && !app.session.has_running_turn() {
        let mut actions = row().w_full().gap(8.0).child(
            rune::el()
                .h(24.0)
                .px(8.0)
                .center()
                .radius(5.0)
                .border(1.0, t.hairline_weak)
                .fill(t.raised)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("timeline.edit_prompt_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.edit_prompt_at(position, tx);
                })
                .child(
                    text(crate::t!("timeline.edit_prompt"))
                        .font(FONT_CAPTION)
                        .color(t.text_secondary),
                ),
        );
        actions = actions.child(
            rune::el()
                .h(24.0)
                .px(8.0)
                .center()
                .radius(5.0)
                .border(1.0, t.hairline_weak)
                .fill(t.raised)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("timeline.regenerate_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.regenerate_turn_at(position, tx);
                })
                .child(
                    text(crate::t!("timeline.regenerate"))
                        .font(FONT_CAPTION)
                        .color(t.text_secondary),
                ),
        );
        actions = actions.child(
            rune::el()
                .h(24.0)
                .px(8.0)
                .center()
                .radius(5.0)
                .border(1.0, t.hairline_weak)
                .fill(t.raised)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("timeline.quote_prompt_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.quote_turn_at(position, tx);
                })
                .child(
                    text(crate::t!("timeline.quote_prompt"))
                        .font(FONT_CAPTION)
                        .color(t.text_secondary),
                ),
        );
        items = items.child(actions);
    }
    let spine = match &turn.status {
        TurnStatus::Running => t.accent.alpha(0.40),
        TurnStatus::Error(_) => t.danger.alpha(0.40),
        _ => t.hairline_weak,
    };
    let body = items
        .w_full()
        .padding(0.0)
        .pl(24.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], spine);
    let mut block = row()
        .w_full()
        .pt(if first { 0.0 } else { RHYTHM_L })
        .child(body.grow(1.0));
    if let Some(dot) = spine_dot(turn, t) {
        block = block.child(dot);
    }
    block
}

fn spine_dot(turn: &Turn, t: &Theme) -> Option<El> {
    let color = match &turn.status {
        TurnStatus::Running => Some(t.accent),
        TurnStatus::Error(_) | TurnStatus::Blocked(_) => Some(t.danger),
        _ => None,
    }?;
    Some(
        el().absolute(20.5, 6.0)
            .size(7.0, 7.0)
            .radius(3.5)
            .fill(color),
    )
}

fn plan_card(t: &Theme, title: &str, markdown: String) -> El {
    let title_owned = title.to_string();
    row()
        .key(format!("plan-card-{title}"))
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.panel)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("timeline.plan_label", title = title))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_plan_preview(title_owned.clone(), markdown.clone()))
        .child(
            text(crate::t!("timeline.plan"))
                .font(FONT_CAPTION)
                .color(t.accent_text),
        )
        .child(
            text(title.to_string())
                .font(FONT_SMALL)
                .color(t.text)
                .single_line()
                .truncate()
                .grow(1.0),
        )
        .child(
            text(crate::t!("composer.preview"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
}

fn compaction_card(
    app: &App,
    t: &Theme,
    compaction_id: &str,
    status: &str,
    summary: Option<&str>,
    shadowed_messages: usize,
    shadowed_tokens: u64,
) -> El {
    let toggle = format!("compaction-{compaction_id}");
    let open = app.expanded.contains(&toggle);
    let color = match status {
        "failed" => t.danger,
        "running" => t.accent_text,
        _ => t.success,
    };
    let mut card = col()
        .key(format!("compaction-{compaction_id}"))
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.panel)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .hover(t.hover)
                .role("button")
                .label(crate::t!("timeline.compaction_label", status = status))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.toggle(toggle.clone());
                    tx.instant();
                })
                .child(
                    text(crate::t!("timeline.compaction"))
                        .font(FONT_CAPTION)
                        .color(color),
                )
                .child(
                    text(status.to_string())
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(
                    text(crate::t!(
                        "timeline.shadowed_counts",
                        messages = shadowed_messages,
                        tokens = shadowed_tokens
                    ))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .single_line()
                    .truncate()
                    .grow(1.0),
                )
                .child(
                    rune::icon(
                        if open {
                            &icons::CHEVRON_DOWN
                        } else {
                            &icons::CHEVRON_RIGHT
                        },
                        12.0,
                    )
                    .color(t.text_faint),
                ),
        );
    if open && let Some(summary) = summary {
        card = card.child(
            text(summary.to_string())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    card
}

fn item_row(app: &App, t: &Theme, turn: &Turn, item: &Item) -> El {
    match item {
        Item::User { id, text: prompt } => user_bubble(app, t, id, prompt),
        Item::Assistant {
            id,
            text: prose,
            reasoning,
            at_ms,
            interrupted,
        } => {
            let key = format!("assistant-{}-{at_ms}", turn.index);
            assistant_block(
                app,
                t,
                &key,
                id,
                turn,
                prose,
                reasoning.as_deref(),
                *interrupted,
            )
        }
        Item::Tool {
            call_id,
            name,
            arguments,
            status,
            result,
            error,
            started_ms,
            finished_ms,
            sub_calls,
        } => crate::ui::tool_card::tool_card(
            app,
            t,
            call_id,
            name,
            arguments,
            *status,
            result.as_deref(),
            error.as_deref(),
            *started_ms,
            *finished_ms,
            sub_calls,
        ),
        Item::WorkflowRun { run } => crate::ui::workflow_card::view(t, run),
        Item::Compaction {
            compaction_id,
            status,
            summary,
            shadowed_messages,
            shadowed_tokens,
        } => compaction_card(
            app,
            t,
            compaction_id,
            status,
            summary.as_deref(),
            *shadowed_messages,
            *shadowed_tokens,
        ),
        Item::Notice { level, text: line } => notice(t, *level, line),
        Item::Attempt { text: line } => row()
            .w_full()
            .pl(22.0)
            .gap(6.0)
            .child(text(line.clone()).font(FONT_SMALL).color(t.text_faint)),
    }
}

fn user_bubble(app: &App, t: &Theme, id: &str, prompt: &str) -> El {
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
        return row()
            .key(format!("user-{id}"))
            .w_full()
            .justify_end()
            .child(
                bubble.child(
                    text(crate::secret_mask::mask_secrets(prompt))
                        .font(t.text_font)
                        .color(t.text)
                        .wrap(),
                ),
            );
    }
    let mut body = bubble;
    for segment in &segments {
        match segment {
            crate::model::references::Segment::Text(body_text) => {
                body = body.child(
                    text(crate::secret_mask::mask_secrets(body_text))
                        .font(t.text_font)
                        .color(t.text)
                        .wrap(),
                );
            }
            crate::model::references::Segment::Reference(path) => {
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
#[allow(clippy::too_many_arguments)]
fn assistant_block(
    app: &App,
    t: &Theme,
    key: &str,
    message_id: &str,
    turn: &Turn,
    prose: &str,
    reasoning: Option<&str>,
    interrupted: bool,
) -> El {
    let (display_prose, cards) = crate::action_card::split_cards(prose);
    let mut block = col().w_full().gap(10.0);
    let transcript_view = app.transcript_view();
    if let Some(reasoning) = reasoning.filter(|_| transcript_view != "compact") {
        let open = transcript_view == "verbose" || app.expanded.contains(&format!("{key}-thought"));
        block = block.child(thought_row(t, key, turn, open));
        if open {
            block = block.child(cot_thought_block(app, t, turn, reasoning));
        }
    }
    if !display_prose.trim().is_empty() {
        block = block.child(
            el().key(format!("{key}-md"))
                .w_full()
                .child(code_copy_frames(display_prose.clone(), t)),
        );
        let copy = display_prose.clone();
        block = block.child(feedback_row(app, t, key, message_id, copy));
        block = block.child(read_aloud_button(app, t, key, &app.session.id, message_id));
    }
    for card in cards {
        let decision = app.session.card_decisions.get(message_id);
        block = block.child(crate::ui::action_card::render(
            app, t, &card, message_id, decision,
        ));
    }
    if interrupted {
        block = block.child(
            row()
                .gap(6.0)
                .child(rune::icon(&icons::CIRCLE_EXCLAMATION, 14.0).color(t.warning))
                .child(
                    text(crate::t!("timeline.reply_stopped"))
                        .font(FONT_CAPTION)
                        .color(t.warning),
                ),
        );
    }
    block
}

/// Markdown with a Copy action above every fenced code block.
fn code_copy_frames(prose: String, t: &Theme) -> El {
    let faint = t.text_faint;
    let hover = t.hover;
    Markdown::new(prose)
        .selectable(true)
        .wrap_anywhere(true)
        .on_link_tx(|app: &mut App, url: &str, tx: &mut rune::Tx| app.open_chat_link(url, tx))
        .code_frame(move |card, frame| {
            let source = frame.source.to_string();
            col()
                .w_full()
                .child(
                    row().w_full().justify_end().child(
                        el().key(format!("copy-code-{}", frame.index))
                            .h(20.0)
                            .px(6.0)
                            .center()
                            .radius(4.0)
                            .hover(hover)
                            .cursor(Cursor::Pointer)
                            .role("button")
                            .label(crate::t!("timeline.copy_code"))
                            .focusable(true)
                            .press_on_return()
                            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                                tx.copy(source.clone());
                                app.notify(crate::t!("timeline.copied_code"), tx);
                            })
                            .child(
                                text(crate::t!("timeline.copy_code"))
                                    .font(FONT_CAPTION)
                                    .color(faint),
                            ),
                    ),
                )
                .child(card)
        })
        .build(t.kit())
}

fn thought_row(t: &Theme, key: &str, turn: &Turn, open: bool) -> El {
    let label = match turn.thought_secs() {
        Some(secs) if secs >= 1.0 => crate::t!("timeline.thought_for", duration = duration(secs)),
        _ => crate::t!("timeline.thought").to_string(),
    };
    let toggle = format!("{key}-thought");
    row()
        .key(format!("{key}-thought-row"))
        .h(24.0)
        .gap(6.0)
        .center_y()
        .radius(RADIUS_MD)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(if open {
            crate::t!("timeline.hide_reasoning")
        } else {
            crate::t!("timeline.show_reasoning")
        })
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.toggle(toggle.clone());
            tx.instant();
        })
        .child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint))
        .child(text(label).font(FONT_UI).color(t.text_tertiary))
        .child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.0,
            )
            .color(t.text_faint),
        )
}

fn notice(t: &Theme, level: NoticeLevel, line: &str) -> El {
    let (color, fill, icon) = match level {
        NoticeLevel::Info => (t.text_tertiary, t.raised, &icons::INFO),
        NoticeLevel::Warning => (t.warning, t.warning_bg, &icons::WARNING),
        NoticeLevel::Error => (t.danger, t.danger_bg, &icons::CIRCLE_EXCLAMATION),
    };
    row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(RADIUS_MD)
        .fill(fill)
        .border(1.0, color.alpha(0.25))
        .child(rune::icon(icon, 14.0).color(color))
        .child(
            text(line.to_string())
                .font(FONT_SMALL)
                .color(color)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}

fn working_row(t: &Theme) -> El {
    row()
        .w_full()
        .pl(22.0)
        .gap(8.0)
        .center_y()
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
        .child(
            text(crate::t!("timeline.working"))
                .font(FONT_UI)
                .color(t.text_tertiary),
        )
}

fn queued_bubble(app: &App, t: &Theme, prompt: &str) -> El {
    let mut footer = row().w_full().justify_end().gap(6.0).child(
        text(crate::t!("timeline.queued"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    if app.queued_id.is_some() {
        footer = footer
            .child(
                rune::el()
                    .h(20.0)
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
                rune::el()
                    .h(20.0)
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
                rune::el()
                    .h(20.0)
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
                    .child(
                        text(crate::secret_mask::mask_secrets(prompt))
                            .font(t.text_font)
                            .color(t.text)
                            .wrap(),
                    ),
            ),
        )
        .child(footer)
}
