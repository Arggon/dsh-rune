//! Desktop notification decisions, delivery, and attention sounds.

use std::process::Command;

/// Whether the app window currently holds keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowFocus {
    /// The window is focused; the user can already see the surface.
    Focused,
    /// The window is unfocused or hidden.
    Unfocused,
}

/// Events that can request a desktop notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotifyEvent {
    /// A scheduled task delivered its prompt as a user message.
    ScheduleDelivered(String),
    /// A turn ended without an error.
    TurnComplete,
    /// A turn ended with an error.
    TurnFailed,
    /// A tool approval is waiting for a decision.
    ApprovalNeeded,
    /// The agent asked the user a structured question.
    UserQuestion,
    /// A plan was submitted for review.
    PlanReview,
    /// A background job settled; `ok` mirrors its completed status.
    JobSettled { ok: bool },
}

/// One notification ready to post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingNotification {
    /// Stable id; posting again replaces the previous notification.
    pub id: &'static str,
    /// Notification title.
    pub title: String,
    /// Notification body.
    pub body: String,
}

/// Decide whether an event posts a notification at the given focus.
///
/// Action-required events (approval, plan review, turn failure) notify at
/// any focus. Informational events (turn complete, user question, job
/// settled) notify only while unfocused, when nothing on screen explains them.
pub fn notification_for(event: NotifyEvent, focus: WindowFocus) -> Option<PendingNotification> {
    if let NotifyEvent::ScheduleDelivered(text) = &event {
        if focus == WindowFocus::Focused {
            return None;
        }
        let clipped: String = text.chars().take(120).collect();
        let body = if text.chars().count() > 120 { format!("{clipped}…") } else { clipped };
        return Some(PendingNotification { id: "schedule-delivered", title: "Scheduled task".to_string(), body });
    }
    let (id, title, body, always) = match &event {
        NotifyEvent::TurnComplete => ("turn-complete", "Turn complete", "The turn finished.", false),
        NotifyEvent::TurnFailed => ("turn-failed", "Turn failed", "The turn ended with an error.", true),
        NotifyEvent::ApprovalNeeded => ("approval-needed", "Approval needed", "A tool is waiting for your decision.", true),
        NotifyEvent::UserQuestion => ("user-question", "Question from the agent", "The agent is waiting for your answer.", false),
        NotifyEvent::PlanReview => ("plan-review", "Plan ready for review", "A plan was submitted.", true),
        NotifyEvent::JobSettled { ok: true } => ("job-settled", "Job finished", "A background job completed.", false),
        NotifyEvent::JobSettled { ok: false } => ("job-failed", "Job failed", "A background job ended with an error.", false),
        NotifyEvent::ScheduleDelivered(_) => unreachable!("handled above"),
    };
    if !always && focus == WindowFocus::Focused {
        return None;
    }
    Some(PendingNotification { id, title: title.to_string(), body: body.to_string() })
}

/// The sound player to try first: canberra, then paplay, then none.
///
/// Returns the binary and arguments for the first available player.
pub fn sound_plan(canberra_available: bool, paplay_available: bool) -> Option<(&'static str, &'static [&'static str])> {
    if canberra_available {
        Some(("canberra-gtk-play", &["--id=message-new-instant"]))
    } else if paplay_available {
        Some(("paplay", &["/usr/share/sounds/freedesktop/stereo/complete.oga"]))
    } else {
        None
    }
}

/// Whether a binary exists on PATH.
fn on_path(binary: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(binary).is_file()))
        .unwrap_or(false)
}

/// Play the attention sound with the first available player, if any.
pub fn play_sound() {
    if let Some((binary, args)) = sound_plan(on_path("canberra-gtk-play"), on_path("paplay")) {
        let _ = Command::new(binary).args(args).spawn();
    }
}

/// Register the app identity for system notifications. Call before any window opens.
pub fn register_identity() {
    let identity = rune_notify::Identity::new("ai.dsh.rune", "DSH Rune");
    let _ = rune_notify::register(&identity);
}

/// Post one notification, with sound when requested.
///
/// Posts through the framework notification crate; when no notification
/// server accepted it, falls back to `notify-send` plus the sound chain.
pub fn post(pending: &PendingNotification, sound: bool) {
    let notification = rune_notify::Notification::new(pending.id, pending.title.clone())
        .body(pending.body.clone())
        .sound(sound);
    if rune_notify::post(&notification) {
        return;
    }
    let _ = Command::new("notify-send").args([&pending.title, &pending.body]).spawn();
    if sound {
        play_sound();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn informational_events_notify_only_while_unfocused() {
        for event in [NotifyEvent::TurnComplete, NotifyEvent::UserQuestion, NotifyEvent::JobSettled { ok: true }, NotifyEvent::JobSettled { ok: false }] {
            assert!(notification_for(event.clone(), WindowFocus::Unfocused).is_some(), "{event:?}");
            assert!(notification_for(event.clone(), WindowFocus::Focused).is_none(), "{event:?}");
        }
    }

    #[test]
    fn action_required_events_notify_at_any_focus() {
        for event in [NotifyEvent::TurnFailed, NotifyEvent::ApprovalNeeded, NotifyEvent::PlanReview] {
            assert!(notification_for(event.clone(), WindowFocus::Focused).is_some(), "{event:?}");
            assert!(notification_for(event.clone(), WindowFocus::Unfocused).is_some(), "{event:?}");
        }
    }

    #[test]
    fn notification_titles_and_ids_are_stable() {
        let failed = notification_for(NotifyEvent::JobSettled { ok: false }, WindowFocus::Unfocused).expect("job failed");
        assert_eq!(failed.id, "job-failed");
        assert_eq!(failed.title, "Job failed");
        let done = notification_for(NotifyEvent::JobSettled { ok: true }, WindowFocus::Unfocused).expect("job done");
        assert_eq!(done.id, "job-settled");
    }

    #[test]
    fn schedule_delivered_notifies_only_while_unfocused_with_clipped_body() {
        let event = NotifyEvent::ScheduleDelivered("Check the inbox".to_string());
        assert!(notification_for(event.clone(), WindowFocus::Focused).is_none());
        let pending = notification_for(event, WindowFocus::Unfocused).expect("schedule delivered");
        assert_eq!(pending.id, "schedule-delivered");
        assert_eq!(pending.title, "Scheduled task");
        assert_eq!(pending.body, "Check the inbox");
        let long = notification_for(NotifyEvent::ScheduleDelivered("x".repeat(200)), WindowFocus::Unfocused).expect("long");
        assert_eq!(long.body.chars().count(), 121);
        assert!(long.body.ends_with('…'));
    }

    #[test]
    fn sound_plan_prefers_canberra_then_paplay_then_none() {
        assert_eq!(sound_plan(true, true).map(|(binary, _)| binary), Some("canberra-gtk-play"));
        assert_eq!(sound_plan(false, true).map(|(binary, _)| binary), Some("paplay"));
        assert_eq!(sound_plan(false, false), None);
    }
}
