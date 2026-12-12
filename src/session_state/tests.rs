use super::*;

#[test]
fn unread_compares_log_time_with_the_last_read_mark() {
    let mut state = SessionState::default();
    assert!(state.is_unread("session-a", 10));
    state.read_at.insert("session-a".into(), 10);
    assert!(!state.is_unread("session-a", 10));
    assert!(!state.is_unread("session-a", 9));
    assert!(state.is_unread("session-a", 11));
}

#[test]
fn host_records_overlay_manual_mark_and_read_through() {
    let mut state = SessionState::default();
    state.manual_unread.insert("session-a".to_string());
    state.apply_host_read_records(
        &[
            HostReadRecord {
                session_id: "session-a".to_string(),
                completed_turn: 3,
                read_turn: 3,
                manual_unread: false,
            },
            HostReadRecord {
                session_id: "session-b".to_string(),
                completed_turn: 2,
                read_turn: 1,
                manual_unread: true,
            },
            HostReadRecord {
                session_id: "session-c".to_string(),
                completed_turn: 0,
                read_turn: 0,
                manual_unread: false,
            },
        ],
        &|id| if id == "session-a" { 42 } else { 0 },
    );
    assert!(
        !state.manual_unread.contains("session-a"),
        "host read clears the local manual mark"
    );
    assert!(
        !state.is_unread("session-a", 42),
        "read-through advances the local read time"
    );
    assert!(
        state.manual_unread.contains("session-b"),
        "host manual unread lands locally"
    );
    assert_eq!(
        state.read_at.get("session-c"),
        None,
        "no completed turn advances nothing"
    );
}

#[test]
fn manual_unread_overrides_the_read_mark_until_read_again() {
    let mut state = SessionState::default();
    state.read_at.insert("session-a".into(), 10);
    assert!(state.toggle_manual_unread("session-a"));
    assert!(state.is_unread("session-a", 10));
    assert!(state.is_unread("session-a", 0));
    state.mark_read("session-a", 10);
    assert!(!state.is_unread("session-a", 10));
    state.toggle_manual_unread("session-a");
    assert_eq!(state.manual_unread.len(), 1);
}

#[test]
fn row_dot_prefers_failed_then_running_then_unread() {
    use crate::model::RunStatus;
    assert_eq!(row_dot(RunStatus::Failed, true), RowDot::Failed);
    assert_eq!(row_dot(RunStatus::Running, true), RowDot::Running);
    assert_eq!(row_dot(RunStatus::Starting, true), RowDot::Running);
    assert_eq!(row_dot(RunStatus::Idle, true), RowDot::Unread);
    assert_eq!(row_dot(RunStatus::Idle, false), RowDot::None);
}

#[test]
fn font_roles_clamp_to_web_ranges_and_cycle_families() {
    let mut state = SessionState::default();
    assert_eq!(state.font_size(FontRole::Text), 14.0);
    assert_eq!(state.font_size(FontRole::Code), 13.0);
    assert_eq!(state.font_size(FontRole::Terminal), 10.5);
    state.font_code_size = 99.0;
    assert_eq!(state.font_size(FontRole::Code), 16.0);
    state.bump_font_size(FontRole::Code, 1.0);
    assert_eq!(state.font_code_size, 16.0);
    state.bump_font_size(FontRole::Text, -100.0);
    assert_eq!(state.font_size(FontRole::Text), 10.0);
    assert_eq!(state.font_family_label(FontRole::Terminal), "Default");
    state.cycle_font_family(FontRole::Terminal);
    assert_eq!(state.font_family(FontRole::Terminal), "sans");
    for _ in 0..FONT_FAMILY_CHOICES.len() - 1 {
        state.cycle_font_family(FontRole::Terminal);
    }
    assert_eq!(state.font_family(FontRole::Terminal), "");
    // Persisted bumps above wrote the real state file; restore defaults.
    state.font_text_size = FontRole::Text.default_size();
    state.font_code_size = FontRole::Code.default_size();
    state.font_terminal_size = FontRole::Terminal.default_size();
    state.font_text_family.clear();
    state.font_code_family.clear();
    state.font_terminal_family.clear();
    state.save();
}

#[test]
fn state_without_font_fields_loads_role_defaults() {
    let state: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
    assert_eq!(state.font_text_size, 14.0);
    assert_eq!(state.font_code_size, 13.0);
    assert_eq!(state.font_terminal_size, 10.5);
    assert!(state.font_text_family.is_empty());
}

#[test]
fn language_round_trips_and_absent_field_means_detect() {
    let mut state = SessionState::default();
    assert_eq!(state.language, None);
    state.language = Some("zh".into());
    let text = serde_json::to_string(&state).expect("serialize");
    let loaded: SessionState = serde_json::from_str(&text).expect("round trip");
    assert_eq!(loaded.language.as_deref(), Some("zh"));
    let legacy: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
    assert_eq!(legacy.language, None);
}

#[test]
fn state_without_manual_unread_field_still_loads() {
    let state: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
    assert!(state.manual_unread.is_empty());
    assert!(state.pinned.contains("s"));
}

#[test]
fn legacy_state_without_model_picker_fields_loads_defaults() {
    let state: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
    assert!(state.model_favorites.is_empty());
    assert!(state.model_recents.is_empty());
    assert!(state.model_hidden.is_empty());
    assert!(state.model_reasoning.is_empty());
}

#[test]
fn model_picker_state_survives_a_temp_file_round_trip() {
    let mut state = SessionState::default();
    let favorite = crate::model_picker::model_key("deepseek-official", "deepseek-v4-pro");
    let recent = crate::model_picker::model_key("acme", "acme-fast");
    state.model_favorites.insert(favorite.clone());
    state.model_recents = vec![recent.clone(), favorite.clone()];
    state.model_hidden.insert(recent.clone());
    state
        .model_reasoning
        .insert(favorite.clone(), "high".into());
    let path = std::env::temp_dir().join(format!(
        "dsh-rune-session-state-{}.json",
        std::process::id()
    ));
    std::fs::write(&path, serde_json::to_string_pretty(&state).unwrap()).unwrap();
    let loaded: SessionState =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(loaded.model_favorites.contains(&favorite));
    assert_eq!(loaded.model_recents, vec![recent, favorite.clone()]);
    assert!(!loaded.model_hidden.is_empty());
    assert_eq!(
        loaded.model_reasoning_level(&favorite),
        Some("high".to_string())
    );
}

#[test]
fn model_picker_methods_toggle_record_and_normalize() {
    let mut state = SessionState::default();
    let key = crate::model_picker::model_key("deepseek-official", "deepseek-flash");
    assert!(state.toggle_model_favorite(&key));
    assert!(!state.toggle_model_favorite(&key));
    state.record_model_recent(&key);
    state.record_model_recent(&key);
    assert_eq!(
        state.model_recents,
        vec![key.clone()],
        "recents dedup on record"
    );
    assert!(state.toggle_model_hidden(&key));
    state.set_model_reasoning(&key, "off");
    assert_eq!(
        state.model_reasoning_level(&key),
        Some("default".to_string())
    );
    state.set_model_reasoning(&key, "MAX");
    assert_eq!(state.model_reasoning_level(&key), Some("max".to_string()));
    // Methods above persisted to the real state file; restore defaults.
    state.model_favorites.clear();
    state.model_recents.clear();
    state.model_hidden.clear();
    state.model_reasoning.clear();
    state.save();
}

#[test]
fn dock_layout_round_trips_and_legacy_state_loads_without_it() {
    let mut state = SessionState::default();
    assert!(state.dock_by_session.is_empty());
    assert_eq!(state.sidebar_width(), crate::theme::SIDEBAR_W);
    let layout = crate::ui::dock_surface::seed_inspector_layout(crate::app::InspectorTab::Files);
    state
        .dock_by_session
        .insert("session-a".to_string(), layout.clone());
    state.sidebar_width = Some(300.0);
    let text = serde_json::to_string(&state).expect("serialize");
    let loaded: SessionState = serde_json::from_str(&text).expect("round trip");
    assert_eq!(
        loaded.dock_by_session.get("session-a"),
        Some(&layout),
        "real dock layout survives the state file"
    );
    assert_eq!(loaded.sidebar_width(), 300.0);
    let legacy: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
    assert!(legacy.dock_by_session.is_empty());
    assert_eq!(legacy.sidebar_width, None);
}

#[test]
fn invalid_dock_entry_is_dropped_by_validation_not_the_loader() {
    let mut state = SessionState::default();
    let mut broken =
        crate::ui::dock_surface::seed_inspector_layout(crate::app::InspectorTab::Files);
    broken.active_pane_id = crate::dockkit::PaneId("pane404".into());
    state.dock_by_session.insert("bad".to_string(), broken);
    let good = crate::ui::dock_surface::seed_inspector_layout(crate::app::InspectorTab::Files);
    state.dock_by_session.insert("good".to_string(), good);
    crate::ui::dock_surface::sanitized_dock_by_session(&mut state.dock_by_session);
    assert!(!state.dock_by_session.contains_key("bad"));
    assert!(state.dock_by_session.contains_key("good"));
}

#[test]
fn draft_quotes_round_trip_and_legacy_state_loads_without_them() {
    let mut state = SessionState::default();
    assert!(state.draft_quotes.is_empty());
    let quote = crate::model::DraftQuote {
        offset: 3,
        length: 7,
        text: "one\ntwo".into(),
        summary: None,
    };
    state
        .draft_quotes
        .insert("session-a".into(), vec![quote.clone()]);
    let text = serde_json::to_string(&state).expect("serialize");
    let loaded: SessionState = serde_json::from_str(&text).expect("round trip");
    assert_eq!(
        loaded.draft_quotes.get("session-a"),
        Some(&vec![quote]),
        "quote spans survive the state file"
    );
    let legacy: SessionState =
        serde_json::from_str("{\"drafts\":{\"session-a\":\"> one\"}}").expect("legacy");
    assert!(legacy.draft_quotes.is_empty());
    assert_eq!(
        legacy.drafts.get("session-a").map(String::as_str),
        Some("> one")
    );
}

#[test]
fn mic_device_id_defaults_to_system_default_and_roundtrips() {
    let mut state = SessionState::default();
    assert_eq!(state.mic_device_id, None, "None is the system default");
    state.mic_device_id = Some("mic-usb".to_string());
    let text = serde_json::to_string(&state).expect("serialize");
    let back: SessionState = serde_json::from_str(&text).expect("parse");
    assert_eq!(back.mic_device_id.as_deref(), Some("mic-usb"));
    // A state file written before the field existed loads as default.
    let legacy: SessionState = serde_json::from_str(r#"{}"#).expect("legacy parse");
    assert_eq!(legacy.mic_device_id, None);
}

#[test]
fn removed_worktree_records_dedup_cap_and_forget() {
    let mut state = SessionState::default();
    let rec = |n: usize| RemovedWorktree {
        path: PathBuf::from(format!("/repo/.agents/worktrees/w{n}")),
        branch: format!("w{n}"),
        head: format!("head{n}"),
        repo_root: PathBuf::from("/repo"),
    };
    for n in 0..25 {
        state.record_removed_worktree(rec(n));
    }
    assert_eq!(state.removed_worktrees.len(), MAX_REMOVED_WORKTREES);
    assert_eq!(state.removed_worktrees[0].branch, "w5");
    assert_eq!(state.removed_worktrees.last().unwrap().head, "head24");
    // Dedup by path: re-recording moves it to the newest slot.
    state.record_removed_worktree(rec(10));
    assert_eq!(state.removed_worktrees.len(), MAX_REMOVED_WORKTREES);
    assert_eq!(state.removed_worktrees.last().unwrap().branch, "w10");
    state.forget_removed_worktree(&rec(10).path);
    assert_eq!(state.removed_worktrees.len(), MAX_REMOVED_WORKTREES - 1);
    // Legacy JSON without the field loads empty.
    let legacy: SessionState = serde_json::from_str("{}").expect("legacy");
    assert!(legacy.removed_worktrees.is_empty());
    let text = serde_json::to_string(&state).expect("ser");
    let back: SessionState = serde_json::from_str(&text).expect("de");
    assert_eq!(back.removed_worktrees.len(), MAX_REMOVED_WORKTREES - 1);
}
