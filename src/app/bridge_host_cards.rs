//! Action-card host responses (extracted from bridge_host).

use rune::Tx;
use serde_json::Value;

use super::App;

impl App {
    /// Act on one action card carrying a card-kind payload (personalized pages).
    pub fn act_action_card_payload(
        &mut self,
        card_id: &str,
        verb: &str,
        payload: Option<Value>,
        tx: &mut Tx,
    ) {
        if self.action_card_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        };
        let request = bridge.action_card_act(&self.session.id, card_id, verb, payload);
        self.action_card_request = Some((request, card_id.to_string(), verb.to_string()));
        self.notify(crate::t!("notify.sending_card_action"), tx);
    }

    /// Request catalog details for every visible plugin card not yet cached.
    pub fn request_card_details(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.session.id.is_empty() {
            return;
        }
        let mut wanted: Vec<String> = Vec::new();
        for turn in &self.session.turns {
            for item in &turn.items {
                let crate::model::Item::Assistant { id, text, .. } = item else {
                    continue;
                };
                for card in crate::action_card::split_cards(text).1 {
                    if card.action == "enable_official_plugin"
                        && !self.card_details.contains_key(id)
                        && !self
                            .card_describe_requests
                            .values()
                            .any(|pending| pending == id)
                        && !wanted.contains(id)
                    {
                        wanted.push(id.clone());
                    }
                }
            }
        }
        let session_id = self.session.id.clone();
        for card_id in wanted {
            let request = bridge.action_card_describe(&session_id, &card_id);
            self.card_describe_requests.insert(request, card_id);
        }
    }
}
