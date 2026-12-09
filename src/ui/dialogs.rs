//! Modal surfaces: approvals, structured questions, model choice, and settings.

use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_kit::Dialog;
use rune_theme_opencode::icons;

use crate::app::{App, Overlay, QuestionRequest};
use crate::model::{Item, Session};
use crate::theme::{
    FONT_CAPTION, FONT_CODE, FONT_H3, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme,
};
use crate::ui::settings;

/// Mount the open overlay, if any, into the root layer.
pub fn mount(app: &App, t: &Theme, layer: &mut Vec<El>) {
    match &app.overlay {
        Overlay::None => {}
        Overlay::Approval(request) => approval(app, t, request, layer),
        Overlay::Question(request) => question(t, request, layer),
        Overlay::Model => model(app, t, layer),
        Overlay::Actions => actions(app, t, layer),
        Overlay::Settings => settings::dialog(app, t, layer),
        Overlay::InstallPlugin { action } => install_plugin(app, t, *action, layer),
        Overlay::ProfileEditor => crate::ui::profile::editor(app, t, layer),
        Overlay::AddConnector => crate::ui::profile::connector(app, t, layer),
        Overlay::ConnectorAuth => connector_auth(app, t, layer),
        Overlay::DeleteSchedule {
            id,
            title,
            updated_at,
        } => delete_schedule(t, id, title, updated_at.as_deref(), layer),
        Overlay::FileEditor => file_editor(app, t, layer),
        Overlay::SessionMenu { id, title } => session_menu(app, t, id, title, layer),
        Overlay::RenameSession { id } => rename_session(app, t, id, layer),
        Overlay::RenameWorkspace { id } => rename_workspace(app, t, id, layer),
        Overlay::SignOutAccount => sign_out_account(t, layer),
        Overlay::Feedback { rating } => feedback_dialog(app, t, rating, layer),
        Overlay::AttachImage => attach_image(app, t, layer),
        Overlay::AttachFile => attach_file(app, t, layer),
        Overlay::About => about(app, t, layer),
        Overlay::ConfirmQuit => confirm_quit(t, layer),
        Overlay::Credential { reference } => credential(app, t, layer, reference),
        Overlay::EditPrompt => edit_prompt(app, t, layer),
        Overlay::MarketDetail => market_detail(app, t, layer),
        Overlay::PullDiff => pull_diff(app, t, layer),
        Overlay::PrReview { number, approve } => pr_review(app, t, layer, *number, *approve),
        Overlay::PrInline { number } => pr_inline(app, t, layer, *number),
        Overlay::EditQueued { item } => edit_queued(app, t, item, layer),
    }
}

fn session_menu(app: &App, t: &Theme, id: &str, title: &str, layer: &mut Vec<El>) {
    let pinned = app.session_state.pinned.contains(id);
    let archived = app.session_state.archived.contains(id);
    let active = id == app.session.id;
    let rename_id = id.to_string();
    let rename_title = title.to_string();
    let pin_id = id.to_string();
    let archive_id = id.to_string();
    let mut body = col().w_full().padding(16.0).gap(8.0);
    body = body.child(
        text(title.to_string())
            .font(FONT_UI_MED)
            .color(t.text)
            .single_line()
            .truncate(),
    );
    body = body.child(
        button(t, "Rename session", false, false).on_press_tx(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.open_rename_session(&rename_id, &rename_title, tx);
            },
        ),
    );
    let window_id = id.to_string();
    body = body.child(
        button(t, "Open in new window", false, false).on_press(move |app: &mut App| {
            app.open_session_window(&window_id);
            app.overlay = Overlay::None;
        }),
    );
    let link_id = id.to_string();
    body = body.child(
        button(t, "Copy session link", false, false).on_press_tx(
            move |app: &mut App, tx: &mut rune::Tx| {
                tx.copy(format!("dsh://session/{link_id}"));
                app.notify("Copied session link", tx);
                app.overlay = Overlay::None;
            },
        ),
    );
    if active {
        body = body.child(
            button(t, "Fork session", false, false).on_press_tx(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.fork_session(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
        body = body.child(
            button(t, "Export session", false, false).on_press_tx(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.export_session(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
        body = body.child(
            button(t, "Export archive", false, false).on_press_tx(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.export_session_archive(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
    }
    body = body.child(
        button(t, if pinned { "Unpin session" } else { "Pin session" }, false, false)
            .on_press(move |app: &mut App| {
                app.toggle_session_pin(&pin_id);
                app.overlay = Overlay::None;
            }),
    );
    if !active {
        body = body.child(
            button(
                t,
                if archived { "Unarchive session" } else { "Archive session" },
                false,
                false,
            )
            .on_press(move |app: &mut App| {
                app.toggle_session_archive(&archive_id);
                app.overlay = Overlay::None;
            }),
        );
    } else {
        body = body.child(
            text("The active session cannot be archived.")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("session-menu-dialog", "Session")
        .open(true)
        .modal(true)
        .width(360.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn edit_queued(app: &App, t: &Theme, _item: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.queued_edit, FONT_UI)
        .key("queued-edit")
        .label("Queued prompt")
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.queued_edit);
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        )
        .child(
            text("Editing replaces the pending prompt before it starts.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, "Remove", false, false).on_press_tx(
                |app: &mut App, tx: &mut rune::Tx| app.remove_queued(tx),
            ),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, "Cancel", false, false)
                        .on_press(|app: &mut App| app.overlay = Overlay::None),
                )
                .child(
                    button(t, "Save", true, false).on_press_tx(
                        |app: &mut App, tx: &mut rune::Tx| app.save_queued_edit(tx),
                    ),
                ),
        );
    Dialog::new("queued-edit-dialog", "Edit queued prompt")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn about(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let runtime = match &app.phase {
        crate::app::RuntimePhase::Idle => "Ready",
        crate::app::RuntimePhase::Starting => "Starting",
        crate::app::RuntimePhase::Ready => "Ready",
        crate::app::RuntimePhase::Failed { .. } => "Failed",
    };
    let home = crate::history::home()
        .map(|home| home.display().to_string())
        .unwrap_or_else(|| "unavailable".into());
    let rows = [
        ("DSH Rune", env!("CARGO_PKG_VERSION").to_string()),
        ("Runtime", runtime.to_string()),
        ("Model", format!("{}/{}", app.config.provider, app.config.model)),
        ("Repository", app.config.repo_root.display().to_string()),
        ("Harness home", home),
    ];
    let mut body = col().w_full().padding(20.0).gap(8.0);
    for (label, value) in rows {
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .child(text(label).font(FONT_CAPTION).color(t.text_faint).w(110.0))
                .child(
                    text(value)
                        .font(FONT_SMALL)
                        .color(t.text)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    body = body.child(
        text("Built on DeepSeek Harness · drawn with Rune")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("about-dialog", "About DSH Rune")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn confirm_quit(t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text("A turn is still running. Quitting abandons the active work.")
            .font(FONT_SMALL)
            .color(t.text)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Quit", true, false).on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                app.allow_quit = true;
                tx.quit();
            }),
        );
    Dialog::new("confirm-quit-dialog", "Quit DSH Rune")
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}







fn pr_inline(app: &App, t: &Theme, layer: &mut Vec<El>, number: u64) {
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            text(format!("Line comment for #{number}"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text_input(&app.pr_inline_path, FONT_CODE)
                        .key("pr-inline-path")
                        .grow(1.0)
                        .h(32.0)
                        .placeholder("src/stream.ts", t.text_faint),
                )
                .child(
                    rune::text_input(&app.pr_inline_line, FONT_CODE)
                        .key("pr-inline-line")
                        .w(80.0)
                        .h(32.0)
                        .placeholder("Line", t.text_faint),
                ),
        )
        .child(
            rune::text_input(&app.pr_inline_body, FONT_UI)
                .key("pr-inline-body")
                .w_full()
                .min_h(100.0)
                .wrap()
                .placeholder("Review comment", t.text_faint),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Comment", true, false).on_press_tx(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.submit_pr_inline(number, tx);
                },
            ),
        );
    Dialog::new("pr-inline-dialog", "Line-level review comment")
        .open(true)
        .modal(true)
        .width(660.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn pr_review(app: &App, t: &Theme, layer: &mut Vec<El>, number: u64, approve: bool) {
    let body = if approve {
        col().w_full().padding(20.0).child(
            text(format!("Approve pull request #{number}?"))
                .font(FONT_SMALL)
                .color(t.text)
                .wrap(),
        )
    } else {
        col()
            .w_full()
            .padding(20.0)
            .gap(8.0)
            .child(
                text(format!("Review comment for #{number}"))
                    .font(FONT_SMALL)
                    .color(t.text_faint),
            )
            .child(
                rune::text_input(&app.pr_review_body, FONT_UI)
                    .key("pr-review-body")
                    .w_full()
                    .min_h(120.0)
                    .wrap()
                    .placeholder("Leave a review comment", t.text_faint),
            )
    };
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, if approve { "Approve" } else { "Comment" }, true, false)
                .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                    app.submit_pr_review(number, approve, tx);
                }),
        );
    Dialog::new(
        "pr-review-dialog",
        if approve {
            "Approve pull request"
        } else {
            "Comment on pull request"
        },
    )
    .open(true)
    .modal(true)
    .width(560.0)
    .fit()
    .close_button(false)
    .on_close(|app: &mut App| app.overlay = Overlay::None)
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

fn pull_diff(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let number = app.pr_diff_number.unwrap_or_default();
    let content = if let Some(error) = &app.pr_diff_error {
        text(error.clone()).font(FONT_SMALL).color(t.danger).wrap()
    } else if let Some(diff) = &app.pr_diff {
        let mut lines = col().w_full().gap(0.0);
        for line in crate::review::pull_diff_lines(diff) {
            let color = match line.kind {
                crate::review::PullLineKind::Added => t.success,
                crate::review::PullLineKind::Removed => t.danger,
                crate::review::PullLineKind::Header => t.text_faint,
                crate::review::PullLineKind::Context => t.text_secondary,
            };
            let mut row_el = row()
                .w_full()
                .gap(8.0)
                .px(4.0)
                .child(
                    text(
                        line.line
                            .map(|number| number.to_string())
                            .unwrap_or_default(),
                    )
                    .font(FONT_CODE)
                    .color(t.text_faint)
                    .w(32.0),
                )
                .child(
                    text(line.text.clone())
                        .font(FONT_CODE)
                        .color(color)
                        .wrap_anywhere(),
                );
            if line.kind == crate::review::PullLineKind::Added
                && let (Some(path), Some(line_number)) = (line.path.clone(), line.line)
            {
                row_el = row_el
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label("Comment on this line")
                    .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_pr_inline_at(number, &path, line_number, tx);
                    });
            }
            lines = lines.child(row_el);
        }
        lines
    } else {
        text("Loading the diff…").font(FONT_SMALL).color(t.text_faint)
    };
    let body = col()
        .w_full()
        .padding(16.0)
        .max_h(560.0)
        .scroll(ScrollSpec::default())
        .child(content);
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("pull-diff-dialog", &format!("Pull request #{number} diff"))
        .open(true)
        .modal(true)
        .width(900.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn market_detail(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let (title, body) = match &app.market_detail {
        Some(detail) => (
            format!("{} · {}", detail.name, detail.origin),
            col()
                .w_full()
                .padding(20.0)
                .gap(8.0)
                .max_h(520.0)
                .scroll(ScrollSpec::default())
                .child(
                    rune_kit::Markdown::new(detail.markdown.clone())
                        .selectable(true)
                        .wrap_anywhere(true)
                        .build(t.kit()),
                ),
        ),
        None => (
            "Market detail".to_string(),
            col()
                .w_full()
                .padding(24.0)
                .child(text("Reading the long description…").font(FONT_SMALL).color(t.text_faint)),
        ),
    };
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("market-detail-dialog", &title)
        .open(true)
        .modal(true)
        .width(760.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn edit_prompt(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        rune::text_input(&app.prompt_edit, FONT_UI)
            .key("prompt-edit")
            .w_full()
            .min_h(96.0)
            .wrap()
            .placeholder("Edit the latest prompt", t.text_faint),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Send on a fork", true, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.submit_prompt_edit(tx)),
        );
    Dialog::new("edit-prompt-dialog", "Edit latest prompt")
        .open(true)
        .modal(true)
        .width(620.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn credential(app: &App, t: &Theme, layer: &mut Vec<El>, reference: &str) {
    let input = rune::text_input(&app.credential_value, FONT_CODE)
        .key("credential-value")
        .w_full()
        .h(36.0)
        .secure()
        .label(reference);
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            text(format!("Value for {reference}"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        )
        .child(input)
        .child(
            text("The value is sent to the Host once and never read back.")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Save", true, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.save_credential(tx)),
        );
    Dialog::new("credential-dialog", &format!("Set {reference}"))
        .open(true)
        .modal(true)
        .width(480.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn attach_file(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.attach_file_path, FONT_UI)
        .key("attach-file")
        .label("File path")
        .placeholder("/home/me/report.pdf", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.attach_file_path);
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        )
        .child(
            text("The file is uploaded to the Host and sent as a durable file handle.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    if let Some(error) = &app.attach_file_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Upload", true, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.attach_file(tx)),
        );
    Dialog::new("attach-file-dialog", "Attach file")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn attach_image(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.attachment_path, FONT_UI)
        .key("attach-image")
        .label("Image path")
        .placeholder("/home/me/picture.png", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.attachment_path);
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        )
        .child(
            text("Images are inlined into the next prompt and shared with the session.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    if let Some(error) = &app.attachment_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Attach", true, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| app.attach_image(tx)),
        );
    Dialog::new("attach-image-dialog", "Attach image")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn feedback_dialog(app: &App, t: &Theme, rating: &str, layer: &mut Vec<El>) {
    const CATEGORIES: &[(&str, &str)] = &[
        ("task-result", "Task result"),
        ("instruction-following", "Instructions"),
        ("product-interaction", "Interaction"),
        ("service-stability", "Stability"),
        ("resource-cost", "Cost"),
        ("security-privacy-permission", "Security"),
        ("other", "Other"),
    ];
    let note = rune::text_input(&app.feedback_note, FONT_UI)
        .key("feedback-note")
        .label("Feedback note")
        .placeholder("Optional details", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.feedback_note);
    let label = if rating == "negative" {
        "What went wrong?"
    } else {
        "What worked well?"
    };
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(10.0)
        .child(text(label).font(FONT_UI_MED).color(t.text));
    let mut rows = Vec::new();
    for chunk in CATEGORIES.chunks(4) {
        let mut row_el = row().w_full().gap(6.0);
        for (value, text_label) in chunk {
            let value = value.to_string();
            let selected = app.feedback_category.as_deref() == Some(value.as_str());
            let mut chip = button(t, text_label, selected, false);
            let value = value.clone();
            chip = chip.on_press(move |app: &mut App| {
                app.feedback_category = if app.feedback_category.as_deref() == Some(&value) {
                    None
                } else {
                    Some(value.clone())
                };
            });
            row_el = row_el.child(chip);
        }
        rows.push(row_el);
    }
    for row_el in rows {
        body = body.child(row_el);
    }
    body = body.child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(note),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, "Skip details", false, false)
                        .on_press(|app: &mut App| app.submit_feedback(false)),
                )
                .child(
                    button(t, "Save feedback", true, false)
                        .on_press(|app: &mut App| app.submit_feedback(true)),
                ),
        );
    Dialog::new("feedback-dialog", "Feedback")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn sign_out_account(t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text("Remove the local DeepSeek account grant? API keys stay configured.")
            .font(FONT_SMALL)
            .color(t.text)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(button(t, "Sign out", true, false).on_press(|app: &mut App| {
            app.sign_out_account();
            app.overlay = Overlay::None;
        }));
    Dialog::new("sign-out-account-dialog", "Sign out")
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}


fn rename_workspace(app: &App, t: &Theme, _id: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.workspace_rename_field, FONT_UI)
        .key("rename-workspace")
        .label("Workspace title")
        .placeholder("Workspace title", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.workspace_rename_field);
    let body = col().w_full().padding(20.0).gap(8.0).child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(field),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Rename", true, false).on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                app.save_workspace_rename(tx);
            }),
        );
    Dialog::new("rename-workspace-dialog", "Rename workspace")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn rename_session(app: &App, t: &Theme, _id: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.rename_field, FONT_UI)
        .key("rename-session")
        .label("Session title")
        .placeholder("Session title", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.rename_field);
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        )
        .child(
            text("Renaming resumes a persisted session and appends a title event.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Rename", true, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                    app.save_rename_session(tx);
                }),
        );
    Dialog::new("rename-session-dialog", "Rename session")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn file_editor(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let path = app.file_editor_path.clone().unwrap_or_default();
    let input = rune::text_input(&app.file_editor, FONT_CODE)
        .key("file-editor")
        .label("File contents")
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(10.0)
        .w_full()
        .min_h(420.0)
        .on_edit(|app: &mut App| &mut app.file_editor);
    let mut body = col().w_full().padding(20.0).gap(8.0).child(
        text(path)
            .font(FONT_CODE)
            .color(t.text_tertiary)
            .single_line()
            .truncate(),
    );
    body = body.child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(input),
    );
    if let Some(error) = &app.file_editor_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    body = body.child(
        text("Ctrl+S saves. Saves replace the file in place after a workspace path check.")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Save", true, false).on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                app.save_file_editor(tx);
            }),
        );
    Dialog::new("file-editor-dialog", "Edit file")
        .open(true)
        .modal(true)
        .width(760.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn delete_schedule(
    t: &Theme,
    id: &str,
    title: &str,
    updated_at: Option<&str>,
    layer: &mut Vec<El>,
) {
    let id = id.to_string();
    let updated = updated_at.map(str::to_string);
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text(format!("Delete “{title}” and its delivery history?"))
            .font(FONT_SMALL)
            .color(t.text)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(button(t, "Delete", true, false).on_press(move |app: &mut App| {
            app.delete_schedule(&id, updated.as_deref());
            app.overlay = Overlay::None;
        }));
    Dialog::new("delete-schedule-dialog", "Delete scheduled task")
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn connector_auth(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let Some(auth) = &app.connector_auth else {
        return;
    };
    let mut body = col().w_full().padding(20.0).gap(10.0);
    body = body.child(
        text(format!("{} · {}", auth.server, auth.phase))
            .font(FONT_SMALL)
            .color(t.text_tertiary),
    );
    if let Some(url) = &auth.url {
        body = body.child(
            text(url.clone())
                .font(FONT_SMALL)
                .color(t.text)
                .wrap(),
        );
    }
    if let Some(error) = &auth.error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    body = body.child(
        text("Authorize in the browser, then close this dialog and refresh the connector list.")
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    );
    let can_cancel = !auth.attempt.is_empty();
    let mut footer = row().w_full().padding(12.0).justify_end().gap(8.0);
    footer = footer.child(
        button(t, "Close", false, false)
            .on_press(|app: &mut App| app.overlay = Overlay::None),
    );
    footer = footer.child(
        button(t, "Sign out", false, false)
            .on_press(|app: &mut App| app.sign_out_connector()),
    );
    footer = footer.child(
        button(t, "Cancel attempt", false, !can_cancel)
            .disabled(!can_cancel)
            .on_press(|app: &mut App| app.cancel_connector_auth()),
    );
    if auth.url.is_some() {
        footer = footer.child(
            button(t, "Open browser", true, false)
                .on_press_tx(|app: &mut App, tx: &mut rune::Tx| {
                    app.open_connector_auth_url(tx);
                }),
        );
    }
    Dialog::new("connector-auth-dialog", "Authorize connector")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn approval(
    app: &App,
    t: &Theme,
    request: &crate::app::ApprovalRequest,
    layer: &mut Vec<El>,
) {
    let arguments = request
        .call_id
        .as_deref()
        .and_then(|call_id| tool_arguments(&app.session, call_id));
    let mut body = col().w_full().padding(20.0).gap(12.0);
    body = body.child(
        row()
            .gap(10.0)
            .center_y()
            .child(rune::icon(&icons::TERMINAL, 18.0).color(t.text_secondary))
            .child(
                col()
                    .gap(2.0)
                    .child(text(request.tool_name.clone()).font(FONT_UI_MED).color(t.text))
                    .child(text("wants to run once").font(FONT_CAPTION).color(t.text_faint)),
            ),
    );
    if let Some(reason) = &request.reason {
        body = body.child(text(reason.clone()).font(FONT_UI).color(t.text_secondary).wrap());
    }
    if let Some(arguments) = arguments {
        body = body.child(
            el()
                .w_full()
                .padding(12.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(
                    text(prettify(arguments))
                        .font(FONT_CODE)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    }
    body = body.child(
        row()
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .radius(RADIUS_MD)
            .fill(t.warning_bg)
            .child(rune::icon(&icons::WARNING, 14.0).color(t.warning))
            .child(
                text("Allowing covers this one operation. Nothing is remembered for next time.")
                    .font(FONT_SMALL)
                    .color(t.warning)
                    .wrap(),
            ),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Reject", false, false)
                .on_press(|app: &mut App| app.resolve_approval("rejected")),
        )
        .child(
            button(t, "Allow once", true, false)
                .on_press(|app: &mut App| app.resolve_approval("allowed-once")),
        );
    Dialog::new("approval-dialog", "Allow this tool?")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.resolve_approval("cancelled"))
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn question(t: &Theme, request: &QuestionRequest, layer: &mut Vec<El>) {
    let mut body = col().w_full().padding(20.0).gap(16.0);
    for (index, question) in request.questions.iter().enumerate() {
        let mut block = col().w_full().gap(6.0);
        block = block.child(text(question.question.clone()).font(FONT_H3).color(t.text));
        if let Some(detail) = &question.detail {
            block = block.child(
                text(detail.clone())
                    .font(FONT_SMALL)
                    .color(t.text_tertiary)
                    .wrap(),
            );
        }
        let mut options = col().w_full().gap(6.0).pt(4.0);
        for option in &question.options {
            let chosen = question.selected.iter().any(|label| label == &option.label);
            let qi = index;
            let label = option.label.clone();
            let mut option_row = row()
                .w_full()
                .padding(10.0)
                .gap(10.0)
                .radius(RADIUS_MD)
                .border(1.0, if chosen { t.accent } else { t.hairline })
                .fill(if chosen { t.selected } else { t.raised })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(option.label.clone())
                .focusable(true).press_on_return()
                .on_press(move |app: &mut App| {
                    if let Overlay::Question(open) = &mut app.overlay {
                        if let Some(target) = open.questions.get_mut(qi) {
                            if target.multi {
                                if let Some(pos) =
                                    target.selected.iter().position(|selected| selected == &label)
                                {
                                    target.selected.remove(pos);
                                } else {
                                    target.selected.push(label.clone());
                                }
                            } else {
                                target.selected = vec![label.clone()];
                            }
                        }
                    }
                })
                .child(
                    el()
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .border(1.0, if chosen { t.accent } else { t.hairline_strong })
                        .center()
                        .child(if chosen {
                            el().size(6.0, 6.0).radius(3.0).fill(t.accent)
                        } else {
                            el()
                        }),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(1.0)
                        .child(text(option.label.clone()).font(FONT_UI).color(t.text))
                        .child(
                            text(
                                option
                                    .description
                                    .clone()
                                    .unwrap_or_else(|| " ".to_string()),
                            )
                            .font(FONT_SMALL)
                            .color(t.text_faint)
                            .wrap(),
                        ),
                );
            option_row = option_row.child(if chosen {
                rune::icon(&icons::CHECK, 14.0).color(t.accent)
            } else {
                el().size(14.0, 14.0)
            });
            options = options.child(option_row);
        }
        body = body.child(block.child(options));
    }
    let complete = request.questions.iter().all(|question| !question.selected.is_empty());
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.cancel_questions()),
        )
        .child(
            button(t, "Submit", true, !complete)
                .disabled(!complete)
                .on_press(|app: &mut App| app.submit_questions()),
        );
    let title = request
        .questions
        .first()
        .and_then(|question| question.header.clone())
        .unwrap_or_else(|| "A question from the agent".to_string());
    Dialog::new("question-dialog", title)
        .open(true)
        .modal(true)
        .width(560.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.cancel_questions())
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn model(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let routes = match &app.profile {
        Some(profile) if !profile.routes.is_empty() => profile.routes.clone(),
        _ => vec![crate::dsh_state::ProviderRoute {
            provider: "deepseek-official".into(),
            label: "DeepSeek API".into(),
            models: vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
        }],
    };
    let efforts = app
        .profile
        .as_ref()
        .map(|profile| profile.efforts.clone())
        .unwrap_or_default();
    let mut body = col().w_full().padding(16.0).gap(4.0);
    body = body.child(
        row()
            .w_full()
            .px(4.0)
            .pb(6.0)
            .child(
                text(format!(
                    "Current · {} · {}",
                    app.config.provider,
                    crate::model::session::model_label(&app.config.model)
                ))
                .font(FONT_SMALL)
                .color(t.text_faint),
            ),
    );
    for route in &routes {
        body = body.child(
            row()
                .w_full()
                .pt(8.0)
                .pb(2.0)
                .px(4.0)
                .gap(8.0)
                .child(text(route.label.clone()).font(FONT_CAPTION).color(t.text_faint))
                .child(
                    text(route.provider.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint.alpha(0.7)),
                ),
        );
        if route.models.is_empty() {
            body = body.child(
                text("No catalog for this provider. Set the model in the runtime profile.")
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .px(4.0),
            );
            continue;
        }
        for model_id in &route.models {
            let current = app.config.provider == route.provider && app.config.model == *model_id;
            let provider = route.provider.clone();
            let model_id = model_id.clone();
            let model_for_click = model_id.clone();
            let label = crate::model::session::model_label(&model_id);
            let effort = app.config.effort.clone();
            body = body.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .radius(RADIUS_MD)
                    .fill(if current { t.selected } else { t.raised })
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(label.clone())
                    .focusable(true)
                    .press_on_return()
                    .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                        app.apply_route(provider.clone(), model_for_click.clone(), effort.clone(), tx);
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .gap(1.0)
                            .child(
                                text(label).font(FONT_UI).color(t.text),
                            )
                            .child(text(model_id).font(FONT_SMALL).color(t.text_faint)),
                    )
                    .child(if current {
                        rune::icon(&icons::CHECK, 14.0).color(t.accent)
                    } else {
                        el().size(14.0, 14.0)
                    }),
            );
        }
    }
    if !efforts.is_empty() {
        body = body.child(
            row()
                .w_full()
                .pt(12.0)
                .px(4.0)
                .gap(6.0)
                .center_y()
                .child(text("Reasoning").font(FONT_CAPTION).color(t.text_faint))
                .children(efforts.iter().map(|effort| {
                    let value = effort.clone();
                    let current = app.config.effort.as_deref() == Some(effort.as_str())
                        || (app.config.effort.is_none() && effort == "off");
                    el()
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(if current { t.selected } else { t.raised })
                        .border(1.0, if current { t.hairline_strong } else { t.hairline_weak })
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(format!("Reasoning {effort}"))
                        .focusable(true)
                        .press_on_return()
                        .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                            let provider = app.config.provider.clone();
                            let model = app.config.model.clone();
                            app.apply_route(provider, model, Some(value.clone()), tx);
                        })
                        .child(
                            text(effort.clone())
                                .font(FONT_CAPTION)
                                .color(if current { t.text } else { t.text_tertiary }),
                        )
                })),
        );
    }
    body = body.child(
        text("Changing the route restarts the runtime. The current session resumes on the new route.")
            .font(FONT_SMALL)
            .color(t.text_faint)
            .pt(8.0)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("model-dialog", "Model")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn install_plugin(
    app: &App,
    t: &Theme,
    action: crate::dsh_state::PluginAction,
    layer: &mut Vec<El>,
) {
    let add = action == crate::dsh_state::PluginAction::Add;
    let field = rune::text_input(&app.plugin_field, crate::theme::FONT_PROMPT)
        .key("plugin-package")
        .label("Plugin package")
        .placeholder("Package, e.g. @scope/dsh-plugin", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.plugin_field);
    let mut body = col().w_full().padding(20.0).gap(12.0);
    body = body.child(
        row()
            .w_full()
            .gap(6.0)
            .child(mode_button(t, "Install", crate::dsh_state::PluginAction::Add, add))
            .child(mode_button(t, "Remove", crate::dsh_state::PluginAction::Remove, !add)),
    );
    body = body.child(
        row()
            .w_full()
            .padding(10.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(el().w_full().child(field)),
    );
    body = body.child(
        text("The package is installed into the sdk profile with pnpm. The runtime restarts when the command finishes, and the session resumes.")
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    );
    let package = app.plugin_field.text.trim().to_string();
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, if add { "Install" } else { "Remove" }, true, package.is_empty())
                .disabled(package.is_empty())
                .on_press_tx(move |app: &mut App, tx: &mut rune::Tx| {
                    let package = app.plugin_field.text.trim().to_string();
                    app.change_plugin(action, package, tx);
                }),
        );
    Dialog::new("plugin-dialog", if add { "Install a plugin" } else { "Remove a plugin" })
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn actions(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let mut body = col().w_full().padding(8.0).gap(2.0);
    body = body
        .child(action_row(
            t,
            &icons::MODELS,
            "Model",
            "Choose a provider, model, and reasoning effort",
            |app: &mut App, _tx: &mut rune::Tx| app.overlay = Overlay::Model,
        ))
        .child(action_row(
            t,
            &icons::UNIFIED,
            "Timeline and inspector",
            "Open goals, timeline reports, files, and the session log",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.inspector_open = true;
                app.inspector_tab = crate::app::InspectorTab::Timeline;
                app.refresh_inspector();
            },
        ))
        .child(action_row(
            t,
            &icons::PROMPT,
            "Goal",
            "Set or view the goal for a long-running task",
            |app: &mut App, tx: &mut rune::Tx| app.compose_command("/goal ", tx),
        ))
        .child(action_row(
            t,
            &icons::TERMINAL,
            "Plan",
            "Enter plan mode",
            |app: &mut App, tx: &mut rune::Tx| app.run_command("/plan", tx),
        ))
        .child(action_row(
            t,
            &icons::OUTLINE_ROTATE_CLOCKWISE,
            "Compact",
            "Compact older conversation history",
            |app: &mut App, tx: &mut rune::Tx| app.run_command("/compact", tx),
        ))
        .child(action_row(
            t,
            &icons::CHECK,
            "Permission",
            "Switch the permission preset from the command line",
            |app: &mut App, tx: &mut rune::Tx| app.compose_command("/permission ", tx),
        ))
        .child(action_row(
            t,
            &icons::SETTINGS_GEAR,
            "Settings",
            "Appearance, model routes, plugins, and runtime details",
            |app: &mut App, _tx: &mut rune::Tx| app.overlay = Overlay::Settings,
        ))
        .child(action_row(
            t,
            &icons::TERMINAL,
            "Terminal",
            "Open an interactive shell in the inspector",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.inspector_open = true;
                app.set_inspector_tab(crate::app::InspectorTab::Terminal);
            },
        ))
        .child(action_row(
            t,
            &icons::CLOUD_UPLOAD,
            "Attach image",
            "Stage a PNG, JPEG, WebP, or GIF for the next prompt",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.attachment_error = None;
                app.overlay = Overlay::AttachImage;
            },
        ))
        .child(action_row(
            t,
            &icons::CLOUD_UPLOAD,
            "Attach file",
            "Upload a non-image file for the next prompt",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.attach_file_error = None;
                app.overlay = Overlay::AttachFile;
            },
        ))
        .child(action_row(
            t,
            &icons::EXTENSIONS,
            "Connectors",
            "Open the configured MCP connectors in Plugins",
            |app: &mut App, _tx: &mut rune::Tx| {
                app.view = crate::app::View::Plugins;
                app.overlay = Overlay::None;
            },
        ));
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    let _ = app;
    Dialog::new("actions-dialog", "Actions")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn action_row(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &str,
    detail: &str,
    action: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    row()
        .w_full()
        .padding(9.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press_tx(action)
        .child(
            row()
                .size(26.0, 26.0)
                .center()
                .radius(6.0)
                .fill(t.code_bg)
                .child(rune::icon(icon, 14.0).color(t.text_tertiary)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(1.0)
                .child(text(label.to_string()).font(FONT_UI).color(t.text))
                .child(
                    text(detail.to_string())
                        .font(FONT_SMALL)
                        .color(t.text_faint),
                ),
        )
        .child(rune::icon(&icons::CHEVRON_RIGHT, 12.0).color(t.text_faint))
}

fn mode_button(
    t: &Theme,
    label: &str,
    action: crate::dsh_state::PluginAction,
    active: bool,
) -> El {
    let text_label = label.to_string();
    el()
        .h(24.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if active { t.selected } else { t.raised })
        .border(1.0, if active { t.hairline_strong } else { t.hairline_weak })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(text_label.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.overlay = Overlay::InstallPlugin { action };
        })
        .child(
            text(text_label)
                .font(FONT_UI)
                .color(if active { t.text } else { t.text_tertiary }),
        )
}

pub(crate) fn button(t: &Theme, label: &str, primary: bool, disabled: bool) -> El {
    let fill = if primary {
        if disabled { t.selected } else { t.accent }
    } else if disabled {
        t.raised
    } else {
        t.raised
    };
    let ink = if primary {
        if disabled { t.text_faint } else { t.on_accent }
    } else if disabled {
        t.text_faint
    } else {
        t.text_secondary
    };
    el()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .border(if primary { 0.0 } else { 1.0 }, t.hairline_weak)
        .hover(if primary {
            if disabled { fill } else { t.accent_hover }
        } else {
            t.hover
        })
        .cursor(if disabled { Cursor::Default } else { Cursor::Pointer })
        .role("button")
        .label(label.to_string())
        .focusable(!disabled).press_on_return()
        .child(text(label.to_string()).font(FONT_UI_MED).color(ink))
}

fn tool_arguments<'a>(session: &'a Session, call_id: &str) -> Option<&'a str> {
    for turn in &session.turns {
        for item in &turn.items {
            if let Item::Tool {
                call_id: id,
                arguments,
                ..
            } = item
            {
                if id == call_id {
                    return Some(arguments);
                }
            }
        }
    }
    None
}

fn prettify(arguments: &str) -> String {
    serde_json::from_str::<serde_json::Value>(arguments)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| arguments.to_string())
}
