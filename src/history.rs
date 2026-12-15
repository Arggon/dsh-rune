use std::fs::{self, File};
use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::events::apply_event;
use crate::model::{RunStatus, Session};

const SESSION_FORMAT_VERSION: u64 = 4;
const LOG_NAME_ZSTD: &str = "session.v4.jsonl.zstd";
const LOG_NAME_PLAIN: &str = "session.v4.jsonl";
const SCAN_BYTE_BUDGET: u64 = 8 * 1024 * 1024;
const SCAN_LINE_BUDGET: usize = 400;
const LOAD_BYTE_BUDGET: u64 = 64 * 1024 * 1024;
const LOAD_LINE_BUDGET: usize = 200_000;
const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;
const TITLE_FALLBACK_CHARS: usize = 80;
const MAX_COMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub workspace: String,
    pub created_at: u64,
    pub modified_at: u64,
    pub path: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("session log not found: {0}")]
    NotFound(PathBuf),
    #[error("cannot read session log {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("session log {0} has no readable header")]
    MissingHeader(PathBuf),
    #[error("session log {path} uses unsupported format version {version}")]
    UnsupportedVersion { path: PathBuf, version: u64 },
    #[error("session log {path} is corrupt: {message}")]
    Corrupt { path: PathBuf, message: String },
}

pub fn home() -> Option<PathBuf> {
    home_from(std::env::var_os("DSH_HOME"), std::env::var_os("HOME"))
}

fn home_from(
    dsh_home: Option<std::ffi::OsString>,
    user_home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let non_empty = |value: Option<std::ffi::OsString>| {
        value.filter(|text| !text.is_empty()).map(PathBuf::from)
    };
    non_empty(dsh_home).or_else(|| non_empty(user_home).map(|home| home.join(".dsh")))
}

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
        if let Some(summary) = summarize(&workspace_dir) {
            found.push(summary);
        }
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

fn session_log(dir: &Path) -> Option<PathBuf> {
    let zstd = dir.join(LOG_NAME_ZSTD);
    if zstd.is_file() {
        return Some(zstd);
    }
    let plain = dir.join(LOG_NAME_PLAIN);
    plain.is_file().then_some(plain)
}

mod decode;

pub use self::decode::load;
use self::decode::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace_files::test_support::TempDir;
    use std::io::Cursor;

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
            home_from(
                Some(OsString::from("/custom/dsh")),
                Some(OsString::from("/home/u"))
            ),
            Some(PathBuf::from("/custom/dsh"))
        );
        assert_eq!(
            home_from(None, Some(OsString::from("/home/u"))),
            Some(PathBuf::from("/home/u/.dsh"))
        );
        assert_eq!(
            home_from(Some(OsString::new()), Some(OsString::new())),
            None
        );
    }

    #[test]
    fn scan_orders_newest_first_and_falls_back_to_the_prompt() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let older = vec![
            header("session-old", 1_000, "/work/old"),
            user_event(1, 1, "the older question\\nsecond line"),
        ];
        let newer = vec![
            header("session-new", 2_000, "/work/new"),
            r#"{"type":"session/title","seq":0,"time":1,"data":{"title":"Named session","messageSeqs":[]}}"#.to_owned(),
            user_event(1, 1, "a prompt that should lose to the title"),
        ];
        write_log(home.path(), "old", "session-old", LOG_NAME_PLAIN, &older);
        write_log(home.path(), "new", "session-new", LOG_NAME_PLAIN, &newer);

        let found = scan(home.path());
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
    fn scan_takes_the_latest_title_after_a_rename() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let lines = vec![
            header("session-r", 1_000, "/work/r"),
            r#"{"type":"session/title","seq":0,"time":1,"data":{"title":"First title","messageSeqs":[]}}"#.to_owned(),
            r#"{"type":"session/title","seq":1,"time":2,"data":{"title":"Renamed title","messageSeqs":[]}}"#.to_owned(),
            user_event(1, 1, "a prompt that should lose to the latest title"),
        ];
        write_log(home.path(), "r", "session-r", LOG_NAME_PLAIN, &lines);

        let found = scan(home.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Renamed title");
    }

    #[test]
    fn scan_reads_the_compressed_log() {
        let home = TempDir::new("history");
        home.dir("sessions");
        write_zstd_log(home.path(), "slug", "session-z", &two_turn_lines());
        let found = scan(home.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "session-a");
        assert_eq!(found[0].title, "first prompt about widgets");
    }

    #[test]
    fn scan_skips_unsupported_versions_and_corrupt_files() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let unsupported = vec![
            r#"{"type":"session","version":3,"id":"session-v3","createdAt":1,"cwd":"/work"}"#
                .to_owned(),
            user_event(1, 1, "ignored"),
        ];
        write_log(
            home.path(),
            "v3",
            "session-v3",
            LOG_NAME_PLAIN,
            &unsupported,
        );
        let bad_dir = home.path().join("sessions").join("bad").join("session-bad");
        std::fs::create_dir_all(&bad_dir).expect("create corrupt session dir");
        std::fs::write(bad_dir.join(LOG_NAME_ZSTD), b"not a zstd frame")
            .expect("write corrupt log");

        assert!(scan(home.path()).is_empty(), "nothing loadable was written");
    }

    #[test]
    fn load_rebuilds_a_two_turn_transcript() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let path = write_log(
            home.path(),
            "slug",
            "session-a",
            LOG_NAME_PLAIN,
            &two_turn_lines(),
        );
        let session = load(&path).expect("load session");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.workspace, "/work/alpha");
        assert_eq!(session.status, RunStatus::Idle);
        assert_eq!(session.turns.len(), 2);
        assert_eq!(session.title, "first prompt about widgets");
        assert!(
            matches!(&session.turns[0].items[0], crate::model::Item::User { text, .. } if text == "first prompt about widgets")
        );
        assert!(
            matches!(&session.turns[0].items[1], crate::model::Item::Assistant { text, .. } if text == "Here is the answer.")
        );
        assert!(
            matches!(&session.turns[1].items[0], crate::model::Item::User { text, .. } if text == "second prompt")
        );
        assert!(session.turns.iter().all(|turn| !turn.is_running()));
        assert_eq!(session.turns[0].end_seq, Some(3));
        assert_eq!(session.turns[1].end_seq, Some(7));
        assert_eq!(session.turns[1].prompt.as_deref(), Some("second prompt"));
    }

    #[test]
    fn load_reads_a_compressed_log() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let path = write_zstd_log(home.path(), "slug", "session-a", &two_turn_lines());
        let session = load(&path).expect("load compressed session");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.turns.len(), 2);
    }

    #[test]
    fn load_tolerates_corrupt_and_truncated_lines() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let mut lines = two_turn_lines();
        lines.insert(2, "{not json at all".to_owned());
        let dir = home.path().join("sessions").join("slug").join("session-a");
        std::fs::create_dir_all(&dir).expect("create session dir");
        let path = dir.join(LOG_NAME_PLAIN);
        let mut text = lines.join("\n");
        text.push('\n');
        text.push_str(r#"{"type":"assistant/message","seq":8,"data":{"turn":2,"#);
        std::fs::write(&path, text).expect("write truncated log");
        let session = load(&path).expect("corrupt tail must not fail the load");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.turns.len(), 2);
        assert!(
            session.unsupported <= 2,
            "only the injected lines are skipped"
        );
    }

    #[test]
    fn load_ignores_unknown_event_types() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let lines = vec![
            header("session-u", 1, "/work"),
            r#"{"type":"team/mode","seq":0,"time":1,"data":{"enabled":true}}"#.to_owned(),
            r#"{"type":"plugin:someone/record","seq":1,"time":2,"data":{},"ignorable":true}"#
                .to_owned(),
            user_event(2, 1, "still works"),
        ];
        let path = write_log(home.path(), "slug", "session-u", LOG_NAME_PLAIN, &lines);
        let session = load(&path).expect("unknown events must not fail");
        assert_eq!(session.turns.len(), 1);
        assert_eq!(session.unsupported, 2);
    }

    #[test]
    fn load_reports_missing_header() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let path = write_log(home.path(), "slug", "empty", LOG_NAME_PLAIN, &[]);
        assert!(matches!(load(&path), Err(HistoryError::MissingHeader(_))));

        let wrong = vec!["{\"type\":\"turn/start\",\"seq\":0,\"data\":{}}".to_owned()];
        let path = write_log(home.path(), "slug", "wrong", LOG_NAME_PLAIN, &wrong);
        assert!(matches!(load(&path), Err(HistoryError::MissingHeader(_))));
    }

    #[test]
    fn load_reports_unsupported_version_and_missing_file() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let lines = vec![r#"{"type":"session","version":3,"id":"s","cwd":"/w"}"#.to_owned()];
        let path = write_log(home.path(), "slug", "v3", LOG_NAME_PLAIN, &lines);
        match load(&path) {
            Err(HistoryError::UnsupportedVersion { version, .. }) => assert_eq!(version, 3),
            other => panic!("expected UnsupportedVersion, got {other:?}"),
        }
        let missing = home
            .path()
            .join("sessions")
            .join("nope")
            .join("session.v4.jsonl");
        assert!(matches!(load(&missing), Err(HistoryError::NotFound(_))));
    }

    #[test]
    fn load_reports_corrupt_container() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let dir = home.path().join("sessions").join("slug").join("session-c");
        std::fs::create_dir_all(&dir).expect("create dir");
        let path = dir.join(LOG_NAME_ZSTD);
        std::fs::write(&path, b"definitely not zstd").expect("write corrupt log");
        assert!(matches!(load(&path), Err(HistoryError::Corrupt { .. })));
    }

    #[test]
    fn scan_stops_at_the_line_budget() {
        let home = TempDir::new("history");
        home.dir("sessions");
        let mut lines = vec![header("session-long", 5, "/work")];
        for index in 0..(SCAN_LINE_BUDGET + 50) {
            lines.push(format!(
                r#"{{"type":"step/start","seq":{index},"time":{index},"data":{{"turn":1,"step":{index}}}}}"#
            ));
        }
        lines.push(user_event(1, 1, "too late to become the title"));
        let path = write_log(home.path(), "slug", "session-long", LOG_NAME_PLAIN, &lines);
        let found = scan(home.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "", "the prompt sits beyond the scan budget");
        let session = load(&path).expect("load ignores the scan budget");
        assert_eq!(session.id, "session-long");
    }

    #[test]
    fn load_reads_a_multi_frame_log() {
        let home = TempDir::new("history");
        home.dir("sessions");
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
        let dir = home
            .path()
            .join("sessions")
            .join("slug")
            .join("session-multi");
        std::fs::create_dir_all(&dir).expect("create session dir");
        let path = dir.join(LOG_NAME_ZSTD);
        std::fs::write(&path, frames).expect("write multi-frame log");

        let session = load(&path).expect("multi-frame log must load");
        assert_eq!(session.id, "session-a");
        assert_eq!(session.turns.len(), 2, "every frame must be decoded");
        assert!(
            matches!(&session.turns[1].items[0], crate::model::Item::User { text, .. } if text == "second prompt")
        );

        let found = scan(home.path());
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
        let home = TempDir::new("history");
        home.dir("sessions");
        let huge = format!(
            r#"{{"type":"user/message","seq":1,"data":{{"source":{{"kind":"user"}},"content":[{{"type":"text","text":"{}"}}]}}}}"#,
            "x".repeat(MAX_LINE_BYTES + 1024)
        );
        let lines = vec![
            header("session-h", 1, "/work"),
            huge,
            user_event(2, 2, "after the giant line"),
        ];
        let path = write_log(home.path(), "slug", "session-h", LOG_NAME_PLAIN, &lines);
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
        assert_eq!(
            texts,
            vec!["after the giant line".to_owned()],
            "turns={:?}",
            session
                .turns
                .iter()
                .map(|turn| turn.index)
                .collect::<Vec<_>>()
        );
    }
}
