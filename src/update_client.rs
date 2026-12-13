//! Single-binary update client: static JSON feed, scheduled checks,
//! verified download, atomic replace, and restart-with-session.
//!
//! The feed origin is build/env configuration (DSH_RUNE_UPDATE_URL).
//! Unconfigured means silent polling and a fail-loud "not configured"
//! row — no origin is ever guessed. Production hosting and publish
//! credentials are the recorded owner wall for row 107.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Base poll interval (mirrors the Desktop 600 s schedule).
pub const INTERVAL: Duration = Duration::from_secs(600);
/// Maximum backoff between checks.
pub const MAX_BACKOFF: Duration = Duration::from_secs(3600);
/// Jitter fraction applied to every delay.
pub const JITTER: f64 = 0.2;

/// One channel feed document.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct UpdateFeed {
    /// Available binary version.
    pub version: String,
    /// Download URL for the binary.
    pub url: String,
    /// Expected SHA-256 hex of the download.
    pub sha256: String,
    /// Expected download size in bytes.
    pub size: u64,
    /// Mandatory minimum version, when the origin enforces one.
    #[serde(default)]
    pub mandatory_min: Option<String>,
}

/// Parse and validate one feed document.
pub fn parse_feed(text: &str) -> Result<UpdateFeed, String> {
    let feed: UpdateFeed = serde_json::from_str(text).map_err(|e| format!("feed parse: {e}"))?;
    if feed.version.trim().is_empty() {
        return Err("feed version is empty".into());
    }
    if feed.url.is_empty() {
        return Err("feed url is empty".into());
    }
    if feed.sha256.len() != 64 || !feed.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("feed sha256 must be 64 hex chars".into());
    }
    Ok(feed)
}

/// Compare dotted versions numerically; non-numeric tails compare lexically per segment.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<(u64, String)> {
        s.split('.')
            .map(|part| {
                let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
                (digits.parse().unwrap_or(0), part.to_string())
            })
            .collect()
    };
    let (pa, pb) = (parse(a), parse(b));
    for i in 0..pa.len().max(pb.len()) {
        let (na, ta) = pa.get(i).cloned().unwrap_or((0, String::new()));
        let (nb, tb) = pb.get(i).cloned().unwrap_or((0, String::new()));
        match na.cmp(&nb) {
            std::cmp::Ordering::Equal => {}
            other => return other,
        }
        match ta.cmp(&tb) {
            std::cmp::Ordering::Equal => {}
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

/// Whether the feed offers a newer binary than `current`.
pub fn is_newer(feed: &UpdateFeed, current: &str) -> bool {
    compare_versions(&feed.version, current) == std::cmp::Ordering::Greater
}

/// Exponential backoff with jitter: delay = min(cap, base * 2^failures) jittered by fraction.
pub fn backoff_delay(failures: u32, jitter_seed: f64) -> Duration {
    let base = INTERVAL.as_secs_f64() * 2f64.powi(failures.min(10) as i32);
    let capped = base.min(MAX_BACKOFF.as_secs_f64());
    let jitter = (jitter_seed.clamp(0.0, 1.0) * 2.0 - 1.0) * JITTER;
    Duration::from_secs_f64((capped * (1.0 + jitter)).max(1.0))
}

/// Update machine state shown in Settings > Runtime.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateState {
    /// No origin configured (default when DSH_RUNE_UPDATE_URL is unset).
    #[default]
    NotConfigured,
    /// Polling configured; no check result yet.
    Idle,
    /// A feed document was fetched.
    Checked,
    /// A newer binary is available.
    Available { version: String, size: u64 },
    /// Download/verify in progress, with bytes fetched.
    Downloading { fetched: u64, total: u64 },
    /// Verified replacement ready to install.
    Ready { version: String },
    /// Mandatory minimum not met: blocking state.
    Mandatory { minimum: String },
    /// Last attempt failed; known blocks are never erased by failures.
    Failed { message: String },
}

/// Client-side update state beside the CLI-version check (row 88).
#[derive(Clone, Debug)]
pub struct UpdateClient {
    /// Feed origin base (empty = not configured).
    pub origin: String,
    /// Selected channel segment in the feed path.
    pub channel: String,
    /// Current machine state.
    pub state: UpdateState,
    /// Consecutive check failures driving backoff.
    pub failures: u32,
    /// Last successful check instant.
    pub last_check: Option<Instant>,
    /// Fetched feed when available.
    pub feed: Option<UpdateFeed>,
}

impl Default for UpdateClient {
    fn default() -> Self {
        let origin = std::env::var("DSH_RUNE_UPDATE_URL").unwrap_or_default();
        let state = if origin.is_empty() {
            UpdateState::NotConfigured
        } else {
            UpdateState::Idle
        };
        Self {
            origin,
            channel: "stable".into(),
            state,
            failures: 0,
            last_check: None,
            feed: None,
        }
    }
}

impl UpdateClient {
    /// Whether a poll is due now.
    pub fn due(&self, now: Instant, seed: f64) -> bool {
        if self.origin.is_empty() {
            return false;
        }
        match self.last_check {
            None => true,
            Some(last) => now.duration_since(last) >= backoff_delay(self.failures, seed),
        }
    }

    /// Fold one fetched feed: availability and mandatory blocking.
    /// A failure never clears a known mandatory block.
    pub fn fold_feed(&mut self, feed: UpdateFeed, current: &str) {
        self.failures = 0;
        self.last_check = Some(Instant::now());
        let mandatory = feed
            .mandatory_min
            .clone()
            .filter(|min| compare_versions(current, min) == std::cmp::Ordering::Less);
        self.feed = Some(feed.clone());
        self.state = if let Some(minimum) = mandatory {
            UpdateState::Mandatory { minimum }
        } else if is_newer(&feed, current) {
            UpdateState::Available {
                version: feed.version.clone(),
                size: feed.size,
            }
        } else {
            UpdateState::Checked
        };
    }

    /// Record one failed check/install attempt.
    pub fn fold_failure(&mut self, message: String) {
        self.failures = self.failures.saturating_add(1);
        self.last_check = Some(Instant::now());
        if !matches!(self.state, UpdateState::Mandatory { .. }) {
            self.state = UpdateState::Failed { message };
        }
    }
}

/// SHA-256 hex of a byte slice.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Verify downloaded bytes against feed size and hash.
pub fn verify_bytes(bytes: &[u8], feed: &UpdateFeed) -> Result<(), String> {
    if bytes.len() as u64 != feed.size {
        return Err(format!(
            "size mismatch: got {} want {}",
            bytes.len(),
            feed.size
        ));
    }
    let got = sha256_hex(bytes);
    if !got.eq_ignore_ascii_case(&feed.sha256) {
        return Err("sha256 mismatch".into());
    }
    Ok(())
}

/// Temp path beside the running executable for the staged download.
pub fn staging_path(exe: &Path) -> PathBuf {
    let dir = exe.parent().unwrap_or_else(|| Path::new("."));
    dir.join(format!(
        ".{}-update.tmp",
        exe.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("dsh-rune")
    ))
}

/// Atomically replace `exe` with the staged file (same directory rename)
/// and fsync the file before the swap.
pub fn replace_executable(staged: &Path, exe: &Path) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .open(staged)
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    let _ = std::io::stdout().flush();
    std::fs::rename(staged, exe).map_err(|e| format!("replace: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Replacement argv: original args, plus --session <id> when active.
pub fn replacement_argv(original: &[String], session_id: Option<&str>) -> Vec<String> {
    let mut argv = original.to_vec();
    if let Some(id) = session_id.filter(|s| !s.is_empty()) {
        argv.push("--session".into());
        argv.push(id.to_string());
    }
    argv
}

/// Fetch over HTTP(S) with the pinned ureq agent (rustls roots).
/// Raw bytes: real binaries are not UTF-8 text, so the body is read
/// untouched (a text read would fail or corrupt the download).
pub fn fetch_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let mut response = agent.get(url).call().map_err(|e| format!("fetch: {e}"))?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("fetch body: {e}"))?;
    Ok(bytes)
}

/// Default ureq agent for update fetches: no redirect surprises beyond
/// the library default, one call bounded by a generous timeout (binary downloads on slow links must not be cut at 30 s).
pub fn update_agent() -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .timeout_per_call(Some(Duration::from_secs(600)))
            .build(),
    )
}

/// Outcome of one background check/download job landed by poll.
pub enum UpdateOutcome {
    /// Feed fetched and folded.
    Feed(UpdateFeed),
    /// Download bytes fetched (unverified here; verification is pure).
    Downloaded { bytes: Vec<u8> },
    /// Job failed with a display message.
    Failed(String),
}

/// Spawn one feed fetch on a worker thread.
pub fn spawn_feed_fetch(
    origin: String,
    channel: String,
    wake: impl Fn() + Send + 'static,
) -> mpsc::Receiver<UpdateOutcome> {
    let (tx, rx) = mpsc::channel();
    let url = format!("{}/{}.json", origin.trim_end_matches('/'), channel);
    std::thread::Builder::new()
        .name("dsh-update-feed".into())
        .spawn(move || {
            let agent = update_agent();
            let result = fetch_bytes(&agent, &url)
                .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()))
                .and_then(|text| parse_feed(&text));
            let outcome = match result {
                Ok(feed) => UpdateOutcome::Feed(feed),
                Err(e) => UpdateOutcome::Failed(e),
            };
            let _ = tx.send(outcome);
            wake();
        })
        .ok();
    rx
}

/// Spawn one binary download on a worker thread.
pub fn spawn_download(
    url: String,
    wake: impl Fn() + Send + 'static,
) -> mpsc::Receiver<UpdateOutcome> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("dsh-update-download".into())
        .spawn(move || {
            let agent = update_agent();
            let outcome = match fetch_bytes(&agent, &url) {
                Ok(bytes) => UpdateOutcome::Downloaded { bytes },
                Err(e) => UpdateOutcome::Failed(e),
            };
            let _ = tx.send(outcome);
            wake();
        })
        .ok();
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn feed_json(version: &str, size: u64, sha: &str) -> String {
        format!(
            "{{\"version\":\"{version}\",\"url\":\"http://127.0.0.1/bin\",\"sha256\":\"{sha}\",\"size\":{size}}}"
        )
    }

    #[test]
    fn fetch_bytes_preserves_non_utf8_binary() {
        use std::io::Read as _;
        // Serve non-UTF8 bytes (invalid UTF-8 sequence) over a local socket;
        // fetch_bytes must return them untouched (a read_to_string path would
        // error or corrupt). Mirrors the live-feed test server shape.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let payload: Vec<u8> = (0u8..=255).collect();
        let expected = payload.clone();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf).unwrap();
            let header = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                payload.len()
            );
            stream.write_all(header.as_bytes()).unwrap();
            stream.write_all(&payload).unwrap();
        });
        let agent = update_agent();
        let got = fetch_bytes(&agent, &format!("http://127.0.0.1:{port}/bin")).unwrap();
        server.join().unwrap();
        assert_eq!(got, expected, "binary bytes must survive the fetch untouched");
        // And the verified-download path agrees on the same bytes.
        let sha = sha256_hex(&expected);
        let feed = parse_feed(&feed_json("0.2.0", expected.len() as u64, &sha)).unwrap();
        verify_bytes(&got, &feed).unwrap();
    }

    #[test]
    fn feed_parse_validates_hash_shape() {
        let sha = "a".repeat(64);
        assert!(parse_feed(&feed_json("0.2.0", 10, &sha)).is_ok());
        assert!(parse_feed(&feed_json("0.2.0", 10, "abc")).is_err());
        assert!(parse_feed("not json").is_err());
    }

    #[test]
    fn version_compare_and_newer() {
        assert_eq!(
            compare_versions("0.2.0", "0.1.9"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_versions("0.1.0", "0.1.0"),
            std::cmp::Ordering::Equal
        );
        assert_eq!(compare_versions("0.1.0", "0.2.0"), std::cmp::Ordering::Less);
        let sha = "b".repeat(64);
        let feed = parse_feed(&feed_json("0.3.0", 1, &sha)).unwrap();
        assert!(is_newer(&feed, "0.1.0"));
        assert!(!is_newer(&feed, "0.3.0"));
    }

    #[test]
    fn backoff_grows_and_caps_with_jitter() {
        let d0 = backoff_delay(0, 0.5);
        let d3 = backoff_delay(3, 0.5);
        assert!(d3 > d0);
        assert!(backoff_delay(30, 0.5) <= MAX_BACKOFF + Duration::from_secs(720));
        assert!(backoff_delay(0, 0.0) >= Duration::from_secs(480));
        assert!(backoff_delay(0, 1.0) <= Duration::from_secs(720));
    }

    #[test]
    fn mandatory_block_survives_failure_and_fold() {
        let mut client = UpdateClient {
            origin: "http://127.0.0.1".into(),
            channel: "stable".into(),
            state: UpdateState::Idle,
            failures: 0,
            last_check: None,
            feed: None,
        };
        let sha = "c".repeat(64);
        let feed = parse_feed(&format!("{{\"version\":\"0.9.0\",\"url\":\"http://127.0.0.1/bin\",\"sha256\":\"{sha}\",\"size\":1,\"mandatory_min\":\"0.5.0\"}}")).unwrap();
        client.fold_feed(feed, "0.1.0");
        assert!(matches!(client.state, UpdateState::Mandatory { .. }));
        client.fold_failure("network down".into());
        assert!(matches!(client.state, UpdateState::Mandatory { .. }));
    }

    #[test]
    fn verify_rejects_size_and_hash_mismatch() {
        let bytes = b"hello update";
        let sha = sha256_hex(bytes);
        let feed = parse_feed(&feed_json("0.2.0", bytes.len() as u64, &sha)).unwrap();
        assert!(verify_bytes(bytes, &feed).is_ok());
        let bad_size = parse_feed(&feed_json("0.2.0", 999, &sha)).unwrap();
        assert!(verify_bytes(bytes, &bad_size).is_err());
        let bad_sha = parse_feed(&feed_json("0.2.0", bytes.len() as u64, &"d".repeat(64))).unwrap();
        assert!(verify_bytes(bytes, &bad_sha).is_err());
    }

    #[test]
    fn loopback_fixture_serves_feed_and_binary() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().unwrap().port();
        let sha = sha256_hex(b"fake-binary");
        let feed_body = format!(
            "{{\"version\":\"0.2.0\",\"url\":\"http://127.0.0.1:{port}/bin\",\"sha256\":\"{sha}\",\"size\":11}}"
        );
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body: &[u8] = if req.contains("/stable.json") {
                    feed_body.as_bytes()
                } else {
                    b"fake-binary"
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });
        let base = format!("http://127.0.0.1:{port}");
        let agent = update_agent();
        let feed_text =
            String::from_utf8(fetch_bytes(&agent, &format!("{base}/stable.json")).unwrap())
                .unwrap();
        let feed = parse_feed(&feed_text).unwrap();
        assert_eq!(feed.version, "0.2.0");
        let bytes = fetch_bytes(&agent, &feed.url).unwrap();
        assert!(verify_bytes(&bytes, &feed).is_ok());
        let dir = std::env::temp_dir().join(format!("dsh-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("dsh-rune");
        std::fs::write(&exe, b"old").unwrap();
        let staged = staging_path(&exe);
        std::fs::write(&staged, &bytes).unwrap();
        replace_executable(&staged, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"fake-binary");
        let _ = std::fs::remove_dir_all(&dir);
        server.join().unwrap();
    }

    #[test]
    fn replacement_argv_appends_session_only_when_active() {
        assert_eq!(
            replacement_argv(&["dsh-rune".into()], None),
            vec!["dsh-rune"]
        );
        assert_eq!(
            replacement_argv(&["dsh-rune".into()], Some("s1")),
            vec!["dsh-rune", "--session", "s1"]
        );
        assert_eq!(
            replacement_argv(&["dsh-rune".into()], Some("")),
            vec!["dsh-rune"]
        );
    }
}
