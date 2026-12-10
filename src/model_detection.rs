//! Model detection for hand-declared provider routes: list the models an
//! endpoint advertises so a form can offer them instead of requiring
//! hand-entered ids.
//!
//! Parsers are pure. The fetch is blocking and bounded; callers run it
//! through spawn_model_detection off the UI thread. Errors are
//! sanitized: they never carry the API key or the response body, only a
//! status code for HTTP failures.

use std::fmt;
use std::io::Read;
use std::sync::mpsc;
use std::time::Duration;

/// Overall and connect budget for one detection request.
pub const DETECTION_TIMEOUT: Duration = Duration::from_secs(10);
/// Largest model-listing response accepted, in bytes.
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
/// Anthropic protocol version sent with model-listing requests.
pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Why a model detection failed. Display text is safe to show in the
/// form: it contains no credential and no response body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelDetectionError {
    /// Plain http to a non-loopback host would send the key in the clear.
    InsecureBaseUrl,
    /// The base URL is empty or not a scheme://host[:port][/path] URL.
    InvalidBaseUrl,
    /// The protocol has no model listing this build can read.
    UnsupportedProtocol(String),
    /// The request exceeded its time budget.
    Timeout,
    /// The endpoint could not be reached.
    Network,
    /// The endpoint answered with a non-success HTTP status.
    HttpStatus(u16),
    /// The endpoint answer outgrew the accepted size.
    TooLarge,
    /// The answer was not a readable model listing.
    Parse,
}

impl fmt::Display for ModelDetectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelDetectionError::InsecureBaseUrl => write!(
                f,
                "the base URL must use https; http is allowed only for loopback hosts"
            ),
            ModelDetectionError::InvalidBaseUrl => write!(
                f,
                "the base URL is invalid; enter a URL like https://host[:port][/path]"
            ),
            ModelDetectionError::UnsupportedProtocol(api) => write!(
                f,
                "protocol {api} has no model listing this build can read; enter models by hand"
            ),
            ModelDetectionError::Timeout => {
                write!(
                    f,
                    "model detection timed out; check the endpoint and try again"
                )
            }
            ModelDetectionError::Network => write!(
                f,
                "could not reach the endpoint; check the base URL and network, then try again"
            ),
            ModelDetectionError::HttpStatus(status) => {
                if *status == 401 || *status == 403 {
                    write!(f, "the endpoint answered HTTP {status}; check the API key")
                } else {
                    write!(f, "the endpoint answered HTTP {status}")
                }
            }
            ModelDetectionError::TooLarge => write!(
                f,
                "the endpoint answer exceeded the maximum accepted size ({} bytes)",
                MAX_RESPONSE_BYTES
            ),
            ModelDetectionError::Parse => write!(
                f,
                "the endpoint answer was not a readable model listing; enter models by hand"
            ),
        }
    }
}

impl std::error::Error for ModelDetectionError {}

/// One model-detection probe: a template protocol id, the endpoint to
/// ask, and the credential typed into the form, when there is one.
#[derive(Clone)]
pub struct ModelDetectionRequest {
    /// Template protocol id, for example "openai-completions".
    pub api: String,
    /// Provider base URL as entered in the form.
    pub base_url: String,
    /// API key to present, when the user supplied one.
    pub api_key: Option<String>,
}

fn push_unique(out: &mut Vec<String>, id: &str) {
    let id = id.trim();
    if !id.is_empty() && !out.iter().any(|seen| seen == id) {
        out.push(id.to_string());
    }
}

/// Model ids from an OpenAI-style listing: the "data" array's "id" fields,
/// in order, duplicates dropped after their first occurrence.
fn parse_data_ids(body: &str) -> Result<Vec<String>, ModelDetectionError> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|_| ModelDetectionError::Parse)?;
    let data = value
        .get("data")
        .and_then(serde_json::Value::as_array)
        .ok_or(ModelDetectionError::Parse)?;
    let mut out = Vec::new();
    for entry in data {
        if let Some(id) = entry.get("id").and_then(serde_json::Value::as_str) {
            push_unique(&mut out, id);
        }
    }
    Ok(out)
}

/// Parse an OpenAI-compatible model listing.
pub fn parse_openai_models(body: &str) -> Result<Vec<String>, ModelDetectionError> {
    parse_data_ids(body)
}

/// Parse an Anthropic model listing. Kept separate from the OpenAI
/// parser so the two listing schemas can evolve independently.
pub fn parse_anthropic_models(body: &str) -> Result<Vec<String>, ModelDetectionError> {
    parse_data_ids(body)
}

/// Parse a Google model listing: the "models" array's "name" fields,
/// with the "models/" resource prefix removed. Entries without that
/// prefix or a usable name are skipped.
pub fn parse_google_models(body: &str) -> Result<Vec<String>, ModelDetectionError> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|_| ModelDetectionError::Parse)?;
    let models = value
        .get("models")
        .and_then(serde_json::Value::as_array)
        .ok_or(ModelDetectionError::Parse)?;
    let mut out = Vec::new();
    for entry in models {
        let Some(name) = entry.get("name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Some(id) = name.trim().strip_prefix("models/") else {
            continue;
        };
        push_unique(&mut out, id);
    }
    Ok(out)
}

fn valid_port(port: &str) -> bool {
    !port.is_empty()
        && port.chars().all(|ch| ch.is_ascii_digit())
        && port
            .parse::<u32>()
            .is_ok_and(|port| (1..=65535).contains(&port))
}

/// Whether base_url is a usable detection endpoint: an http or https
/// URL with a host, and https unless the host is loopback.
fn validate_base_url(base_url: &str) -> Result<(), ModelDetectionError> {
    let base = base_url.trim();
    if base.is_empty()
        || base.chars().any(|ch| ch.is_whitespace() || ch.is_control())
        || base.contains('?')
        || base.contains('#')
    {
        return Err(ModelDetectionError::InvalidBaseUrl);
    }
    let Some((scheme, rest)) = base.split_once("://") else {
        return Err(ModelDetectionError::InvalidBaseUrl);
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(ModelDetectionError::InvalidBaseUrl);
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let hostport = authority.rsplit('@').next().unwrap_or_default();
    if hostport.is_empty() {
        return Err(ModelDetectionError::InvalidBaseUrl);
    }
    let loopback = if let Some(bracketed) = hostport.strip_prefix('[') {
        let Some(end) = bracketed.find(']') else {
            return Err(ModelDetectionError::InvalidBaseUrl);
        };
        let host = &bracketed[..end];
        let tail = &bracketed[end + 1..];
        if host.is_empty()
            || !host
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '.' | '%'))
            || (!tail.is_empty() && !tail.strip_prefix(':').is_some_and(valid_port))
        {
            return Err(ModelDetectionError::InvalidBaseUrl);
        }
        host == "::1"
    } else {
        let host = hostport.split(':').next().unwrap_or_default();
        if host.is_empty()
            || hostport.matches(':').count() > 1
            || hostport
                .split_once(':')
                .is_some_and(|(_, port)| !valid_port(port))
            || !host
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '%'))
        {
            return Err(ModelDetectionError::InvalidBaseUrl);
        }
        host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")
    };
    if scheme == "http" && !loopback {
        return Err(ModelDetectionError::InsecureBaseUrl);
    }
    Ok(())
}

fn join_models(trimmed_base: &str) -> String {
    if trimmed_base.ends_with("/models") {
        trimmed_base.to_string()
    } else {
        format!("{trimmed_base}/models")
    }
}

/// The listing URL for api at base_url, after security validation.
fn models_url(api: &str, base_url: &str) -> Result<String, ModelDetectionError> {
    validate_base_url(base_url)?;
    let trimmed = base_url.trim().trim_end_matches('/');
    match api {
        "openai-completions" | "openai-responses" | "custom" => Ok(join_models(trimmed)),
        "google-generative-ai" => Ok(join_models(trimmed)),
        "anthropic-messages" => {
            if trimmed.ends_with("/v1/models") {
                Ok(trimmed.to_string())
            } else if trimmed.ends_with("/v1") {
                Ok(format!("{trimmed}/models"))
            } else {
                Ok(format!("{trimmed}/v1/models"))
            }
        }
        other => Err(ModelDetectionError::UnsupportedProtocol(other.to_string())),
    }
}

fn map_ureq_error(error: ureq::Error) -> ModelDetectionError {
    match error {
        ureq::Error::StatusCode(status) => ModelDetectionError::HttpStatus(status),
        ureq::Error::Timeout(_) => ModelDetectionError::Timeout,
        ureq::Error::BadUri(_) => ModelDetectionError::InvalidBaseUrl,
        ureq::Error::RequireHttpsOnly(_) => ModelDetectionError::InsecureBaseUrl,
        ureq::Error::Io(io_error)
            if matches!(
                io_error.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            ModelDetectionError::Timeout
        }
        _ => ModelDetectionError::Network,
    }
}

/// Read a response body up to MAX_RESPONSE_BYTES without ever holding
/// more than that plus one chunk.
fn read_bounded(
    response: &mut ureq::http::Response<ureq::Body>,
) -> Result<Vec<u8>, ModelDetectionError> {
    if let Some(declared) = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<usize>().ok())
        && declared > MAX_RESPONSE_BYTES
    {
        return Err(ModelDetectionError::TooLarge);
    }
    let mut reader = response.body_mut().as_reader();
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => return Ok(bytes),
            Ok(read) => {
                if bytes.len() + read > MAX_RESPONSE_BYTES {
                    return Err(ModelDetectionError::TooLarge);
                }
                bytes.extend_from_slice(&chunk[..read]);
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                return Err(ModelDetectionError::Timeout);
            }
            Err(_) => return Err(ModelDetectionError::Network),
        }
    }
}

/// Ask an endpoint which models it advertises.
///
/// Blocking: run it on a worker (see spawn_model_detection), never
/// on the UI thread. The base URL is validated before any request, the
/// credential travels only in a protocol header, and errors carry no
/// credential or response body.
pub fn detect_models(req: &ModelDetectionRequest) -> Result<Vec<String>, ModelDetectionError> {
    let url = models_url(&req.api, &req.base_url)?;
    let key = req
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    let agent = ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .timeout_global(Some(DETECTION_TIMEOUT))
            .timeout_connect(Some(DETECTION_TIMEOUT))
            .timeout_per_call(Some(DETECTION_TIMEOUT))
            .build(),
    );
    let mut request = agent.get(&url).header("Accept", "application/json");
    request = match req.api.as_str() {
        "anthropic-messages" => {
            request = request.header("anthropic-version", ANTHROPIC_VERSION);
            match key {
                Some(key) => request.header("x-api-key", key),
                None => request,
            }
        }
        "google-generative-ai" => match key {
            Some(key) => request.header("x-goog-api-key", key),
            None => request,
        },
        _ => match key {
            Some(key) => request.header("Authorization", format!("Bearer {key}")),
            None => request,
        },
    };
    let mut response = request.call().map_err(map_ureq_error)?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(ModelDetectionError::HttpStatus(status));
    }
    let bytes = read_bounded(&mut response)?;
    let body = String::from_utf8(bytes).map_err(|_| ModelDetectionError::Parse)?;
    match req.api.as_str() {
        "anthropic-messages" => parse_anthropic_models(&body),
        "google-generative-ai" => parse_google_models(&body),
        _ => parse_openai_models(&body),
    }
}

/// Run one detection on a worker thread named "model-detection": send
/// the result on the returned channel, then call wake.
pub fn spawn_model_detection(
    req: ModelDetectionRequest,
    wake: impl Fn() + Send + 'static,
) -> mpsc::Receiver<Result<Vec<String>, ModelDetectionError>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("model-detection".into())
        .spawn(move || {
            let result = detect_models(&req);
            let _ = tx.send(result);
            wake();
        })
        .ok();
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::time::Duration as StdDuration;

    fn request(api: &str, base_url: &str, api_key: Option<&str>) -> ModelDetectionRequest {
        ModelDetectionRequest {
            api: api.to_string(),
            base_url: base_url.to_string(),
            api_key: api_key.map(str::to_string),
        }
    }

    /// Serve one HTTP response on loopback; the returned channel
    /// receives the captured request head (line and headers).
    fn serve_once(
        status: u16,
        body: &str,
        declared_len: Option<usize>,
    ) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("local addr").port();
        let (tx, rx) = mpsc::channel();
        let body = body.to_string();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = stream.set_read_timeout(Some(StdDuration::from_secs(5)));
            let mut buf: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 1024];
            while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => buf.extend_from_slice(&chunk[..read]),
                    Err(_) => break,
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
            let reason = match status {
                200 => "OK",
                401 => "Unauthorized",
                _ => "Status",
            };
            let len = declared_len.unwrap_or(body.len());
            let _ = write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(body.as_bytes());
            let _ = stream.flush();
        });
        (format!("http://127.0.0.1:{port}"), rx)
    }

    #[test]
    fn openai_parser_reads_ids_in_order_dedupes_and_skips_bad_entries() {
        let body = r#"{"data":[{"id":"m-a"},{"id":"m-b"},{"id":"m-a"},{"id":""},{"id":7},{},{"id":" m-c "}]}"#;
        assert_eq!(parse_openai_models(body).unwrap(), ["m-a", "m-b", "m-c"]);
    }

    #[test]
    fn anthropic_parser_reads_ids_in_order_dedupes_and_skips_bad_entries() {
        let body = r#"{"data":[{"id":"claude-a"},{"id":"claude-a"},42,{"id":"claude-b"}]}"#;
        assert_eq!(
            parse_anthropic_models(body).unwrap(),
            ["claude-a", "claude-b"]
        );
    }

    #[test]
    fn google_parser_strips_models_prefix_and_skips_others() {
        let body = r#"{"models":[{"name":"models/gemini-a"},{"name":"gemini-b"},{"name":"models/"},{"name":9},{"name":"models/gemini-a"},{"name":"models/gemini-c"}]}"#;
        assert_eq!(parse_google_models(body).unwrap(), ["gemini-a", "gemini-c"]);
    }

    #[test]
    fn parsers_reject_malformed_json_and_missing_arrays() {
        for body in ["not json", "{}", r#"{"data":{}}"#, r#"{"models":{}}"#, "[]"] {
            assert_eq!(
                parse_openai_models(body),
                Err(ModelDetectionError::Parse),
                "{body}"
            );
            assert_eq!(
                parse_anthropic_models(body),
                Err(ModelDetectionError::Parse),
                "{body}"
            );
            assert_eq!(
                parse_google_models(body),
                Err(ModelDetectionError::Parse),
                "{body}"
            );
        }
    }

    #[test]
    fn openai_models_url_trims_slash_and_keeps_existing_models_suffix() {
        assert_eq!(
            models_url("openai-completions", "https://api.example.com/v1/").unwrap(),
            "https://api.example.com/v1/models"
        );
        assert_eq!(
            models_url("openai-responses", "https://api.example.com/v1/models").unwrap(),
            "https://api.example.com/v1/models"
        );
        assert_eq!(
            models_url("custom", "https://gateway.example.com/v1/models/").unwrap(),
            "https://gateway.example.com/v1/models"
        );
    }

    #[test]
    fn anthropic_models_url_adds_v1_or_uses_existing_v1() {
        assert_eq!(
            models_url("anthropic-messages", "https://api.anthropic.com").unwrap(),
            "https://api.anthropic.com/v1/models"
        );
        assert_eq!(
            models_url("anthropic-messages", "https://api.anthropic.com/v1").unwrap(),
            "https://api.anthropic.com/v1/models"
        );
        assert_eq!(
            models_url("anthropic-messages", "https://api.anthropic.com/v1/").unwrap(),
            "https://api.anthropic.com/v1/models"
        );
    }

    #[test]
    fn google_models_url_appends_models() {
        assert_eq!(
            models_url(
                "google-generative-ai",
                "https://generativelanguage.googleapis.com/v1beta/"
            )
            .unwrap(),
            "https://generativelanguage.googleapis.com/v1beta/models"
        );
    }

    #[test]
    fn https_is_required_for_non_loopback_but_loopback_http_is_allowed() {
        assert_eq!(
            validate_base_url("http://api.example.com/v1"),
            Err(ModelDetectionError::InsecureBaseUrl)
        );
        assert_eq!(validate_base_url("https://api.example.com/v1"), Ok(()));
        assert_eq!(validate_base_url("http://127.0.0.1:8787/v1"), Ok(()));
        assert_eq!(validate_base_url("http://localhost:1234"), Ok(()));
        assert_eq!(validate_base_url("http://[::1]:1234/v1"), Ok(()));
        for invalid in [
            "",
            "api.example.com/v1",
            "ftp://api.example.com",
            "https://",
            "https://api.example.com:99999",
        ] {
            assert_eq!(
                validate_base_url(invalid),
                Err(ModelDetectionError::InvalidBaseUrl),
                "{invalid}"
            );
        }
    }

    #[test]
    fn unsupported_protocol_and_insecure_base_fail_before_any_request() {
        assert_eq!(
            detect_models(&request(
                "bedrock-converse-stream",
                "https://api.example.com/v1",
                None
            )),
            Err(ModelDetectionError::UnsupportedProtocol(
                "bedrock-converse-stream".to_string()
            ))
        );
        assert_eq!(
            detect_models(&request(
                "openai-completions",
                "http://api.example.com/v1",
                Some("k")
            )),
            Err(ModelDetectionError::InsecureBaseUrl)
        );
    }

    #[test]
    fn loopback_round_trip_sends_bearer_and_parses_ids() {
        let (base, captured) = serve_once(
            200,
            r#"{"data":[{"id":"muse-ember-1.1-free"},{"id":"other"}]}"#,
            None,
        );
        let ids = detect_models(&request(
            "openai-completions",
            &format!("{base}/v1"),
            Some("test-detection-key"),
        ))
        .unwrap();
        assert_eq!(ids, ["muse-ember-1.1-free", "other"]);
        let head = captured
            .recv_timeout(Duration::from_secs(5))
            .expect("captured request");
        let lower = head.to_lowercase();
        assert!(head.starts_with("GET /v1/models"), "{head}");
        assert!(
            lower.contains("authorization: bearer test-detection-key"),
            "{head}"
        );
    }

    #[test]
    fn loopback_401_error_is_status_only_and_hides_key() {
        let (base, captured) = serve_once(401, r#"{"error":"nope"}"#, None);
        let key = "test-detection-key";
        let error = detect_models(&request(
            "openai-completions",
            &format!("{base}/v1"),
            Some(key),
        ))
        .expect_err("401 fails");
        assert_eq!(error, ModelDetectionError::HttpStatus(401));
        assert!(!error.to_string().contains(key), "{}", error.to_string());
        let _ = captured.recv_timeout(Duration::from_secs(5));
    }

    #[test]
    fn loopback_anthropic_and_google_dispatch_send_protocol_headers() {
        let (anthropic_base, anthropic_head) =
            serve_once(200, r#"{"data":[{"id":"claude-a"}]}"#, None);
        let ids = detect_models(&request(
            "anthropic-messages",
            &anthropic_base,
            Some("anthropic-key"),
        ))
        .unwrap();
        assert_eq!(ids, ["claude-a"]);
        let head = anthropic_head
            .recv_timeout(Duration::from_secs(5))
            .expect("anthropic request");
        let lower = head.to_lowercase();
        assert!(head.starts_with("GET /v1/models"), "{head}");
        assert!(lower.contains("x-api-key: anthropic-key"), "{head}");
        assert!(lower.contains("anthropic-version: 2023-06-01"), "{head}");

        let (google_base, google_head) =
            serve_once(200, r#"{"models":[{"name":"models/gemini-a"}]}"#, None);
        let ids = detect_models(&request(
            "google-generative-ai",
            &format!("{google_base}/v1beta"),
            Some("google-key"),
        ))
        .unwrap();
        assert_eq!(ids, ["gemini-a"]);
        let head = google_head
            .recv_timeout(Duration::from_secs(5))
            .expect("google request");
        assert!(head.starts_with("GET /v1beta/models"), "{head}");
        assert!(
            head.to_lowercase().contains("x-goog-api-key: google-key"),
            "{head}"
        );
        assert!(
            !head.contains("google-key&") && !head.to_lowercase().contains("?key="),
            "{head}"
        );
    }

    #[test]
    fn loopback_oversized_declared_length_is_too_large() {
        let (base, _captured) = serve_once(200, "{}", Some(MAX_RESPONSE_BYTES + 1));
        assert_eq!(
            detect_models(&request("openai-completions", &base, None)),
            Err(ModelDetectionError::TooLarge)
        );
    }

    #[test]
    fn spawn_model_detection_delivers_result_and_wakes() {
        let (base, captured) = serve_once(200, r#"{"data":[{"id":"spawned"}]}"#, None);
        let (wake_tx, wake_rx) = mpsc::channel::<()>();
        let rx = spawn_model_detection(
            request("openai-completions", &base, Some("  ")),
            move || {
                let _ = wake_tx.send(());
            },
        );
        let ids = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("detection result")
            .unwrap();
        assert_eq!(ids, ["spawned"]);
        wake_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("wake fired");
        let head = captured
            .recv_timeout(Duration::from_secs(5))
            .expect("captured request");
        assert!(!head.to_lowercase().contains("authorization:"), "{head}");
    }
}
