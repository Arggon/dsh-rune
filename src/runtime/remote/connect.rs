//! Launch-token exchange: GET /connect?token=...&interactions=answer -> 302
//! with one signed API cookie (browser-auth.ts authorizeConnect).
//!
//! The cookie name is derived from the request authority on the host, so the
//! client stores the whole Set-Cookie name=value pair verbatim and never
//! recomputes a name. The redirect target is not followed: the exchange is
//! complete at the 302. The launch token is used once for this request and
//! never stored, logged, or placed in an error message.

use std::time::Duration;

use super::rpc::{agent, transport_message};

/// Exchange timeout: pairing is one small request.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Failure of the /connect token exchange. No variant carries the token or
/// the issued cookie.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ConnectError {
    /// The origin was empty after trimming.
    #[error("remote origin is empty")]
    EmptyOrigin,
    /// The host answered with a status other than 302.
    #[error("host connect exchange failed with HTTP {0}")]
    HttpStatus(u16),
    /// The 302 response carried no usable Set-Cookie pair.
    #[error("host connect response carried no usable session cookie")]
    MissingCookie,
    /// The request never completed.
    #[error("host connect transport failure: {0}")]
    Transport(String),
}

/// Interaction mode declared to /connect: answer (this client answers
/// approvals and user questions) or none (passive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Interactions {
    /// Owner answering client.
    Answer,
    /// Passive client; the host refuses $events streams for it.
    /// Wire parity: authorizeConnect accepts interactions=none, so this
    /// variant stays even though no in-repo caller pairs passively yet.
    #[allow(dead_code)]
    None,
}

impl Interactions {
    fn as_str(self) -> &'static str {
        match self {
            Interactions::Answer => "answer",
            Interactions::None => "none",
        }
    }
}

/// Percent-encode one query value: unreserved bytes pass through, every
/// other byte becomes %XX. Launch tokens are base64url, so this is a
/// belt-and-braces encode for operator-pasted tokens.
fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// Build the /connect URL for an origin, token, and interaction mode.
pub(super) fn connect_url(origin: &str, token: &str, interactions: Interactions) -> String {
    format!(
        "{}/connect?token={}&interactions={}",
        origin.trim_end_matches('/'),
        percent_encode(token),
        interactions.as_str(),
    )
}

/// Extract the stored pair (name=value) from one Set-Cookie header value:
/// everything before the first attribute separator. Returns None when the
/// first segment is not a non-empty name=value pair.
pub(super) fn parse_set_cookie_pair(header: &str) -> Option<String> {
    let pair = header.split(';').next()?.trim();
    let (name, value) = pair.split_once('=')?;
    if name.trim().is_empty() || value.trim().is_empty() {
        return None;
    }
    Some(format!("{}={}", name.trim(), value.trim()))
}

/// Pick the first usable pair from the response's Set-Cookie values.
pub(super) fn cookie_pair_from_headers(values: &[String]) -> Result<String, ConnectError> {
    values
        .iter()
        .find_map(|value| parse_set_cookie_pair(value))
        .ok_or(ConnectError::MissingCookie)
}

/// Exchange one launch token for the signed API cookie pair.
///
/// The pair returned is the whole Cookie header value to send on later
/// requests. Only a 302 with a usable Set-Cookie succeeds; anything else is
/// a typed error the caller surfaces as a re-pairing prompt.
pub(crate) fn exchange(
    origin: &str,
    token: &str,
    interactions: Interactions,
) -> Result<String, ConnectError> {
    if origin.trim().trim_end_matches('/').is_empty() {
        return Err(ConnectError::EmptyOrigin);
    }
    let url = connect_url(origin, token, interactions);
    let mut response = agent(CONNECT_TIMEOUT)
        .get(&url)
        .call()
        .map_err(|error| ConnectError::Transport(transport_message(&error)))?;
    let status = response.status().as_u16();
    if status != 302 {
        return Err(ConnectError::HttpStatus(status));
    }
    let values: Vec<String> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok().map(ToOwned::to_owned))
        .collect();
    let _ = response.body_mut().read_to_string();
    cookie_pair_from_headers(&values)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded shape of the authorizeConnect 302 (browser-auth.ts): one
    /// sessionCookie with Max-Age, Expires, HttpOnly, SameSite=Strict.
    const RECORDED_HEADER: &str = "dsh-auth-Nv8sK2mP4xQ7wR1tY6uI0oP3aS5dF8gH2jK4lM6nA0=v2.eyJ2ZXJzaW9uIjoyLCJhdXRob3JpdHkiOiIxMjcuMC4wLjE6ODc4NyJ9.signaturebytes";

    #[test]
    fn captures_pair_from_recorded_302_cookie() {
        let header = format!(
            "{RECORDED_HEADER}; Max-Age=2592000; Path=/; Expires=Fri, 08 Jan 2027 12:00:00 GMT; HttpOnly; SameSite=Strict"
        );
        let pair = parse_set_cookie_pair(&header).expect("pair");
        assert_eq!(pair, RECORDED_HEADER);
        assert!(!pair.contains("Max-Age"), "attributes must not be stored");
        assert!(
            !pair.contains(' '),
            "pair is a single Cookie header segment"
        );
    }

    #[test]
    fn rejects_unusable_cookie_headers() {
        assert_eq!(parse_set_cookie_pair("no-equals-sign; Path=/"), None);
        assert_eq!(parse_set_cookie_pair("=value; Path=/"), None);
        assert_eq!(parse_set_cookie_pair("name=; Path=/"), None);
        assert_eq!(parse_set_cookie_pair("  ; Path=/"), None);
        assert!(matches!(
            cookie_pair_from_headers(&[]),
            Err(ConnectError::MissingCookie)
        ));
    }

    #[test]
    fn picks_first_usable_cookie_value() {
        let values = vec!["garbage".to_owned(), format!("{RECORDED_HEADER}; HttpOnly")];
        assert_eq!(cookie_pair_from_headers(&values).unwrap(), RECORDED_HEADER);
    }

    #[test]
    fn builds_connect_url_and_encodes_token() {
        assert_eq!(
            connect_url(
                "http://127.0.0.1:8787/",
                "abc-DEF_123",
                Interactions::Answer
            ),
            "http://127.0.0.1:8787/connect?token=abc-DEF_123&interactions=answer"
        );
        assert_eq!(
            connect_url("https://host.example", "a+b/c=", Interactions::None),
            "https://host.example/connect?token=a%2Bb%2Fc%3D&interactions=none"
        );
    }
}
