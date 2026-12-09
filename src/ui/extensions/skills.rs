//! Skills tab: Host skill inventory for the active workspace.

use rune::{El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

/// Skills matching `query` by name, description, when-to-use, source, or
/// provider (case-insensitive substring). An empty query matches all.
pub(super) fn filter_skills<'a>(
    skills: &'a [crate::host_state::SkillInfo],
    query: &str,
) -> Vec<&'a crate::host_state::SkillInfo> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return skills.iter().collect();
    }
    skills
        .iter()
        .filter(|skill| {
            let haystacks = [
                skill.name.as_str(),
                skill.description.as_str(),
                skill.when_to_use.as_deref().unwrap_or_default(),
                skill.source.as_str(),
                skill.provider.as_str(),
            ];
            haystacks
                .iter()
                .any(|text| text.to_ascii_lowercase().contains(&needle))
        })
        .collect()
}

pub(super) fn subtitle(app: &App) -> String {
    match &app.skills {
        Some(skills) => {
            let shown = filter_skills(skills, &app.skill_query.text).len();
            if shown == skills.len() {
                format!(
                    "{} {} · merged from Host providers",
                    skills.len(),
                    if skills.len() == 1 { "skill" } else { "skills" }
                )
            } else {
                format!(
                    "{shown} of {} skills · merged from Host providers",
                    skills.len()
                )
            }
        }
        None if app.skills_request.is_some() => "Reading the Host skill registry…".to_string(),
        None => "Skill inventory not loaded".to_string(),
    }
}

pub(super) fn actions(_app: &App, t: &Theme) -> Vec<El> {
    vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
        app.refresh_skills()
    })]
}

pub(super) fn body(app: &App, t: &Theme) -> El {
    match &app.skills {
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
            let mut body = col().w_full().gap(8.0);
            body = body.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .radius(RADIUS_MD)
                    .fill(t.raised)
                    .border(1.0, t.hairline_weak)
                    .child(
                        rune::text_input(&app.skill_query, FONT_SMALL)
                            .key("skill-search")
                            .label("Search skills")
                            .placeholder("Search skills by name, description, or source…", t.text_faint)
                            .color(t.text)
                            .caret(t.accent, t.selected)
                            .padding(0.0)
                            .w_full()
                            .on_edit(|app: &mut App| &mut app.skill_query),
                    ),
            );
            let shown = filter_skills(skills, &app.skill_query.text);
            if shown.is_empty() {
                body = body.child(panel::empty(
                    t,
                    &icons::GRADUATION_CAP,
                    "No skills match",
                    &format!(
                        "No skill matches {:?}. Clear the search to see the full inventory.",
                        app.skill_query.text.trim()
                    ),
                    vec![panel::action(
                        t,
                        &icons::REFRESH,
                        "Clear search",
                        |app: &mut App| {
                            app.skill_query = rune::TextEdit::new("");
                        },
                    )],
                ));
            } else {
                let mut list = col().w_full().gap(8.0);
                for skill in shown {
                    list = list.child(skill_row(t, skill));
                }
                body = body.child(list);
            }
            body
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, description: &str, when: Option<&str>) -> crate::host_state::SkillInfo {
        crate::host_state::SkillInfo {
            name: name.into(),
            description: description.into(),
            when_to_use: when.map(str::to_string),
            source: "filesystem".into(),
            provider: "skill-filesystem".into(),
            model_invocable: true,
            user_invocable: false,
        }
    }

    #[test]
    fn filter_skills_matches_name_description_when_source_and_provider() {
        let skills = vec![
            skill("dsh-doc", "Answer questions about DSH", Some("The task is about DSH itself.")),
            skill("office", "Create and render Office documents", None),
            skill("pdf-tools", "Extract text from PDFs", Some("The input is a PDF.")),
        ];
        let names = |query: &str| {
            filter_skills(&skills, query)
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(""), vec!["dsh-doc", "office", "pdf-tools"]);
        assert_eq!(names("  "), vec!["dsh-doc", "office", "pdf-tools"]);
        assert_eq!(names("OFFICE"), vec!["office"]);
        assert_eq!(names("documents"), vec!["office"]);
        assert_eq!(names("itself"), vec!["dsh-doc"]);
        assert_eq!(names("skill-filesystem"), vec!["dsh-doc", "office", "pdf-tools"]);
        assert_eq!(names("filesystem"), vec!["dsh-doc", "office", "pdf-tools"]);
        assert_eq!(names("missing"), Vec::<&str>::new());
    }
}