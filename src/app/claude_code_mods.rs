//! Claude Code mods band: live snapshot state above the composer.
//!
//! Transport is `Plan::Stream` (`claudeCodeMods/watchBand`): snapshots
//! arrive as successive `Event::Response`s under the watch request id and
//! cancellation reuses the `readAloud/cancel` intercept (`claude_code_mods`
//! watch ids cancel through the same generic stream-cancel path in
//! `backend/dispatch.rs`). The host ships the namespace only via a
//! source-overlay patch, in no shipped profile, so an absent namespace
//! surfaces as a typed stream error and the band stays hidden (no retry).
//!
//! Wire shapes pinned from source: `claudeCodeMods/pressBand` unary
//! `{agentId, generation, actionId}` -> `SurfaceSnapshot`; `watchBand`
//! stream `{agentId}` -> `SurfaceSnapshot{generation, tree}` where
//! `agentId` is the `SessionId`
//! (`packages/experimental/claude-code-mods/lib/typert.remote-client.d.ts:13-14`,
//! `src/types.ts:117-135`). `generation` increases per redraw; a press
//! names the generation it saw, and stale generations are refused
//! client-side (the fold keeps the latest snapshot only).

use rune::Tx;
use serde_json::Value;

use super::App;

/// One serialized element of a band tree (`SerializedElement`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BandNode {
    /// A run of text.
    Text(String),
    /// `Box` container: row/column layout with optional padding, gap, border.
    Box {
        /// True for `flexDirection: "row"`, column otherwise.
        row: bool,
        /// Horizontal padding in points (host unit x4), when carried.
        padding_x: Option<f32>,
        /// Vertical padding in points (host unit x4), when carried.
        padding_y: Option<f32>,
        /// Gap between children in points (host unit x4), when carried.
        gap: Option<f32>,
        /// Bordered when the prop is present and not `false`.
        bordered: bool,
        /// Border color name matched against the theme palette.
        border_color: Option<String>,
        /// Child nodes.
        children: Vec<BandNode>,
    },
    /// `Text` element: styled run whose children carry the content.
    Styled {
        /// Color name (`color` prop) matched against the theme palette.
        color: Option<String>,
        /// Bold flag (`bold` prop).
        bold: bool,
        /// Dim flag (`dimColor` prop).
        dim: bool,
        /// Italic flag (`italic` prop).
        italic: bool,
        /// Underline flag (`underline` prop).
        underline: bool,
        /// Child nodes (strings and nested elements).
        children: Vec<BandNode>,
    },
    /// `Button` element: drawn, pressable only with an `actionId`.
    Button {
        /// Button label (`label` prop).
        label: String,
        /// Hotkey hint (`hotkey` prop), drawn as a suffix hint.
        hotkey: Option<String>,
        /// Disabled flag (`disabled` prop).
        disabled: bool,
        /// Host-held callback id; `None` means drawn but never pressable.
        action_id: Option<String>,
    },
}

/// The current band snapshot for the active session.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct BandState {
    /// Session the snapshot belongs to; folds for another session drop.
    pub session_id: String,
    /// Latest generation seen (monotonic; stale folds are dropped).
    pub generation: Option<u64>,
    /// Parsed tree, or `None` when the band is hidden (no snapshot, null
    /// tree, or an absent namespace).
    pub tree: Option<Vec<BandNode>>,
    /// True once the namespace errored: the watch never reopens this session.
    pub unavailable: bool,
    /// In-flight watch stream request id.
    pub watch_request: Option<u64>,
    /// In-flight press request id and the action being pressed.
    pub press_request: Option<u64>,
    /// Pending-press generation/action for stale-press refusal.
    pub press_pending: Option<(u64, String)>,
    /// Set when a press named a stale generation (shown in the band).
    pub stale_notice: bool,
    /// Set when a press failed on the host (shown in the band).
    pub press_error: Option<String>,
}

impl BandState {
    /// Whether the band renders: a tree is present and the namespace lives.
    pub(crate) fn visible(&self) -> bool {
        !self.unavailable && self.tree.is_some()
    }

    /// Fold one snapshot value. Returns `true` when the visible state
    /// changed. Stale generations (older than the latest kept) drop; equal
    /// generations replace (a press response may redraw the same number).
    fn fold_snapshot(&mut self, session_id: &str, value: &Value) -> bool {
        let generation = value.get("generation").and_then(Value::as_u64);
        if let (Some(seen), Some(kept)) = (generation, self.generation)
            && seen < kept
        {
            return false;
        }
        let tree = parse_band_tree(value);
        let changed = self.session_id != session_id
            || self.generation != generation
            || self.tree != tree
            || self.unavailable;
        self.session_id = session_id.to_string();
        self.generation = generation;
        self.tree = tree;
        self.unavailable = false;
        changed
    }

    /// Test seam: fold one snapshot for `session_id` (production folds ride
    /// the watch/press response path).
    #[cfg(test)]
    pub(crate) fn fold_for_test(&mut self, session_id: &str, value: &Value) -> bool {
        self.fold_snapshot(session_id, value)
    }

    /// Mark the namespace unavailable: hide the band, drop the watch,
    /// never retry for this session.
    fn mark_unavailable(&mut self) {
        self.unavailable = true;
        self.tree = None;
        self.watch_request = None;
    }
}

/// Parse a `SurfaceSnapshot` tree. `tree: null` (or a missing/non-array
/// tree) yields `None` (band hidden). Unknown node types and non-scalar
/// props are tolerated: unknown elements degrade to their children text
/// shape, unknown props are ignored.
pub(crate) fn parse_band_tree(value: &Value) -> Option<Vec<BandNode>> {
    let rows = value.get("tree")?.as_array()?;
    Some(rows.iter().filter_map(parse_band_node).collect())
}

fn parse_band_node(node: &Value) -> Option<BandNode> {
    if let Some(text) = node.as_str() {
        return Some(BandNode::Text(text.to_string()));
    }
    let object = node.as_object()?;
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let props = object.get("props").and_then(Value::as_object);
    let prop_str = |key: &str| {
        props
            .and_then(|props| props.get(key))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let prop_bool = |key: &str| {
        props
            .and_then(|props| props.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    let prop_unit = |key: &str| {
        props
            .and_then(|props| props.get(key))
            .and_then(Value::as_u64)
            .map(|units| units as f32 * 4.0)
    };
    let children: Vec<BandNode> = object
        .get("children")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(parse_band_node).collect())
        .unwrap_or_default();
    match kind {
        "Button" => Some(BandNode::Button {
            label: prop_str("label").unwrap_or_default(),
            hotkey: prop_str("hotkey"),
            disabled: prop_bool("disabled"),
            action_id: object
                .get("actionId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(str::to_string),
        }),
        "Text" => Some(BandNode::Styled {
            color: prop_str("color"),
            bold: prop_bool("bold"),
            dim: prop_bool("dimColor"),
            italic: prop_bool("italic"),
            underline: prop_bool("underline"),
            children,
        }),
        "Box" => Some(BandNode::Box {
            row: prop_str("flexDirection").as_deref() == Some("row"),
            padding_x: prop_unit("paddingX").or_else(|| prop_unit("padding")),
            padding_y: prop_unit("paddingY").or_else(|| prop_unit("padding")),
            gap: prop_unit("gap"),
            bordered: props
                .and_then(|props| props.get("border"))
                .is_some_and(|border| *border != Value::Bool(false)),
            border_color: prop_str("borderColor"),
            children,
        }),
        // Unknown element: keep its children so text still draws.
        _ if !children.is_empty() => Some(BandNode::Box {
            row: false,
            padding_x: None,
            padding_y: None,
            gap: None,
            bordered: false,
            border_color: None,
            children,
        }),
        _ => None,
    }
}

/// The plain text a node draws (host `textOf`): strings verbatim, Button
/// labels, children joined in order. Used by render tests and goldens.
#[cfg(test)]
pub(crate) fn band_text(nodes: &[BandNode]) -> String {
    nodes.iter().map(node_text).collect()
}

#[cfg(test)]
fn node_text(node: &BandNode) -> String {
    match node {
        BandNode::Text(text) => text.clone(),
        BandNode::Button { label, .. } => label.clone(),
        BandNode::Box { children, .. } | BandNode::Styled { children, .. } => {
            children.iter().map(node_text).collect()
        }
    }
}

impl App {
    /// Open the mods watch for the active session (idempotent). Refuses
    /// locally without a bridge, an empty session id, or an already-open
    /// or unavailable watch, so a profile without the namespace never
    /// spams opens.
    pub(crate) fn open_band_watch(&mut self, tx: &mut Tx) {
        if self.band.watch_request.is_some() || self.band.unavailable {
            return;
        }
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.band.session_id != session_id {
            self.band.session_id = session_id.clone();
            self.band.generation = None;
            self.band.tree = None;
            self.band.unavailable = false;
        }
        self.band.watch_request = Some(bridge.claude_code_mods_watch_band(&session_id));
        tx.instant();
    }

    /// Cancel the open watch and clear band state (session switch/close).
    /// The cancel rides the generic stream-cancel shim; the pending cancel
    /// id is kept so its own ack folds silently instead of surfacing.
    pub(crate) fn close_band_watch(&mut self, tx: &mut Tx) {
        if let Some(id) = self.band.watch_request.take()
            && let Some(bridge) = &self.bridge
        {
            self.band_cancel_request = Some(bridge.read_aloud_cancel(id));
        }
        self.band = BandState {
            session_id: self.session.id.clone(),
            ..BandState::default()
        };
        tx.instant();
    }

    /// Press one button of the current snapshot. Refused client-side when
    /// the named generation is stale (the fold kept a newer snapshot) or
    /// the button carries no action id; the stale refusal shows the Web
    /// `press.stale` notice copy in the band.
    pub(crate) fn press_band_button(&mut self, action_id: &str, tx: &mut Tx) {
        let Some(generation) = self.band.generation else {
            return;
        };
        if action_id.is_empty() || self.band.press_request.is_some() {
            return;
        }
        // The press names the currently kept generation; a stale notice is
        // display-only and never blocks a fresh press.
        let session_id = self.session.id.clone();
        if session_id.is_empty() || session_id != self.band.session_id {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.band.press_pending = Some((generation, action_id.to_string()));
        self.band.press_error = None;
        self.band.stale_notice = false;
        self.band.press_request =
            Some(bridge.claude_code_mods_press_band(&session_id, generation, action_id));
        tx.instant();
    }

    /// Whether a press naming `generation` is stale against the kept
    /// snapshot (pure gate, pinned by tests).
    pub(crate) fn band_press_is_stale(&self, generation: u64) -> bool {
        self.band.generation.is_some_and(|kept| generation < kept)
    }

    /// Fold one watch/press/cancel response. Watch items are snapshots;
    /// `{streamEnded: true}` (host half-close) clears the watch id without
    /// hiding a drawn band; any stream error hides the band permanently
    /// for this session (no retry spam). Press results replace the current
    /// snapshot. Unknown ids pass through untouched to later handlers.
    pub(crate) fn fold_band_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.band_cancel_request {
            self.band_cancel_request = None;
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.band.watch_request {
            match result {
                Ok(value) => {
                    if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                        self.band.watch_request = None;
                    } else {
                        let session_id = self.session.id.clone();
                        self.band.fold_snapshot(&session_id, &value);
                    }
                }
                Err(_) => {
                    self.band.mark_unavailable();
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.band.press_request {
            self.band.press_request = None;
            let pending = self.band.press_pending.take();
            match result {
                Ok(value) => {
                    let session_id = self.session.id.clone();
                    if pending.is_some_and(|(seen, _)| self.band_press_is_stale(seen)) {
                        self.band.stale_notice = true;
                    } else {
                        self.band.fold_snapshot(&session_id, &value);
                    }
                }
                Err(error) => {
                    self.band.press_error = Some(error.to_string());
                }
            }
            tx.instant();
            return Ok(());
        }
        Err(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct RecordingBackend {
        sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>,
    }

    impl crate::runtime::backend::Backend for RecordingBackend {
        fn dispatch(&self, id: u64, method: &str, params: Value) {
            self.sent
                .lock()
                .expect("recording lock")
                .push((id, method.to_string(), params));
        }

        fn respond(&self, _id: crate::runtime::RpcId, _result: Value) {}
        fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}
        fn shutdown(&self, _id: u64) {}
    }

    type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

    fn app_with_recording_bridge() -> (App, SentFrames) {
        let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let backend = RecordingBackend { sent: sent.clone() };
        let (_tx, rx) = std::sync::mpsc::channel();
        let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
        let mut app = App {
            bridge: Some(bridge),
            ..Default::default()
        };
        app.session.id = "s1".to_string();
        (app, sent)
    }

    fn sent_methods(sent: &SentFrames) -> Vec<String> {
        sent.lock()
            .expect("recording lock")
            .iter()
            .map(|(_, method, _)| method.clone())
            .collect()
    }

    fn nested_fixture() -> Value {
        json!({
            "generation": 7,
            "tree": [
                { "type": "Box",
                  "props": { "flexDirection": "row", "gap": 2, "paddingX": 1 },
                  "children": [
                      { "type": "Text", "props": { "color": "yellow", "bold": true },
                        "children": ["hi ", { "type": "Text", "props": { "dimColor": true }, "children": ["there"] }] },
                      { "type": "Button", "props": { "label": "Go", "hotkey": "g" }, "children": [], "actionId": "a1" },
                      " tail"
                  ] }
            ]
        })
    }

    #[test]
    fn null_tree_hides_the_band() {
        let mut state = BandState::default();
        assert!(state.fold_snapshot("s1", &json!({ "generation": 1, "tree": null })));
        assert!(!state.visible());
        assert_eq!(state.tree, None, "null tree stores no rows");
        // No tree field at all also hides.
        let mut state = BandState::default();
        state.fold_snapshot("s1", &json!({ "generation": 1 }));
        assert!(!state.visible());
    }

    #[test]
    fn nested_box_text_button_parse_golden() {
        let tree = parse_band_tree(&nested_fixture()).expect("tree");
        assert_eq!(band_text(&tree), "hi thereGo tail");
        let BandNode::Box {
            row,
            gap,
            padding_x,
            children,
            ..
        } = &tree[0]
        else {
            panic!("expected Box root");
        };
        assert!(*row);
        assert_eq!(*gap, Some(8.0));
        assert_eq!(*padding_x, Some(4.0));
        assert!(matches!(
            &children[0],
            BandNode::Styled { color: Some(c), bold: true, .. } if c == "yellow"
        ));
        assert!(matches!(
            &children[1],
            BandNode::Button { label, hotkey: Some(h), disabled: false, action_id: Some(a) }
                if label == "Go" && h == "g" && a == "a1"
        ));
        assert!(matches!(&children[2], BandNode::Text(t) if t == " tail"));
    }

    #[test]
    fn unknown_node_type_tolerated_and_unknown_props_ignored() {
        let value = json!({
            "generation": 2,
            "tree": [
                { "type": "Sparkle", "props": { "wobble": 3 },
                  "children": ["kept"] },
                { "type": "Text", "props": { "mystery": true }, "children": ["x"] },
                { "type": "Button", "props": { "label": "NoAction" }, "children": [] },
            ]
        });
        let tree = parse_band_tree(&value).expect("tree");
        assert_eq!(band_text(&tree), "keptxNoAction");
        assert!(matches!(
            &tree[2],
            BandNode::Button {
                action_id: None,
                ..
            }
        ));
    }

    #[test]
    fn stale_generation_folds_drop_and_press_gate_refuses() {
        let mut state = BandState::default();
        state.fold_snapshot("s1", &nested_fixture());
        assert_eq!(state.generation, Some(7));
        // Older generation drops silently.
        assert!(!state.fold_snapshot("s1", &json!({ "generation": 3, "tree": ["old"] })));
        assert_eq!(state.generation, Some(7));
        // Equal generation replaces (press redraw).
        assert!(state.fold_snapshot("s1", &json!({ "generation": 7, "tree": ["fresh"] })));
        assert_eq!(band_text(state.tree.as_ref().expect("tree")), "fresh");
        // App-level gate: a press naming generation 3 is stale.
        let mut app = App::default();
        app.session.id = "s1".to_string();
        app.band.fold_snapshot("s1", &nested_fixture());
        assert!(app.band_press_is_stale(3));
        assert!(!app.band_press_is_stale(7));
        assert!(!app.band_press_is_stale(8));
    }

    #[test]
    fn watch_open_fold_press_and_cancel_lifecycle() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.open_band_watch(&mut tx);
        assert_eq!(sent_methods(&sent), ["claudeCodeMods/watchBand"]);
        assert_eq!(
            sent.lock().expect("recording lock")[0].2,
            json!({ "agentId": "s1" })
        );
        // Second open is a no-op (one watch per session).
        app.open_band_watch(&mut tx);
        assert_eq!(sent_methods(&sent).len(), 1);
        let watch_id = app.band.watch_request.expect("watch id");
        app.handle_response_host(watch_id, Ok(nested_fixture()), &mut tx)
            .expect("handled");
        assert!(app.band.visible());
        assert_eq!(app.band.generation, Some(7));
        // Press current generation: unary pressBand, response replaces.
        app.press_band_button("a1", &mut tx);
        assert_eq!(
            sent_methods(&sent).last().map(String::as_str),
            Some("claudeCodeMods/pressBand")
        );
        assert_eq!(
            sent.lock()
                .expect("recording lock")
                .last()
                .expect("press frame")
                .2,
            json!({ "agentId": "s1", "generation": 7, "actionId": "a1" })
        );
        let press_id = app.band.press_request.expect("press id");
        app.handle_response_host(
            press_id,
            Ok(json!({ "generation": 8, "tree": ["after"] })),
            &mut tx,
        )
        .expect("handled");
        assert_eq!(app.band.generation, Some(8));
        // Session switch cancels the watch through the stream-cancel shim.
        app.session.id = "s2".to_string();
        app.close_band_watch(&mut tx);
        assert_eq!(
            sent_methods(&sent).last().map(String::as_str),
            Some("readAloud/cancel")
        );
        assert_eq!(
            sent.lock()
                .expect("recording lock")
                .last()
                .expect("cancel frame")
                .2,
            json!({ "id": watch_id })
        );
        assert!(!app.band.visible());
        assert_eq!(app.band.session_id, "s2");
    }

    #[test]
    fn namespace_error_hides_band_and_never_reopens() {
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.open_band_watch(&mut tx);
        let watch_id = app.band.watch_request.expect("watch id");
        let error = crate::runtime::RpcError {
            code: None,
            message: "claudeCodeMods/watchBand: unknown namespace".to_string(),
            data: Some(json!({ "remoteCode": "claudeCodeMods/unknown" })),
        };
        app.handle_response_host(watch_id, Err(error), &mut tx)
            .expect("handled");
        assert!(app.band.unavailable);
        assert!(!app.band.visible());
        assert_eq!(app.band.watch_request, None);
        let before = sent_methods(&sent).len();
        app.open_band_watch(&mut tx);
        assert_eq!(sent_methods(&sent).len(), before, "no retry spam");
    }

    #[test]
    fn press_without_snapshot_or_action_refuses_without_dispatch() {
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.press_band_button("a1", &mut tx);
        app.press_band_button("", &mut tx);
        assert!(sent_methods(&sent).is_empty());
        app.band.fold_snapshot("s1", &nested_fixture());
        app.press_band_button("", &mut tx);
        assert!(sent_methods(&sent).is_empty());
    }

    #[test]
    fn foreign_response_ids_pass_through_untouched() {
        let mut app = App::default();
        let mut tx = Tx::default();
        let outcome =
            app.fold_band_response(999, Ok(json!({ "generation": 1, "tree": [] })), &mut tx);
        assert!(outcome.is_err(), "unknown ids stay for later handlers");
    }
}
