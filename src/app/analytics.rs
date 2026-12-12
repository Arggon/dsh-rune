//! Product analytics gate: pure event builders and the collection-policy
//! gate. Nothing is sent unless the Host policy snapshot read enabled;
//! an unreadable snapshot drops every event (never queue, never retry).
//! The Host already auto-reports context_compression, so no builder for
//! that event exists here.

use serde_json::{Value, json};

use super::App;

/// One product event on the wire, mirroring ProductEventMap fields.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductEvent {
    /// Event name, for example desktop_app_launch.
    pub event_name: &'static str,
    /// Selected attributes only; never message contents or credentials.
    pub attributes: Value,
    /// Occurrence time in Unix epoch milliseconds.
    pub timestamp: u64,
}

impl ProductEvent {
    /// The wire object the SDK productAnalytics/report method carries.
    pub fn wire(&self) -> Value {
        json!({
            "eventName": self.event_name,
            "attributes": self.attributes,
            "timestamp": self.timestamp,
        })
    }
}

/// Current time in Unix epoch milliseconds.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Build the once-per-runtime-ready launch event; attributes are empty.
pub fn desktop_app_launch(timestamp: u64) -> ProductEvent {
    ProductEvent {
        event_name: "desktop_app_launch",
        attributes: json!({}),
        timestamp,
    }
}

/// Selected fields for a send-button event.
pub struct SendButtonClick<'a> {
    /// Owning Session id, when known.
    pub session_id: Option<&'a str>,
    /// Model name, when known.
    pub model_name: Option<&'a str>,
    /// Reasoning effort, when known.
    pub thinking_effort: Option<&'a str>,
    /// Run mode: plan, goal, or default.
    pub run_mode: &'a str,
    /// Message type: default, steer, or queue.
    pub msg_type: &'a str,
    /// Whether this is the first message of a blank Session.
    pub is_new_session: bool,
    /// Fixed category of the Session preset, when known.
    pub agent_preset: Option<&'a str>,
}

/// Build a send-button event. Wired at submit sites in a later slice.
pub fn send_button_click(timestamp: u64, fields: SendButtonClick<'_>) -> ProductEvent {
    let mut attributes = json!({
        "run_mode": fields.run_mode,
        "msg_type": fields.msg_type,
        "is_new_session": fields.is_new_session,
    });
    if let Some(session_id) = fields.session_id {
        attributes["session_id"] = json!(session_id);
    }
    if let Some(model_name) = fields.model_name {
        attributes["model_name"] = json!(model_name);
    }
    if let Some(thinking_effort) = fields.thinking_effort {
        attributes["thinking_effort"] = json!(thinking_effort);
    }
    if let Some(agent_preset) = fields.agent_preset {
        attributes["agent_preset"] = json!(agent_preset);
    }
    ProductEvent {
        event_name: "send_button_click",
        attributes,
        timestamp,
    }
}

/// Build a model-switch event. Wired at model-switch sites in a later slice.
pub fn model_switch(
    timestamp: u64,
    session_id: Option<&str>,
    switch_from: &str,
    switch_to: &str,
) -> ProductEvent {
    let mut attributes = json!({ "switch_from": switch_from, "switch_to": switch_to });
    if let Some(session_id) = session_id {
        attributes["session_id"] = json!(session_id);
    }
    ProductEvent {
        event_name: "model_switch",
        attributes,
        timestamp,
    }
}

/// Counting fake sender for tests across modules.
#[cfg(test)]
#[derive(Default)]
pub struct FakeSenderForTest {
    /// Events the gate allowed through.
    pub events: Vec<ProductEvent>,
}

#[cfg(test)]
impl AnalyticsSender for FakeSenderForTest {
    fn report(&mut self, event: &ProductEvent) {
        self.events.push(event.clone());
    }
}

/// Sink for gated events. Tests substitute a counting fake.
pub trait AnalyticsSender {
    /// Deliver one event the gate allowed through.
    fn report(&mut self, event: &ProductEvent);
}

/// The collection-policy gate over one runtime startup.
#[derive(Clone, Debug, Default)]
pub struct AnalyticsGate {
    /// Host policy snapshot; None means unreadable, which drops everything.
    pub enabled: Option<bool>,
    /// Whether desktop_app_launch already fired for this startup.
    pub launch_sent: bool,
}

impl AnalyticsGate {
    /// Send one event through the gate; a disabled or unreadable policy
    /// makes no sender call at all.
    pub fn track<S: AnalyticsSender>(&self, sender: &mut S, event: &ProductEvent) {
        if self.enabled == Some(true) {
            sender.report(event);
        }
    }

    /// Fire desktop_app_launch exactly once for this startup.
    ///
    /// Returns whether the event was sent.
    pub fn track_launch<S: AnalyticsSender>(&mut self, sender: &mut S, timestamp: u64) -> bool {
        if self.launch_sent || self.enabled != Some(true) {
            return false;
        }
        self.track(sender, &desktop_app_launch(timestamp));
        self.launch_sent = true;
        true
    }
}

/// Sender that forwards through the live SDK bridge.
struct BridgeSender<'a>(&'a crate::runtime::Bridge);

impl AnalyticsSender for BridgeSender<'_> {
    fn report(&mut self, event: &ProductEvent) {
        self.0.product_analytics_report(&event.wire());
    }
}

impl App {
    /// Request the Host collection-policy snapshot once per startup.
    pub(super) fn request_analytics_policy(&mut self) {
        if self.analytics.enabled.is_some() || self.analytics_enabled_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.analytics_enabled_request = Some(bridge.product_analytics_enabled());
        }
    }

    /// Fold the policy snapshot response; an error or malformed result
    /// leaves the gate unreadable so every later event drops.
    pub(super) fn fold_analytics_policy(
        &mut self,
        result: &Result<Value, crate::runtime::RpcError>,
    ) {
        if let Ok(value) = result
            && let Some(enabled) = value.get("enabled").and_then(Value::as_bool)
        {
            self.analytics.enabled = Some(enabled);
        }
        if self.analytics.enabled == Some(true) {
            self.fire_desktop_app_launch();
        }
    }

    /// Report one event when the policy snapshot allows it; otherwise drop.
    pub(super) fn track_product_event(&mut self, event: &ProductEvent) {
        if self.analytics.enabled != Some(true) {
            return;
        }
        if let Some(bridge) = &self.bridge {
            let mut sender = BridgeSender(bridge);
            self.analytics.track(&mut sender, event);
        }
    }

    /// Fire desktop_app_launch through the bridge, once per startup.
    fn fire_desktop_app_launch(&mut self) {
        if let Some(bridge) = &self.bridge {
            let mut sender = BridgeSender(bridge);
            self.analytics.track_launch(&mut sender, now_ms());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise_triggers(gate: &mut AnalyticsGate, sender: &mut FakeSenderForTest) {
        gate.track_launch(sender, 100);
        gate.track(
            sender,
            &send_button_click(
                101,
                SendButtonClick {
                    session_id: Some("s1"),
                    model_name: Some("m1"),
                    thinking_effort: Some("high"),
                    run_mode: "default",
                    msg_type: "default",
                    is_new_session: true,
                    agent_preset: None,
                },
            ),
        );
        gate.track(sender, &model_switch(102, Some("s1"), "m1", "m2"));
    }

    #[test]
    fn unreadable_or_disabled_policy_sends_nothing_across_triggers() {
        for enabled in [None, Some(false)] {
            let mut gate = AnalyticsGate {
                enabled,
                launch_sent: false,
            };
            let mut sender = FakeSenderForTest::default();
            exercise_triggers(&mut gate, &mut sender);
            assert!(
                sender.events.is_empty(),
                "enabled={enabled:?} sent {:?}",
                sender.events
            );
            assert!(!gate.launch_sent);
        }
    }

    #[test]
    fn enabled_policy_sends_launch_exactly_once_with_empty_attributes() {
        let mut gate = AnalyticsGate {
            enabled: Some(true),
            launch_sent: false,
        };
        let mut sender = FakeSenderForTest::default();
        assert!(gate.track_launch(&mut sender, 100));
        assert!(!gate.track_launch(&mut sender, 200));
        assert_eq!(sender.events.len(), 1);
        let event = &sender.events[0];
        assert_eq!(event.event_name, "desktop_app_launch");
        assert_eq!(event.attributes, json!({}));
        assert_eq!(
            event.wire(),
            json!({ "eventName": "desktop_app_launch", "attributes": {}, "timestamp": 100 })
        );
    }

    #[test]
    fn builders_carry_only_their_selected_fields() {
        let send = send_button_click(
            1,
            SendButtonClick {
                session_id: Some("s1"),
                model_name: Some("m1"),
                thinking_effort: None,
                run_mode: "plan",
                msg_type: "queue",
                is_new_session: false,
                agent_preset: Some("ptc"),
            },
        );
        assert_eq!(send.event_name, "send_button_click");
        assert_eq!(send.attributes["session_id"], json!("s1"));
        assert_eq!(send.attributes["run_mode"], json!("plan"));
        assert_eq!(send.attributes["msg_type"], json!("queue"));
        assert_eq!(send.attributes["is_new_session"], json!(false));
        assert_eq!(send.attributes["agent_preset"], json!("ptc"));
        assert!(send.attributes.get("thinking_effort").is_none());
        let switching = model_switch(2, None, "m1", "m2");
        assert_eq!(
            switching.attributes,
            json!({ "switch_from": "m1", "switch_to": "m2" })
        );
        // The Host auto-reports context_compression; no builder may exist.
        for name in [
            desktop_app_launch(0).event_name,
            send.event_name,
            switching.event_name,
        ] {
            assert_ne!(name, "context_compression");
        }
    }

    #[test]
    fn policy_response_folds_the_snapshot_and_garbage_stays_unreadable() {
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.analytics_enabled_request = Some(7);
        assert!(
            app.handle_response_host(7, Ok(json!({ "enabled": true })), &mut tx)
                .is_ok_and(|handled| handled)
        );
        assert_eq!(app.analytics.enabled, Some(true));
        assert_eq!(app.analytics_enabled_request, None);

        let mut app = App {
            analytics_enabled_request: Some(8),
            ..App::default()
        };
        assert!(
            app.handle_response_host(8, Err(crate::runtime::RpcError::local("absent")), &mut tx)
                .is_ok_and(|handled| handled)
        );
        assert_eq!(app.analytics.enabled, None);
    }
}
