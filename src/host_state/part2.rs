//! Wire records for the Part 2 SDK slices (schedule create, action-card
//! describe, official connector catalog, skill detail), kept out of the
//! capped host_state.rs following the presets submodule pattern.

use serde_json::Value;

use super::SdkScheduleTask;

/// Parse one schedule task row shared by catalog and create results.
fn schedule_row(row: &Value) -> Option<SdkScheduleTask> {
    let id = row.get("id")?.as_str()?;
    Some(SdkScheduleTask {
        id: id.to_string(),
        title: row.get("title").and_then(Value::as_str).unwrap_or_default().to_string(),
        prompt: row.get("prompt").and_then(Value::as_str).unwrap_or_default().to_string(),
        status: row.get("status").and_then(Value::as_str).unwrap_or("ended").to_string(),
        kind: row.get("kind").and_then(Value::as_str).unwrap_or("unknown").to_string(),
        scheduled_at: row.get("scheduledAt").and_then(Value::as_str).map(str::to_string),
        target: row.get("target").and_then(Value::as_str).map(str::to_string),
        updated_at: row.get("updatedAt").and_then(Value::as_str).map(str::to_string),
    })
}

/// Parse the `schedule/create` result: the created task.
pub fn parse_schedule_create(value: &Value) -> Result<SdkScheduleTask, String> {
    let task = value.get("task").ok_or_else(|| "schedule/create returned no task".to_string())?;
    schedule_row(task).ok_or_else(|| "schedule/create task has no id".to_string())
}

/// One localized-text value projected to a display string (en, else any).
pub(crate) fn localized_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Object(map)) => map
            .get("en")
            .and_then(Value::as_str)
            .or_else(|| map.values().find_map(Value::as_str))
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

/// Catalog details for one plugin-recommendation card (`action-cards/describe`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecommendationDetails {
    /// An eligible catalog plugin or an installed official connector.
    Available {
        /// Catalog title.
        title: String,
        /// Catalog description.
        description: String,
        /// Whether the plugin is currently selected.
        enabled: bool,
        /// Whether this is an official connector.
        connector: bool,
    },
    /// An official connector the profile does not hold yet.
    Installable {
        /// Connector catalog title.
        title: String,
        /// Connector catalog description.
        description: String,
    },
    /// No catalog text is available for this card.
    Refused {
        /// Coded refusal reason from the Host.
        reason: String,
    },
}

/// Parse the `action-cards/describe` result.
pub fn parse_recommendation_details(value: &Value) -> Result<RecommendationDetails, String> {
    match value.get("status").and_then(Value::as_str) {
        Some("available") => Ok(RecommendationDetails::Available {
            title: localized_text(value.get("title")),
            description: localized_text(value.get("description")),
            enabled: value.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            connector: value.get("connector").and_then(Value::as_bool).unwrap_or(false),
        }),
        Some("installable") => Ok(RecommendationDetails::Installable {
            title: localized_text(value.get("title")),
            description: localized_text(value.get("description")),
        }),
        Some("refused") => Ok(RecommendationDetails::Refused {
            reason: value.get("reason").and_then(Value::as_str).unwrap_or("unavailable").to_string(),
        }),
        other => Err(format!("action-cards/describe returned unknown status {other:?}")),
    }
}

/// One official connector entry from §connectors/catalog§.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficialConnector {
    /// Exact npm package name accepted by plugins/install.
    pub package_name: String,
    /// Localized catalog title projected to display text.
    pub title: String,
    /// Localized catalog description projected to display text.
    pub description: String,
    /// Self-contained SVG icon data URI.
    pub icon: String,
}

/// Parse the §connectors/catalog§ result.
pub fn parse_official_catalog(value: &Value) -> Result<Vec<OfficialConnector>, String> {
    let rows = value
        .get("connectors")
        .and_then(Value::as_array)
        .ok_or_else(|| "connectors/catalog returned no connectors array".to_string())?;
    let mut connectors = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(package_name) = row.get("packageName").and_then(Value::as_str) else {
            continue;
        };
        connectors.push(OfficialConnector {
            package_name: package_name.to_string(),
            title: localized_text(row.get("title")),
            description: localized_text(row.get("description")),
            icon: row.get("icon").and_then(Value::as_str).unwrap_or_default().to_string(),
        });
    }
    Ok(connectors)
}

/// One loaded skill from §skills/get§: inventory fields plus the body text.
/// The resource base and instruction path never cross the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillDetail {
    /// Kebab-case identifier.
    pub name: String,
    /// Routing description.
    pub description: String,
    /// Extra routing guidance.
    pub when_to_use: Option<String>,
    /// Discovery source label.
    pub source: String,
    /// Owning provider.
    pub provider: String,
    /// Whether model-facing catalogs include it.
    pub model_invocable: bool,
    /// Whether user-facing catalogs include it.
    pub user_invocable: bool,
    /// Markdown instruction body.
    pub content: String,
}

/// Parse the §skills/get§ result (null skill parses to None).
pub fn parse_skill_detail(value: &Value) -> Result<Option<SkillDetail>, String> {
    let skill = value.get("skill").ok_or_else(|| "skills/get returned no skill field".to_string())?;
    if skill.is_null() {
        return Ok(None);
    }
    let name = skill.get("name").and_then(Value::as_str).ok_or_else(|| "skills/get skill has no name".to_string())?;
    Ok(Some(SkillDetail {
        name: name.to_string(),
        description: skill.get("description").and_then(Value::as_str).unwrap_or_default().to_string(),
        when_to_use: skill.get("whenToUse").and_then(Value::as_str).map(str::to_string),
        source: skill.get("source").and_then(Value::as_str).unwrap_or_default().to_string(),
        provider: skill.get("provider").and_then(Value::as_str).unwrap_or_default().to_string(),
        model_invocable: skill.get("modelInvocable").and_then(Value::as_bool).unwrap_or(false),
        user_invocable: skill.get("userInvocable").and_then(Value::as_bool).unwrap_or(false),
        content: skill.get("content").and_then(Value::as_str).unwrap_or_default().to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_schedule_create_task() {
        let value = json!({"task": {"id": "t9", "title": "Daily", "prompt": "p", "status": "active",
            "kind": "daily", "scheduledAt": "2026-01-01T09:00:00Z", "target": "new_once"}});
        let task = parse_schedule_create(&value).unwrap();
        assert_eq!(task.id, "t9");
        assert_eq!(task.kind, "daily");
        assert_eq!(task.target.as_deref(), Some("new_once"));
        assert!(parse_schedule_create(&json!({})).is_err());
    }

    #[test]
    fn parses_recommendation_details_statuses() {
        let available = json!({"status": "available", "title": {"en": "Linear", "zh": "X"}, "description": "Issues", "enabled": true, "connector": true});
        assert_eq!(
            parse_recommendation_details(&available).unwrap(),
            RecommendationDetails::Available { title: "Linear".into(), description: "Issues".into(), enabled: true, connector: true }
        );
        let installable = json!({"status": "installable", "title": "Feishu", "description": {"zh": "Docs"}});
        assert_eq!(
            parse_recommendation_details(&installable).unwrap(),
            RecommendationDetails::Installable { title: "Feishu".into(), description: "Docs".into() }
        );
        let refused = json!({"status": "refused", "reason": "unavailable"});
        assert_eq!(
            parse_recommendation_details(&refused).unwrap(),
            RecommendationDetails::Refused { reason: "unavailable".into() }
        );
        assert!(parse_recommendation_details(&json!({"status": "weird"})).is_err());
    }

    #[test]
    fn parses_official_catalog_rows() {
        let value = json!({"connectors": [
            {"packageName": "@deepseek-ai/dsh-feishu", "title": {"en": "Feishu", "zh": "X"}, "description": "Docs", "icon": "data:image/svg+xml;base64,AA=="},
            {"packageName": "@deepseek-ai/dsh-linear", "title": "Linear", "description": "Issues"}
        ]});
        let rows = parse_official_catalog(&value).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "Feishu");
        assert!(rows[0].icon.starts_with("data:image/svg+xml"));
        assert_eq!(rows[1].icon, "");
        assert!(parse_official_catalog(&json!({})).is_err());
    }

    #[test]
    fn parses_skill_detail_and_null() {
        let value = json!({"skill": {"name": "alpha", "description": "Alpha", "whenToUse": "When alpha", "source": "project-agents", "provider": "filesystem", "modelInvocable": true, "userInvocable": false, "content": "# Alpha"}});
        let detail = parse_skill_detail(&value).unwrap().unwrap();
        assert_eq!(detail.name, "alpha");
        assert_eq!(detail.content, "# Alpha");
        assert_eq!(detail.when_to_use.as_deref(), Some("When alpha"));
        assert!(parse_skill_detail(&json!({"skill": null})).unwrap().is_none());
        assert!(parse_skill_detail(&json!({})).is_err());
    }
}
