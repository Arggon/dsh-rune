//! Right inspector: workspace files, timeline, session log, and environment.

use rune::{Cursor, El, PhysicalInput, PhysicalKeyCode, ScrollSpec, TextStyle, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, InspectorTab};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, Theme};

/// Fixed inspector width.

/// The inspector column inside the session card.
pub fn view(app: &App, t: &Theme) -> El {
    let mut header = row()
        .w_full()
        .h(44.0)
        .px(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
        .child(
            text("Inspector")
                .font(FONT_UI_MED)
                .color(t.text)
                .grow(1.0),
        );
    if app.inspector_busy {
        header = header.child(
            text("reading…")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    header = header.child(
        rune::el()
            .key("inspector-close")
            .size(24.0, 24.0)
            .center()
            .radius(5.0)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Close inspector")
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App| app.inspector_open = false)
            .child(rune::icon(&icons::CLOSE, 13.0).color(t.text_faint)),
    );
    let body = match app.inspector_tab {
        InspectorTab::Files => files(app, t),
        InspectorTab::Timeline => timeline(app, t),
        InspectorTab::Log => log(app, t),
        InspectorTab::Environment => environment(app, t),
        InspectorTab::Terminal => terminal(app, t),
    };
    col()
        .key("inspector")
        .w(app.inspector_width)
        .h_full()
        .min_h(0.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(header)
        .child(tabs(app, t))
        .child(body)
}

fn tabs(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .w_full()
        .h(32.0)
        .px(6.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [
        InspectorTab::Files,
        InspectorTab::Timeline,
        InspectorTab::Log,
        InspectorTab::Environment,
        InspectorTab::Terminal,
    ] {
        let selected = app.inspector_tab == tab;
        bar = bar.child(
            el()
                .key(format!("inspector-tab-{}", tab.label()))
                .h(24.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .fill(if selected { t.selected } else { rune::Color::TRANSPARENT })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(tab.label())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.set_inspector_tab(tab))
                .child(
                    text(tab.label())
                        .font(if selected { FONT_UI_MED } else { FONT_UI })
                        .color(if selected { t.text } else { t.text_tertiary }),
                ),
        );
    }
    bar
}

fn files(app: &App, t: &Theme) -> El {
    let mut tree = col().w_full().gap(1.0).padding(6.0);
    if app.files.is_empty() {
        tree = tree.child(empty_hint(
            t,
            if app.inspector_busy {
                "Scanning the workspace…"
            } else {
                "No files found"
            },
        ));
    } else {
        for (index, file) in app.files.iter().enumerate() {
            let selected = app.selected_file.as_deref() == Some(file.relative.as_str());
            let relative = file.relative.clone();
            let name = file.name.clone();
            let dir = file.dir;
            let mut row_el = row()
                .key(format!("file-{index}"))
                .w_full()
                .min_w(0.0)
                .h(22.0)
                .pl(6.0 + file.depth as f32 * 10.0)
                .pr(4.0)
                .gap(5.0)
                .center_y()
                .radius(4.0)
                .fill(if selected {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .child(
                    rune::icon(
                        if dir { &icons::FOLDER } else { &icons::FILE_DOCUMENT },
                        12.0,
                    )
                    .color(if dir { t.text_tertiary } else { t.text_faint }),
                )
                .child(
                    text(name)
                        .font(FONT_UI)
                        .color(if selected { t.text } else { t.text_secondary })
                        .single_line()
                        .truncate()
                        .min_w(0.0)
                        .grow(1.0),
                );
            if !dir {
                row_el = row_el
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(format!("Preview {}", relative))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.open_file(&relative));
            }
            tree = tree.child(row_el);
        }
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            col()
                .key("inspector-tree")
                .w_full()
                .h(240.0)
                .scroll(ScrollSpec::default())
                .child(tree),
        )
        .child(el().h(1.0).w_full().fill(t.hairline_weak))
        .child(preview(app, t))
}

fn preview(app: &App, t: &Theme) -> El {
    let Some(preview) = &app.file_preview else {
        return col()
            .w_full()
            .grow(1.0)
            .padding(16.0)
            .child(empty_hint(t, "Select a file to preview"));
    };
    let mut header = row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
        .child(
            text(preview.relative.clone())
                .font(FONT_CODE)
                .color(t.text_tertiary)
                .grow(1.0)
                .single_line()
                .truncate(),
        );
    if preview.truncated {
        header = header.child(
            text("truncated")
                .font(FONT_CAPTION)
                .color(t.warning),
        );
    }
    let open_relative = preview.relative.clone();
    header = header.child(
        row()
            .h(22.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(1.0, t.hairline_weak)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Open file")
            .focusable(true)
            .press_on_return()
            .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                app.open_inspector_file(&open_relative, tx);
            })
            .child(text("Open").font(FONT_CAPTION).color(t.text_tertiary)),
    );
    let save_relative = preview.relative.clone();
    header = header.child(
        row()
            .h(22.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(1.0, t.hairline_weak)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Save a copy")
            .focusable(true)
            .press_on_return()
            .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                app.save_inspector_file_as(&save_relative, tx);
            })
            .child(text("Save").font(FONT_CAPTION).color(t.text_tertiary)),
    );
    header = header.child(
        row()
            .h(22.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(1.0, t.hairline_weak)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Edit file")
            .focusable(true)
            .press_on_return()
            .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.open_file_editor(tx))
            .child(text("Edit").font(FONT_CAPTION).color(t.text_tertiary)),
    );
    let mut body = col()
        .key("inspector-preview")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(10.0);
    if let (Some(bytes), Some(cache)) = (&app.file_image, &app.image_cache) {
        let cache = cache.clone();
        let bytes = bytes.clone();
        body = body.child(
            el()
                .w_full()
                .max_w(app.inspector_width - 20.0)
                .child(
                    rune_kit::Markdown::new("![preview](preview.png)".to_string())
                        .images(move |_| Some(cache.load(bytes.clone())))
                        .build(t.kit()),
                ),
        );
    } else {
        body = body.child(
            text(preview.text.clone())
                .font(FONT_CODE)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(body)
}

fn timeline(app: &App, t: &Theme) -> El {
    let trajectory = &app.session.trajectory;
    if trajectory.goals.is_empty() && trajectory.timeline.is_empty() {
        return scroll_body(
            t,
            col().w_full().padding(16.0).child(empty_hint(t, "No goals or timeline reports")),
        );
    }
    let mut body = col().w_full().padding(10.0).gap(8.0);
    for goal in &trajectory.goals {
        body = body.child(
            col()
                .key(format!("goal-{}", goal.id))
                .w_full()
                .padding(10.0)
                .gap(4.0)
                .radius(6.0)
                .border(1.0, t.hairline_weak)
                .fill(t.raised)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text("Goal")
                                .font(FONT_CAPTION)
                                .color(t.accent),
                        )
                        .child(
                            text(goal.phase.clone())
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        ),
                )
                .child(
                    text(goal.objective.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    }
    for entry in trajectory.timeline.iter().rev() {
        let span = ms_label(entry.start_ms, entry.end_ms);
        let mut report = col()
            .key(format!("timeline-{}", entry.id))
            .w_full()
            .padding(10.0)
            .gap(4.0)
            .radius(6.0)
            .border(1.0, t.hairline_weak)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text("Timeline")
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(text(span).font(FONT_CAPTION).color(t.text_faint))
                    .child(el().grow(1.0))
                    .child(
                        text(format!("{} tools", entry.tools))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            );
        for line in entry.summary.iter().take(3) {
            report = report.child(
                text(line.clone())
                    .font(FONT_SMALL)
                    .color(t.text_tertiary)
                    .wrap(),
            );
        }
        body = body.child(report);
    }
    scroll_body(t, body)
}

fn log(app: &App, t: &Theme) -> El {
    if app.session.log.is_empty() {
        return scroll_body(t, col().w_full().padding(16.0).child(empty_hint(t, "No events yet")));
    }
    let query = app.log_filter.text.trim().to_lowercase();
    let matching = app
        .session
        .log
        .iter()
        .rev()
        .filter(|entry| {
            query.is_empty()
                || entry.kind.to_lowercase().contains(&query)
                || entry.summary.to_lowercase().contains(&query)
        })
        .take(300);
    let mut body = col().w_full().gap(1.0).padding(6.0);
    for (index, entry) in matching.enumerate() {
        body = body.child(
            row()
                .key(format!("log-{index}"))
                .w_full()
                .py(3.0)
                .px(4.0)
                .gap(6.0)
                .child(
                    text(clock(entry.time))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(
                    text(entry.kind.clone())
                        .font(FONT_CODE)
                        .color(t.text_tertiary)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(entry.summary.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row().w_full().padding(8.0).child(
                rune::text_input(&app.log_filter, FONT_CAPTION)
                    .key("log-filter")
                    .w_full()
                    .h(26.0)
                    .radius(5.0)
                    .fill(t.raised)
                    .border(1.0, t.hairline_weak)
                    .on_edit(|app: &mut App| &mut app.log_filter),
            ),
        )
        .child(scroll_body(t, body))
}

fn environment(app: &App, t: &Theme) -> El {
    let env = &app.environment;
    let mut body = col().w_full().padding(10.0).gap(10.0);
    body = body.child(
        col()
            .w_full()
            .padding(10.0)
            .gap(5.0)
            .radius(6.0)
            .border(1.0, t.hairline_weak)
            .fill(t.raised)
            .child(section(t, "Workspace"))
            .child(detail(t, "Worktree", &env.worktree))
            .child(detail(t, "Branch", &env.branch))
            .child(detail(t, "Directory", &app.session.workspace))
            .child(detail(t, "Changes", &env.changes.to_string()))
            .child(detail(
                t,
                "Diff",
                &format!("+{} −{}", env.added, env.removed),
            )),
    );
    body = body.child(list_section(t, "Subagents", app.session.trajectory.subagents.len(), {
        app.session
            .trajectory
            .subagents
            .iter()
            .map(|subagent| {
                let id = subagent.id.clone();
                let label = subagent.label.clone();
                row()
                    .key(format!("subagent-{}", subagent.id))
                    .w_full()
                    .gap(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(format!("Open subagent {label}"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.open_session_window(&id))
                    .child(el().size(6.0, 6.0).radius(3.0).fill(t.success))
                    .child(
                        text(subagent.label.clone())
                            .font(FONT_SMALL)
                            .color(t.text_secondary)
                            .single_line()
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(subagent.name.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
            })
            .collect::<Vec<_>>()
    }));
    body = body.child(list_section(t, "Team tasks", app.session.trajectory.tasks.len(), {
        app.session
            .trajectory
            .tasks
            .iter()
            .map(|task| {
                row()
                    .w_full()
                    .gap(6.0)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
                    .child(
                        text(task.subject.clone())
                            .font(FONT_SMALL)
                            .color(t.text_secondary)
                            .single_line()
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(task.status.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
            })
            .collect::<Vec<_>>()
    }));
    body = body.child(list_section(t, "Background jobs", app.session.trajectory.jobs.len(), {
        app.session
            .trajectory
            .jobs
            .iter()
            .rev()
            .take(20)
            .map(|job| {
                row()
                    .w_full()
                    .gap(6.0)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(if job.ok {
                        t.success
                    } else {
                        t.text_faint
                    }))
                    .child(
                        text(job.label.clone())
                            .font(FONT_SMALL)
                            .color(t.text_secondary)
                            .single_line()
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(job.kind.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
            })
            .collect::<Vec<_>>()
    }));
    scroll_body(t, body)
}

fn terminal_tabs(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for (index, _) in app.terminals.iter().enumerate() {
        let active = index == app.terminal_active;
        bar = bar.child(
            row()
                .key(format!("terminal-tab-{index}"))
                .h(22.0)
                .px(7.0)
                .gap(4.0)
                .center_y()
                .radius(4.0)
                .fill(if active { t.selected } else { rune::Color::TRANSPARENT })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(format!("Shell {}", index + 1))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.terminal_active = index)
                .child(
                    text(format!("Shell {}", index + 1))
                        .font(FONT_CAPTION)
                        .color(if active { t.text } else { t.text_tertiary }),
                )
                .child(
                    rune::el()
                        .key(format!("terminal-tab-close-{index}"))
                        .size(14.0, 14.0)
                        .center()
                        .radius(3.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Close terminal")
                        .on_press(move |app: &mut App| app.close_terminal(index))
                        .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    bar = bar.child(
        rune::el()
            .key("terminal-tab-new")
            .size(22.0, 22.0)
            .center()
            .radius(4.0)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("New terminal")
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App| app.new_terminal())
            .child(text("+").font(FONT_UI).color(t.text_faint)),
    );
    bar
}

fn terminal_scroll_button(t: &Theme, label: &'static str, delta: i32) -> El {
    rune::el()
        .h(18.0)
        .px(5.0)
        .center()
        .radius(3.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .on_press(move |app: &mut App| {
            if let Some(terminal) = app.active_terminal() {
                let screen = terminal.screen();
                let next = if delta == 0 {
                    0
                } else {
                    (screen.scrollback as i32 - delta)
                        .max(0)
                        .min(screen.scrollback_len as i32) as usize
                };
                terminal.set_scrollback(next);
            }
        })
        .child(text(label).font(FONT_CAPTION).color(t.text_faint))
}

fn terminal(app: &App, t: &Theme) -> El {
    if let Some(error) = &app.terminal_error {
        return scroll_body(
            t,
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .child(empty_hint(t, "The shell could not start"))
                .child(
                    text(error.clone())
                        .font(FONT_SMALL)
                        .color(t.danger)
                        .wrap(),
                )
                .child(
                    rune::el()
                        .on_press(|app: &mut App| {
                            app.terminal_error = None;
                            app.ensure_terminal();
                        })
                        .child(
                            text("Try again")
                                .font(FONT_UI)
                                .color(t.accent),
                        ),
                ),
        );
    }
    let screen = app
        .terminal_screen
        .clone()
        .or_else(|| app.active_terminal().map(|terminal| terminal.screen()));
    let Some(screen) = screen else {
        return scroll_body(
            t,
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .child(empty_hint(t, "No shell running"))
                .child(
                    rune::el()
                        .h(28.0)
                        .px(10.0)
                        .center()
                        .radius(6.0)
                        .fill(t.accent)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Start terminal")
                        .on_press(|app: &mut App| app.ensure_terminal())
                        .child(
                            text("Start terminal")
                                .font(FONT_UI_MED)
                                .color(t.on_accent),
                        ),
                ),
        );
    };
    let font = TextStyle::new(10.5, 420.0).lh(13.0).mono();
    let mut grid = col().w_full().gap(0.0).padding(6.0);
    for (row_index, line) in screen.lines.iter().enumerate() {
        let cursor = screen
            .cursor
            .filter(|(row, _)| *row as usize == row_index)
            .map(|(_, col)| col as usize);
        grid = grid.child(terminal_line(t, font, line, cursor));
    }
    let cwd = if app.session.workspace.is_empty() {
        app.config.workspace.display().to_string()
    } else {
        app.session.workspace.clone()
    };
    let copy_text = screen.lines.join("\n");
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
                .child(
                    text(cwd)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                )
                .child(
                    rune::el()
                        .h(20.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Copy terminal screen")
                        .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                            tx.copy(copy_text.clone());
                            app.notify("Copied terminal screen", tx);
                        })
                        .child(text("Copy").font(FONT_CAPTION).color(t.text_faint)),
                )
                .child(
                    rune::el()
                        .h(20.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Paste into terminal")
                        .on_press_tx(|_app: &mut App, tx: &mut rune::Tx| {
                            tx.read_clipboard(|app: &mut App, content: &rune::ClipboardContent, _tx: &mut rune::Tx| {
                                if let Some(terminal) = app.active_terminal() {
                                    let _ = terminal.write(content.text().as_bytes());
                                }
                            });
                        })
                        .child(text("Paste").font(FONT_CAPTION).color(t.text_faint)),
                )
                .child(terminal_scroll_button(t, "Older", -10))
                .child(terminal_scroll_button(t, "Newer", 10))
                .child(terminal_scroll_button(t, "Live", 0))
                .child(
                    text("PTY 48×28")
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        )
        .child(terminal_tabs(app, t))
        .child(
            col()
                .key("terminal-screen")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(t.code_bg)
                .focusable(true)
                .on_physical_input(
                    |app: &mut App, input: &rune::PhysicalInput, _tx: &mut rune::Tx| {
                        if app.active_terminal().is_none() {
                            return false;
                        }
                        if let Some(bytes) = terminal_bytes(input) {
                            if let Some(terminal) = app.active_terminal() {
                                terminal.set_scrollback(0);
                                let _ = terminal.write(&bytes);
                            }
                            true
                        } else {
                            false
                        }
                    },
                )
                .scroll(ScrollSpec::default())
                .child(grid),
        )
}

fn terminal_line(
    t: &Theme,
    font: TextStyle,
    line: &str,
    cursor: Option<usize>,
) -> El {
    let mut chars: Vec<char> = line.chars().collect();
    let col = cursor.unwrap_or(usize::MAX);
    if col != usize::MAX {
        while chars.len() <= col {
            chars.push(' ');
        }
    }
    let mut row_el = row().w_full().h(13.0).min_w(0.0);
    if col == usize::MAX || col >= chars.len() {
        return row_el.child(
            text(chars.into_iter().collect::<String>())
                .font(font)
                .color(t.text_secondary)
                .single_line(),
        );
    }
    let before: String = chars[..col].iter().collect();
    let at = chars[col];
    let after: String = chars[col + 1..].iter().collect();
    row_el = row_el.child(
        text(before)
            .font(font)
            .color(t.text_secondary)
            .single_line(),
    );
    row_el = row_el.child(
        rune::el()
            .fill(t.accent)
            .child(text(at.to_string()).font(font).color(t.on_accent)),
    );
    row_el.child(
        text(after)
            .font(font)
            .color(t.text_secondary)
            .single_line(),
    )
}

fn terminal_bytes(input: &PhysicalInput) -> Option<Vec<u8>> {
    let PhysicalInput::Key {
        key,
        mods,
        pressed: true,
        text,
        ..
    } = input
    else {
        return None;
    };
    if mods.cmd {
        match key {
            PhysicalKeyCode::KeyC => return Some(vec![0x03]),
            PhysicalKeyCode::KeyD => return Some(vec![0x04]),
            PhysicalKeyCode::KeyL => return Some(vec![0x0c]),
            _ => {}
        }
    }
    match key {
        PhysicalKeyCode::Enter => return Some(b"\r".to_vec()),
        PhysicalKeyCode::Backspace => return Some(vec![0x7f]),
        PhysicalKeyCode::Tab => return Some(b"\t".to_vec()),
        PhysicalKeyCode::Escape => return Some(vec![0x1b]),
        PhysicalKeyCode::ArrowUp => return Some(b"\x1b[A".to_vec()),
        PhysicalKeyCode::ArrowDown => return Some(b"\x1b[B".to_vec()),
        PhysicalKeyCode::ArrowRight => return Some(b"\x1b[C".to_vec()),
        PhysicalKeyCode::ArrowLeft => return Some(b"\x1b[D".to_vec()),
        PhysicalKeyCode::Home => return Some(b"\x1b[H".to_vec()),
        PhysicalKeyCode::End => return Some(b"\x1b[F".to_vec()),
        PhysicalKeyCode::Delete => return Some(b"\x1b[3~".to_vec()),
        PhysicalKeyCode::PageUp => return Some(b"\x1b[5~".to_vec()),
        PhysicalKeyCode::PageDown => return Some(b"\x1b[6~".to_vec()),
        _ => {}
    }
    text.as_ref()
        .filter(|text| !text.is_empty())
        .map(|text| text.as_bytes().to_vec())
}

fn list_section(t: &Theme, title: &str, count: usize, rows: Vec<El>) -> El {
    let mut column = col()
        .w_full()
        .padding(10.0)
        .gap(5.0)
        .radius(6.0)
        .border(1.0, t.hairline_weak)
        .child(
            row()
                .w_full()
                .child(section(t, title))
                .child(el().grow(1.0))
                .child(
                    text(count.to_string())
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        );
    if rows.is_empty() {
        column = column.child(
            text("None in this session")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    for row_el in rows {
        column = column.child(row_el);
    }
    column
}

fn section(t: &Theme, label: &str) -> El {
    text(label.to_string()).font(FONT_CAPTION).color(t.text_faint)
}

fn detail(t: &Theme, label: &str, value: &str) -> El {
    row()
        .w_full()
        .gap(8.0)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .w(64.0),
        )
        .child(
            text(value.to_string())
                .font(FONT_CODE)
                .color(t.text_secondary)
                .single_line()
                .truncate()
                .grow(1.0),
        )
}

fn empty_hint(t: &Theme, message: &str) -> El {
    col().w_full().pt(24.0).center().child(
        text(message.to_string())
            .font(FONT_SMALL)
            .color(t.text_faint)
            .align(rune::Align::Center),
    )
}

fn scroll_body(t: &Theme, child: El) -> El {
    let _ = t;
    col()
        .key("inspector-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(child)
}

fn ms_label(start: u64, end: u64) -> String {
    crate::ui::trajectory::ms_label(end.saturating_sub(start))
}

fn clock(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        (ms / 3_600_000) % 24,
        (ms / 60_000) % 60,
        (ms / 1_000) % 60
    )
}
