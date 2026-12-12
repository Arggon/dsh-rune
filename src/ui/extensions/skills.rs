//! Skills tab: Host skill inventory for the active workspace.

use rune::{Cursor, El, col, el, row, text};
use rune_kit::Markdown;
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
            let shown = filter_skills(skills, &app.extensions_query.text).len();
            if shown == skills.len() {
                if skills.len() == 1 {
                    crate::t!("extensions.skills.subtitle_one", count = skills.len())
                } else {
                    crate::t!("extensions.skills.subtitle_many", count = skills.len())
                }
            } else {
                crate::t!(
                    "extensions.skills.subtitle_filtered",
                    shown = shown,
                    total = skills.len()
                )
            }
        }
        None if app.skills_request.is_some() => {
            crate::t!("extensions.skills.reading_registry").to_string()
        }
        None => crate::t!("extensions.skills.not_loaded").to_string(),
    }
}

pub(super) fn actions(_app: &App, t: &Theme) -> Vec<El> {
    vec![panel::action(
        t,
        &icons::REFRESH,
        crate::t!("panel.refresh"),
        |app: &mut App| app.refresh_skills(),
    )]
}

pub(super) fn body(app: &App, t: &Theme) -> El {
    if app.skill_detail_name.is_some() {
        return detail_view(app, t);
    }
    match &app.skills {
        None => panel::empty(
            t,
            &icons::GRADUATION_CAP,
            crate::t!("extensions.skills.no_inventory_title"),
            crate::t!("extensions.skills.no_inventory_body"),
            vec![panel::action(
                t,
                &icons::REFRESH,
                crate::t!("panel.refresh"),
                |app: &mut App| app.refresh_skills(),
            )],
        ),
        Some(skills) if skills.is_empty() => panel::empty(
            t,
            &icons::GRADUATION_CAP,
            crate::t!("extensions.skills.no_skills_title"),
            crate::t!("extensions.skills.no_skills_body"),
            vec![panel::action(
                t,
                &icons::REFRESH,
                crate::t!("panel.refresh"),
                |app: &mut App| app.refresh_skills(),
            )],
        ),
        Some(skills) => {
            let mut body = col().w_full().gap(8.0);
            let shown = filter_skills(skills, &app.extensions_query.text);
            if shown.is_empty() {
                body = body.child(panel::empty(
                    t,
                    &icons::GRADUATION_CAP,
                    crate::t!("extensions.skills.no_match_title"),
                    &crate::t!(
                        "extensions.skills.no_match_body",
                        query = format!("{:?}", app.extensions_query.text.trim())
                    ),
                    vec![panel::action(
                        t,
                        &icons::CLOSE,
                        crate::t!("extensions.skills.clear_search"),
                        |app: &mut App| app.clear_extensions_query(),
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
        header = header.child(panel::badge(
            t,
            crate::t!("extensions.skills.model_badge"),
            t.success,
        ));
    }
    if skill.user_invocable {
        header = header.child(panel::badge(
            t,
            crate::t!("extensions.skills.user_badge"),
            t.info,
        ));
    }
    card = card.child(header).child(
        text(skill.description.clone())
            .font(FONT_SMALL)
            .color(t.text_secondary)
            .wrap(),
    );
    if let Some(when) = &skill.when_to_use {
        card = card.child(
            text(crate::t!("extensions.skills.use_when", when = when))
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    }
    let name = skill.name.clone();
    card.hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(skill.name.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_skill_detail(&name))
}

impl App {
    /// Open one skill's detail view and load its body.
    pub fn open_skill_detail(&mut self, name: &str) {
        self.skill_detail_name = Some(name.to_string());
        self.skill_detail = None;
        self.skill_detail_error = None;
        self.request_skill_detail();
    }

    /// Return from the detail view to the inventory.
    pub fn close_skill_detail(&mut self) {
        self.skill_detail_name = None;
        self.skill_detail = None;
        self.skill_detail_error = None;
    }

    /// Retry loading the open skill's detail after a failure.
    pub fn retry_skill_detail(&mut self) {
        self.skill_detail_error = None;
        self.request_skill_detail();
    }

    fn request_skill_detail(&mut self) {
        if self.skill_detail_request.is_some() {
            return;
        }
        let Some(name) = self.skill_detail_name.clone() else {
            return;
        };
        let cwd = if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        };
        if let Some(bridge) = &self.bridge {
            self.skill_detail_request = Some(bridge.skills_get(&name, &cwd));
        }
    }
}

fn detail_view(app: &App, t: &Theme) -> El {
    let name = app.skill_detail_name.as_deref().unwrap_or_default();
    let mut body = col().w_full().gap(8.0);
    body = body.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(small_button(
                t,
                crate::t!("extensions.skills.back"),
                move |app: &mut App| app.close_skill_detail(),
            ))
            .child(text(name.to_string()).font(FONT_UI_MED).color(t.text)),
    );
    if let Some(detail) = &app.skill_detail {
        let mut header = row().w_full().gap(8.0).center_y();
        header = header
            .child(panel::badge(t, &detail.source, t.accent))
            .child(panel::badge(t, &detail.provider, t.text_faint));
        if detail.model_invocable {
            header = header.child(panel::badge(
                t,
                crate::t!("extensions.skills.model_badge"),
                t.success,
            ));
        }
        if detail.user_invocable {
            header = header.child(panel::badge(
                t,
                crate::t!("extensions.skills.user_badge"),
                t.info,
            ));
        }
        body = body.child(header).child(
            text(detail.description.clone())
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .wrap(),
        );
        if let Some(when) = &detail.when_to_use {
            body = body.child(
                text(crate::t!("extensions.skills.use_when", when = when))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .wrap(),
            );
        }
        body = body.child(
            el().w_full().child(
                Markdown::new(detail.content.clone())
                    .selectable(true)
                    .wrap_anywhere(true)
                    .build(t.kit()),
            ),
        );
    } else if let Some(error) = &app.skill_detail_error {
        body = body
            .child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap())
            .child(small_button(
                t,
                crate::t!("extensions.common.retry"),
                |app: &mut App| app.retry_skill_detail(),
            ));
    } else {
        body = body.child(
            text(crate::t!("extensions.skills.reading"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    body
}

fn small_button(t: &Theme, label: &str, on_press: impl Fn(&mut App) + 'static) -> El {
    el().h(24.0)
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
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        )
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
            skill(
                "dsh-doc",
                "Answer questions about DSH",
                Some("The task is about DSH itself."),
            ),
            skill("office", "Create and render Office documents", None),
            skill(
                "pdf-tools",
                "Extract text from PDFs",
                Some("The input is a PDF."),
            ),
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
        assert_eq!(
            names("skill-filesystem"),
            vec!["dsh-doc", "office", "pdf-tools"]
        );
        assert_eq!(names("filesystem"), vec!["dsh-doc", "office", "pdf-tools"]);
        assert_eq!(names("missing"), Vec::<&str>::new());
    }
}
