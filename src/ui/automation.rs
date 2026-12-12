//! Host automation tasks (scheduled reminders delivered as follow-up messages).

use rune::{Cursor, El, TextEdit, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

/// Built-in recommendations mirroring the Web task manager tiles:
/// (title, schedule label, description, new-session prefill prompt).
fn recommendations() -> [(&'static str, &'static str, &'static str, &'static str); 8] {
    [
        (
            crate::t!("automation.rec1_title"),
            crate::t!("automation.rec1_schedule"),
            crate::t!("automation.rec1_description"),
            "Create an automation task named \"Daily brief\": every weekday at 9:00, review the last 24 hours of changes in the current workspace and list what needs my follow-up and what to do first today; when the workspace is a code repository, also cover new commits, pull requests awaiting my review, and failing CI.",
        ),
        (
            crate::t!("automation.rec2_title"),
            crate::t!("automation.rec2_schedule"),
            crate::t!("automation.rec2_description"),
            "Create an automation task named \"Weekly review\": every Friday at 16:00, review what I did in the current workspace this week and list what is still unfinished and what to do first next week; when the workspace is a code repository, look only at my commits this week and the pull requests I opened that were merged this week or are still open. Summarize here only; do not change files in the workspace.",
        ),
        (
            crate::t!("automation.rec3_title"),
            crate::t!("automation.rec3_schedule"),
            crate::t!("automation.rec3_description"),
            "Create an automation task named \"Issue scan\": every weekday at 10:00, scan new issues in the current workspace repository, sort them into bugs, requests, and questions, and flag duplicates and ones that need my reply. Summarize here only; do not reply on GitHub.",
        ),
        (
            crate::t!("automation.rec4_title"),
            crate::t!("automation.rec4_schedule"),
            crate::t!("automation.rec4_description"),
            "Create an automation task named \"Plugin compatibility check\": every day at 10:00, check whether a new DSH version is available; if so, read its upgrade guide, check whether each non-official or self-made plugin I have installed is affected, and list what to change and how.",
        ),
        (
            crate::t!("automation.rec5_title"),
            crate::t!("automation.rec5_schedule"),
            crate::t!("automation.rec5_description"),
            "Create an automation task named \"Topic and paper tracking\": every day at 9:00, search for new articles and arXiv papers on the topics I follow and list a few key points for each. Before creating it, ask me for the topics, keywords, and sources.",
        ),
        (
            crate::t!("automation.rec6_title"),
            crate::t!("automation.rec6_schedule"),
            crate::t!("automation.rec6_description"),
            "Create an automation task named \"Branch and worktree cleanup\": every Friday at 17:00, list local branches and worktrees in the current workspace whose pull requests are merged or closed, and delete them only after I confirm.",
        ),
        (
            crate::t!("automation.rec7_title"),
            crate::t!("automation.rec7_schedule"),
            crate::t!("automation.rec7_description"),
            "Create an automation task named \"Weather and travel\": every day at 7:30, tell me the weather in my city for today and the next three days, and call out when I should bring an umbrella, dress warmer, or expect travel disruption. Before creating it, ask me for my city.",
        ),
        (
            crate::t!("automation.rec8_title"),
            crate::t!("automation.rec8_schedule"),
            crate::t!("automation.rec8_description"),
            "Create an automation task named \"Weekly workout plan\": every Sunday at 20:00, plan my workouts for next week around my goals and the days I can train, without asking me anything when it runs. Before creating it, ask me about my goals, how many days a week I can train, which days I am free, and where I train.",
        ),
    ]
}

/// Panel body.
pub fn view(app: &App, t: &Theme) -> El {
    let active = app
        .automation
        .iter()
        .filter(|task| task.status == "active")
        .count();
    let paused = app
        .automation
        .iter()
        .filter(|task| task.status == "paused")
        .count();
    let subtitle = if app.panel_busy {
        crate::t!("automation.reading_tasks").to_string()
    } else if app.automation.is_empty() {
        crate::t!("automation.no_tasks").to_string()
    } else {
        crate::t!(
            "automation.subtitle_counts",
            active = active,
            paused = paused
        )
    };
    let actions = vec![
        panel::refresh_action(t),
        panel::primary_action(
            t,
            &icons::PLUS,
            crate::t!("automation.new_task"),
            |app: &mut App| {
                app.open_schedule_create();
            },
        ),
    ];
    let body = if app.automation.is_empty() {
        let mut tiles = col().w_full().gap(8.0).pt(4.0);
        tiles = tiles.child(
            text(crate::t!("automation.recommended"))
                .font(FONT_UI_MED)
                .color(t.text),
        );
        let recs = recommendations();
        for pair in recs.chunks(2) {
            let mut tile_row = row().w_full().gap(8.0);
            for (title, schedule, description, prompt) in pair {
                let prompt = (*prompt).to_string();
                tile_row =
                    tile_row.child(recommendation_tile(t, title, schedule, description, prompt));
            }
            tiles = tiles.child(tile_row);
        }
        col()
            .w_full()
            .gap(10.0)
            .child(panel::empty(
                t,
                &icons::OUTLINE_ROTATE_CLOCKWISE,
                crate::t!("automation.nothing_title"),
                crate::t!("automation.nothing_body"),
                Vec::new(),
            ))
            .child(tiles)
    } else {
        let mut list = col().w_full().gap(8.0);
        for (index, task) in app.automation.iter().enumerate() {
            list = list.child(task_row(t, task, index));
        }
        list
    };
    panel::page(
        t,
        crate::app::View::Automation.title(),
        &subtitle,
        actions,
        body,
    )
}

fn task_row(t: &Theme, task: &crate::dsh_state::AutomationTask, index: usize) -> El {
    let (color, label) = match task.status.as_str() {
        "active" => (t.success, crate::t!("automation.status_active")),
        "paused" => (t.warning, crate::t!("automation.status_paused")),
        _ => (t.text_faint, crate::t!("automation.status_ended")),
    };
    let schedule = task
        .scheduled_at
        .as_deref()
        .map(|at| format!("{} · {}", task.kind, format_instant(at)))
        .unwrap_or_else(|| task.kind.clone());
    let pause_id = task.id.clone();
    let pause_updated = task.updated_at.clone();
    let pause_active = task.status != "active";
    let run_id = task.id.clone();
    let delete_id = task.id.clone();
    let delete_title = task.title.clone();
    let delete_updated = task.updated_at.clone();
    let mut actions = row().w_full().gap(6.0).pt(4.0);
    if task.status != "ended" {
        actions = actions.child(
            action_button(
                t,
                if pause_active {
                    crate::t!("shell.resume")
                } else {
                    crate::t!("shell.pause")
                },
            )
            .on_press(move |app: &mut App| {
                app.set_schedule_active(&pause_id, pause_active, pause_updated.as_deref());
            }),
        );
    }
    actions = actions
        .child(
            action_button(t, crate::t!("automation.run_now"))
                .on_press(move |app: &mut App| app.run_schedule(&run_id)),
        )
        .child(
            action_button(t, crate::t!("dialogs.common.delete")).on_press(move |app: &mut App| {
                app.overlay = crate::app::Overlay::DeleteSchedule {
                    id: delete_id.clone(),
                    title: delete_title.clone(),
                    updated_at: delete_updated.clone(),
                };
            }),
        );
    panel::card(t)
        .key(format!("task-{index}"))
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().size(7.0, 7.0).radius(3.5).fill(color))
                .child(
                    text(task.title.clone())
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(panel::badge(t, label, color))
                .child(
                    text(schedule)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line(),
                ),
        )
        .child(
            text(task.prompt.clone())
                .font(FONT_SMALL)
                .color(t.text_tertiary)
                .max_lines(2)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .pt(2.0)
                .child(
                    text(task.target.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                )
                .child(el().grow(1.0))
                .child(
                    text(
                        task.updated_at
                            .as_deref()
                            .map(|at| {
                                crate::t!("automation.updated_at", instant = format_instant(at))
                            })
                            .unwrap_or_default(),
                    )
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
                ),
        )
        .child(actions)
        .hover(t.hover)
        .cursor(Cursor::Default)
        .role("listitem")
        .label(task.title.clone())
}

fn action_button(t: &Theme, label: &str) -> El {
    row()
        .h(24.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        )
}

/// Render a stored UTC instant as a compact local-looking `YYYY-MM-DD HH:MM`.
fn format_instant(value: &str) -> String {
    let without_zone = value.trim_end_matches('Z');
    let without_fraction = without_zone.split('.').next().unwrap_or(without_zone);
    without_fraction.replace('T', " ")
}

fn recommendation_tile(
    t: &Theme,
    title: &str,
    schedule: &str,
    description: &str,
    prompt: String,
) -> El {
    col()
        .grow(1.0)
        .padding(10.0)
        .gap(3.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(title.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| open_template(app, &prompt))
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(rune::icon(&icons::PLUS, 13.0).color(t.text_faint))
                .child(text(title.to_string()).font(FONT_UI_MED).color(t.text)),
        )
        .child(
            text(description.to_string())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .max_lines(2)
                .wrap(),
        )
        .child(
            text(schedule.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
}

fn open_template(app: &mut App, prompt: &str) {
    app.new_session();
    app.draft = TextEdit::new(prompt);
    app.view = crate::app::View::Session;
    app.overlay = crate::app::Overlay::None;
}

impl App {
    /// Open the structured schedule-create dialog with daily defaults.
    pub fn open_schedule_create(&mut self) {
        self.schedule_create_kind = "daily".to_string();
        self.schedule_create_target = "new_once".to_string();
        self.schedule_timing_value = TextEdit::new("09:00");
        self.schedule_zone = TextEdit::new("UTC");
        self.schedule_weekdays = TextEdit::new("1,2,3,4,5");
        self.schedule_create_error = None;
        self.overlay = crate::app::Overlay::CreateSchedule;
        self.view = crate::app::View::Automation;
    }

    /// Validate the dialog draft and send schedule/create through the bridge.
    pub fn submit_schedule_create(&mut self) {
        if self.schedule_create_request.is_some() {
            return;
        }
        let build = || {
            let timing = crate::ui::schedule_create::build_timing(
                &self.schedule_create_kind,
                &self.schedule_timing_value.text,
                &self.schedule_zone.text,
                &self.schedule_weekdays.text,
            )?;
            let target = crate::ui::schedule_create::build_target(
                &self.schedule_create_target,
                &self.schedule_session.text,
            )?;
            crate::ui::schedule_create::build_create_params(
                &self.schedule_title.text,
                &self.schedule_prompt.text,
                timing,
                target,
            )
        };
        match build() {
            Ok(params) => {
                let Some(bridge) = &self.bridge else {
                    self.schedule_create_error =
                        Some(crate::t!("notify.runtime_not_ready").to_string());
                    return;
                };
                self.schedule_create_request = Some(bridge.schedule_create(params));
                self.schedule_busy = true;
            }
            Err(error) => self.schedule_create_error = Some(error),
        }
    }
}
