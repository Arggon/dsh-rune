//! Modal surfaces: approvals, structured questions, model choice, and settings.

pub mod account;
pub mod bots;
pub mod environment;
pub mod files;
pub mod general;
pub mod integrations;
pub mod model_actions;
pub mod model_picker;
pub mod permission;
pub mod plan;
pub mod prompt;
pub mod review;
pub mod schedule_create;
pub mod session;
pub mod voice_setup;

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::settings;
use rune::{Cursor, El, Tx, col, el, row, text};
use rune_kit::Dialog;

use self::account::{credential, feedback_dialog, sign_out_account};
use self::bots::im_bot;
use self::environment::environment_menu;
use self::files::{attach_chooser, attach_file, attach_image, file_editor};
use self::general::{about, confirm_quit, delete_schedule, delete_workspace};
use self::integrations::integrations;
use self::model_actions::{install_plugin, preset};
use self::model_picker::{manage_models, model};
use self::permission::permission_menu;
use self::prompt::{approval, connector_auth, edit_prompt, question};
use self::review::{market_detail, pr_inline, pr_review, pull_diff};
use self::schedule_create::schedule_create;
use self::session::{edit_queued, rename_session, rename_workspace, session_menu};
use self::voice_setup::voice_setup;

/// Mount the open overlay, if any, into the root layer.
pub fn mount(app: &App, t: &Theme, layer: &mut Vec<El>) {
    match &app.overlay {
        Overlay::None => {}
        Overlay::Approval(request) => approval(app, t, request, layer),
        Overlay::Question(request) => question(t, request, layer),
        Overlay::Model => model(app, t, layer),
        Overlay::ManageModels => manage_models(app, t, layer),
        Overlay::Integrations => integrations(app, t, layer),
        Overlay::VoiceSetup => voice_setup(app, t, layer),
        Overlay::ImBot => im_bot(app, t, layer),
        Overlay::Preset => preset(app, t, layer),
        Overlay::PermissionMenu => permission_menu(app, t, layer),
        Overlay::EnvironmentMenu => environment_menu(app, t, layer),
        Overlay::AttachChooser => attach_chooser(app, t, layer),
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
        Overlay::DeleteWorkspace { id, title } => delete_workspace(t, id, title, layer),
        Overlay::CreateSchedule => schedule_create(app, t, layer),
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
        Overlay::PlanPreview { title, markdown } => plan::plan_preview(t, title, markdown, layer),
        Overlay::PrReview { number, approve } => pr_review(app, t, layer, *number, *approve),
        Overlay::PrInline { number } => pr_inline(app, t, layer, *number),
        Overlay::ConfirmHunk { path, hunk, op } => {
            review::confirm_hunk(app, t, layer, path, *hunk, *op)
        }
        Overlay::EditQueued { item } => edit_queued(app, t, item, layer),
    }
}

pub(crate) fn button(t: &Theme, label: &str, primary: bool, disabled: bool) -> El {
    let fill = if primary {
        if disabled { t.selected } else { t.accent }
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
    el().h(28.0)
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
        .cursor(if disabled {
            Cursor::Default
        } else {
            Cursor::Pointer
        })
        .role("button")
        .label(label.to_string())
        .focusable(!disabled)
        .press_on_return()
        .child(text(label.to_string()).font(FONT_UI_MED).color(ink))
}

/// Destructive-action button: danger fill instead of the accent primary.
pub(crate) fn button_danger(t: &Theme, label: &str, disabled: bool) -> El {
    let ink = if disabled { t.text_faint } else { t.on_accent };
    el().h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(t.danger)
        .border(0.0, t.hairline_weak)
        .hover(t.danger)
        .cursor(if disabled {
            Cursor::Default
        } else {
            Cursor::Pointer
        })
        .role("button")
        .label(label.to_string())
        .focusable(!disabled)
        .press_on_return()
        .child(text(label.to_string()).font(FONT_UI_MED).color(ink))
}

/// Standard open modal shell: fit-to-content, scrollable body, no close
/// button, and `Overlay::None` on close unless overridden with `.on_close`.
pub(crate) fn modal(key: impl Into<String>, title: impl Into<String>, width: f32) -> Dialog {
    Dialog::new(key, title)
        .open(true)
        .modal(true)
        .width(width)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
}

/// Footer button row, end-aligned by default.
pub(crate) fn footer_row(_t: &Theme, justify_end: bool, children: Vec<El>) -> El {
    let mut footer = row().w_full().padding(12.0);
    footer = if justify_end {
        footer.justify_end()
    } else {
        footer.justify_between()
    };
    footer = footer.gap(8.0);
    for child in children {
        footer = footer.child(child);
    }
    footer
}

/// Content of one text confirm dialog.
pub(crate) struct ConfirmDialog {
    /// Modal key.
    pub key: &'static str,
    /// Dialog title.
    pub title: String,
    /// Body element wrapped in the padded column.
    pub body: El,
    /// Confirm button label.
    pub confirm_label: &'static str,
    /// Danger-styled confirm button.
    pub danger: bool,
}

/// One text confirm: wraps `dialog.body` in a padded column and adds a
/// cancel + confirm footer (danger-styled when `dialog.danger`).
pub(crate) fn confirm_dialog(
    t: &Theme,
    layer: &mut Vec<El>,
    dialog: ConfirmDialog,
    on_confirm: impl Fn(&mut App, &mut Tx) + Clone + 'static,
) {
    let ConfirmDialog {
        key,
        title,
        body,
        confirm_label,
        danger,
    } = dialog;
    let body = col().w_full().padding(20.0).gap(8.0).child(body);
    let confirm = if danger {
        button_danger(t, confirm_label, false)
    } else {
        button(t, confirm_label, true, false)
    };
    let footer = footer_row(
        t,
        true,
        vec![
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
            confirm.on_press(on_confirm),
        ],
    );
    modal(key, title, 440.0)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

/// Bordered code-background row wrapping one text input (the repeated
/// `row().fill(code_bg).border…child(field)` block).
pub(crate) fn field_row(t: &Theme, input: El) -> El {
    row()
        .w_full()
        .padding(8.0)
        .radius(RADIUS_MD)
        .fill(t.code_bg)
        .border(1.0, t.hairline_weak)
        .child(input)
}

/// Text-entry dialog body: input row, optional note, optional error row.
pub(crate) fn text_field_dialog_body(
    t: &Theme,
    input: El,
    note: Option<&str>,
    error: Option<&str>,
) -> El {
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(field_row(t, input));
    if let Some(note) = note {
        body = body.child(
            text(note.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    }
    if let Some(error) = error {
        body = body.child(
            text(error.to_string())
                .font(FONT_SMALL)
                .color(t.danger)
                .wrap(),
        );
    }
    body
}
