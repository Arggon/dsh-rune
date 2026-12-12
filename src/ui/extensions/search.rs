//! The one Extensions search field and the pure predicates behind it.

use rune::{Cursor, El, row};
use rune_theme_opencode::icons;

use crate::app::{App, ExtensionsTab};
use crate::theme::{FONT_SMALL, RADIUS_MD, Theme};
use crate::ui::panel;

/// Case-insensitive substring match over `haystacks`. A blank query matches all.
pub(super) fn matches_query(query: &str, haystacks: &[&str]) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || haystacks
            .iter()
            .any(|text| text.to_lowercase().contains(&needle))
}

pub(super) fn placeholder_for(tab: ExtensionsTab) -> Option<&'static str> {
    match tab {
        ExtensionsTab::Installed => Some(crate::t!("extensions.search.placeholder_installed")),
        ExtensionsTab::Connectors => Some(crate::t!("extensions.search.placeholder_connectors")),
        ExtensionsTab::Skills => Some(crate::t!("extensions.search.placeholder_skills")),
        ExtensionsTab::Discover => Some(crate::t!("extensions.search.placeholder_discover")),
        ExtensionsTab::Bots => None,
        ExtensionsTab::Profile => None,
    }
}

/// The shared search field below the Extensions tab bar. On Discover it also
/// carries the market query: editing or submitting it searches the selected
/// index, and the Search button repeats that search.
pub(super) fn search_row(app: &App, t: &Theme) -> El {
    let discover = app.extensions_tab == ExtensionsTab::Discover;
    let input = rune::text_input(&app.extensions_query, FONT_SMALL)
        .key("extensions-search")
        .label(crate::t!("extensions.search.label"))
        .placeholder(
            placeholder_for(app.extensions_tab)
                .unwrap_or(crate::t!("extensions.search.placeholder")),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .grow(1.0)
        .min_w(0.0)
        .on_edit(|app: &mut App| &mut app.extensions_query)
        .on_input_change(|app: &mut App, _tx: &mut rune::Tx| {
            if app.extensions_tab == ExtensionsTab::Discover {
                app.request_market_search();
            }
        })
        .on_submit(|app: &mut App, _tx: &mut rune::Tx| {
            if app.extensions_tab == ExtensionsTab::Discover {
                app.request_market_search();
            }
        })
        .on_input_key(
            |app: &mut App, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
                if matches!(event.key, rune::Key::Escape)
                    && !app.extensions_query.text.trim().is_empty()
                {
                    app.clear_extensions_query();
                    true
                } else {
                    false
                }
            },
        );
    let mut bar = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .child(input);
    if !app.extensions_query.text.trim().is_empty() {
        bar = bar.child(
            rune::el()
                .key("extensions-search-clear")
                .size(22.0, 22.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.search.clear_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.clear_extensions_query())
                .child(rune::icon(&icons::CLOSE, 12.0).color(t.text_tertiary)),
        );
    }
    if discover {
        bar = bar.child(panel::action(
            t,
            &icons::REFRESH,
            crate::t!("extensions.discover.search"),
            |app: &mut App| app.request_market_search(),
        ));
    }
    bar
}

/// The shared no-match empty state for a non-empty query with no rows left.
pub(super) fn no_matches(app: &App, t: &Theme) -> El {
    panel::empty(
        t,
        &icons::EXTENSIONS,
        crate::t!("extensions.search.no_match_title"),
        &crate::t!(
            "extensions.search.no_match_body",
            query = format!("{:?}", app.extensions_query.text.trim())
        ),
        vec![panel::action(
            t,
            &icons::CLOSE,
            crate::t!("extensions.skills.clear_search"),
            |app: &mut App| app.clear_extensions_query(),
        )],
    )
}

pub(super) fn plugin_matches_query(
    plugin: &crate::dsh_state::PluginRow,
    state_label: &str,
    query: &str,
) -> bool {
    matches_query(
        query,
        &[
            plugin.id.as_str(),
            plugin.package.as_str(),
            plugin.section.as_str(),
            state_label,
        ],
    )
}

/// Composed plugins matching `query`, grouped by section in first-appearance
/// order. Sections with no matching plugin are dropped.
pub(super) fn plugin_sections<'a>(
    plugins: &'a [crate::dsh_state::PluginRow],
    query: &str,
    state_label: impl Fn(&crate::dsh_state::PluginRow) -> String,
) -> Vec<(&'a str, Vec<&'a crate::dsh_state::PluginRow>)> {
    let mut sections: Vec<(&'a str, Vec<&'a crate::dsh_state::PluginRow>)> = Vec::new();
    for plugin in plugins {
        if !plugin_matches_query(plugin, &state_label(plugin), query) {
            continue;
        }
        match sections
            .iter_mut()
            .find(|(section, _)| *section == plugin.section.as_str())
        {
            Some((_, rows)) => rows.push(plugin),
            None => sections.push((plugin.section.as_str(), vec![plugin])),
        }
    }
    sections
}

pub(super) fn bundle_matches_query(
    bundle: &crate::host_state::SdkBundle,
    state_label: &str,
    query: &str,
) -> bool {
    matches_query(
        query,
        &[
            bundle.name.as_str(),
            bundle.description.as_deref().unwrap_or_default(),
            bundle.version.as_deref().unwrap_or_default(),
            state_label,
        ],
    )
}

pub(super) fn filter_bundles<'a>(
    bundles: &'a [crate::host_state::SdkBundle],
    query: &str,
    state_label: impl Fn(&crate::host_state::SdkBundle) -> String,
) -> Vec<&'a crate::host_state::SdkBundle> {
    bundles
        .iter()
        .filter(|bundle| bundle_matches_query(bundle, &state_label(bundle), query))
        .collect()
}

pub(super) fn connector_matches_query(
    connector: &crate::connectors::Connector,
    state_label: &str,
    live_state: &str,
    query: &str,
) -> bool {
    matches_query(
        query,
        &[
            connector.server.as_str(),
            connector.id.as_str(),
            connector.transport.as_str(),
            connector.detail.as_str(),
            state_label,
            live_state,
        ],
    )
}

pub(super) fn official_matches_query(
    entry: &crate::host_state::OfficialConnector,
    state_label: &str,
    query: &str,
) -> bool {
    matches_query(
        query,
        &[
            entry.title.as_str(),
            entry.package_name.as_str(),
            entry.description.as_str(),
            state_label,
        ],
    )
}

pub(super) fn builtin_matches_query(
    title: &str,
    owner_id: &str,
    package: &str,
    description: &str,
    query: &str,
) -> bool {
    matches_query(query, &[title, owner_id, package, description])
}

pub(super) fn advanced_matches_query(name: &str, description: &str, query: &str) -> bool {
    matches_query(query, &[name, description])
}

pub(super) fn api_key_matches_query(reference: &str, state_label: &str, query: &str) -> bool {
    matches_query(query, &[reference, state_label])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(
        id: &str,
        package: &str,
        section: &str,
        state: crate::dsh_state::PluginState,
    ) -> crate::dsh_state::PluginRow {
        crate::dsh_state::PluginRow {
            section: section.into(),
            id: id.into(),
            package: package.into(),
            state,
            rune_patch: false,
        }
    }

    fn state_label(plugin: &crate::dsh_state::PluginRow) -> String {
        match plugin.state {
            crate::dsh_state::PluginState::Enabled => "Enabled".into(),
            crate::dsh_state::PluginState::Disabled => "Disabled".into(),
            crate::dsh_state::PluginState::Conditional => "Conditional".into(),
        }
    }

    #[test]
    fn search_placeholder_is_scoped_to_the_active_tab() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        use crate::app::ExtensionsTab;
        assert_eq!(
            placeholder_for(ExtensionsTab::Installed),
            Some("Search plugins, bundles, and settings")
        );
        assert_eq!(
            placeholder_for(ExtensionsTab::Connectors),
            Some("Search connectors")
        );
        assert_eq!(
            placeholder_for(ExtensionsTab::Skills),
            Some("Search skills")
        );
        assert_eq!(
            placeholder_for(ExtensionsTab::Discover),
            Some("Search the market")
        );
        assert_eq!(placeholder_for(ExtensionsTab::Profile), None);
    }

    #[test]
    fn plugins_match_on_id_package_section_and_state_label() {
        use crate::dsh_state::PluginState;
        let zen = plugin(
            "llm-zen-proxy",
            "@deepseek-ai/dsh-llm-zen-proxy",
            "sdk-rune",
            PluginState::Disabled,
        );
        let agent = plugin(
            "agent",
            "@deepseek-ai/dsh-agent",
            "base",
            PluginState::Enabled,
        );
        assert!(plugin_matches_query(&zen, &state_label(&zen), "zen"));
        assert!(plugin_matches_query(
            &zen,
            &state_label(&zen),
            "LLM-ZEN-PROXY"
        ));
        assert!(plugin_matches_query(
            &zen,
            &state_label(&zen),
            "dsh-llm-zen-proxy"
        ));
        assert!(plugin_matches_query(&zen, &state_label(&zen), "sdk-rune"));
        assert!(plugin_matches_query(&zen, &state_label(&zen), "disabled"));
        assert!(plugin_matches_query(
            &agent,
            &state_label(&agent),
            "enabled"
        ));
        assert!(!plugin_matches_query(&zen, &state_label(&zen), "office"));
        assert!(!plugin_matches_query(
            &agent,
            &state_label(&agent),
            "disabled"
        ));
        assert!(plugin_matches_query(&zen, &state_label(&zen), ""));
        assert!(plugin_matches_query(&zen, &state_label(&zen), "  "));
    }

    #[test]
    fn plugin_sections_collapse_to_matching_sections_and_clearing_restores_all() {
        use crate::dsh_state::PluginState;
        let plugins = vec![
            plugin(
                "agent",
                "@deepseek-ai/dsh-agent",
                "base",
                PluginState::Enabled,
            ),
            plugin(
                "office-kit",
                "@deepseek-ai/dsh-office-kit",
                "base",
                PluginState::Disabled,
            ),
            plugin(
                "llm-zen-proxy",
                "@deepseek-ai/dsh-llm-zen-proxy",
                "sdk-rune",
                PluginState::Disabled,
            ),
        ];
        let zen_sections = plugin_sections(&plugins, "zen", state_label);
        assert_eq!(zen_sections.len(), 1);
        assert_eq!(zen_sections[0].0, "sdk-rune");
        assert_eq!(
            zen_sections[0]
                .1
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            vec!["llm-zen-proxy"]
        );
        let all_sections = plugin_sections(&plugins, "", state_label);
        assert_eq!(
            all_sections
                .iter()
                .map(|(section, _)| *section)
                .collect::<Vec<_>>(),
            vec!["base", "sdk-rune"]
        );
        assert_eq!(
            all_sections
                .iter()
                .map(|(_, rows)| rows.len())
                .collect::<Vec<_>>(),
            vec![2, 1]
        );
        assert!(plugin_sections(&plugins, "missing", state_label).is_empty());
    }

    #[test]
    fn bundles_match_on_name_description_version_and_state_label() {
        let bundle = crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-base".into(),
            enabled: true,
            installed: true,
            version: Some("0.2.3".into()),
            description: Some("Core agent services".into()),
            removable: false,
            optional: false,
        };
        let label = |bundle: &crate::host_state::SdkBundle| {
            if bundle.installed {
                "Installed".to_string()
            } else {
                "Not installed".to_string()
            }
        };
        assert_eq!(
            filter_bundles(std::slice::from_ref(&bundle), "CORE", label).len(),
            1
        );
        assert_eq!(
            filter_bundles(std::slice::from_ref(&bundle), "services", label).len(),
            1
        );
        assert_eq!(
            filter_bundles(std::slice::from_ref(&bundle), "0.2.3", label).len(),
            1
        );
        assert_eq!(
            filter_bundles(std::slice::from_ref(&bundle), "installed", label).len(),
            1
        );
        assert_eq!(
            filter_bundles(std::slice::from_ref(&bundle), "", label).len(),
            1
        );
        assert!(filter_bundles(std::slice::from_ref(&bundle), "web", label).is_empty());
    }

    #[test]
    fn connectors_and_official_match_on_server_state_and_description() {
        let connector = crate::connectors::Connector {
            id: "mcp-github".into(),
            server: "github".into(),
            transport: "stdio".into(),
            detail: "npx server-github".into(),
            enabled: true,
        };
        assert!(connector_matches_query(
            &connector,
            "Enabled",
            "connected",
            "GIT"
        ));
        assert!(connector_matches_query(
            &connector,
            "Enabled",
            "connected",
            "mcp-github"
        ));
        assert!(connector_matches_query(
            &connector,
            "Enabled",
            "connected",
            "enabled"
        ));
        assert!(connector_matches_query(
            &connector,
            "Enabled",
            "connected",
            "connected"
        ));
        assert!(!connector_matches_query(
            &connector,
            "Enabled",
            "connected",
            "linear"
        ));
        assert!(connector_matches_query(
            &connector,
            "Enabled",
            "connected",
            ""
        ));
        let official = crate::host_state::OfficialConnector {
            package_name: "@deepseek-ai/dsh-linear".into(),
            title: "Linear".into(),
            description: "Issues and projects".into(),
            icon: String::new(),
        };
        assert!(official_matches_query(&official, "Installed", "linear"));
        assert!(official_matches_query(&official, "Installed", "issues"));
        assert!(official_matches_query(&official, "Installed", "installed"));
        assert!(!official_matches_query(&official, "", "installed"));
    }

    #[test]
    fn builtin_advanced_and_api_key_rows_match_their_visible_text() {
        assert!(builtin_matches_query(
            "llm-zen-proxy",
            "zen:llm-zen-proxy",
            "@deepseek-ai/dsh-llm-zen-proxy",
            "Zen relay",
            "zen"
        ));
        assert!(builtin_matches_query(
            "ui-settings",
            "ui-settings",
            "@deepseek-ai/dsh-ui",
            "Theme profile",
            "theme"
        ));
        assert!(!builtin_matches_query(
            "ui-settings",
            "ui-settings",
            "@deepseek-ai/dsh-ui",
            "Theme profile",
            "zen"
        ));
        assert!(advanced_matches_query(
            "agent",
            "12 editable fields",
            "AGENT"
        ));
        assert!(advanced_matches_query(
            "agent",
            "12 editable fields",
            "editable"
        ));
        assert!(!advanced_matches_query(
            "agent",
            "12 editable fields",
            "shell"
        ));
        assert!(api_key_matches_query(
            "DEEPSEEK_API_KEY",
            "Configured",
            "deepseek"
        ));
        assert!(api_key_matches_query(
            "DEEPSEEK_API_KEY",
            "Configured",
            "configured"
        ));
        assert!(!api_key_matches_query(
            "DEEPSEEK_API_KEY",
            "Not set",
            "configured"
        ));
        assert!(api_key_matches_query("DEEPSEEK_API_KEY", "Not set", ""));
    }
}
