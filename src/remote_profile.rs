//! Stored remote connection profiles and launch selection.
//!
//! Profiles live in <home>/rune/remote-profiles.json (parent 0700, file
//! 0600, following the host credential-store precedent). The file holds the
//! signed API cookie pair per host; it never holds a launch token (tokens
//! are exchanged once and discarded) and it is never the session-state file.
//! A unix load refuses a file or directory carrying group/other permission
//! bits instead of trusting a world-readable cookie jar.
//!
//! Launch precedence in start_runtime: DSH_RUNE_REMOTE_URL wins for that
//! launch (DSH_RUNE_REMOTE_TOKEN triggers one exchange, never persisted);
//! otherwise the stored active profile; otherwise the local stdio runtime.

use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One stored host connection: origin plus the signed cookie pair for it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteProfile {
    /// Stable profile identity (uuid).
    pub id: String,
    /// Operator-facing name (host authority by default).
    pub name: String,
    /// Validated origin, for example http://127.0.0.1:8787.
    pub origin: String,
    /// Whole Cookie header pair (name=value) from the /connect exchange.
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub cookie_pair: String,
}

impl std::fmt::Debug for RemoteProfile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RemoteProfile")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("origin", &self.origin)
            .field("cookie_pair", &"<redacted>")
            .finish()
    }
}

/// On-disk profile document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProfileDocument {
    /// Document format version.
    pub version: u32,
    /// All stored profiles.
    #[serde(default)]
    pub profiles: Vec<RemoteProfile>,
    /// Active profile id, when one is selected.
    #[serde(default)]
    pub active_id: Option<String>,
}

impl ProfileDocument {
    /// The active profile, if set and present.
    pub fn active(&self) -> Option<&RemoteProfile> {
        let id = self.active_id.as_deref()?;
        self.profiles.iter().find(|profile| profile.id == id)
    }

    /// Insert or replace one profile by origin (one cookie jar per host).
    pub fn upsert(&mut self, profile: RemoteProfile) {
        if let Some(existing) = self
            .profiles
            .iter_mut()
            .find(|existing| existing.origin == profile.origin)
        {
            let id = existing.id.clone();
            *existing = profile;
            existing.id = id;
            return;
        }
        self.profiles.push(profile);
    }

    /// Remove a profile by id; clears the active marker when it pointed there.
    pub fn remove(&mut self, id: &str) {
        self.profiles.retain(|profile| profile.id != id);
        if self.active_id.as_deref() == Some(id) {
            self.active_id = None;
        }
    }
}

/// Why an origin string is not an acceptable remote host origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OriginError {
    /// Malformed origin (userinfo, fragment, query, path, bad port, ...).
    BadOrigin(String),
    /// Plain http/ws to a non-loopback host would expose the cookie and
    /// every prompt in clear text; https/wss is required there.
    PlaintextNonLoopback,
}

impl std::fmt::Display for OriginError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OriginError::BadOrigin(reason) => write!(formatter, "invalid remote origin: {reason}"),
            OriginError::PlaintextNonLoopback => {
                write!(
                    formatter,
                    "plain HTTP to a non-loopback host is refused; use an HTTPS host URL"
                )
            }
        }
    }
}

impl std::error::Error for OriginError {}

/// Validate and normalize a host origin.
///
/// Accepts scheme://authority with an optional single trailing slash. ws/wss
/// spellings normalize to http/https. http/ws are loopback-only (localhost,
/// any 127.0.0.0/8 address, or ::1); every other host requires https/wss.
/// Userinfo, query, fragment, and non-root paths are rejected.
pub fn validate_origin(raw: &str) -> Result<String, OriginError> {
    let raw = raw.trim();
    let (scheme, rest) = raw
        .split_once("://")
        .ok_or_else(|| OriginError::BadOrigin("missing scheme".to_owned()))?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "ws" | "wss") {
        return Err(OriginError::BadOrigin(format!(
            "unsupported scheme {scheme}"
        )));
    }
    if rest.contains('#') {
        return Err(OriginError::BadOrigin(
            "fragment is not allowed in an origin".to_owned(),
        ));
    }
    if rest.contains('?') {
        return Err(OriginError::BadOrigin(
            "query is not allowed in an origin".to_owned(),
        ));
    }
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, String::new()),
    };
    if !path.is_empty() && path != "/" {
        return Err(OriginError::BadOrigin(
            "an origin carries no path".to_owned(),
        ));
    }
    if authority.contains('@') {
        return Err(OriginError::BadOrigin(
            "userinfo is not allowed in an origin".to_owned(),
        ));
    }
    let (host, port) = split_authority(authority)?;
    if let Some(ref port) = port {
        let valid = !port.is_empty()
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && port
                .parse::<u32>()
                .is_ok_and(|value| (1..=65535).contains(&value));
        if !valid {
            return Err(OriginError::BadOrigin("invalid port".to_owned()));
        }
    }
    let loopback = is_loopback_host(&host);
    let secure = matches!(scheme.as_str(), "https" | "wss");
    if !secure && !loopback {
        return Err(OriginError::PlaintextNonLoopback);
    }
    let canonical_scheme = if secure { "https" } else { "http" };
    let canonical_authority = match port {
        Some(port) => format!("{}:{}", host.to_ascii_lowercase(), port),
        None => host.to_ascii_lowercase(),
    };
    Ok(format!("{canonical_scheme}://{canonical_authority}"))
}

fn split_authority(authority: &str) -> Result<(String, Option<String>), OriginError> {
    if authority.is_empty() {
        return Err(OriginError::BadOrigin("missing host".to_owned()));
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let Some((address, tail)) = rest.split_once(']') else {
            return Err(OriginError::BadOrigin("unterminated IPv6 host".to_owned()));
        };
        if address.parse::<IpAddr>().is_err() {
            return Err(OriginError::BadOrigin("invalid IPv6 host".to_owned()));
        }
        return Ok(match tail.strip_prefix(':') {
            Some(port) => (format!("[{address}]"), Some(port.to_owned())),
            None if tail.is_empty() => (format!("[{address}]"), None),
            None => {
                return Err(OriginError::BadOrigin(
                    "unexpected text after IPv6 host".to_owned(),
                ));
            }
        });
    }
    Ok(match authority.split_once(':') {
        Some((host, port)) if !authority[host.len() + 1..].contains(':') => {
            (host.to_owned(), Some(port.to_owned()))
        }
        Some(_) => return Err(OriginError::BadOrigin("invalid authority".to_owned())),
        None => (authority.to_owned(), None),
    })
}

fn is_loopback_host(host: &str) -> bool {
    let unbracketed = host
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
        .unwrap_or(host);
    if unbracketed.eq_ignore_ascii_case("localhost") {
        return true;
    }
    unbracketed
        .parse::<IpAddr>()
        .is_ok_and(|address| address.is_loopback())
}

/// Parse an operator-pasted host URL: the validated origin plus the launch
/// token when the pasted URL carries one (the printed dsh web URL does).
/// The token is returned for one exchange and must not be persisted.
pub fn parse_pasted_url(raw: &str) -> Result<(String, Option<String>), OriginError> {
    let raw = raw.trim();
    let token = raw.split('?').nth(1).and_then(|query| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find_map(|(key, value)| {
                if key == "token" && !value.is_empty() {
                    Some(percent_decode(value))
                } else {
                    None
                }
            })
    });
    let origin_part = raw.split(['?', '#']).next().unwrap_or(raw);
    Ok((validate_origin(origin_part)?, token))
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                decoded.push(byte);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// How this launch attaches: env exchange, stored profile, or local stdio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchPlan {
    /// Exchange env token against origin once (never persisted by env path).
    Exchange {
        /// Validated host origin.
        origin: String,
        /// One-time launch token.
        token: String,
    },
    /// Use the stored active profile's cookie as-is.
    Stored {
        /// Stored profile id.
        profile_id: String,
        /// Stored origin.
        origin: String,
        /// Stored cookie pair.
        cookie_pair: String,
    },
}

/// Why launch selection cannot produce a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionError {
    /// The origin failed validation.
    Origin(OriginError),
    /// An env origin was named but no token or stored cookie covers it.
    MissingToken,
}

impl std::fmt::Display for SelectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SelectionError::Origin(error) => write!(formatter, "{error}"),
            SelectionError::MissingToken => {
                write!(
                    formatter,
                    "remote origin named without a pairing token or stored cookie; pair it in Settings > Runtime"
                )
            }
        }
    }
}

impl std::error::Error for SelectionError {}

/// Pure launch precedence: env URL wins this launch; env token exchanges
/// once against the env origin (or the active profile origin when no env
/// URL is set); otherwise the stored active profile; otherwise local.
pub fn select_launch(
    env_url: Option<&str>,
    env_token: Option<&str>,
    document: &ProfileDocument,
) -> Result<Option<LaunchPlan>, SelectionError> {
    let active = document.active();
    if let Some(url) = env_url.filter(|url| !url.trim().is_empty()) {
        let origin = validate_origin(url).map_err(SelectionError::Origin)?;
        if let Some(token) = env_token.filter(|token| !token.is_empty()) {
            return Ok(Some(LaunchPlan::Exchange {
                origin,
                token: token.to_owned(),
            }));
        }
        if let Some(profile) =
            active.filter(|profile| profile.origin == origin && !profile.cookie_pair.is_empty())
        {
            return Ok(Some(LaunchPlan::Stored {
                profile_id: profile.id.clone(),
                origin: profile.origin.clone(),
                cookie_pair: profile.cookie_pair.clone(),
            }));
        }
        return Err(SelectionError::MissingToken);
    }
    if let Some(token) = env_token.filter(|token| !token.is_empty())
        && let Some(profile) = active
    {
        return Ok(Some(LaunchPlan::Exchange {
            origin: profile.origin.clone(),
            token: token.to_owned(),
        }));
    }
    Ok(active.and_then(|profile| {
        if profile.cookie_pair.is_empty() {
            None
        } else {
            Some(LaunchPlan::Stored {
                profile_id: profile.id.clone(),
                origin: profile.origin.clone(),
                cookie_pair: profile.cookie_pair.clone(),
            })
        }
    }))
}

/// Why profile storage failed. Messages never carry cookie material.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    /// The file or its directory carries group/other permission bits.
    #[error("remote profile store at {path} has loose permissions; refusing to trust it")]
    LoosePermissions {
        /// Offending path.
        path: PathBuf,
    },
    /// The document is not valid profile JSON.
    #[error("remote profile store is corrupt: {0}")]
    Corrupt(String),
    /// A filesystem operation failed.
    #[error("remote profile store: {0}")]
    Io(String),
}

/// Load the local document for app startup: (document, load error) where an
/// error leaves an empty version-1 document. Startup never fails on this.
pub fn load_local() -> (ProfileDocument, Option<String>) {
    let Some(store) = ProfileStore::from_local_home() else {
        return (
            ProfileDocument {
                version: 1,
                profiles: Vec::new(),
                active_id: None,
            },
            None,
        );
    };
    match store.load() {
        Ok(document) => (document, None),
        Err(error) => (
            ProfileDocument {
                version: 1,
                profiles: Vec::new(),
                active_id: None,
            },
            Some(error.to_string()),
        ),
    }
}

/// File-backed profile document at <home>/rune/remote-profiles.json.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    path: PathBuf,
}

impl ProfileStore {
    /// Store rooted at a harness home directory.
    pub fn new(home: &Path) -> Self {
        Self {
            path: home.join("rune").join("remote-profiles.json"),
        }
    }

    /// Store at the resolved local home, when one exists.
    pub fn from_local_home() -> Option<Self> {
        crate::history::home().map(|home| Self::new(&home))
    }

    /// Load the document; a missing file is an empty document. On unix a
    /// file with group/other bits is refused. The shared rune/ parent is
    /// tightened to 0700 on save but not policed on load: session-state
    /// already lives there under older permissions, and the cookie file's
    /// own mode is the secret boundary.
    ///
    /// # Errors
    /// ProfileError for loose permissions, corrupt JSON, or io failures.
    pub fn load(&self) -> Result<ProfileDocument, ProfileError> {
        check_permissions(&self.path)?;
        match std::fs::read(&self.path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                let mut document: ProfileDocument = serde_json::from_str(&text)
                    .map_err(|error| ProfileError::Corrupt(error.to_string()))?;
                if document.version == 0 {
                    document.version = 1;
                }
                Ok(document)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(ProfileDocument {
                version: 1,
                profiles: Vec::new(),
                active_id: None,
            }),
            Err(error) => Err(ProfileError::Io(error.to_string())),
        }
    }

    /// Persist the document: parent directory 0700, file 0600 (unix).
    ///
    /// # Errors
    /// ProfileError when the directory or file cannot be created or written.
    pub fn save(&self, document: &ProfileDocument) -> Result<(), ProfileError> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| ProfileError::Io("profile store has no parent directory".to_owned()))?;
        std::fs::create_dir_all(parent).map_err(|error| ProfileError::Io(error.to_string()))?;
        set_permissions(parent, 0o700)?;
        let text = serde_json::to_string_pretty(document)
            .map_err(|error| ProfileError::Corrupt(error.to_string()))?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&self.path)
            .map_err(|error| ProfileError::Io(error.to_string()))?;
        use std::io::Write;
        file.write_all(text.as_bytes())
            .map_err(|error| ProfileError::Io(error.to_string()))?;
        file.write_all(b"\n")
            .map_err(|error| ProfileError::Io(error.to_string()))?;
        drop(file);
        set_permissions(&self.path, 0o600)?;
        Ok(())
    }
}

#[cfg(unix)]
fn check_permissions(path: &Path) -> Result<(), ProfileError> {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(metadata) => {
            if metadata.permissions().mode() & 0o077 != 0 {
                Err(ProfileError::LoosePermissions {
                    path: path.to_path_buf(),
                })
            } else {
                Ok(())
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ProfileError::Io(error.to_string())),
    }
}

#[cfg(not(unix))]
fn check_permissions(_path: &Path) -> Result<(), ProfileError> {
    Ok(())
}

#[cfg(unix)]
fn set_permissions(path: &Path, mode: u32) -> Result<(), ProfileError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .map_err(|error| ProfileError::Io(error.to_string()))
}

#[cfg(not(unix))]
fn set_permissions(_path: &Path, _mode: u32) -> Result<(), ProfileError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace_files::test_support::TempDir;

    #[test]
    fn validates_loopback_and_secure_origins() {
        assert_eq!(
            validate_origin("http://127.0.0.1:8787").unwrap(),
            "http://127.0.0.1:8787"
        );
        assert_eq!(
            validate_origin("http://127.0.0.2:8787/").unwrap(),
            "http://127.0.0.2:8787"
        );
        assert_eq!(
            validate_origin("http://localhost:8787").unwrap(),
            "http://localhost:8787"
        );
        assert_eq!(
            validate_origin("http://[::1]:8787").unwrap(),
            "http://[::1]:8787"
        );
        assert_eq!(
            validate_origin("ws://127.0.0.1:8787").unwrap(),
            "http://127.0.0.1:8787"
        );
        assert_eq!(
            validate_origin("https://HOST.example:8443").unwrap(),
            "https://host.example:8443"
        );
        assert_eq!(
            validate_origin("wss://host.example").unwrap(),
            "https://host.example"
        );
    }

    #[test]
    fn rejects_plaintext_nonloopback_and_malformed_origins() {
        assert_eq!(
            validate_origin("http://192.168.1.20:8787"),
            Err(OriginError::PlaintextNonLoopback)
        );
        assert_eq!(
            validate_origin("ws://example.com"),
            Err(OriginError::PlaintextNonLoopback)
        );
        assert!(matches!(
            validate_origin("http://user@127.0.0.1:8"),
            Err(OriginError::BadOrigin(_))
        ));
        assert!(matches!(
            validate_origin("http://127.0.0.1:8/#frag"),
            Err(OriginError::BadOrigin(_))
        ));
        assert!(matches!(
            validate_origin("http://127.0.0.1:8/?token=x"),
            Err(OriginError::BadOrigin(_))
        ));
        assert!(matches!(
            validate_origin("http://127.0.0.1:8/app"),
            Err(OriginError::BadOrigin(_))
        ));
        assert!(matches!(
            validate_origin("http://127.0.0.1:99999"),
            Err(OriginError::BadOrigin(_))
        ));
        assert!(matches!(
            validate_origin("127.0.0.1:8787"),
            Err(OriginError::BadOrigin(_))
        ));
        assert!(matches!(
            validate_origin("ftp://127.0.0.1"),
            Err(OriginError::BadOrigin(_))
        ));
    }

    #[test]
    fn pasted_printed_url_yields_origin_and_token() {
        let (origin, token) =
            parse_pasted_url("http://127.0.0.1:37671/?token=abc-DEF_123").unwrap();
        assert_eq!(origin, "http://127.0.0.1:37671");
        assert_eq!(token.as_deref(), Some("abc-DEF_123"));
        let (origin, token) = parse_pasted_url("https://host.example").unwrap();
        assert_eq!(origin, "https://host.example");
        assert_eq!(token, None);
    }

    #[test]
    fn debug_output_redacts_cookie() {
        let profile = RemoteProfile {
            id: "1".into(),
            name: "h".into(),
            origin: "http://127.0.0.1:9".into(),
            cookie_pair: "dsh-auth-x=v2.secretvalue".into(),
        };
        let rendered = format!("{profile:?}");
        assert!(!rendered.contains("secretvalue"), "{rendered}");
        assert!(rendered.contains("<redacted>"));
    }

    fn store_path(home: &Path) -> PathBuf {
        home.join("rune").join("remote-profiles.json")
    }

    #[test]
    fn store_roundtrips_with_strict_modes() {
        let home = TempDir::new("roundtrip");
        let store = ProfileStore::new(home.path());
        let mut document = ProfileDocument {
            version: 1,
            profiles: Vec::new(),
            active_id: None,
        };
        document.upsert(RemoteProfile {
            id: "p1".into(),
            name: "local".into(),
            origin: "http://127.0.0.1:8787".into(),
            cookie_pair: "dsh-auth-x=v2.a.b".into(),
        });
        document.active_id = Some("p1".into());
        store.save(&document).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded, document);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file_mode = std::fs::metadata(store_path(home.path()))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(file_mode, 0o600, "profile file mode");
            let dir_mode = std::fs::metadata(store_path(home.path()).parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(dir_mode, 0o700, "profile dir mode");
        }
    }

    #[cfg(unix)]
    #[test]
    fn load_refuses_loose_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let home = TempDir::new("loose");
        let store = ProfileStore::new(home.path());
        let document = ProfileDocument {
            version: 1,
            profiles: Vec::new(),
            active_id: None,
        };
        store.save(&document).unwrap();
        std::fs::set_permissions(
            store_path(home.path()),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        match store.load() {
            Err(ProfileError::LoosePermissions { .. }) => {}
            other => panic!("expected loose-permissions refusal, got {other:?}"),
        }
    }

    #[test]
    fn missing_file_loads_as_empty_document() {
        let home = TempDir::new("missing");
        let store = ProfileStore::new(home.path());
        assert_eq!(
            store.load().unwrap(),
            ProfileDocument {
                version: 1,
                profiles: Vec::new(),
                active_id: None
            }
        );
    }

    fn stored_document() -> ProfileDocument {
        ProfileDocument {
            version: 1,
            profiles: vec![RemoteProfile {
                id: "p1".into(),
                name: "h".into(),
                origin: "http://127.0.0.1:8787".into(),
                cookie_pair: "dsh-auth-x=v2.a.b".into(),
            }],
            active_id: Some("p1".into()),
        }
    }

    #[test]
    fn env_url_and_token_win_over_stored() {
        let planned = select_launch(
            Some("https://other.example"),
            Some("tok"),
            &stored_document(),
        )
        .unwrap();
        assert_eq!(
            planned,
            Some(LaunchPlan::Exchange {
                origin: "https://other.example".into(),
                token: "tok".into()
            })
        );
    }

    #[test]
    fn env_url_reuses_matching_stored_cookie_without_token() {
        let planned =
            select_launch(Some("http://127.0.0.1:8787"), None, &stored_document()).unwrap();
        assert!(matches!(planned, Some(LaunchPlan::Stored { .. })));
    }

    #[test]
    fn env_url_without_token_or_cookie_is_missing_token() {
        let planned = select_launch(Some("https://other.example"), None, &stored_document());
        assert_eq!(planned, Err(SelectionError::MissingToken));
    }

    #[test]
    fn stored_active_is_the_default_and_none_means_local() {
        let planned = select_launch(None, None, &stored_document()).unwrap();
        assert!(matches!(planned, Some(LaunchPlan::Stored { .. })));
        let empty = ProfileDocument {
            version: 1,
            profiles: Vec::new(),
            active_id: None,
        };
        assert_eq!(select_launch(None, None, &empty).unwrap(), None);
        assert_eq!(select_launch(None, Some("tok"), &empty).unwrap(), None);
    }

    #[test]
    fn env_token_alone_exchanges_against_active_origin() {
        let planned = select_launch(None, Some("tok"), &stored_document()).unwrap();
        assert_eq!(
            planned,
            Some(LaunchPlan::Exchange {
                origin: "http://127.0.0.1:8787".into(),
                token: "tok".into()
            })
        );
    }
}
