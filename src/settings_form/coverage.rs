use super::SettingsNamespace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginOwner {
    pub id: String,
    pub package: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginSettingsGroup {
    pub owner: PluginOwner,
    pub namespaces: Vec<String>,
}

fn package_short(package: &str) -> &str {
    package.rsplit('/').next().unwrap_or(package)
}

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

pub fn owner_for_namespace(ns: &str, owners: &[PluginOwner]) -> Option<usize> {
    owners
        .iter()
        .position(|owner| owner_names(owner).iter().any(|name| name == ns))
}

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
