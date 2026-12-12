//! Grouping of settings namespaces under the plugin entry that owns them.
//!
//! The settings describe wire names each namespace by its profile entry id,
//! so a namespace belongs to the plugin row whose id or package it names.
//! Namespaces naming no known plugin row stay reachable under the advanced
//! group instead of dropping out of the list.

use super::SettingsNamespace;

/// One plugin entry that can own settings namespaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginOwner {
    /// Profile entry identity.
    pub id: String,
    /// NPM package the entry loads.
    pub package: String,
}

/// Namespaces owned by one plugin row, in describe order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginSettingsGroup {
    /// Owning plugin row.
    pub owner: PluginOwner,
    /// Namespace names the row owns.
    pub namespaces: Vec<String>,
}

/// The last path segment of a package specifier.
fn package_short(package: &str) -> &str {
    package.rsplit('/').next().unwrap_or(package)
}

/// Candidate names a namespace can carry for one owner.
fn owner_names(owner: &PluginOwner) -> Vec<String> {
    let short = package_short(&owner.package);
    let mut names = vec![
        owner.id.clone(),
        owner.id.rsplit(':').next().unwrap_or(&owner.id).to_string(),
        owner.package.clone(),
        short.to_string(),
        short.strip_prefix("dsh-").unwrap_or(short).to_string(),
    ];
    names.dedup();
    names.retain(|name| !name.is_empty());
    names
}

/// The index of the first owner whose names include the namespace name, when any.
pub fn owner_for_namespace(ns: &str, owners: &[PluginOwner]) -> Option<usize> {
    owners
        .iter()
        .position(|owner| owner_names(owner).iter().any(|name| name == ns))
}

/// Group namespaces by owning plugin row.
///
/// Groups appear in first-namespace order. Namespaces with no owner come
/// back in describe order as the advanced list. Every input namespace
/// appears exactly once across the two results.
pub fn group_namespaces(
    namespaces: &[SettingsNamespace],
    owners: &[PluginOwner],
) -> (Vec<PluginSettingsGroup>, Vec<String>) {
    let mut groups: Vec<PluginSettingsGroup> = Vec::new();
    let mut advanced: Vec<String> = Vec::new();
    for namespace in namespaces {
        match owner_for_namespace(&namespace.ns, owners) {
            Some(index) => {
                if let Some(group) = groups.iter_mut().find(|group| group.owner == owners[index]) {
                    group.namespaces.push(namespace.ns.clone());
                } else {
                    groups.push(PluginSettingsGroup {
                        owner: owners[index].clone(),
                        namespaces: vec![namespace.ns.clone()],
                    });
                }
            }
            None => advanced.push(namespace.ns.clone()),
        }
    }
    (groups, advanced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ns(name: &str) -> SettingsNamespace {
        SettingsNamespace {
            ns: name.into(),
            revision: 0,
            value: json!({}),
            base: json!({}),
            user: None,
            secrets: vec![],
            schema: json!({}),
        }
    }

    fn owners() -> Vec<PluginOwner> {
        vec![
            PluginOwner {
                id: "office-kit".into(),
                package: "@deepseek-ai/dsh-office-kit".into(),
            },
            PluginOwner {
                id: "include:agent".into(),
                package: "@deepseek-ai/dsh-agent".into(),
            },
            PluginOwner {
                id: "llm-deepseek".into(),
                package: "@deepseek-ai/dsh-llm-deepseek-api-key".into(),
            },
        ]
    }

    #[test]
    fn matches_entry_id_package_short_and_include_suffix() {
        let owners = owners();
        assert_eq!(owner_for_namespace("office-kit", &owners), Some(0));
        assert_eq!(
            owner_for_namespace("@deepseek-ai/dsh-office-kit", &owners),
            Some(0)
        );
        assert_eq!(owner_for_namespace("dsh-office-kit", &owners), Some(0));
        assert_eq!(owner_for_namespace("agent", &owners), Some(1));
        assert_eq!(owner_for_namespace("include:agent", &owners), Some(1));
        assert_eq!(owner_for_namespace("shell", &owners), None);
    }

    #[test]
    fn every_namespace_is_grouped_or_advanced_exactly_once() {
        let rows: Vec<_> = [
            "agent",
            "ui-settings",
            "office-kit",
            "agent-extra",
            "llm-deepseek",
        ]
        .iter()
        .map(|name| ns(name))
        .collect();
        let (groups, advanced) = group_namespaces(&rows, &owners());
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].owner.id, "include:agent");
        assert_eq!(groups[0].namespaces, ["agent"]);
        assert_eq!(groups[1].owner.id, "office-kit");
        assert_eq!(groups[2].owner.id, "llm-deepseek");
        assert_eq!(advanced, ["ui-settings", "agent-extra"]);
        let mut listed: Vec<String> = groups
            .iter()
            .flat_map(|group| group.namespaces.clone())
            .chain(advanced)
            .collect();
        listed.sort();
        let mut described: Vec<String> = rows.iter().map(|row| row.ns.clone()).collect();
        described.sort();
        assert_eq!(listed, described);
    }

    #[test]
    fn multiple_namespaces_share_one_owner_group_in_describe_order() {
        let rows = vec![
            ns("llm-deepseek"),
            ns("agent"),
            ns("dsh-llm-deepseek-api-key"),
        ];
        let (groups, advanced) = group_namespaces(&rows, &owners());
        assert!(advanced.is_empty());
        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[0].namespaces,
            ["llm-deepseek", "dsh-llm-deepseek-api-key"]
        );
        assert_eq!(groups[1].namespaces, ["agent"]);
    }
}
