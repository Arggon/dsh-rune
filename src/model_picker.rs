//! Pure model-picker logic: catalog flattening, search ranking, and the
//! favorite, recent, hidden, and per-model reasoning stores.
//!
//! Everything here is a pure function over the provider routes and the
//! persisted picker sets, so the dialog only renders what these return.

use std::collections::BTreeSet;

use crate::dsh_state::ProviderRoute;

/// Maximum stored recents; the oldest drop off beyond this.
pub const RECENT_CAP: usize = 8;

/// Stored level meaning "the provider default", mapping to no effort.
pub const DEFAULT_LEVEL: &str = "default";

/// Composite identity of one catalog model across a provider route.
/// The same model id can appear under two providers, so the provider
/// route id is part of the identity everywhere the picker stores it.
pub fn model_key(provider: &str, model: &str) -> String {
    format!("{provider}\u{1f}{model}")
}

/// Element key of the picker row at one display index.
pub fn row_key(index: usize) -> String {
    format!("model-row-{index}")
}

/// Element key of the reasoning affordance on the row at one display index.
pub fn reasoning_key(index: usize) -> String {
    format!("model-reasoning-{index}")
}

/// One catalog model with the provider label it was listed under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelEntry {
    /// Provider route id, for example `deepseek-official`.
    pub provider: String,
    /// Provider display name, for example `DeepSeek API`.
    pub provider_label: String,
    /// Model id as listed by the route.
    pub model: String,
}

impl ModelEntry {
    /// Composite picker identity of this entry.
    pub fn key(&self) -> String {
        model_key(&self.provider, &self.model)
    }

    /// Display label derived from the model id, as elsewhere in the UI.
    pub fn label(&self) -> String {
        crate::model::session::model_label(&self.model)
    }
}

/// Which picker section a visible row belongs to, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerSection {
    /// Models the user favorited, in catalog order.
    Favorites,
    /// Last successful selections, most recent first.
    Recent,
    /// Every visible model under its provider route.
    Provider,
}

/// One visible picker row: a catalog entry plus its section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerRow {
    /// The model shown.
    pub entry: ModelEntry,
    /// The section the row renders in.
    pub section: PickerSection,
}

/// Flatten provider routes into catalog entries in route order.
pub fn catalog_entries(routes: &[ProviderRoute]) -> Vec<ModelEntry> {
    let mut entries = Vec::new();
    for route in routes {
        for model in &route.models {
            entries.push(ModelEntry {
                provider: route.provider.clone(),
                provider_label: route.label.clone(),
                model: model.clone(),
            });
        }
    }
    entries
}

/// Search rank of one entry for a query; lower ranks sort first.
///
/// Rank 0 is a model label or model id prefix match, rank 1 a substring
/// match in the label or id, and rank 2 a provider label or provider id
/// match. An empty query matches every entry at rank 0, preserving
/// catalog order. `None` means the entry does not match.
pub fn search_rank(entry: &ModelEntry, query: &str) -> Option<u8> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Some(0);
    }
    let label = entry.label().to_lowercase();
    let model = entry.model.to_lowercase();
    if label.starts_with(&needle) || model.starts_with(&needle) {
        return Some(0);
    }
    if label.contains(&needle) || model.contains(&needle) {
        return Some(1);
    }
    if entry.provider_label.to_lowercase().contains(&needle)
        || entry.provider.to_lowercase().contains(&needle)
    {
        return Some(2);
    }
    None
}

/// Whether an entry matches the query at any rank.
pub fn matches_query(entry: &ModelEntry, query: &str) -> bool {
    search_rank(entry, query).is_some()
}

/// Favorited entries excluding hidden models and query non-matches.
/// Under a query they are search-ranked, with catalog order breaking
/// ties; an empty query keeps catalog order.
pub fn favorite_entries(
    entries: &[ModelEntry],
    favorites: &BTreeSet<String>,
    hidden: &BTreeSet<String>,
    query: &str,
) -> Vec<ModelEntry> {
    let mut result: Vec<ModelEntry> = entries
        .iter()
        .filter(|entry| favorites.contains(&entry.key()) && !hidden.contains(&entry.key()))
        .filter(|entry| matches_query(entry, query))
        .cloned()
        .collect();
    result.sort_by_key(|entry| search_rank(entry, query).unwrap_or(u8::MAX));
    result
}

/// Recent entries excluding favorites, hidden models, and query
/// non-matches. Keys with no catalog entry are skipped; they carry no
/// provider to render. Under a query they are search-ranked, with
/// stored recency order breaking ties; an empty query keeps stored
/// order, most recent first.
pub fn recent_entries(
    entries: &[ModelEntry],
    recents: &[String],
    favorites: &BTreeSet<String>,
    hidden: &BTreeSet<String>,
    query: &str,
) -> Vec<ModelEntry> {
    let mut result: Vec<ModelEntry> = recents
        .iter()
        .filter(|key| !favorites.contains(key.as_str()) && !hidden.contains(key.as_str()))
        .filter_map(|key| entries.iter().find(|entry| &entry.key() == key))
        .filter(|entry| matches_query(entry, query))
        .cloned()
        .collect();
    result.sort_by_key(|entry| search_rank(entry, query).unwrap_or(u8::MAX));
    result
}

/// The full picker row list in section order: Favorites, Recent, then
/// provider groups. Provider rows are catalog-ranked within their
/// group; a provider with no matching visible model contributes no
/// rows, so its group collapses under a search.
pub fn display_rows(
    routes: &[ProviderRoute],
    favorites: &BTreeSet<String>,
    recents: &[String],
    hidden: &BTreeSet<String>,
    query: &str,
) -> Vec<PickerRow> {
    let entries = catalog_entries(routes);
    let mut rows: Vec<PickerRow> = favorite_entries(&entries, favorites, hidden, query)
        .into_iter()
        .map(|entry| PickerRow {
            entry,
            section: PickerSection::Favorites,
        })
        .collect();
    rows.extend(
        recent_entries(&entries, recents, favorites, hidden, query)
            .into_iter()
            .map(|entry| PickerRow {
                entry,
                section: PickerSection::Recent,
            }),
    );
    for route in routes {
        let mut group: Vec<ModelEntry> = route
            .models
            .iter()
            .map(|model| ModelEntry {
                provider: route.provider.clone(),
                provider_label: route.label.clone(),
                model: model.clone(),
            })
            .filter(|entry| !hidden.contains(&entry.key()))
            .filter(|entry| matches_query(entry, query))
            .collect();
        group.sort_by_key(|entry| search_rank(entry, query).unwrap_or(u8::MAX));
        rows.extend(group.into_iter().map(|entry| PickerRow {
            entry,
            section: PickerSection::Provider,
        }));
    }
    rows
}

/// Toggle one key in a set; returns the new presence state.
pub fn toggle_key(set: &mut BTreeSet<String>, key: &str) -> bool {
    if set.remove(key) {
        false
    } else {
        set.insert(key.to_string());
        true
    }
}

/// Record one selection at the front of the recents list, dropping an
/// earlier duplicate and capping the list at [`RECENT_CAP`].
pub fn record_recent(recents: &mut Vec<String>, key: &str) {
    recents.retain(|existing| existing != key);
    recents.insert(0, key.to_string());
    recents.truncate(RECENT_CAP);
}

/// Normalize a stored or offered effort to a picker level: `off` and
/// the empty effort both mean the provider default.
pub fn normalize_level(level: &str) -> String {
    let level = level.trim().to_ascii_lowercase();
    if level.is_empty() || level == "off" {
        DEFAULT_LEVEL.to_string()
    } else {
        level
    }
}

/// Picker levels offered for a route's efforts, Default first, then the
/// remaining efforts in listed order without duplicates. A route with
/// no offered efforts offers only Default.
pub fn reasoning_levels(efforts: &[String]) -> Vec<String> {
    let mut levels = vec![DEFAULT_LEVEL.to_string()];
    for effort in efforts {
        let level = normalize_level(effort);
        if !levels.contains(&level) {
            levels.push(level);
        }
    }
    levels
}

/// The effort to apply for a picker level: Default applies no effort,
/// which is the runtime's provider-default path.
pub fn effort_for_level(level: &str) -> Option<String> {
    let level = normalize_level(level);
    (level != DEFAULT_LEVEL).then_some(level)
}

/// The effort to apply for one model given the efforts it supports:
/// Default and `off` apply no effort, a supported effort passes
/// through normalized, and any other effort is dropped. `None` for
/// `supported` means the route is outside the known inventory, so
/// support cannot be proved and the effort passes through unchanged.
pub fn sanitize_effort(supported: Option<&[String]>, effort: Option<&str>) -> Option<String> {
    let effort = effort_for_level(effort?)?;
    match supported {
        None => Some(effort),
        Some(supported) => supported
            .iter()
            .any(|candidate| normalize_level(candidate) == effort)
            .then_some(effort),
    }
}

/// The picker level for one model given the efforts it supports: the
/// normalized level when `sanitize_effort` keeps it, else Default.
pub fn sanitize_level(supported: Option<&[String]>, level: &str) -> String {
    sanitize_effort(supported, Some(level)).unwrap_or_else(|| DEFAULT_LEVEL.to_string())
}

/// The level a submenu should check for one model: the stored level
/// when one exists, else the current route's effort when the model is
/// the current selection, else Default.
pub fn effective_level(
    stored: Option<&str>,
    is_current: bool,
    current_effort: Option<&str>,
) -> String {
    if let Some(stored) = stored {
        return normalize_level(stored);
    }
    if is_current {
        return normalize_level(current_effort.unwrap_or_default());
    }
    DEFAULT_LEVEL.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn routes() -> Vec<ProviderRoute> {
        vec![
            ProviderRoute::with_model_efforts(
                "deepseek-official".into(),
                "DeepSeek API".into(),
                vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
                &crate::dsh_state::DEEPSEEK_EFFORTS,
            ),
            ProviderRoute {
                provider: "acme".into(),
                label: "Acme Cloud".into(),
                models: vec!["acme-fast".into(), "acme-deepseek-chat".into()],
                model_efforts: [(
                    "acme-deepseek-chat".to_string(),
                    vec!["low".to_string(), "high".to_string()],
                )]
                .into_iter()
                .collect(),
            },
        ]
    }

    fn set(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    fn search_entries() -> Vec<ModelEntry> {
        let entry = |provider: &str, provider_label: &str, model: &str| ModelEntry {
            provider: provider.into(),
            provider_label: provider_label.into(),
            model: model.into(),
        };
        vec![
            entry("acme", "Acme Cloud", "x-deepseek-chat"),
            entry("deepseek-official", "DeepSeek API", "plain-model"),
            entry("acme", "Acme Cloud", "deepseek-fast"),
            entry("acme", "Acme Cloud", "deepseek-slow"),
            entry("acme", "Acme Cloud", "another-deepseek"),
        ]
    }

    fn model_names(entries: &[ModelEntry]) -> Vec<String> {
        entries.iter().map(|entry| entry.model.clone()).collect()
    }

    #[test]
    fn search_ranks_label_prefix_before_substring_before_provider() {
        let entries = catalog_entries(&routes());
        let by_model = |name: &str| entries.iter().find(|e| e.model == name).unwrap();
        assert_eq!(search_rank(by_model("deepseek-flash"), "deepseek"), Some(0));
        assert_eq!(
            search_rank(by_model("acme-deepseek-chat"), "seek-chat"),
            Some(1)
        );
        assert_eq!(search_rank(by_model("acme-fast"), "acme cloud"), Some(2));
        assert_eq!(search_rank(by_model("deepseek-flash"), "acme cloud"), None);
        assert_eq!(search_rank(by_model("acme-fast"), ""), Some(0));
        assert_eq!(search_rank(by_model("acme-fast"), "  "), Some(0));
    }

    #[test]
    fn provider_rows_match_name_id_and_provider_and_sort_by_rank() {
        let provider_models = |query: &str| -> Vec<String> {
            display_rows(&routes(), &BTreeSet::new(), &[], &BTreeSet::new(), query)
                .iter()
                .filter(|row| row.section == PickerSection::Provider)
                .map(|row| row.entry.model.clone())
                .collect()
        };
        // "acme" prefixes acme-fast (rank 0) and only appears inside
        // acme-deepseek-chat (rank 1), so the prefix match sorts first.
        assert_eq!(
            provider_models("acme"),
            vec!["acme-fast", "acme-deepseek-chat"]
        );
        // Provider-label match keeps only the DeepSeek API route.
        assert_eq!(
            provider_models("deepseek api"),
            vec!["deepseek-flash", "deepseek-v4-pro"]
        );
        assert!(provider_models("no-such-model").is_empty());
    }

    #[test]
    fn favorites_rank_prefix_before_substring_before_provider_under_search() {
        let entries = search_entries();
        let favorites: BTreeSet<String> = entries.iter().map(|entry| entry.key()).collect();
        let ranked = favorite_entries(&entries, &favorites, &BTreeSet::new(), "deepseek");
        assert_eq!(
            model_names(&ranked),
            vec![
                "deepseek-fast",
                "deepseek-slow",
                "x-deepseek-chat",
                "another-deepseek",
                "plain-model"
            ]
        );
    }

    #[test]
    fn recents_rank_by_match_quality_then_stored_order_under_search() {
        let entries = search_entries();
        let by_model = |name: &str| entries.iter().find(|e| e.model == name).unwrap().key();
        let recents = vec![
            by_model("plain-model"),
            by_model("another-deepseek"),
            by_model("x-deepseek-chat"),
            by_model("deepseek-slow"),
            by_model("deepseek-fast"),
        ];
        let ranked = recent_entries(
            &entries,
            &recents,
            &BTreeSet::new(),
            &BTreeSet::new(),
            "deepseek",
        );
        assert_eq!(
            model_names(&ranked),
            vec![
                "deepseek-slow",
                "deepseek-fast",
                "another-deepseek",
                "x-deepseek-chat",
                "plain-model"
            ]
        );
    }

    #[test]
    fn favorites_and_recents_keep_previous_order_under_empty_query() {
        let entries = search_entries();
        let favorites: BTreeSet<String> = entries.iter().map(|entry| entry.key()).collect();
        assert_eq!(
            model_names(&favorite_entries(
                &entries,
                &favorites,
                &BTreeSet::new(),
                ""
            )),
            model_names(&entries)
        );
        let by_model = |name: &str| entries.iter().find(|e| e.model == name).unwrap().key();
        let recents = vec![
            by_model("plain-model"),
            by_model("another-deepseek"),
            by_model("x-deepseek-chat"),
            by_model("deepseek-slow"),
            by_model("deepseek-fast"),
        ];
        assert_eq!(
            model_names(&recent_entries(
                &entries,
                &recents,
                &BTreeSet::new(),
                &BTreeSet::new(),
                ""
            )),
            vec![
                "plain-model",
                "another-deepseek",
                "x-deepseek-chat",
                "deepseek-slow",
                "deepseek-fast"
            ]
        );
    }

    #[test]
    fn hidden_models_leave_every_section_but_stay_in_the_catalog() {
        let hidden = set(&[&model_key("deepseek-official", "deepseek-flash")]);
        let favorites = set(&[&model_key("deepseek-official", "deepseek-flash")]);
        let recents = vec![model_key("deepseek-official", "deepseek-flash")];
        assert_eq!(catalog_entries(&routes()).len(), 4);
        let rows = display_rows(&routes(), &favorites, &recents, &hidden, "");
        assert!(
            rows.iter()
                .all(|r| r.entry.key() != model_key("deepseek-official", "deepseek-flash")),
            "hidden favorites and recents are excluded while hidden"
        );
    }

    #[test]
    fn favorite_toggle_flips_presence() {
        let mut favorites = BTreeSet::new();
        assert!(toggle_key(&mut favorites, "a"));
        assert!(favorites.contains("a"));
        assert!(!toggle_key(&mut favorites, "a"));
        assert!(favorites.is_empty());
    }

    #[test]
    fn recents_dedup_move_to_front_and_cap_at_eight() {
        let mut recents = Vec::new();
        for index in 0..10 {
            record_recent(&mut recents, &format!("m{index}"));
        }
        assert_eq!(recents.len(), RECENT_CAP);
        assert_eq!(recents[0], "m9");
        assert_eq!(recents.last().unwrap(), "m2");
        record_recent(&mut recents, "m5");
        assert_eq!(recents[0], "m5");
        assert_eq!(recents.iter().filter(|key| key.as_str() == "m5").count(), 1);
    }

    #[test]
    fn display_rows_order_sections_and_drop_favorites_from_recents() {
        let favorites = set(&[&model_key("acme", "acme-fast")]);
        let recents = vec![
            model_key("acme", "acme-fast"),
            model_key("deepseek-official", "deepseek-flash"),
        ];
        let rows = display_rows(&routes(), &favorites, &recents, &BTreeSet::new(), "");
        let sections: Vec<PickerSection> = rows.iter().map(|row| row.section).collect();
        assert_eq!(
            sections,
            vec![
                PickerSection::Favorites,
                PickerSection::Recent,
                PickerSection::Provider,
                PickerSection::Provider,
                PickerSection::Provider,
                PickerSection::Provider,
            ]
        );
        assert_eq!(rows[0].entry.model, "acme-fast");
        assert_eq!(rows[1].entry.model, "deepseek-flash");
        assert_eq!(
            rows.iter().filter(|r| r.entry.model == "acme-fast").count(),
            2
        );
    }

    #[test]
    fn display_rows_collapse_provider_groups_without_matches() {
        let rows = display_rows(
            &routes(),
            &BTreeSet::new(),
            &[],
            &BTreeSet::new(),
            "deepseek api",
        );
        assert!(
            rows.iter()
                .all(|row| row.entry.provider == "deepseek-official")
        );
        assert!(!rows.is_empty());
    }

    #[test]
    fn reasoning_levels_map_off_to_default_first() {
        assert_eq!(
            reasoning_levels(&["off".into(), "low".into(), "high".into(), "max".into()]),
            vec!["default", "low", "high", "max"]
        );
        assert_eq!(reasoning_levels(&[]), vec!["default"]);
        assert_eq!(
            reasoning_levels(&["low".into(), "low".into(), "off".into()]),
            vec!["default", "low"]
        );
    }

    #[test]
    fn reasoning_store_mapping_round_trips_through_effort() {
        assert_eq!(effort_for_level("default"), None);
        assert_eq!(effort_for_level("off"), None);
        assert_eq!(effort_for_level(""), None);
        assert_eq!(effort_for_level("high"), Some("high".to_string()));
        assert_eq!(effort_for_level("HIGH"), Some("high".to_string()));
        assert_eq!(normalize_level("off"), "default");
    }

    #[test]
    fn sanitize_effort_drops_unsupported_and_keeps_supported_or_unknown() {
        let deepseek: Vec<String> = ["off", "low", "high", "max"]
            .iter()
            .map(|e| e.to_string())
            .collect();
        let id_only: Vec<String> = Vec::new();
        assert_eq!(
            sanitize_effort(Some(&id_only), Some("max")),
            None,
            "id-only model drops max"
        );
        assert_eq!(
            sanitize_effort(Some(&deepseek), Some("max")),
            Some("max".to_string())
        );
        assert_eq!(
            sanitize_effort(Some(&deepseek), Some("MAX")),
            Some("max".to_string())
        );
        assert_eq!(sanitize_effort(Some(&deepseek), Some("xhigh")), None);
        assert_eq!(
            sanitize_effort(None, Some("max")),
            Some("max".to_string()),
            "unknown route passes through"
        );
        assert_eq!(sanitize_effort(Some(&id_only), None), None);
        assert_eq!(sanitize_effort(Some(&id_only), Some("off")), None);
        assert_eq!(sanitize_level(Some(&id_only), "max"), DEFAULT_LEVEL);
        assert_eq!(sanitize_level(Some(&deepseek), "high"), "high");
        assert_eq!(sanitize_level(None, "high"), "high");
    }

    #[test]
    fn effective_level_prefers_stored_then_current_effort_then_default() {
        assert_eq!(effective_level(Some("high"), true, Some("low")), "high");
        assert_eq!(effective_level(Some("off"), true, Some("low")), "default");
        assert_eq!(effective_level(None, true, Some("max")), "max");
        assert_eq!(effective_level(None, true, None), "default");
        assert_eq!(effective_level(None, false, Some("max")), "default");
    }
}
