//! Diagnostics reports: credential redaction, bounded stderr tails, and
//! the fatal-report file written once per runtime failure.

use std::path::PathBuf;

/// Maximum bytes kept from the end of a diagnostics text field.
pub const REPORT_TAIL_BYTES: usize = 64 * 1024;
/// Fatal report files retained under the diagnostics directory.
pub const REPORT_KEEP: usize = 10;

const SECRET_KEYS: &[&str] = &[
    "authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "api-key",
    "apikey",
    "token",
    "access_token",
    "refresh_token",
    "secret",
    "password",
    "passwd",
    "credential",
    "credentials",
    "private-key",
    "session_key",
    "dsh-auth",
];

const SECRET_FILES: &[&str] = &[
    "remote-profiles.json",
    "credentials.json",
    "auth.json",
    "token.json",
    ".env",
];

/// Redact credential-bearing values from free text: secret key values,
/// bearer tokens, credential-store paths, and long opaque tokens.
pub fn redact(text: &str) -> String {
    redact_secret_schemes(&redact_paths(&redact_key_values(text)))
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '/' | '=')
}

fn redact_key_values(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut rest_lower = lower.as_str();
    loop {
        let mut best: Option<(usize, usize, usize)> = None;
        for key in SECRET_KEYS {
            if let Some(at) = rest_lower.find(key) {
                let after = at + key.len();
                let tail = &rest_lower[after..];
                if *key == "authorization" && tail.starts_with(": bearer ") {
                    let start = at + key.len() + ": bearer ".len();
                    let end = rest[start..]
                        .find(|c: char| !is_token_char(c))
                        .map(|o| start + o)
                        .unwrap_or(rest.len());
                    let range = (at, start, end);
                    if best.is_none_or(|current| (range.0, range.2) < (current.0, current.2)) {
                        best = Some(range);
                    }
                    continue;
                }
                let range = if let Some(stripped) = tail.strip_prefix(": ") {
                    let end = stripped
                        .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',')
                        .unwrap_or(stripped.len());
                    (at, after + 2, after + 2 + end)
                } else if let Some(stripped) = tail.strip_prefix('=') {
                    let end = stripped
                        .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',')
                        .unwrap_or(stripped.len());
                    (at, after + 1, after + 1 + end)
                } else {
                    continue;
                };
                if best.is_none_or(|current| (range.0, range.2) < (current.0, current.2)) {
                    best = Some(range);
                }
            }
        }
        let Some((match_start, value_start, value_end)) = best else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..value_start.max(match_start)]);
        out.push_str("[redacted]");
        let consumed = value_end.min(rest.len());
        rest = &rest[consumed..];
        rest_lower = &rest_lower[consumed..];
    }
    out
}

fn redact_secret_schemes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let lower = rest.to_ascii_lowercase();
        let mut best: Option<(usize, usize)> = None;
        for scheme in ["bearer ", "basic "] {
            if let Some(at) = lower.find(scheme) {
                let start = at + scheme.len();
                let end = rest[start..]
                    .find(|c: char| !is_token_char(c))
                    .map(|offset| start + offset)
                    .unwrap_or(rest.len());
                if best.is_none_or(|(_, e)| end > e) {
                    best = Some((start, end));
                }
            }
        }
        let Some((start, end)) = best else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..start]);
        out.push_str("[redacted]");
        rest = &rest[end..];
    }
}

fn redact_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let lower = rest.to_ascii_lowercase();
        let mut hit: Option<(usize, usize)> = None;
        for name in SECRET_FILES {
            if let Some(at) = lower.find(name) {
                let mut start = at;
                while start > 1 {
                    let prev = rest[..start - 1].chars().last().unwrap();
                    if prev == '/' {
                        if rest[..start - 1].ends_with('/') {
                            break;
                        }
                        start -= 1;
                        continue;
                    }
                    break;
                }
                // Walk back over path segments to the first separator.
                let mut seg = at;
                while seg > 0 {
                    let c = rest[..seg].chars().last().unwrap();
                    if c == '/' {
                        break;
                    }
                    seg -= 1;
                }
                let start = if seg < at { seg + 1 } else { start.min(at) };
                let end = at + name.len();
                if hit.is_none_or(|(_, e)| end > e) {
                    hit = Some((start, end));
                }
            }
        }
        let Some((start, end)) = hit else {
            out.push_str(&redact_long_tokens(rest));
            return out;
        };
        out.push_str(&redact_long_tokens(&rest[..start]));
        out.push_str("[redacted-path]");
        rest = &rest[end..];
    }
}

fn redact_long_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run_start: Option<usize> = None;
    for (index, c) in text.char_indices() {
        if is_token_char(c) {
            if run_start.is_none() {
                run_start = Some(index);
            }
        } else if let Some(start) = run_start.take() {
            push_token(&mut out, &text[start..index]);
            out.push(c);
        } else {
            out.push(c);
        }
    }
    if let Some(start) = run_start {
        push_token(&mut out, &text[start..]);
    }
    out
}

fn push_token(out: &mut String, token: &str) {
    let long = token.chars().count() >= 40
        && token.chars().any(|c| c.is_ascii_digit())
        && token.chars().any(|c| c.is_ascii_alphabetic());
    if long {
        out.push_str("[redacted-token]");
    } else {
        out.push_str(token);
    }
}

/// Keep at most the last REPORT_TAIL_BYTES bytes, aligned to a UTF-8
/// boundary, with an explicit truncation notice when text was dropped.
pub fn bounded_tail(text: &str) -> String {
    if text.len() <= REPORT_TAIL_BYTES {
        return text.to_string();
    }
    let mut start = text.len() - REPORT_TAIL_BYTES;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    format!(
        "[truncated {} bytes] {}",
        text.len() - start,
        &text[start..]
    )
}

/// Civil date-time from days since the Unix epoch (proleptic Gregorian).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Format epoch milliseconds as a UTC timestamp for report file names
/// and report bodies. Pure, so golden tests pin it.
pub fn fmt_utc(ms: u64) -> String {
    let seconds = (ms / 1_000) as i64;
    let days = seconds.div_euclid(86_400);
    let secs = seconds.rem_euclid(86_400);
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// File name for one fatal report: crash-<UTC>-<source>.log.
pub fn report_file_name(ms: u64, source: &str) -> String {
    let stamp = fmt_utc(ms).replace(':', "-");
    format!("crash-{stamp}-{source}.log")
}

/// The diagnostics directory under the Harness home.
pub fn diagnostics_dir() -> Option<PathBuf> {
    crate::history::home().map(|home| home.join("rune").join("diagnostics"))
}

/// Write one fatal report file, then prune to the newest REPORT_KEEP.
pub fn write_fatal_report(ms: u64, source: &str, body: &str) -> Result<PathBuf, String> {
    let dir = diagnostics_dir().ok_or("DSH home is unavailable")?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join(report_file_name(ms, source));
    std::fs::write(&path, body).map_err(|error| error.to_string())?;
    prune_reports(&dir, REPORT_KEEP);
    Ok(path)
}

fn prune_reports(dir: &std::path::Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name.starts_with("crash-") && name.ends_with(".log")).then_some(name)
        })
        .collect();
    names.sort();
    for name in names.iter().take(names.len().saturating_sub(keep)) {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_timestamps() {
        assert_eq!(fmt_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(fmt_utc(1_709_164_800_000), "2024-02-29T00:00:00Z");
        assert_eq!(fmt_utc(1_735_689_600_000), "2025-01-01T00:00:00Z");
        assert_eq!(
            report_file_name(0, "runtime"),
            "crash-1970-01-01T00-00-00Z-runtime.log"
        );
    }

    #[test]
    fn redacts_keys_bearer_tokens_paths_and_opaque_values() {
        let text = "token=abc123secret cookie: session=xyz Bearer eyJhbGciOiJIUzI1NiJ9.payloadpart.signaturepart1234567890 /home/u/.dsh/rune/remote-profiles.json password: hunter2";
        let out = redact(text);
        for leaked in [
            "abc123secret",
            "session=xyz",
            "eyJhbGciOiJIUzI1NiJ9",
            "hunter2",
            "remote-profiles.json",
        ] {
            assert!(!out.contains(leaked), "leaked {leaked}: {out}");
        }
        assert!(out.contains("[redacted]"), "{out}");
        assert!(
            out.contains("[redacted-path]") || !out.contains("remote-profiles"),
            "{out}"
        );
    }

    #[test]
    fn safe_text_passes_through() {
        let text = "runtime ready provider deepseek-official model deepseek-v4-pro session-123";
        assert_eq!(redact(text), text);
    }

    #[test]
    fn bounded_tail_keeps_the_end_and_notes_truncation() {
        let text = "x".repeat(70 * 1024) + "tail-marker";
        let out = bounded_tail(&text);
        assert!(out.starts_with("[truncated "), "{out}");
        assert!(out.ends_with("tail-marker"));
        assert!(out.len() <= REPORT_TAIL_BYTES + 64);
        assert_eq!(bounded_tail("short"), "short");
    }
}
