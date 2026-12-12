//! Account status, sign-in, and account notifications.

use rune::Tx;

use super::types::*;

use super::App;

impl App {
    /// Refresh account status, then profile and balances when a grant is stored.
    pub fn request_account(&mut self) {
        if !self.phase.is_ready() || self.account_state_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.account_state_request = Some(bridge.account_state());
            self.account_busy = true;
            self.account_error = None;
        }
    }

    pub(super) fn request_account_details(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.account_profile_request.is_none() {
            self.account_profile_request = Some(bridge.account_profile("en", 0));
        }
        if self.account_balance_request.is_none() {
            self.account_balance_request = Some(bridge.account_balance("en", 0));
        }
        if self.account_notifications_request.is_none() {
            self.account_notifications_request = Some(bridge.account_notifications("en", 0));
        }
    }

    /// Remove the local account grant.
    pub fn sign_out_account(&mut self) {
        if let Some(bridge) = &self.bridge {
            self.account_signout_request = Some(bridge.account_sign_out("en", 0));
            self.account_busy = true;
        }
    }

    /// Start browser sign-in for the DeepSeek account.
    pub fn sign_in_account(&mut self) {
        if let Some(bridge) = &self.bridge {
            self.account_signin_request = Some(bridge.account_sign_in("en", 0));
            self.account_busy = true;
            self.account_error = None;
        }
    }

    /// Cancel the pending sign-in attempt.
    pub fn cancel_account_signin(&mut self) {
        let Some(attempt) = self
            .account_state
            .as_ref()
            .and_then(|state| state.attempt_id.as_deref())
        else {
            return;
        };
        let attempt = attempt.to_string();
        if let Some(bridge) = &self.bridge {
            self.account_cancel_request = Some(bridge.account_cancel_sign_in(&attempt));
            self.account_busy = true;
        }
    }

    /// Dismiss one account notification and report it.
    pub fn dismiss_account_notification(&mut self, id: &str) {
        if let Some(bridge) = &self.bridge {
            let _ = bridge.account_notification_event(id, "dismissed", "en", 0);
        }
        self.account_notifications
            .retain(|notification| notification.id != id);
    }

    /// Report one notification action and consume it locally.
    pub fn act_account_notification(&mut self, id: &str, target: &str, tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            let event = if target == "dismiss" {
                "dismissed"
            } else {
                "cta_clicked"
            };
            let _ = bridge.account_notification_event(id, event, "en", 0);
        }
        self.account_notifications
            .retain(|notification| notification.id != id);
        if target == "account" {
            self.open_settings(SettingsTab::Account);
            self.notify(crate::t!("notify.opened_account_settings"), tx);
        }
    }

    /// Open an external URL in the desktop browser.
    pub fn open_url(&mut self, url: &str, tx: &mut Tx) {
        match std::process::Command::new("xdg-open").arg(url).spawn() {
            Ok(_) => self.notify(crate::t!("notify.opened_browser"), tx),
            Err(error) => self.notify(
                crate::t!("notify.error.could_not_open_the_browser", error = error),
                tx,
            ),
        }
    }
}
