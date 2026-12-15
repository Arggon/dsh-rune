use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowFocus {
    Focused,
    Unfocused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotifyEvent {
    ScheduleDelivered(String),
    TurnComplete,
    TurnFailed,
    ApprovalNeeded,
    UserQuestion,
    PlanReview,
    JobSettled { ok: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingNotification {
    pub id: &'static str,
    pub title: String,
    pub body: String,
}

pub fn notification_for(event: NotifyEvent, focus: WindowFocus) -> Option<PendingNotification> {
    if let NotifyEvent::ScheduleDelivered(text) = &event {
        if focus == WindowFocus::Focused {
            return None;
        }
        let clipped: String = text.chars().take(120).collect();
        let body = if text.chars().count() > 120 {
            format!("{clipped}…")
        } else {
            clipped
        };
        return Some(PendingNotification {
            id: "schedule-delivered",
            title: crate::t!("notify.desktop_schedule_title").to_string(),
            body,
        });
    }
    let (id, title, body, always) = match &event {
        NotifyEvent::TurnComplete => (
            "turn-complete",
            crate::t!("notify.desktop_turn_complete_title"),
            crate::t!("notify.desktop_turn_complete_body"),
            false,
        ),
        NotifyEvent::TurnFailed => (
            "turn-failed",
            crate::t!("notify.desktop_turn_failed_title"),
            crate::t!("notify.desktop_turn_failed_body"),
            true,
        ),
        NotifyEvent::ApprovalNeeded => (
            "approval-needed",
            crate::t!("notify.desktop_approval_title"),
            crate::t!("notify.desktop_approval_body"),
            true,
        ),
        NotifyEvent::UserQuestion => (
            "user-question",
            crate::t!("notify.desktop_question_title"),
            crate::t!("notify.desktop_question_body"),
            false,
        ),
        NotifyEvent::PlanReview => (
            "plan-review",
            crate::t!("notify.desktop_plan_title"),
            crate::t!("notify.desktop_plan_body"),
            true,
        ),
        NotifyEvent::JobSettled { ok: true } => (
            "job-settled",
            crate::t!("notify.desktop_job_done_title"),
            crate::t!("notify.desktop_job_done_body"),
            false,
        ),
        NotifyEvent::JobSettled { ok: false } => (
            "job-failed",
            crate::t!("notify.desktop_job_failed_title"),
            crate::t!("notify.desktop_job_failed_body"),
            false,
        ),
        NotifyEvent::ScheduleDelivered(_) => unreachable!("handled above"),
    };
    if !always && focus == WindowFocus::Focused {
        return None;
    }
    Some(PendingNotification {
        id,
        title: title.to_string(),
        body: body.to_string(),
    })
}

pub fn sound_plan(
    canberra_available: bool,
    paplay_available: bool,
) -> Option<(&'static str, &'static [&'static str])> {
    if canberra_available {
        Some(("canberra-gtk-play", &["--id=message-new-instant"]))
    } else if paplay_available {
        Some((
            "paplay",
            &["/usr/share/sounds/freedesktop/stereo/complete.oga"],
        ))
    } else {
        None
    }
}

fn on_path(binary: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(binary).is_file()))
        .unwrap_or(false)
}

pub fn play_sound() {
    if let Some((binary, args)) = sound_plan(on_path("canberra-gtk-play"), on_path("paplay")) {
        let _ = Command::new(binary).args(args).spawn();
    }
}

pub fn register_identity() {
    let identity = rune_notify::Identity::new("ai.dsh.rune", "DSH Rune");
    let _ = rune_notify::register(&identity);
}

pub fn post(pending: &PendingNotification, sound: bool) {
    let notification = rune_notify::Notification::new(pending.id, pending.title.clone())
        .body(pending.body.clone())
        .sound(sound);
    if rune_notify::post(&notification) {
        return;
    }
    let _ = Command::new("notify-send")
        .args([&pending.title, &pending.body])
        .spawn();
    if sound {
        play_sound();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn informational_events_notify_only_while_unfocused() {
        for event in [
            NotifyEvent::TurnComplete,
            NotifyEvent::UserQuestion,
            NotifyEvent::JobSettled { ok: true },
            NotifyEvent::JobSettled { ok: false },
        ] {
            assert!(
                notification_for(event.clone(), WindowFocus::Unfocused).is_some(),
                "{event:?}"
            );
            assert!(
                notification_for(event.clone(), WindowFocus::Focused).is_none(),
                "{event:?}"
            );
        }
    }

    #[test]
    fn action_required_events_notify_at_any_focus() {
        for event in [
            NotifyEvent::TurnFailed,
            NotifyEvent::ApprovalNeeded,
            NotifyEvent::PlanReview,
        ] {
            assert!(
                notification_for(event.clone(), WindowFocus::Focused).is_some(),
                "{event:?}"
            );
            assert!(
                notification_for(event.clone(), WindowFocus::Unfocused).is_some(),
                "{event:?}"
            );
        }
    }

    #[test]
    fn notification_titles_and_ids_are_stable() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let failed = notification_for(
            NotifyEvent::JobSettled { ok: false },
            WindowFocus::Unfocused,
        )
        .expect("job failed");
        assert_eq!(failed.id, "job-failed");
        assert_eq!(failed.title, "Job failed");
        let done = notification_for(NotifyEvent::JobSettled { ok: true }, WindowFocus::Unfocused)
            .expect("job done");
        assert_eq!(done.id, "job-settled");
        crate::i18n::set_locale("");
    }

    #[test]
    fn schedule_delivered_notifies_only_while_unfocused_with_clipped_body() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let event = NotifyEvent::ScheduleDelivered("Check the inbox".to_string());
        assert!(notification_for(event.clone(), WindowFocus::Focused).is_none());
        let pending = notification_for(event, WindowFocus::Unfocused).expect("schedule delivered");
        assert_eq!(pending.id, "schedule-delivered");
        assert_eq!(pending.title, "Scheduled task");
        assert_eq!(pending.body, "Check the inbox");
        let long = notification_for(
            NotifyEvent::ScheduleDelivered("x".repeat(200)),
            WindowFocus::Unfocused,
        )
        .expect("long");
        assert!(long.body.chars().count() <= 121);
        assert!(long.body.ends_with('…'));
        crate::i18n::set_locale("");
    }

    #[test]
    fn sound_plan_prefers_canberra_then_paplay_then_none() {
        assert_eq!(
            sound_plan(true, true).map(|(binary, _)| binary),
            Some("canberra-gtk-play")
        );
        assert_eq!(
            sound_plan(false, true).map(|(binary, _)| binary),
            Some("paplay")
        );
        assert_eq!(sound_plan(false, false), None);
    }
}
