//! Modal surfaces: approvals, structured questions, model choice, and settings.

pub mod account;
pub mod files;
pub mod general;
pub mod integrations;
pub mod model_actions;
pub mod model_picker;
pub mod permission;
pub mod plan;
pub mod prompt;
pub mod schedule_create;
pub mod review;
pub mod session;

use rune::{Cursor, El, el, text};
use crate::app::{App, Overlay};
use crate::theme::{FONT_UI_MED, Theme};
use crate::ui::settings;

use self::account::{credential, feedback_dialog, sign_out_account};
use self::files::{attach_chooser, attach_file, attach_image, file_editor};
use self::general::{about, confirm_quit, delete_schedule, delete_workspace};
use self::model_actions::{install_plugin, preset};
use self::integrations::integrations;
use self::model_picker::{manage_models, model};
use self::permission::permission_menu;
use self::prompt::{approval, connector_auth, edit_prompt, question};
use self::schedule_create::schedule_create;
use self::review::{market_detail, pr_inline, pr_review, pull_diff};
use self::session::{edit_queued, rename_session, rename_workspace, session_menu};

/// Mount the open overlay, if any, into the root layer.
pub fn mount(app: &App, t: &Theme, layer: &mut Vec<El>) {
    match &app.overlay {
        Overlay::None => {}
        Overlay::Approval(request) => approval(app, t, request, layer),
        Overlay::Question(request) => question(t, request, layer),
        Overlay::Model => model(app, t, layer),
        Overlay::ManageModels => manage_models(app, t, layer),
        Overlay::Integrations => integrations(app, t, layer),
        Overlay::Preset => preset(app, t, layer),
        Overlay::PermissionMenu => permission_menu(app, t, layer),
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
        Overlay::ConfirmHunk { path, hunk, op } => review::confirm_hunk(app, t, layer, path, *hunk, *op),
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

/// Destructive-action button: danger fill instead of the accent primary.
pub(crate) fn button_danger(t: &Theme, label: &str, disabled: bool) -> El {
    let ink = if disabled { t.text_faint } else { t.on_accent };
    el()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(t.danger)
        .border(0.0, t.hairline_weak)
        .hover(if disabled { t.danger } else { t.danger })
        .cursor(if disabled { Cursor::Default } else { Cursor::Pointer })
        .role("button")
        .label(label.to_string())
        .focusable(!disabled).press_on_return()
        .child(text(label.to_string()).font(FONT_UI_MED).color(ink))
}
