use super::*;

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
    let app = App {
        phase: RuntimePhase::Ready,
        bridge: Some(bridge),
        ..Default::default()
    };
    (app, sent)
}

#[test]
fn add_market_index_surfaces_validation_errors_in_the_discover_error_slot() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App::default();
    let mut tx = rune::Tx::default();

    app.market_index_draft = TextEdit::new("not-a-url");
    app.add_market_index(&mut tx);
    assert_eq!(
        app.market_error.as_deref(),
        Some("Index URLs use https://, http://, or git+")
    );

    app.market_index_draft = TextEdit::new("  ");
    app.add_market_index(&mut tx);
    assert_eq!(app.market_error.as_deref(), Some("Enter an index URL"));

    app.market_indexes = Some(vec![crate::market::MarketIndex {
        url: "https://example.com/index.json".to_string(),
        title: "Example".to_string(),
        error: None,
    }]);
    app.market_index_draft = TextEdit::new("https://example.com/index.json");
    app.add_market_index(&mut tx);
    assert_eq!(
        app.market_error.as_deref(),
        Some("That index is already configured")
    );
    crate::i18n::set_locale("");
}

#[test]
fn install_market_entry_sends_a_named_request_id_and_tracks_progress() {
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = rune::Tx::default();
    app.install_market_entry("@deepseek-ai/dsh-feishu", &mut tx);
    assert_eq!(
        app.plugin_install_ui.active_request_id.as_deref(),
        Some("rune-install-1")
    );
    assert!(app.note_plugin_install_progress("rune-install-1", "installing", Some(1), Some(2)));
    assert_eq!(
        app.plugin_install_ui.progress_phase.as_deref(),
        Some("installing")
    );
    let sent = sent.lock().expect("recording lock");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, "plugins/install");
    assert_eq!(
        sent[0].2.get("requestId").and_then(Value::as_str),
        Some("rune-install-1")
    );
}

#[test]
fn sign_out_connector_named_sends_sign_out_without_open_dialog() {
    let (mut app, sent) = app_with_recording_bridge();
    app.sign_out_connector_named("oauth-signout");
    assert!(app.connector_signout_request.is_some());
    let sent = sent.lock().expect("recording lock");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, "connectors/sign-out");
    assert_eq!(
        sent[0].2.get("name").and_then(Value::as_str),
        Some("oauth-signout")
    );
}

#[test]
fn stage_image_bytes_validates_mime_size_and_name() {
    let png =
        stage_image_bytes(std::path::Path::new("/tmp/diagram.PNG"), &[1, 2, 3]).expect("png stage");
    assert_eq!(png.mime, "image/png");
    assert_eq!(png.name, "diagram.PNG");
    assert!(!png.data.is_empty());
    assert!(stage_image_bytes(std::path::Path::new("notes.txt"), &[1]).is_err());
    assert!(
        stage_image_bytes(
            std::path::Path::new("big.jpg"),
            &vec![0u8; 10 * 1024 * 1024 + 1]
        )
        .is_err()
    );
}

#[test]
fn pasted_clipboard_image_stages_and_text_paste_declines() {
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
    let image = rune::ClipboardImage::from_png(png).expect("png clipboard image");
    let content = rune::ClipboardContent::default().with_image(image);
    let mut app = App::default();
    let mut tx = rune::Tx::default();
    assert!(app.accept_pasted_content(&content, &mut tx));
    assert_eq!(app.attachments.len(), 1);
    match &app.attachments[0] {
        StagedAttachment::Image(staged) => assert_eq!(staged.name, "pasted.png"),
        StagedAttachment::File(_) => panic!("pasted image must stage inline"),
    }
    let text = rune::ClipboardContent::new("plain text");
    assert!(!app.accept_pasted_content(&text, &mut tx));
    assert_eq!(app.attachments.len(), 1);
}

#[test]
fn classify_dropped_paths_splits_images_files_and_folders() {
    let paths = vec![
        std::path::PathBuf::from("/tmp/diagram.PNG"),
        std::path::PathBuf::from("/tmp/report.pdf"),
        std::path::PathBuf::from("/tmp"),
    ];
    let dropped = classify_dropped_paths(&paths);
    assert_eq!(
        dropped.images,
        vec![std::path::PathBuf::from("/tmp/diagram.PNG")]
    );
    assert_eq!(
        dropped.files,
        vec![std::path::PathBuf::from("/tmp/report.pdf")]
    );
    assert_eq!(dropped.folders, vec![std::path::PathBuf::from("/tmp")]);
}

#[test]
fn accept_dropped_paths_stages_images_and_skips_folders() {
    let dir = std::env::temp_dir().join(format!("dsh-rune-drop-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let image = dir.join("dropped.png");
    std::fs::write(&image, [1, 2, 3]).expect("drop image");
    let mut app = App::default();
    let mut tx = rune::Tx::default();
    app.accept_dropped_paths(&[image.clone(), dir.clone()], &mut tx);
    assert_eq!(app.attachments.len(), 1);
    match &app.attachments[0] {
        StagedAttachment::Image(staged) => assert_eq!(staged.name, "dropped.png"),
        StagedAttachment::File(_) => panic!("dropped image must stage inline"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}
