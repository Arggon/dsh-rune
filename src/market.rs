//! Plugin market indexes and search results projected for the
//! Extensions view Discover tab.

use serde_json::Value;

/// One configured market index source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketIndex {
    /// Source URL.
    pub url: String,
    /// Market title from the last successful read.
    pub title: String,
    /// Last read failure, when any.
    pub error: Option<String>,
}

/// One plugin returned by a market search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketEntry {
    /// Package name.
    pub name: String,
    /// Localized title, flattened to display text.
    pub title: String,
    /// Localized description, flattened to display text.
    pub description: String,
    /// Version installed by default.
    pub version: Option<String>,
    /// Install spec accepted by the plugin manager.
    pub install_spec: Option<String>,
    /// Installation status reported by the market.
    pub status: String,
    /// Installed version when known.
    pub installed_version: Option<String>,
    /// Category id.
    pub category: Option<String>,
    /// Label ids.
    pub labels: Vec<String>,
}

/// One category or label offered by an index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketFilter {
    /// Stable id used in queries.
    pub id: String,
    /// Display title.
    pub title: String,
}

/// One page of market search results.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketPage {
    /// Market title.
    pub title: String,
    /// Number of matches.
    pub total: usize,
    /// Entries on this page.
    pub entries: Vec<MarketEntry>,
    /// Categories declared by the index.
    pub categories: Vec<MarketFilter>,
}

/// Parse a `market/list-indexes` result.
pub fn parse_indexes(value: &Value) -> Vec<MarketIndex> {
    value
        .get("indexes")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some(MarketIndex {
                        url: row.get("url").and_then(Value::as_str)?.to_string(),
                        title: localized(row.get("title"))
                            .unwrap_or_else(|| "Untitled market".into()),
                        error: row.get("error").and_then(Value::as_str).map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse a `market/search` result.
pub fn parse_search(value: &Value) -> MarketPage {
    let entries: Vec<MarketEntry> = value
        .get("entries")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some(MarketEntry {
                        name: row.get("name").and_then(Value::as_str)?.to_string(),
                        title: localized(row.get("title")).unwrap_or_default(),
                        description: localized(row.get("description")).unwrap_or_default(),
                        version: row
                            .get("defaultVersion")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        install_spec: row
                            .get("installSpec")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        status: row
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_string(),
                        installed_version: row
                            .get("installedVersion")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        category: row
                            .get("category")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        labels: row
                            .get("labels")
                            .and_then(Value::as_array)
                            .map(|labels| {
                                labels
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_string)
                                    .collect()
                            })
                            .unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let categories = value
        .get("categories")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some(MarketFilter {
                        id: row.get("id").and_then(Value::as_str)?.to_string(),
                        title: localized(row.get("title")).unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    MarketPage {
        title: localized(value.get("title")).unwrap_or_else(|| "Market".into()),
        total: value
            .get("total")
            .and_then(Value::as_u64)
            .unwrap_or(entries.len() as u64) as usize,
        entries,
        categories,
    }
}

/// Pick English text, then the first available language.
fn localized(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Object(languages) => languages
            .get("en")
            .or_else(|| languages.get("en-US"))
            .and_then(Value::as_str)
            .or_else(|| languages.values().find_map(Value::as_str))
            .map(str::to_string),
        _ => None,
    }
}

/// Long description for one market entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketDetail {
    /// Entry name the detail was read for.
    pub name: String,
    /// Markdown document.
    pub markdown: String,
    /// Source of the document.
    pub origin: String,
}

/// Parse a `market/read-detail` result into markdown, when present.
pub fn parse_detail(value: &Value, name: &str) -> Option<MarketDetail> {
    if value.get("status").and_then(Value::as_str) != Some("found") {
        return None;
    }
    Some(MarketDetail {
        name: name.to_string(),
        markdown: value
            .get("markdown")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        origin: value
            .get("origin")
            .and_then(Value::as_str)
            .unwrap_or("readme")
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_indexes_and_errors() {
        let indexes = parse_indexes(&json!({"indexes": [
            {"url": "https://a.example/index.json", "title": {"en": "A", "zh": "甲"}},
            {"url": "https://b.example/index.json", "error": "offline"}
        ]}));
        assert_eq!(indexes[0].title, "A");
        assert_eq!(indexes[1].error.as_deref(), Some("offline"));
    }

    #[test]
    fn parses_search_entries() {
        let page = parse_search(&json!({
            "title": {"en": "Market"}, "total": 1,
            "entries": [{
                "name": "dsh-x", "title": "X", "description": {"en": "Adds X"},
                "defaultVersion": "1.2.3", "installSpec": "dsh-x@1.2.3",
                "status": "not-installed"
            }]
        }));
        assert_eq!(page.total, 1);
        assert_eq!(page.entries[0].description, "Adds X");
        assert_eq!(page.entries[0].install_spec.as_deref(), Some("dsh-x@1.2.3"));
    }
}
