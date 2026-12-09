//! DSH session history: discovery and loading for the session list.
//!
//! A persisted session lives at
//! `<home>/sessions/<workspace-slug>/<session-id>/session.v4.jsonl.zstd`
//! (a plain `session.v4.jsonl` is also accepted). The first line is the session
//! header — `{"type":"session","version":4,"id":…,"createdAt":…,"cwd":…}` — and
//! every following line is one `SessionEvent` envelope, replayed through
//! [`crate::model::events::apply_event`] to rebuild the transcript.
//!
//! The JSONL writer appends one Zstandard frame per flush, so a log is a
//! concatenation of hundreds of frames rather than a single frame; the reader
//! decodes them in sequence.
//!
//! Both entry points are safe to call from a background thread: they only read
//! the paths they are given, never write, never print, and never panic on a
//! corrupt file. All decoding is bounded so one damaged session cannot stall the
//! UI (see the constants below).

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::events::apply_event;
use crate::model::{RunStatus, Session};

/// Session format this reader understands; every other version is skipped.
const SESSION_FORMAT_VERSION: u64 = 4;
/// Zstandard-compressed log file name inside a session directory.
const LOG_NAME_ZSTD: &str = "session.v4.jsonl.zstd";
/// Plain JSONL log file name, accepted for uncompressed deployments and tests.
const LOG_NAME_PLAIN: &str = "session.v4.jsonl";
/// Decompressed bytes a [`scan`] may read per session (header plus title probe).
const SCAN_BYTE_BUDGET: u64 = 8 * 1024 * 1024;
/// Lines a [`scan`] may read per session.
const SCAN_LINE_BUDGET: usize = 400;
/// Decompressed bytes [`load`] may read per session.
const LOAD_BYTE_BUDGET: u64 = 64 * 1024 * 1024;
/// Event lines [`load`] may apply per session.
const LOAD_LINE_BUDGET: usize = 200_000;
/// Longest logical line accepted; longer lines are skipped without buffering.
const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;
/// Clip length for a title derived from the first prompt.
const TITLE_FALLBACK_CHARS: usize = 80;
/// Largest compressed log accepted; larger files are rejected instead of being
/// read into memory before the decompressed-byte budget can apply.
const MAX_COMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

/// One persisted session discovered by [`scan`], newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    /// Durable session id from the log header.
    pub id: String,
    /// Best available title: a `session/title` event, else the first prompt.
    ///
    /// Empty when the session has neither; the UI falls back to other labels.
    pub title: String,
    /// Working directory recorded on the header, or empty when absent.
    pub workspace: String,
    /// Header `createdAt` in Unix epoch milliseconds, or `0` when absent.
    pub created_at: u64,
    /// Log modification time in Unix epoch milliseconds, or `0` when unavailable.
    pub modified_at: u64,
    /// Log file to pass to [`load`].
    pub path: PathBuf,
}

/// Why a session could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    /// The log file does not exist.
    #[error("session log not found: {0}")]
    NotFound(PathBuf),
    /// The file exists but could not be read.
    #[error("cannot read session log {path}: {source}")]
    Io {
        /// Log file that failed.
        path: PathBuf,
        /// Underlying I/O failure.
        #[source]
        source: std::io::Error,
    },
    /// The file is empty or its first line is not a session header.
    #[error("session log {0} has no readable header")]
    MissingHeader(PathBuf),
    /// The header declares a format this reader does not understand.
    #[error("session log {path} uses unsupported format version {version}")]
    UnsupportedVersion {
        /// Log file that was rejected.
        path: PathBuf,
        /// Version found in the header.
        version: u64,
    },
    /// The container could not be decoded (for example, not a Zstandard frame).
    #[error("session log {path} is corrupt: {message}")]
    Corrupt {
        /// Log file that failed.
        path: PathBuf,
        /// Decoder detail, already user-readable.
        message: String,
    },
}

/// Resolve the Harness home directory.
///
/// `DSH_HOME` wins when it is set and non-empty; otherwise `$HOME/.dsh` is
/// used. Returns `None` when neither is available, which leaves the UI with an
/// empty history.
pub fn home() -> Option<PathBuf> {
    home_from(std::env::var_os("DSH_HOME"), std::env::var_os("HOME"))
}

/// Pure [`home`] resolution, separated so it is testable without touching the
/// process environment.
fn home_from(dsh_home: Option<std::ffi::OsString>, user_home: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let non_empty = |value: Option<std::ffi::OsString>| {
        value.filter(|text| !text.is_empty()).map(PathBuf::from)
    };
    non_empty(dsh_home).or_else(|| non_empty(user_home).map(|home| home.join(".dsh")))
}

/// List every persisted v4 session under `<home>/sessions`, newest first.
///
/// Corrupt, unreadable, or unsupported-version logs are skipped rather than
/// reported: the session list must always render. Timestamps come from each
/// header's `createdAt`; ties break by id so the order is deterministic.
pub fn scan(home: &Path) -> Vec<SessionSummary> {
    let mut found: Vec<SessionSummary> = Vec::new();
    let Ok(entries) = fs::read_dir(home.join("sessions")) else {
        return found;
    };
    for entry in entries.flatten() {
        let workspace_dir = entry.path();
        if !workspace_dir.is_dir() {
            continue;
        }
        // `<sessions>/<session-id>/log` (flattened layout).
        if let Some(summary) = summarize(&workspace_dir) {
            found.push(summary);
        }
        // `<sessions>/<workspace-slug>/<session-id>/log` (the shipped layout).
        let Ok(sessions) = fs::read_dir(&workspace_dir) else {
            continue;
        };
        for session in sessions.flatten() {
            let dir = session.path();
            if !dir.is_dir() {
                continue;
            }
            if let Some(summary) = summarize(&dir) {
                found.push(summary);
            }
        }
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    found.dedup_by(|left, right| left.path == right.path);
    found.sort_by(|left, right| {
        right
            .created_at
            .cmp(&left.created_at)
            .then_with(|| right.id.cmp(&left.id))
    });
    found
}

/// Load one session log into a transcript ready to render.
///
/// Events replay through [`apply_event`]; unknown event types are counted by
/// the reducer rather than failing the load, and malformed or truncated tail
/// lines are skipped (a crashed runtime can leave a partial frame). The result
/// always reports [`RunStatus::Idle`] with `id`, `workspace`, and a derived
/// title filled in.
///
/// # Errors
/// [`HistoryError`] when the file is missing, unreadable, not a session header,
/// of another format version, or not a decodable frame.
pub fn load(path: &Path) -> Result<Session, HistoryError> {
    let mut reader = LogReader::open(path, LOAD_BYTE_BUDGET, LOAD_LINE_BUDGET)?;
    let header = read_header(&mut reader, path)?;

    let mut session = Session::default();
    session.id = header.id.clone();
    session.workspace = header.workspace.clone();

    loop {
        match reader.next_line() {
            NextLine::Line(line) => {
                // A single bad line (or a truncated tail) must not lose the
                // rest of the transcript.
                if let Ok(event) = serde_json::from_str::<Value>(&line)
                    && event.is_object()
                {
                    let _ = apply_event(&mut session, &event);
                }
            }
            NextLine::End | NextLine::Failed(_) => break,
        }
    }

    session.workspace = if session.workspace.is_empty() {
        header.workspace
    } else {
        session.workspace
    };
    session.status = RunStatus::Idle;
    session.ensure_title();
    Ok(session)
}

/// Parsed session header.
struct Header {
    id: String,
    workspace: String,
    created_at: u64,
}

/// Build a summary from one session directory, or `None` when it holds no
/// readable v4 log.
fn summarize(dir: &Path) -> Option<SessionSummary> {
    let path = session_log(dir)?;
    let mut reader = LogReader::open(&path, SCAN_BYTE_BUDGET, SCAN_LINE_BUDGET).ok()?;
    let header = read_header(&mut reader, &path).ok()?;
    let title = probe_title(&mut reader).unwrap_or_default();
    let modified_at = std::fs::metadata(&path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    Some(SessionSummary {
        id: header.id,
        title,
        workspace: header.workspace,
        created_at: header.created_at,
        modified_at,
        path,
    })
}

/// Log file inside a session directory, preferring the compressed encoding.
fn session_log(dir: &Path) -> Option<PathBuf> {
    let zstd = dir.join(LOG_NAME_ZSTD);
    if zstd.is_file() {
        return Some(zstd);
    }
    let plain = dir.join(LOG_NAME_PLAIN);
    plain.is_file().then_some(plain)
}

/// Read the first non-blank line and validate it as a v4 session header.
fn read_header(reader: &mut LogReader, path: &Path) -> Result<Header, HistoryError> {
    loop {
        match reader.next_line() {
            NextLine::Line(line) => {
                let value: Value = serde_json::from_str(&line)
                    .map_err(|_| HistoryError::MissingHeader(path.to_path_buf()))?;
                if value.get("type").and_then(Value::as_str) != Some("session") {
                    return Err(HistoryError::MissingHeader(path.to_path_buf()));
                }
                let version = value.get("version").and_then(Value::as_u64).unwrap_or(0);
                if version != SESSION_FORMAT_VERSION {
                    return Err(HistoryError::UnsupportedVersion {
                        path: path.to_path_buf(),
                        version,
                    });
                }
                let id = value
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| HistoryError::MissingHeader(path.to_path_buf()))?;
                return Ok(Header {
                    id: id.to_owned(),
                    workspace: value
                        .get("cwd")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    created_at: value.get("createdAt").and_then(Value::as_u64).unwrap_or(0),
                });
            }
            NextLine::End => return Err(HistoryError::MissingHeader(path.to_path_buf())),
            NextLine::Failed(source) => {
                return Err(HistoryError::Corrupt {
                    path: path.to_path_buf(),
                    message: source.to_string(),
                });
            }
        }
    }
}

/// Find a title for the session list: the first `session/title`, else the first
/// human prompt's first line.
fn probe_title(reader: &mut LogReader) -> Option<String> {
    loop {
        let NextLine::Line(line) = reader.next_line() else {
            return None;
        };
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let kind = event.get("type").and_then(Value::as_str).unwrap_or_default();
        let data = event.get("data").unwrap_or(&Value::Null);
        match kind {
            "session/title" => {
                let title = data.get("title").and_then(Value::as_str).unwrap_or_default();
                let title = title.trim();
                if !title.is_empty() {
                    return Some(clip(title, TITLE_FALLBACK_CHARS));
                }
            }
            "user/message" => {
                let source = data
                    .get("source")
                    .and_then(|source| source.get("kind"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if source != "user" {
                    continue;
                }
                if let Some(text) = first_text_block(data.get("content")) {
                    let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or(&text);
                    return Some(clip(line.trim(), TITLE_FALLBACK_CHARS));
                }
            }
            _ => {}
        }
    }
}

/// First non-empty `text` block of a content-block array.
fn first_text_block(content: Option<&Value>) -> Option<String> {
    content?
        .as_array()?
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .find(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

/// Clip to `max` characters, appending an ellipsis when shortened.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

/// One bounded read attempt from a session log.
enum NextLine {
    /// A non-blank line, without its terminator.
    Line(String),
    /// The budget or the file ended, or only a truncated tail remained.
    End,
    /// Reading failed; callers decide whether that is fatal.
    Failed(std::io::Error),
}

/// Bounded line reader over a decoded session log.
///
/// The byte budget is enforced on decompressed bytes, so a small compressed
/// file cannot expand into unbounded work.
struct LogReader {
    reader: BufReader<CappedReader<Box<dyn Read>>>,
    lines_read: usize,
    line_budget: usize,
}

impl LogReader {
    /// Open a log, selecting Zstandard or plain decoding by file name.
    fn open(path: &Path, byte_budget: u64, line_budget: usize) -> Result<LogReader, HistoryError> {
        let compressed = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".zstd"));
        let inner: Box<dyn Read> = if compressed {
            let bytes = read_compressed(path)?;
            if bytes.is_empty() {
                // No header and no frame; the header reader reports it.
                Box::new(Cursor::new(bytes))
            } else {
                let mut frames = Frames::new(bytes);
                if !frames.open_next() {
                    return Err(HistoryError::Corrupt {
                        path: path.to_path_buf(),
                        message: "no Zstandard frame at the start of the log".to_owned(),
                    });
                }
                Box::new(frames)
            }
        } else {
            Box::new(File::open(path).map_err(|source| {
                if source.kind() == std::io::ErrorKind::NotFound {
                    HistoryError::NotFound(path.to_path_buf())
                } else {
                    HistoryError::Io {
                        path: path.to_path_buf(),
                        source,
                    }
                }
            })?)
        };
        Ok(LogReader {
            reader: BufReader::new(CappedReader {
                inner,
                remaining: byte_budget,
            }),
            lines_read: 0,
            line_budget,
        })
    }

    /// Read the next non-blank line within the budgets.
    fn next_line(&mut self) -> NextLine {
        loop {
            if self.lines_read >= self.line_budget {
                return NextLine::End;
            }
            match self.read_one() {
                Ok(Some(line)) => {
                    self.lines_read += 1;
                    if line.trim().is_empty() {
                        continue;
                    }
                    return NextLine::Line(line);
                }
                Ok(None) => return NextLine::End,
                Err(error) => return NextLine::Failed(error),
            }
        }
    }

    /// Read one newline-terminated line. `Ok(None)` means the stream ended; a
    /// final line without a newline is a truncated tail and is dropped.
    /// Oversized lines are skipped and returned as empty strings.
    fn read_one(&mut self) -> std::io::Result<Option<String>> {
        let mut line: Vec<u8> = Vec::new();
        let mut oversized = false;
        loop {
            let available = self.reader.fill_buf()?;
            if available.is_empty() {
                return Ok(None);
            }
            if let Some(newline) = available.iter().position(|byte| *byte == b'\n') {
                if !oversized && line.len() + newline > MAX_LINE_BYTES {
                    oversized = true;
                    line = Vec::new();
                }
                if !oversized {
                    line.extend_from_slice(&available[..newline]);
                }
                self.reader.consume(newline + 1);
                if oversized {
                    return Ok(Some(String::new()));
                }
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if !oversized && line.len() + available.len() > MAX_LINE_BYTES {
                oversized = true;
                line = Vec::new();
            }
            let consumed = available.len();
            if !oversized {
                line.extend_from_slice(available);
            }
            self.reader.consume(consumed);
        }
    }
}

/// Read a compressed log's bytes, bounded before allocation.
fn read_compressed(path: &Path) -> Result<Vec<u8>, HistoryError> {
    let file = File::open(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            HistoryError::NotFound(path.to_path_buf())
        } else {
            HistoryError::Io {
                path: path.to_path_buf(),
                source,
            }
        }
    })?;
    let size = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    if size > MAX_COMPRESSED_BYTES {
        return Err(HistoryError::Corrupt {
            path: path.to_path_buf(),
            message: format!("compressed log is larger than {MAX_COMPRESSED_BYTES} bytes"),
        });
    }
    let mut bytes = Vec::with_capacity(size as usize);
    BufReader::new(file)
        .read_to_end(&mut bytes)
        .map_err(|source| HistoryError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(bytes)
}

/// Zstandard log reader across concatenated frames.
///
/// The DSH JSONL writer appends one Zstandard frame per flush, so a session log
/// is hundreds of frames, not one. A single [`ruzstd::decoding::StreamingDecoder`]
/// stops at the first frame; this adapter decodes each frame in turn and hands
/// them out as one continuous stream.
struct Frames {
    source: Cursor<Vec<u8>>,
    decoder: Option<ruzstd::decoding::StreamingDecoder<Cursor<Vec<u8>>, ruzstd::decoding::FrameDecoder>>,
}

impl Frames {
    fn new(bytes: Vec<u8>) -> Frames {
        Frames {
            source: Cursor::new(bytes),
            decoder: None,
        }
    }

    /// Start the next frame; `false` when the input is exhausted or the next
    /// bytes are not a decodable frame (a truncated tail keeps the prefix).
    fn open_next(&mut self) -> bool {
        if self.source.position() >= self.source.get_ref().len() as u64 {
            return false;
        }
        let source = std::mem::replace(&mut self.source, Cursor::new(Vec::new()));
        match ruzstd::decoding::StreamingDecoder::new(source) {
            Ok(decoder) => {
                self.decoder = Some(decoder);
                true
            }
            Err(_) => false,
        }
    }
}

impl Read for Frames {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.decoder.is_none() && !self.open_next() {
                return Ok(0);
            }
            let read = match self.decoder.as_mut() {
                Some(decoder) => decoder.read(buffer)?,
                None => return Ok(0),
            };
            if read > 0 {
                return Ok(read);
            }
            // Frame finished: recover the shared cursor and continue with the
            // next frame, if any.
            if let Some(mut finished) = self.decoder.take() {
                self.source = std::mem::replace(finished.get_mut(), Cursor::new(Vec::new()));
            }
        }
    }
}

/// Reader adapter that stops the stream once a byte budget is exhausted.
struct CappedReader<R: Read> {
    inner: R,
    remaining: u64,
}

impl<R: Read> Read for CappedReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 || buffer.is_empty() {
            return Ok(0);
        }
        let allowed = buffer.len().min(self.remaining as usize);
        let read = self.inner.read(&mut buffer[..allowed])?;
        self.remaining -= read as u64;
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Temporary Harness home removed on drop.
    struct TempHome {
        root: PathBuf,
    }

    impl TempHome {
        fn new() -> TempHome {
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "dsh-rune-history-{}-{unique}",
                std::process::id()
            ));
            std::fs::create_dir_all(root.join("sessions")).expect("create fixture home");
            TempHome { root }
        }

        fn home(&self) -> &Path {
            &self.root
        }
    }

    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn header(id: &str, created_at: u64, cwd: &str) -> String {
        format!(
            r#"{{"type":"session","version":4,"id":"{id}","createdAt":{created_at},"cwd":"{cwd}","isSeeded":false}}"#
        )
    }

    fn user_event(seq: u64, turn: u64, text: &str) -> String {
        format!(
            r#"{{"type":"user/message","seq":{seq},"time":{seq},"data":{{"turn":{turn},"id":"m{seq}","source":{{"kind":"user"}},"content":[{{"type":"text","text":"{text}"}}]}}}}"#
        )
    }

    fn two_turn_lines() -> Vec<String> {
        vec![
            header("session-a", 1_700_000_000_000, "/work/alpha"),
            r#"{"type":"turn/start","seq":0,"time":1,"data":{"turn":1}}"#.to_owned(),
            user_event(1, 1, "first prompt about widgets"),
            r#"{"type":"assistant/message","seq":2,"time":3,"data":{"turn":1,"step":1,"message":{"content":[{"type":"text","text":"Here is the answer."}]}}}"#.to_owned(),
            r#"{"type":"turn/end","seq":3,"time":4,"data":{"turn":1,"reason":{"kind":"completed"}}}"#.to_owned(),
            r#"{"type":"turn/start","seq":4,"time":5,"data":{"turn":2}}"#.to_owned(),
            user_event(5, 2, "second prompt"),
            r#"{"type":"assistant/message","seq":6,"time":7,"data":{"turn":2,"step":1,"message":{"content":[{"type":"text","text":"Done."}]}}}"#.to_owned(),
            r#"{"type":"turn/end","seq":7,"time":8,"data":{"turn":2,"reason":{"kind":"completed"}}}"#.to_owned(),
        ]
    }

    /// Write a plain JSONL log at `<home>/sessions/<slug>/<id>/<name>`.
    fn write_log(home: &Path, slug: &str, id: &str, name: &str, lines: &[String]) -> PathBuf {
        let dir = home.join("sessions").join(slug).join(id);
        std::fs::create_dir_all(&dir).expect("create session dir");
        let path = dir.join(name);
        let mut text = lines.join("\n");
        text.push('\n');
        std::fs::write(&path, text).expect("write log");
        path
    }

    fn write_zstd_log(home: &Path, slug: &str, id: &str, lines: &[String]) -> PathBuf {
        let dir = home.join("sessions").join(slug).join(id);
        std::fs::create_dir_all(&dir).expect("create session dir");
        let path = dir.join(LOG_NAME_ZSTD);
        let mut text = lines.join("\n");
        text.push('\n');
        let compressed = ruzstd::encoding::compress_to_vec(
            Cursor::new(text.as_bytes()),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        std::fs::write(&path, compressed).expect("write zstd log");
        path
    }

    #[test]
    fn home_prefers_dsh_home_then_user_home() {
        use std::ffi::OsString;
        assert_eq!(
            home_from(Some(OsString::from("/custom/dsh")), Some(OsString::from("/home/u"))),
            Some(PathBuf::from("/custom/dsh"))
        );
        assert_eq!(
            home_from(None, Some(OsString::from("/home/u"))),
            Some(PathBuf::from("/home/u/.dsh"))
        );
        assert_eq!(home_from(Some(OsString::new()), Some(OsString::new())), None);
    }

    #[test]
    fn scan_orders_newest_first_and_falls_back_to_the_prompt() {
        let home = TempHome::new();
        let older = vec![
            header("session-old", 1_000, "/work/old"),
            user_event(1, 1, "the older question\\nsecond line"),
        ];
        let newer = vec![
            header("session-new", 2_000, "/work/new"),
            r#"{"type":"session/title","seq":0,"time":1,"data":{"title":"Named session","messageSeqs":[]}}"#.to_owned(),
            user_event(1, 1, "a prompt that should lose to the title"),
        ];
        write_log(home.home(), "old", "session-old", LOG_NAME_PLAIN, &older);
        write_log(home.home(), "new", "session-new", LOG_NAME_PLAIN, &newer);

        let found = scan(home.home());
        assert_eq!(found.len(), 2, "both sessions must be discovered");
        assert_eq!(found[0].id, "session-new");
        assert_eq!(found[0].title, "Named session");
        assert_eq!(found[0].workspace, "/work/new");
        assert_eq!(found[0].created_at, 2_000);
        assert_eq!(found[1].id, "session-old");
        assert_eq!(found[1].title, "the older question");
        assert_eq!(found[1].workspace, "/work/old");
    }

    #[test]
    fn scan_reads_the_compressed_log() {
        let home = TempHome::new();
        write_zstd_log(home.home(), "slug", "session-z", &two_turn_lines());
        let found = scan(home.home());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "session-a");
        assert_eq!(found[0].title, "first prompt about widgets");
    }

    #[test]
    fn scan_skips_unsupported_versions_and_corrupt_files() {
        let home = TempHome::new();
        let unsupported = vec![
            r#"{"type":"session","version":3,"id":"session-v3","createdAt":1,"cwd":"/work"}"#.to_owned(),
            user_event(1, 1, "ignored"),
        ];
        write_log(home.home(), "v3", "session-v3", LOG_NAME_PLAIN, &unsupported);
        let bad_dir = home.home().join("sessions").join("bad").join("session-bad");
        std::fs::create_dir_all(&bad_dir).expect("create corrupt session dir");
        std::fs::write(bad_dir.join(LOG_NAME_ZSTD), b"not a zstd frame").expect("write corrupt log");

        assert!(scan(home.home()).is_empty(), "nothing loadable was written");
    }

    #[test]
    fn load_rebuilds_a_two_turn_transcript() {
        let home = TempHome::new();
        let path = write_log(home.home(), "slug", "session-a", LOG_NAME_PLAIN, &two_turn_lines());
        let session = load(&path).expect("load session");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.workspace, "/work/alpha");
        assert_eq!(session.status, RunStatus::Idle);
        assert_eq!(session.turns.len(), 2);
        assert_eq!(session.title, "first prompt about widgets");
        assert!(matches!(&session.turns[0].items[0], crate::model::Item::User { text, .. } if text == "first prompt about widgets"));
        assert!(matches!(&session.turns[0].items[1], crate::model::Item::Assistant { text, .. } if text == "Here is the answer."));
        assert!(matches!(&session.turns[1].items[0], crate::model::Item::User { text, .. } if text == "second prompt"));
        assert!(session.turns.iter().all(|turn| !turn.is_running()));
        assert_eq!(session.turns[0].end_seq, Some(3));
        assert_eq!(session.turns[1].end_seq, Some(7));
        assert_eq!(session.turns[1].prompt.as_deref(), Some("second prompt"));
    }

    #[test]
    fn load_reads_a_compressed_log() {
        let home = TempHome::new();
        let path = write_zstd_log(home.home(), "slug", "session-a", &two_turn_lines());
        let session = load(&path).expect("load compressed session");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.turns.len(), 2);
    }

    #[test]
    fn load_tolerates_corrupt_and_truncated_lines() {
        let home = TempHome::new();
        let mut lines = two_turn_lines();
        lines.insert(2, "{not json at all".to_owned());
        let dir = home.home().join("sessions").join("slug").join("session-a");
        std::fs::create_dir_all(&dir).expect("create session dir");
        let path = dir.join(LOG_NAME_PLAIN);
        // A crash mid-write leaves a final line without its newline: that tail
        // must be dropped without losing the turns before it.
        let mut text = lines.join("\n");
        text.push('\n');
        text.push_str(r#"{"type":"assistant/message","seq":8,"data":{"turn":2,"#);
        std::fs::write(&path, text).expect("write truncated log");
        let session = load(&path).expect("corrupt tail must not fail the load");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.turns.len(), 2);
        assert!(session.unsupported <= 2, "only the injected lines are skipped");
    }

    #[test]
    fn load_ignores_unknown_event_types() {
        let home = TempHome::new();
        let lines = vec![
            header("session-u", 1, "/work"),
            r#"{"type":"team/mode","seq":0,"time":1,"data":{"enabled":true}}"#.to_owned(),
            r#"{"type":"plugin:someone/record","seq":1,"time":2,"data":{},"ignorable":true}"#.to_owned(),
            user_event(2, 1, "still works"),
        ];
        let path = write_log(home.home(), "slug", "session-u", LOG_NAME_PLAIN, &lines);
        let session = load(&path).expect("unknown events must not fail");
        assert_eq!(session.turns.len(), 1);
        assert_eq!(session.unsupported, 2);
    }

    #[test]
    fn load_reports_missing_header() {
        let home = TempHome::new();
        let path = write_log(home.home(), "slug", "empty", LOG_NAME_PLAIN, &[]);
        assert!(matches!(load(&path), Err(HistoryError::MissingHeader(_))));

        let wrong = vec!["{\"type\":\"turn/start\",\"seq\":0,\"data\":{}}".to_owned()];
        let path = write_log(home.home(), "slug", "wrong", LOG_NAME_PLAIN, &wrong);
        assert!(matches!(load(&path), Err(HistoryError::MissingHeader(_))));
    }

    #[test]
    fn load_reports_unsupported_version_and_missing_file() {
        let home = TempHome::new();
        let lines = vec![r#"{"type":"session","version":3,"id":"s","cwd":"/w"}"#.to_owned()];
        let path = write_log(home.home(), "slug", "v3", LOG_NAME_PLAIN, &lines);
        match load(&path) {
            Err(HistoryError::UnsupportedVersion { version, .. }) => assert_eq!(version, 3),
            other => panic!("expected UnsupportedVersion, got {other:?}"),
        }
        let missing = home.home().join("sessions").join("nope").join("session.v4.jsonl");
        assert!(matches!(load(&missing), Err(HistoryError::NotFound(_))));
    }

    #[test]
    fn load_reports_corrupt_container() {
        let home = TempHome::new();
        let dir = home.home().join("sessions").join("slug").join("session-c");
        std::fs::create_dir_all(&dir).expect("create dir");
        let path = dir.join(LOG_NAME_ZSTD);
        std::fs::write(&path, b"definitely not zstd").expect("write corrupt log");
        assert!(matches!(load(&path), Err(HistoryError::Corrupt { .. })));
    }

    #[test]
    fn scan_stops_at_the_line_budget() {
        let home = TempHome::new();
        let mut lines = vec![header("session-long", 5, "/work")];
        for index in 0..(SCAN_LINE_BUDGET + 50) {
            lines.push(format!(
                r#"{{"type":"step/start","seq":{index},"time":{index},"data":{{"turn":1,"step":{index}}}}}"#
            ));
        }
        lines.push(user_event(1, 1, "too late to become the title"));
        let path = write_log(home.home(), "slug", "session-long", LOG_NAME_PLAIN, &lines);
        let found = scan(home.home());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "", "the prompt sits beyond the scan budget");
        let session = load(&path).expect("load ignores the scan budget");
        assert_eq!(session.id, "session-long");
    }

    #[test]
    fn load_reads_a_multi_frame_log() {
        // The runtime appends one Zstandard frame per flush, so the header is
        // its own frame and every batch of events follows as more frames.
        let home = TempHome::new();
        let lines = two_turn_lines();
        let mut frames: Vec<u8> = Vec::new();
        for line in &lines {
            let mut text = line.clone();
            text.push('\n');
            frames.extend(ruzstd::encoding::compress_to_vec(
                Cursor::new(text.into_bytes()),
                ruzstd::encoding::CompressionLevel::Fastest,
            ));
        }
        let dir = home.home().join("sessions").join("slug").join("session-multi");
        std::fs::create_dir_all(&dir).expect("create session dir");
        let path = dir.join(LOG_NAME_ZSTD);
        std::fs::write(&path, frames).expect("write multi-frame log");

        let session = load(&path).expect("multi-frame log must load");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.turns.len(), 2, "every frame must be decoded");
        assert!(matches!(&session.turns[1].items[0], crate::model::Item::User { text, .. } if text == "second prompt"));

        let found = scan(home.home());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "first prompt about widgets");
    }

    #[test]
    fn reader_skips_an_oversized_line() {
        let mut data = String::new();
        data.push_str(&"z".repeat(MAX_LINE_BYTES + 10));
        data.push('\n');
        data.push_str("ok\n");
        let mut reader = LogReader {
            reader: BufReader::new(CappedReader {
                inner: Box::new(Cursor::new(data.into_bytes())),
                remaining: u64::MAX,
            }),
            lines_read: 0,
            line_budget: 10,
        };
        match reader.next_line() {
            NextLine::Line(line) => assert_eq!(line, "ok", "the oversized line must be dropped"),
            _ => panic!("expected the line after the oversized one"),
        }
    }

    #[test]
    fn load_skips_an_oversized_line_without_buffering_it() {
        let home = TempHome::new();
        let huge = format!(
            r#"{{"type":"user/message","seq":1,"data":{{"source":{{"kind":"user"}},"content":[{{"type":"text","text":"{}"}}]}}}}"#,
            "x".repeat(MAX_LINE_BYTES + 1024)
        );
        let lines = vec![header("session-h", 1, "/work"), huge, user_event(2, 2, "after the giant line")];
        let path = write_log(home.home(), "slug", "session-h", LOG_NAME_PLAIN, &lines);
        let session = load(&path).expect("oversized line is skipped");
        let texts: Vec<String> = session
            .turns
            .iter()
            .flat_map(|turn| turn.items.iter())
            .filter_map(|item| match item {
                crate::model::Item::User { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["after the giant line".to_owned()], "turns={:?}", session.turns.iter().map(|turn| turn.index).collect::<Vec<_>>());
    }
}
