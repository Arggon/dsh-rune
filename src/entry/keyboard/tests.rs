use super::*;

fn entry(name: &str, relative: &str, dir: bool, depth: usize) -> crate::workspace_files::FileEntry {
    crate::workspace_files::FileEntry {
        name: name.to_string(),
        relative: relative.to_string(),
        dir,
        depth,
        bytes: 0,
    }
}

/// Visible rows in display order: folders expanded over their children.
fn tree_files() -> Vec<crate::workspace_files::FileEntry> {
    vec![
        entry("docs", "docs", true, 0),
        entry("a.txt", "docs/a.txt", false, 1),
        entry("b.txt", "docs/b.txt", false, 1),
        entry("root.txt", "root.txt", false, 0),
        entry("src", "src", true, 0),
        entry("main.rs", "src/main.rs", false, 1),
    ]
}

fn tree_app(selected: Option<&str>) -> App {
    let mut app = App::default();
    app.inspector_open = true;
    app.inspector_tab = InspectorTab::Files;
    app.files = tree_files();
    // Seed both folders expanded so the visible rows are tree_files
    // in full, as the pre-collapse tests assumed.
    app.file_tree_expanded = ["docs", "src"].into_iter().map(str::to_string).collect();
    app.selected_file = selected.map(str::to_string);
    app
}

fn collapsed_tree_app(selected: Option<&str>) -> App {
    let mut app = tree_app(selected);
    app.file_tree_expanded.clear();
    app
}

fn plain(app: &mut App, key: rune::Key) -> (bool, rune::Tx) {
    let event = rune::KeyEvent {
        key,
        mods: rune::Mods::default(),
    };
    let mut tx = rune::Tx::default();
    let handled = on_key(app, &event, &mut tx);
    (handled, tx)
}

#[test]
fn tree_step_moves_one_visible_row_and_clamps() {
    let files = tree_files();
    let expanded: std::collections::BTreeSet<String> =
        ["docs", "src"].into_iter().map(str::to_string).collect();
    let visible = crate::workspace_files::visible_entries(&files, &expanded);
    let relatives: Vec<&str> = visible
        .iter()
        .map(|row| row.entry.relative.as_str())
        .collect();
    let target =
        |selected: Option<&str>, step: TreeStep| tree_nav_target(&relatives, selected, step);
    // One press = exactly one visible row, folders included.
    assert_eq!(target(Some("docs"), TreeStep::Down), Some(1));
    assert_eq!(target(Some("docs/a.txt"), TreeStep::Down), Some(2));
    assert_eq!(target(Some("docs/b.txt"), TreeStep::Down), Some(3));
    assert_eq!(target(Some("root.txt"), TreeStep::Down), Some(4));
    assert_eq!(target(Some("src/main.rs"), TreeStep::Down), Some(5));
    assert_eq!(target(Some("root.txt"), TreeStep::Up), Some(2));
    // Boundaries clamp instead of wrapping.
    assert_eq!(target(Some("docs"), TreeStep::Up), Some(0));
    assert_eq!(target(Some("src/main.rs"), TreeStep::Down), Some(5));
    // No selection enters like the focus group does.
    assert_eq!(target(None, TreeStep::Down), Some(0));
    assert_eq!(target(None, TreeStep::Up), Some(5));
    assert_eq!(target(None, TreeStep::PageUp), Some(0));
    assert_eq!(target(None, TreeStep::PageDown), Some(5));
    // Home/End and pages clamp to the ends.
    assert_eq!(target(Some("root.txt"), TreeStep::Home), Some(0));
    assert_eq!(target(Some("root.txt"), TreeStep::End), Some(5));
    assert_eq!(target(Some("docs/a.txt"), TreeStep::PageDown), Some(5));
    assert_eq!(target(Some("src/main.rs"), TreeStep::PageUp), Some(0));
    assert_eq!(tree_nav_target(&[], Some("docs"), TreeStep::Down), None);
}

#[test]
fn discrete_down_selects_one_row_focuses_it_and_repaints_instantly() {
    let mut app = tree_app(Some("docs/a.txt"));
    let (handled, tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs/b.txt"));
    let _ = tx;

    // Landing on a folder selects it and clears any preview.
    let mut app = tree_app(Some("root.txt"));
    app.file_preview = Some(crate::app::FilePreview {
        relative: "root.txt".to_string(),
        text: "root".to_string(),
        truncated: false,
    });
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("src"));
    assert!(
        app.file_preview.is_none(),
        "a folder row carries no preview"
    );

    // At the last row, Down is consumed and selection stays put.
    let mut app = tree_app(Some("src/main.rs"));
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("src/main.rs"));

    // No selection: Down enters at the first row.
    let mut app = tree_app(None);
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
}

#[test]
fn modified_arrows_are_not_tree_steps() {
    let mut app = tree_app(Some("docs/a.txt"));
    let event = rune::KeyEvent {
        key: rune::Key::Down,
        mods: rune::Mods {
            shift: true,
            ..Default::default()
        },
    };
    let mut tx = rune::Tx::default();
    assert!(!on_key(&mut app, &event, &mut tx));
    assert_eq!(app.selected_file.as_deref(), Some("docs/a.txt"));

    // Another inspector tab, a closed inspector, and an overlay all
    // leave the key to their other handlers.
    let mut app = tree_app(Some("docs/a.txt"));
    app.inspector_tab = InspectorTab::Environment;
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(!handled);
    let mut app = tree_app(Some("docs/a.txt"));
    app.inspector_open = false;
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(!handled);
    let mut app = tree_app(Some("docs/a.txt"));
    app.overlay = Overlay::Settings;
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(!handled);
}

fn runtime_with(app: App) -> rune::Runtime<App> {
    let mut rt = rune::Runtime::new(
        app,
        super::super::view,
        (1280.0, 820.0),
        rune::Env::new(true, 1.0),
    );
    rt.on_key = Some(on_key);
    rt.poll = Some(|app: &mut App, time: f64, tx: &mut rune::Tx| app.poll(time, tx));
    rt.frame(0.0);
    rt
}

fn press_key(rt: &mut rune::Runtime<App>, key: rune::Key) {
    rt.key(rune::KeyEvent {
        key,
        mods: rune::Mods::default(),
    });
    rt.frame(0.1);
}

#[test]
fn inspector_tree_arrows_step_one_row_from_a_clicked_row() {
    let mut rt = runtime_with(tree_app(Some("docs/a.txt")));
    rt.try_click("file-1").expect("docs/a.txt row present");
    rt.frame(0.1);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs/a.txt"));
    // One discrete press moves exactly one visible row, focus included.
    press_key(&mut rt, rune::Key::Down);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs/b.txt"));
    assert_eq!(rt.presented_focus_key(), Some("file-2"));
    // Repeated presses keep stepping one row at a time (held-key repeat
    // arrives as repeated presses).
    press_key(&mut rt, rune::Key::Down);
    assert_eq!(rt.state.selected_file.as_deref(), Some("root.txt"));
    assert_eq!(rt.presented_focus_key(), Some("file-3"));
    press_key(&mut rt, rune::Key::Up);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs/b.txt"));
    press_key(&mut rt, rune::Key::End);
    assert_eq!(rt.state.selected_file.as_deref(), Some("src/main.rs"));
    press_key(&mut rt, rune::Key::Home);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    // At the boundary the selection clamps.
    press_key(&mut rt, rune::Key::Up);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
}

#[test]
fn up_down_skip_hidden_children() {
    let mut app = collapsed_tree_app(Some("docs"));
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(
        app.selected_file.as_deref(),
        Some("root.txt"),
        "hidden docs children are skipped"
    );
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("src"));
    let (handled, _tx) = plain(&mut app, rune::Key::Up);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("root.txt"));
    let (handled, _tx) = plain(&mut app, rune::Key::Up);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
    assert!(app.file_tree_expanded.is_empty());
}

#[test]
fn right_on_collapsed_folder_expands_and_keeps_selection() {
    let mut app = collapsed_tree_app(Some("docs"));
    let (handled, _tx) = plain(&mut app, rune::Key::Right);
    assert!(handled);
    assert!(app.file_tree_expanded.contains("docs"));
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
    // The revealed child sits directly beneath the folder.
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs/a.txt"));
}

#[test]
fn right_on_expanded_folder_descends_to_first_child() {
    let mut app = tree_app(Some("docs"));
    let (handled, _tx) = plain(&mut app, rune::Key::Right);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs/a.txt"));
    assert!(
        app.file_tree_expanded.contains("docs"),
        "descending does not collapse"
    );
}

#[test]
fn left_on_expanded_folder_collapses_and_keeps_selection() {
    let mut app = tree_app(Some("docs"));
    let (handled, _tx) = plain(&mut app, rune::Key::Left);
    assert!(handled);
    assert!(!app.file_tree_expanded.contains("docs"));
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
    let (handled, _tx) = plain(&mut app, rune::Key::Down);
    assert!(handled);
    assert_eq!(
        app.selected_file.as_deref(),
        Some("root.txt"),
        "collapsed children are hidden"
    );
}

#[test]
fn left_on_file_ascends_to_parent_folder() {
    let mut app = tree_app(Some("docs/a.txt"));
    let (handled, _tx) = plain(&mut app, rune::Key::Left);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
    assert!(
        app.file_tree_expanded.contains("docs"),
        "ascending does not collapse the parent"
    );
}

#[test]
fn left_on_collapsed_folder_ascends_to_parent_folder() {
    let mut app = collapsed_tree_app(Some("docs/sub"));
    app.files = vec![
        entry("docs", "docs", true, 0),
        entry("sub", "docs/sub", true, 1),
        entry("deep.txt", "docs/sub/deep.txt", false, 2),
        entry("a.txt", "docs/a.txt", false, 1),
    ];
    app.file_tree_expanded = ["docs"].into_iter().map(str::to_string).collect();
    let (handled, _tx) = plain(&mut app, rune::Key::Left);
    assert!(handled);
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
    assert_eq!(
        app.file_tree_expanded,
        ["docs"]
            .into_iter()
            .map(str::to_string)
            .collect::<std::collections::BTreeSet<String>>()
    );
}

#[test]
fn collapsing_ancestor_of_selected_file_moves_selection_to_folder() {
    let mut app = tree_app(Some("docs/a.txt"));
    app.file_preview = Some(crate::app::FilePreview {
        relative: "docs/a.txt".to_string(),
        text: "a".to_string(),
        truncated: false,
    });
    app.toggle_file_folder("docs");
    assert!(!app.file_tree_expanded.contains("docs"));
    assert_eq!(app.selected_file.as_deref(), Some("docs"));
    assert!(
        app.file_preview.is_none(),
        "the folder row carries no preview"
    );
}

#[test]
fn clicking_folder_toggles_expansion_and_selects_it() {
    let mut rt = runtime_with(collapsed_tree_app(None));
    rt.try_click("file-0").expect("docs folder row present");
    rt.frame(0.1);
    assert!(
        rt.state.file_tree_expanded.contains("docs"),
        "first click expands"
    );
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    rt.try_click("file-0").expect("docs folder row still first");
    rt.frame(0.1);
    assert!(
        !rt.state.file_tree_expanded.contains("docs"),
        "second click collapses"
    );
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
}

#[test]
fn left_right_arrows_expand_descend_ascend_and_collapse_from_a_clicked_row() {
    let mut rt = runtime_with(collapsed_tree_app(Some("root.txt")));
    // Visible rows collapsed: docs file-0, root.txt file-1, src file-2.
    rt.try_click("file-1").expect("root.txt row present");
    rt.frame(0.1);
    assert_eq!(rt.state.selected_file.as_deref(), Some("root.txt"));
    // Arrow-landing on the folder sole selects it; expansion is
    // unchanged until Right.
    press_key(&mut rt, rune::Key::Up);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    assert!(
        rt.state.file_tree_expanded.is_empty(),
        "arrow landing must not toggle"
    );
    press_key(&mut rt, rune::Key::Right);
    assert!(rt.state.file_tree_expanded.contains("docs"));
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    assert_eq!(rt.presented_focus_key(), Some("file-0"));
    press_key(&mut rt, rune::Key::Right);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs/a.txt"));
    assert_eq!(rt.presented_focus_key(), Some("file-1"));
    press_key(&mut rt, rune::Key::Left);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    assert_eq!(rt.presented_focus_key(), Some("file-0"));
    assert!(rt.state.file_tree_expanded.contains("docs"));
    press_key(&mut rt, rune::Key::Left);
    assert!(!rt.state.file_tree_expanded.contains("docs"));
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    press_key(&mut rt, rune::Key::Down);
    assert_eq!(
        rt.state.selected_file.as_deref(),
        Some("root.txt"),
        "collapsed children stay hidden"
    );
}

#[test]
fn composer_arrows_keep_the_caret_and_do_not_move_the_tree() {
    let mut app = tree_app(Some("docs/a.txt"));
    app.draft = rune::TextEdit::new("one\ntwo");
    let mut rt = runtime_with(app);
    rt.try_click("composer").expect("composer present");
    rt.frame(0.1);
    assert_eq!(rt.presented_focus_key(), Some("composer"));
    press_key(&mut rt, rune::Key::Down);
    assert_eq!(
        rt.state.selected_file.as_deref(),
        Some("docs/a.txt"),
        "the caret owns arrows in a text field"
    );
    press_key(&mut rt, rune::Key::Right);
    assert_eq!(
        rt.state.selected_file.as_deref(),
        Some("docs/a.txt"),
        "the caret owns Left/Right in a text field"
    );
    assert_eq!(rt.presented_focus_key(), Some("composer"));
    press_key(&mut rt, rune::Key::Left);
    assert_eq!(rt.state.selected_file.as_deref(), Some("docs/a.txt"));
    assert_eq!(rt.presented_focus_key(), Some("composer"));
    assert_eq!(rt.presented_focus_key(), Some("composer"));
    assert_eq!(rt.state.draft.text, "one\ntwo");
}

#[test]
fn escape_closes_sidebar_and_focuses_toggle() {
    let mut app = App::default();
    app.sidebar_open = true;
    app.view = View::Session;
    app.inspector_open = false;
    let mut rt = runtime_with(app);
    press_key(&mut rt, rune::Key::Escape);
    assert!(!rt.state.sidebar_open, "escape closes the sidebar layer");
    assert_eq!(rt.presented_focus_key(), Some("toggle-sidebar"));
}

#[test]
fn escape_with_permission_menu_open_leaves_sidebar_open() {
    let mut app = App::default();
    app.sidebar_open = true;
    app.view = View::Session;
    app.overlay = Overlay::PermissionMenu;
    let (handled, _tx) = plain(&mut app, rune::Key::Escape);
    assert!(handled, "the permission branch handles escape");
    assert!(matches!(app.overlay, Overlay::None));
    assert!(app.sidebar_open, "the higher layer wins; the sidebar stays");
}

#[test]
fn escape_with_sidebar_closed_is_not_handled() {
    let mut app = App::default();
    app.sidebar_open = false;
    app.view = View::Session;
    app.inspector_open = false;
    let (handled, _tx) = plain(&mut app, rune::Key::Escape);
    assert!(!handled);
    assert!(!app.sidebar_open);
}

#[test]
fn escape_closes_inspector_before_sidebar() {
    let mut app = App::default();
    app.sidebar_open = true;
    app.view = View::Session;
    app.inspector_open = true;
    let (handled, _tx) = plain(&mut app, rune::Key::Escape);
    assert!(handled);
    assert!(!app.inspector_open);
    assert!(app.sidebar_open, "one escape closes one layer");
}

#[test]
fn escape_in_composer_does_not_close_sidebar() {
    let mut app = App::default();
    app.sidebar_open = true;
    app.view = View::Session;
    app.inspector_open = false;
    let mut rt = runtime_with(app);
    rt.try_click("composer").expect("composer present");
    rt.frame(0.1);
    assert_eq!(rt.presented_focus_key(), Some("composer"));
    press_key(&mut rt, rune::Key::Escape);
    assert!(
        rt.state.sidebar_open,
        "the focused field keeps its own escape"
    );
}

fn command(app: &mut App, key: rune::Key, shift: bool) -> (bool, rune::Tx) {
    let event = rune::KeyEvent {
        key,
        mods: rune::Mods {
            cmd: true,
            shift,
            ..Default::default()
        },
    };
    let mut tx = rune::Tx::default();
    let handled = on_key(app, &event, &mut tx);
    (handled, tx)
}

fn dock_app_with_split() -> App {
    use crate::ui::dock_surface as dock;
    let mut app = App::default();
    let layout = dock::seed_inspector_layout(app.inspector_tab);
    let session_id = app.session.id.clone();
    let ops = dock::split_pane_batch(&layout, &layout.active_pane_id.clone()).expect("split");
    dock::apply_recorded(&mut app.session_state, &session_id, &layout, &ops).expect("record");
    app
}

#[test]
fn ctrl_z_undoes_and_ctrl_shift_z_redoes_the_dock_layout() {
    let mut app = dock_app_with_split();
    let session_id = app.session.id.clone();
    let split = app.session_state.dock_by_session[&session_id].clone();
    assert_eq!(crate::dockkit::dock_pane_ids(&split).unwrap().len(), 2);
    let (handled, _tx) = command(&mut app, rune::Key::Command('z'), false);
    assert!(handled, "Ctrl+Z steps the dock history");
    let undone = app.session_state.dock_by_session[&session_id].clone();
    assert_eq!(
        crate::dockkit::dock_pane_ids(&undone).unwrap().len(),
        1,
        "undo returns to the single seeded pane"
    );
    let (handled, _tx) = command(&mut app, rune::Key::Command('z'), true);
    assert!(handled, "Ctrl+Shift+Z steps forward");
    assert_eq!(
        app.session_state.dock_by_session[&session_id], split,
        "redo restores the recorded split"
    );
}

#[test]
fn dock_undo_redo_on_empty_history_are_not_handled() {
    let mut app = App::default();
    let (handled, _tx) = command(&mut app, rune::Key::Command('z'), false);
    assert!(!handled, "empty undo stack leaves the key alone");
    let (handled, _tx) = command(&mut app, rune::Key::Command('z'), true);
    assert!(!handled, "empty redo stack leaves the key alone");
}
