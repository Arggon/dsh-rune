//! Plugin change actions: install/remove through the SDK manager or
//! the profile CLI fallback, with failure retention in the dialog.

#[allow(unused_imports)]
use std::sync::mpsc;

use rune::Tx;

use super::types::*;
use super::App;

impl App {
    pub fn change_plugin(
        &mut self,
        action: crate::dsh_state::PluginAction,
        package: String,
        tx: &mut Tx,
    ) {
        if package.trim().is_empty() {
            self.notify(crate::t!("notify.enter_package_first"), tx);
            return;
        }
        self.plugin_failure = None;
        if self.phase.is_ready() {
            let request = self.bridge.as_ref().map(|bridge| match action {
                crate::dsh_state::PluginAction::Add => {
                    bridge.install_plugin(&package, self.plugin_enabled_choice)
                }
                crate::dsh_state::PluginAction::Remove => bridge.remove_plugin(&package),
            });
            if let Some(request) = request {
                match action {
                    crate::dsh_state::PluginAction::Add => {
                        self.plugin_install_request = Some(request);
                    }
                    crate::dsh_state::PluginAction::Remove => {
                        self.plugin_remove_request = Some(request);
                    }
                }
                self.panel_busy = true;
                self.plugin_busy = Some(package);
                return;
            }
        }
        let (Some(tx_panel), Some(wake)) = (self.panel_tx.clone(), self.wake.clone()) else {
            self.notify(crate::t!("notify.panel_channel_not_ready"), tx);
            return;
        };
        let repo_root = self.config.repo_root.clone();
        self.panel_busy = true;
        self.plugin_busy = Some(package.clone());
        let _ = std::thread::Builder::new()
            .name("dsh-plugin-change".into())
            .spawn(move || {
                let result = crate::dsh_state::change_plugin(&repo_root, "sdk", action, &package);
                let _ = tx_panel.send(PanelEvent::PluginFinished {
                    action,
                    package,
                    result,
                });
                wake();
            });
    }

}
