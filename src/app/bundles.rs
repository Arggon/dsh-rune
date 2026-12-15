use rune::TextEdit;

use super::App;
use super::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleKind {
    Core,
    Installed,
    Available,
    Catalog,
}

pub fn bundle_kind(bundle: &crate::host_state::SdkBundle) -> BundleKind {
    if bundle.name == "@deepseek-ai/dsh-base" || bundle.name == "@deepseek-ai/dsh-sdk-app" {
        return BundleKind::Core;
    }
    if bundle.installed {
        return BundleKind::Installed;
    }
    if bundle.version.is_some() {
        return BundleKind::Available;
    }
    BundleKind::Catalog
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleAction {
    None,
    Toggle { enabled: bool },
    InstallDialog,
}

pub fn bundle_action(bundle: &crate::host_state::SdkBundle) -> BundleAction {
    match bundle_kind(bundle) {
        BundleKind::Core => BundleAction::None,
        BundleKind::Installed => BundleAction::Toggle {
            enabled: !bundle.enabled,
        },
        BundleKind::Available => BundleAction::Toggle { enabled: true },
        BundleKind::Catalog => BundleAction::InstallDialog,
    }
}

pub fn bundle_section(name: &str) -> String {
    name.strip_prefix("@deepseek-ai/dsh-").map_or_else(
        || name.rsplit('/').next().unwrap_or(name).to_owned(),
        str::to_owned,
    )
}

pub fn bundle_members<'a>(
    profile: &'a crate::dsh_state::ProfileInventory,
    bundle_name: &str,
) -> Vec<&'a crate::dsh_state::PluginRow> {
    let section = bundle_section(bundle_name);
    profile
        .plugins
        .iter()
        .filter(|row| row.section == section)
        .collect()
}

impl App {
    pub fn live_bundle(&self, detail: &BundleDetail) -> crate::host_state::SdkBundle {
        self.sdk_bundles
            .as_deref()
            .and_then(|rows| rows.iter().find(|row| row.name == detail.bundle.name))
            .cloned()
            .unwrap_or_else(|| detail.bundle.clone())
    }

    pub fn open_bundle_detail(&mut self, name: &str) {
        let Some(bundle) = self
            .sdk_bundles
            .as_deref()
            .and_then(|rows| rows.iter().find(|row| row.name == name))
            .cloned()
        else {
            return;
        };
        self.view = View::Extensions;
        self.extensions_tab = ExtensionsTab::Installed;
        self.extensions_detail = None;
        self.extensions_bundle = Some(BundleDetail { bundle });
        self.overlay = Overlay::None;
    }

    pub fn close_bundle_detail(&mut self) {
        self.extensions_bundle = None;
        self.bundle_error = None;
    }

    pub fn install_bundle(&mut self, name: &str) {
        if self.bundle_busy.is_some() {
            return;
        }
        let Some(bundle) = self
            .sdk_bundles
            .as_deref()
            .and_then(|rows| rows.iter().find(|row| row.name == name))
            .cloned()
        else {
            return;
        };
        match bundle_action(&bundle) {
            BundleAction::None => {}
            BundleAction::Toggle { enabled } => self.toggle_bundle(name, enabled),
            BundleAction::InstallDialog => self.open_bundle_install_dialog(name),
        }
    }

    pub fn open_bundle_remove_dialog(&mut self, name: &str) {
        self.plugin_install_is_bundle = true;
        self.plugin_field = TextEdit::new(name);
        self.plugin_failure = None;
        self.plugin_confirm_remove = false;
        self.plugin_install_ui.inspection = None;
        self.plugin_install_ui.pending_builds.clear();
        self.plugin_install_ui.approved_builds.clear();
        self.overlay = Overlay::InstallPlugin {
            action: crate::dsh_state::PluginAction::Remove,
        };
    }

    pub fn open_bundle_install_dialog(&mut self, name: &str) {
        self.plugin_install_is_bundle = true;
        self.plugin_field = TextEdit::new(name);
        self.plugin_enabled_choice = true;
        self.plugin_failure = None;
        self.plugin_confirm_remove = false;
        self.plugin_install_ui.inspection = None;
        self.plugin_install_ui.pending_builds.clear();
        self.plugin_install_ui.approved_builds.clear();
        self.overlay = Overlay::InstallPlugin {
            action: crate::dsh_state::PluginAction::Add,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(
        name: &str,
        installed: bool,
        enabled: bool,
        version: Option<&str>,
    ) -> crate::host_state::SdkBundle {
        crate::host_state::SdkBundle {
            name: name.to_string(),
            enabled,
            installed,
            version: version.map(str::to_string),
            description: None,
            removable: false,
            optional: false,
        }
    }

    fn profile() -> crate::dsh_state::ProfileInventory {
        use crate::dsh_state::{PluginRow, PluginState};
        let row = |section: &str, id: &str, package: &str| PluginRow {
            section: section.to_string(),
            id: id.to_string(),
            package: package.to_string(),
            state: PluginState::Enabled,
            rune_patch: false,
        };
        crate::dsh_state::ProfileInventory {
            sections: vec!["base".to_string(), "sdk-app".to_string()],
            plugins: vec![
                row("base", "agent", "@deepseek-ai/dsh-agent"),
                row("base", "llm", "@deepseek-ai/dsh-llm"),
                row(
                    "sdk-app",
                    "sdk-jsonrpc-server",
                    "@deepseek-ai/dsh-sdk-jsonrpc-server",
                ),
                row("sdk-app", "office-kit", "@deepseek-ai/dsh-office-kit"),
            ],
            routes: Vec::new(),
            default_provider: None,
            default_model: None,
        }
    }

    #[test]
    fn kind_and_action_follow_the_reported_fields() {
        let core = bundle("@deepseek-ai/dsh-base", true, true, Some("1.0.0"));
        assert_eq!(bundle_kind(&core), BundleKind::Core);
        assert_eq!(bundle_action(&core), BundleAction::None);

        let selected = bundle("@deepseek-ai/dsh-web-app", true, true, Some("1.0.0"));
        assert_eq!(bundle_kind(&selected), BundleKind::Installed);
        assert_eq!(
            bundle_action(&selected),
            BundleAction::Toggle { enabled: false }
        );

        let declared = bundle("@deepseek-ai/dsh-web-app", true, false, Some("1.0.0"));
        assert_eq!(
            bundle_action(&declared),
            BundleAction::Toggle { enabled: true }
        );

        let shipped = bundle(
            "@deepseek-ai/dsh-experimental-voice-input-bundle",
            false,
            false,
            Some("1.0.0"),
        );
        assert_eq!(bundle_kind(&shipped), BundleKind::Available);
        assert_eq!(
            bundle_action(&shipped),
            BundleAction::Toggle { enabled: true }
        );

        let catalog = bundle("@deepseek-ai/dsh-subagent-codex", false, false, None);
        assert_eq!(bundle_kind(&catalog), BundleKind::Catalog);
        assert_eq!(bundle_action(&catalog), BundleAction::InstallDialog);
    }

    #[test]
    fn section_and_members_come_from_the_composed_inventory() {
        assert_eq!(bundle_section("@deepseek-ai/dsh-base"), "base");
        assert_eq!(bundle_section("@deepseek-ai/dsh-sdk-app"), "sdk-app");
        assert_eq!(
            bundle_section("@deepseek-ai/dsh-experimental-voice-input-bundle"),
            "experimental-voice-input-bundle"
        );
        assert_eq!(bundle_section("@scope/other-tool"), "other-tool");

        let inventory = profile();
        let base: Vec<&str> = bundle_members(&inventory, "@deepseek-ai/dsh-base")
            .iter()
            .map(|row| row.id.as_str())
            .collect();
        assert_eq!(base, ["agent", "llm"]);
        let sdk_app: Vec<&str> = bundle_members(&inventory, "@deepseek-ai/dsh-sdk-app")
            .iter()
            .map(|row| row.package.as_str())
            .collect();
        assert_eq!(
            sdk_app,
            [
                "@deepseek-ai/dsh-sdk-jsonrpc-server",
                "@deepseek-ai/dsh-office-kit"
            ]
        );
        assert!(
            bundle_members(&inventory, "@deepseek-ai/dsh-headless").is_empty(),
            "a bundle outside the composed profile contributes no members"
        );
    }

    #[test]
    fn detail_navigation_stacks_above_and_below_plugin_config() {
        let mut app = App {
            sdk_bundles: Some(vec![
                bundle("@deepseek-ai/dsh-sdk-app", true, true, Some("1.0.0")),
                bundle("@deepseek-ai/dsh-headless", false, false, Some("1.0.0")),
            ]),
            ..App::default()
        };
        app.open_bundle_detail("@deepseek-ai/dsh-sdk-app");
        assert_eq!(app.view, View::Extensions);
        assert_eq!(app.extensions_tab, ExtensionsTab::Installed);
        assert!(app.extensions_detail.is_none());
        assert_eq!(
            app.extensions_bundle
                .as_ref()
                .map(|d| d.bundle.name.as_str()),
            Some("@deepseek-ai/dsh-sdk-app")
        );

        app.open_plugin_config("office-kit", "@deepseek-ai/dsh-office-kit");
        assert!(
            app.extensions_detail.is_some(),
            "member opens plugin config"
        );
        assert!(
            app.extensions_bundle.is_some(),
            "bundle detail stays beneath plugin config"
        );

        app.close_plugin_detail();
        assert!(app.extensions_detail.is_none());
        assert!(
            app.extensions_bundle.is_some(),
            "closing returns to the bundle"
        );

        app.bundle_error = Some("boom".to_string());
        app.close_bundle_detail();
        assert!(app.extensions_bundle.is_none());
        assert!(app.bundle_error.is_none());
    }

    #[test]
    fn unknown_and_core_bundles_offer_no_detail_or_action() {
        let mut app = App {
            sdk_bundles: Some(vec![bundle(
                "@deepseek-ai/dsh-base",
                true,
                true,
                Some("1.0.0"),
            )]),
            ..App::default()
        };
        app.open_bundle_detail("@deepseek-ai/dsh-missing");
        assert!(app.extensions_bundle.is_none());
        app.install_bundle("@deepseek-ai/dsh-base");
        assert!(matches!(app.overlay, Overlay::None));
        assert!(app.bundle_busy.is_none());
    }

    #[test]
    fn catalog_install_prefills_the_package_dialog() {
        let mut app = App {
            sdk_bundles: Some(vec![bundle(
                "@deepseek-ai/dsh-subagent-codex",
                false,
                false,
                None,
            )]),
            plugin_failure: Some("stale".to_string()),
            ..App::default()
        };
        app.install_bundle("@deepseek-ai/dsh-subagent-codex");
        assert!(matches!(
            app.overlay,
            Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add
            }
        ));
        assert_eq!(app.plugin_field.text, "@deepseek-ai/dsh-subagent-codex");
        assert!(
            app.plugin_install_is_bundle,
            "catalog install is marked as a bundle install"
        );
        assert!(app.plugin_enabled_choice);
        assert!(app.plugin_failure.is_none(), "stale dialog failure cleared");
    }

    #[test]
    fn removable_bundle_remove_prefills_the_remove_dialog() {
        let mut app = App {
            plugin_failure: Some("stale".to_string()),
            plugin_confirm_remove: true,
            ..App::default()
        };
        app.open_bundle_remove_dialog("@deepseek-ai/dsh-web-app");
        assert!(matches!(
            app.overlay,
            Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Remove
            }
        ));
        assert_eq!(app.plugin_field.text, "@deepseek-ai/dsh-web-app");
        assert!(
            app.plugin_install_is_bundle,
            "bundle remove is marked as a bundle remove"
        );
        assert!(!app.plugin_confirm_remove, "first submit arms confirmation");
        assert!(app.plugin_failure.is_none(), "stale dialog failure cleared");
    }

    #[test]
    fn shipped_install_without_a_ready_runtime_starts_nothing() {
        let mut app = App {
            sdk_bundles: Some(vec![bundle(
                "@deepseek-ai/dsh-experimental-voice-input-bundle",
                false,
                false,
                Some("1.0.0"),
            )]),
            ..App::default()
        };
        app.install_bundle("@deepseek-ai/dsh-experimental-voice-input-bundle");
        assert!(app.bundle_busy.is_none(), "no request means no stuck busy");
        assert!(matches!(app.overlay, Overlay::None));
    }
}
