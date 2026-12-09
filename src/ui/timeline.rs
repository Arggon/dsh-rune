//! Transcript: turns on a hairline spine, with prose, reasoning, and tool cards.

use rune::{Color, Cursor, El, ScrollSpec, col, el, row, text};
use rune_kit::Markdown;
use rune_theme_opencode::icons;

use crate::app::App;
use crate::ui::dialogs::button;
use crate::model::{Item, NoticeLevel, Session, Turn, TurnStatus};
use crate::theme::{
    BUBBLE_MAX_W, CONTENT_W, FONT_CAPTION, FONT_SMALL, FONT_THOUGHT,
    FONT_UI, FONT_UI_MED, PIPELINE_GUTTER, RADIUS_MD, RADIUS_XL, RHYTHM_L, RHYTHM_M, Theme,
};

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
        if let Item::Tool { name, arguments, .. } = item && name == "exit_plan_mode"
            && let Some((title, markdown)) = crate::model::submitted_plan(arguments) {
                items = items.child(plan_card(t, &title, markdown));
            }
    }
    if !turn.is_running() && let Some(card) = crate::ui::deliverables::view(app, t, turn) {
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
                    .label("Retry failed generation")
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.retry_turn(tx))
                    .child(text("Retry").font(FONT_CAPTION).color(t.text_secondary)),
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
                .label("Edit this prompt")
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.edit_prompt_at(position, tx);
                })
                .child(text("Edit prompt").font(FONT_CAPTION).color(t.text_secondary)),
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
                .label("Regenerate this turn")
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.regenerate_turn_at(position, tx);
                })
                .child(text("Regenerate").font(FONT_CAPTION).color(t.text_secondary)),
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
    let mut block = row().w_full().pt(if first { 0.0 } else { RHYTHM_L }).child(body.grow(1.0));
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
        el()
            .absolute(20.5, 6.0)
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
        .label(format!("Submitted plan: {title}"))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_plan_preview(title_owned.clone(), markdown.clone()))
        .child(text("Plan").font(FONT_CAPTION).color(t.accent_text))
        .child(text(title.to_string()).font(FONT_SMALL).color(t.text).single_line().truncate().grow(1.0))
        .child(text("Preview").font(FONT_CAPTION).color(t.text_faint))
}

fn compaction_card(app: &App, t: &Theme, compaction_id: &str, status: &str, summary: Option<&str>, shadowed_messages: usize, shadowed_tokens: u64) -> El {
    let toggle = format!("compaction-{compaction_id}");
    let open = app.expanded.contains(&toggle);
    let color = match status { "failed" => t.danger, "running" => t.accent_text, _ => t.success };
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
                .label(format!("Compaction {status}"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| { app.toggle(toggle.clone()); tx.instant(); })
                .child(text("Compaction").font(FONT_CAPTION).color(color))
                .child(text(status.to_string()).font(FONT_CAPTION).color(t.text_faint))
                .child(text(format!("{shadowed_messages} messages · {shadowed_tokens} tokens")).font(FONT_CAPTION).color(t.text_faint).single_line().truncate().grow(1.0))
                .child(rune::icon(if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, 12.0).color(t.text_faint)),
        );
    if open && let Some(summary) = summary {
        card = card.child(text(summary.to_string()).font(FONT_SMALL).color(t.text_secondary).wrap());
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
            assistant_block(app, t, &key, id, turn, prose, reasoning.as_deref(), *interrupted)
        }
        Item::Tool {
            call_id,
            name,
            arguments,
            status,
            result,
            error,
        } => crate::ui::tool_card::tool_card(
            app,
            t,
            call_id,
            name,
            arguments,
            *status,
            result.as_deref(),
            error.as_deref(),
        ),
        Item::WorkflowRun { run } => crate::ui::workflow_card::view(t, run),
        Item::Compaction { compaction_id, status, summary, shadowed_messages, shadowed_tokens } => compaction_card(app, t, compaction_id, status, summary.as_deref(), *shadowed_messages, *shadowed_tokens),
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
    let bubble = col().max_w(BUBBLE_MAX_W).fill(t.bubble).radius(RADIUS_XL).padding(12.0);
    if segments.len() == 1 {
        return row().key(format!("user-{id}")).w_full().justify_end().child(bubble.child(text(prompt.to_string()).font(crate::theme::FONT_BUBBLE).color(t.text).wrap()));
    }
    let mut body = bubble;
    for segment in &segments {
        match segment {
            crate::model::references::Segment::Text(body_text) => {
                body = body.child(text(body_text.clone()).font(crate::theme::FONT_BUBBLE).color(t.text).wrap());
            }
            crate::model::references::Segment::Reference(path) => {
                let owned = path.clone();
                body = body.child(
                    el()
                        .key(format!("user-reference-{path}"))
                        .h(24.0)
                        .px(7.0)
                        .center()
                        .radius(5.0)
                        .fill(t.selected)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(format!("Open {path}"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App| {
                            app.inspector_open = true;
                            app.open_file(&owned);
                        })
                        .child(text(format!("@{path}")).font(FONT_SMALL).color(t.accent_text)),
                );
            }
        }
    }
    row().key(format!("user-{id}")).w_full().justify_end().child(body)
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
    if let Some(reasoning) = reasoning {
        let open = app.expanded.contains(&format!("{key}-thought"));
        block = block.child(thought_row(t, key, turn, open));
        if open {
            block = block.child(
                text(reasoning.to_string())
                    .font(FONT_THOUGHT)
                    .color(t.text_tertiary)
                    .wrap()
                    .pl(22.0)
                    .border_sides([0.0, 0.0, 0.0, 2.0], t.hairline),
            );
        }
    }
    if !display_prose.trim().is_empty() {
        block = block.child(
            el()
                .key(format!("{key}-md"))
                .w_full()
                .child(code_copy_frames(display_prose.clone(), t)),
        );
        let copy = display_prose.clone();
        block = block.child(
            row()
                .w_full()
                .justify_end()
                .gap(4.0)
                .child(feedback_button(app, t, key, message_id, "positive"))
                .child(feedback_button(app, t, key, message_id, "negative"))
                .child(
                    rune::el()
                        .key(format!("{key}-copy"))
                        .h(22.0)
                        .px(7.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Copy reply")
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            tx.copy(copy.clone());
                            app.notify("Copied reply", tx);
                        })
                        .child(text("Copy").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    for card in cards {
        let decision = app.session.card_decisions.get(message_id);
        block = block.child(action_card(t, &card, message_id, decision));
    }
    if interrupted {
        block = block.child(
            row()
                .gap(6.0)
                .child(rune::icon(&icons::CIRCLE_EXCLAMATION, 14.0).color(t.warning))
                .child(text("Reply stopped").font(FONT_CAPTION).color(t.warning)),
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
        .code_frame(move |card, frame| {
            let source = frame.source.to_string();
            col()
                .w_full()
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(
                            el()
                                .key(format!("copy-code-{}", frame.index))
                                .h(20.0)
                                .px(6.0)
                                .center()
                                .radius(4.0)
                                .hover(hover)
                                .cursor(Cursor::Pointer)
                                .role("button")
                                .label("Copy code")
                                .focusable(true)
                                .press_on_return()
                                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                                    tx.copy(source.clone());
                                    app.notify("Copied code", tx);
                                })
                                .child(text("Copy code").font(FONT_CAPTION).color(faint)),
                        ),
                )
                .child(card)
        })
        .build(t.kit())
}

fn action_card(
    t: &Theme,
    card: &crate::action_card::ActionCard,
    card_id: &str,
    decision: Option<&crate::model::session::CardDecision>,
) -> El {
    let mut body = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .child(text(card.title.clone()).font(FONT_UI_MED).color(t.text))
        .child(
            text(card.brief.clone())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        );
    let settled = decision.is_some_and(|decision| {
        !matches!(decision.phase.as_str(), "failed" | "unconfirmed")
    });
    if let Some(decision) = decision {
        let mut badge = row().w_full().gap(6.0);
        badge = badge.child(text(&decision.phase).font(FONT_CAPTION).color(if settled {
            t.success
        } else {
            t.danger
        }));
        if let Some(error) = &decision.error {
            badge = badge.child(text(error).font(FONT_CAPTION).color(t.danger));
        }
        body = body.child(badge);
    }
    if settled {
        return body;
    }
    let mut actions = row().w_full().justify_end().gap(6.0);
    if card.action == "enable_official_plugin"
        && decision.is_some_and(|decision| decision.phase == "failed")
    {
        let id = card_id.to_string();
        actions = actions.child(
            button(t, "Approve install", false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.act_action_card(&id, "approve", tx);
                },
            ),
        );
    }
    if card.action == "enable_official_plugin" {
        let id = card_id.to_string();
        actions = actions.child(
            button(t, "Enable plugin", false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.act_action_card(&id, "enable", tx);
                },
            ),
        );
    }
    let id = card_id.to_string();
    actions = actions.child(
        button(t, "Dismiss", false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.act_action_card(&id, "dismiss", tx);
            },
        ),
    );
    body.child(actions)
}

fn feedback_button(app: &App, t: &Theme, key: &str, message_id: &str, rating: &str) -> El {
    let active = app
        .feedback
        .get(message_id)
        .is_some_and(|item| item.rating == rating);
    let label = if rating == "positive" {
        "Helpful"
    } else {
        "Not helpful"
    };
    let id = message_id.to_string();
    let rating = rating.to_string();
    rune::el()
        .key(format!("{key}-feedback-{rating}"))
        .h(22.0)
        .px(7.0)
        .center()
        .radius(4.0)
        .fill(if active { t.selected } else { t.hover })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.rate_message(&id, &rating, tx);
        })
        .child(
            text(label)
                .font(FONT_CAPTION)
                .color(if active { t.text } else { t.text_faint }),
        )
}

fn thought_row(t: &Theme, key: &str, turn: &Turn, open: bool) -> El {
    let label = match turn.thought_secs() {
        Some(secs) if secs >= 1.0 => format!("Thought for {}", duration(secs)),
        _ => "Thought".to_string(),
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
        .label(if open { "Hide reasoning" } else { "Show reasoning" })
        .focusable(true).press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.toggle(toggle.clone());
            tx.instant();
        })
        .child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint))
        .child(text(label).font(FONT_UI).color(t.text_tertiary))
        .child(
            rune::icon(
                if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT },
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
        .child(text(line.to_string()).font(FONT_SMALL).color(color).wrap())
}

fn working_row(t: &Theme) -> El {
    row()
        .w_full()
        .pl(22.0)
        .gap(8.0)
        .center_y()
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
        .child(text("Working").font(FONT_UI).color(t.text_tertiary))
}

fn queued_bubble(app: &App, t: &Theme, prompt: &str) -> El {
    let mut footer = row()
        .w_full()
        .justify_end()
        .gap(6.0)
        .child(text("Queued").font(FONT_CAPTION).color(t.text_faint));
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
                    .label("Edit queued prompt")
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.open_edit_queued(tx))
                    .child(text("Edit").font(FONT_CAPTION).color(t.text_faint)),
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
                    .label("Steer the running turn")
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.steer_queued(tx))
                    .child(text("Steer").font(FONT_CAPTION).color(t.text_faint)),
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
                    .label("Remove queued prompt")
                    .focusable(true)
                    .press_on_return()
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.remove_queued(tx))
                    .child(text("Remove").font(FONT_CAPTION).color(t.text_faint)),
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
                    .child(text(prompt.to_string()).font(crate::theme::FONT_BUBBLE).color(t.text).wrap()),
            ),
        )
        .child(footer)
}

fn duration(secs: f64) -> String {
    if secs < 60.0 {
        format!("{}s", secs.round() as u64)
    } else {
        format!("{}m {}s", (secs / 60.0) as u64, (secs % 60.0).round() as u64)
    }
}

/// Approximate elapsed label for the working row.
#[allow(dead_code)]
fn elapsed(session: &Session) -> Option<String> {
    let turn = session.turns.last()?;
    let ended = turn.ended_at?;
    Some(duration((ended - turn.started_at) as f64 / 1000.0))
}

#[allow(dead_code)]
fn tint(color: Color, alpha: f32) -> Color {
    color.alpha(alpha)
}
