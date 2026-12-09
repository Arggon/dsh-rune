//! Skills tab: Host skill inventory for the active workspace.

use rune::{El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

/// Header subtitle for the Skills tab.
pub(super) fn subtitle(app: &App) -> String {
    match &app.skills {
        Some(skills) => format!(
            "{} {} · merged from Host providers",
            skills.len(),
            if skills.len() == 1 { "skill" } else { "skills" }
        ),
        None if app.skills_request.is_some() => "Reading the Host skill registry…".to_string(),
        None => "Skill inventory not loaded".to_string(),
    }
}

/// Header actions for the Skills tab.
pub(super) fn actions(_app: &App, t: &Theme) -> Vec<El> {
    vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
        app.refresh_skills()
    })]
}

/// Skills tab body.
pub(super) fn body(app: &App, t: &Theme) -> El {
    let body = match &app.skills {
        None => panel::empty(
            t,
            &icons::GRADUATION_CAP,
            "No skill inventory",
            "Open this page after the runtime is ready, or refresh to query the Host skill registry.",
            vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
                app.refresh_skills()
            })],
        ),
        Some(skills) if skills.is_empty() => panel::empty(
            t,
            &icons::GRADUATION_CAP,
            "No skills found",
            "The Host reported no skills for this workspace.",
            vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
                app.refresh_skills()
            })],
        ),
        Some(skills) => {
            let mut list = col().w_full().gap(8.0);
            for skill in skills {
                list = list.child(skill_row(t, skill));
            }
            list
        }
    };
    body
}

fn skill_row(t: &Theme, skill: &crate::host_state::SkillInfo) -> El {
    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak);
    let mut header = row().w_full().gap(8.0).center_y();
    header = header
        .child(text(skill.name.clone()).font(FONT_UI_MED).color(t.text))
        .child(panel::badge(t, &skill.source, t.accent))
        .child(panel::badge(t, &skill.provider, t.text_faint));
    if skill.model_invocable {
        header = header.child(panel::badge(t, "Model", t.success));
    }
    if skill.user_invocable {
        header = header.child(panel::badge(t, "User", t.info));
    }
    card = card.child(header).child(
        text(skill.description.clone())
            .font(FONT_SMALL)
            .color(t.text_secondary)
            .wrap(),
    );
    if let Some(when) = &skill.when_to_use {
        card = card.child(
            text(format!("Use when: {when}"))
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    }
    card
}
