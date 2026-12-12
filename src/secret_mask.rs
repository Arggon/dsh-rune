//! Credential display masking for sent user text, ported from Web's
//! `ui-secret-mask` (`credential-formats.ts`, `credential-scanner.ts`,
//! `credential-masks.ts`, and its regex-oracle test specification).
//!
//! A value is recognized by its published format alone: provider key and
//! token prefixes, JSON Web Tokens, private key blocks, and the password of
//! an address that carries credentials. Free-form passwords and `name=value`
//! assignments have no such format and stay plain. Masking changes only the
//! drawn text; the stored message keeps the original characters.

use std::collections::HashMap;

/// Character that replaces each hidden credential character.
const MASK: char = '*';
/// Leading characters of a prefixed key left readable: the prefix and little else.
const VISIBLE_PREFIX: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    KeyBlock,
    Address,
    Prefixed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    Key,
    Alnum,
    Word,
    AlnumDash,
    UpperAlnum,
}

impl Run {
    fn contains(self, c: char) -> bool {
        match self {
            Run::Key => c.is_ascii_alphanumeric() || c == '_' || c == '-',
            Run::Alnum => c.is_ascii_alphanumeric(),
            Run::Word => c.is_ascii_alphanumeric() || c == '_',
            Run::AlnumDash => c.is_ascii_alphanumeric() || c == '-',
            Run::UpperAlnum => c.is_ascii_uppercase() || c.is_ascii_digit(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Run,
    Bounded,
    Sk,
    Google,
    Jwt,
}

struct Format {
    literal: &'static str,
    shape: Shape,
    run: Run,
    min: usize,
    max: usize,
}

const fn prefixed(literal: &'static str, shape: Shape, run: Run, min: usize, max: usize) -> Format {
    Format {
        literal,
        shape,
        run,
        min,
        max,
    }
}

/// Every prefixed format matches more than the 8 characters a mask leaves readable.
const FORMATS: &[Format] = &[
    prefixed("sk-", Shape::Sk, Run::Key, 20, 0),
    prefixed("AIza", Shape::Google, Run::Key, 35, 0),
    prefixed("ghp_", Shape::Run, Run::Alnum, 36, 0),
    prefixed("gho_", Shape::Run, Run::Alnum, 36, 0),
    prefixed("ghu_", Shape::Run, Run::Alnum, 36, 0),
    prefixed("ghs_", Shape::Run, Run::Alnum, 36, 0),
    prefixed("ghr_", Shape::Run, Run::Alnum, 36, 0),
    prefixed("github_pat_", Shape::Run, Run::Word, 22, 0),
    prefixed("glpat-", Shape::Run, Run::Key, 20, 0),
    prefixed("npm_", Shape::Run, Run::Alnum, 36, 0),
    prefixed("hf_", Shape::Run, Run::Alnum, 30, 0),
    prefixed("AKIA", Shape::Bounded, Run::UpperAlnum, 16, 16),
    prefixed("ASIA", Shape::Bounded, Run::UpperAlnum, 16, 16),
    prefixed("LTAI", Shape::Bounded, Run::Alnum, 12, 20),
    prefixed("AKID", Shape::Bounded, Run::Alnum, 28, 36),
    prefixed("xoxa-", Shape::Run, Run::AlnumDash, 10, 0),
    prefixed("xoxb-", Shape::Run, Run::AlnumDash, 10, 0),
    prefixed("xoxp-", Shape::Run, Run::AlnumDash, 10, 0),
    prefixed("xoxr-", Shape::Run, Run::AlnumDash, 10, 0),
    prefixed("xoxs-", Shape::Run, Run::AlnumDash, 10, 0),
    prefixed("sk_live_", Shape::Run, Run::Alnum, 16, 0),
    prefixed("sk_test_", Shape::Run, Run::Alnum, 16, 0),
    prefixed("rk_live_", Shape::Run, Run::Alnum, 16, 0),
    prefixed("rk_test_", Shape::Run, Run::Alnum, 16, 0),
    prefixed("whsec_", Shape::Run, Run::Alnum, 24, 0),
    prefixed("eyJ", Shape::Jwt, Run::Key, 8, 2048),
];

struct Candidate {
    start: usize,
    end: usize,
    kind: Kind,
    order: u32,
}

/// Return `text` with every recognized credential drawn masked.
pub fn mask_secrets(text: &str) -> String {
    // Every literal begins with one of these bytes; without one, no format can match.
    if !text.bytes().any(|b| {
        matches!(
            b,
            b'-' | b':' | b's' | b'A' | b'g' | b'n' | b'h' | b'L' | b'x' | b'r' | b'w' | b'e'
        )
    }) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut candidates = Vec::new();
    let mut block_ends: HashMap<usize, usize> = HashMap::new();
    for at in 0..chars.len() {
        if starts_at(&chars, at, "-----BEGIN ")
            && let Some(end) = key_block_end(&chars, at, &mut block_ends)
        {
            candidates.push(Candidate {
                start: at,
                end,
                kind: Kind::KeyBlock,
                order: 0,
            });
        }
        if starts_at(&chars, at, "://")
            && let Some((start, end)) = address_password(&chars, at)
        {
            candidates.push(Candidate {
                start,
                end,
                kind: Kind::Address,
                order: 1,
            });
        }
        for (index, format) in FORMATS.iter().enumerate() {
            if starts_at(&chars, at, format.literal)
                && let Some(end) = prefixed_end(&chars, at, format)
            {
                candidates.push(Candidate {
                    start: at,
                    end,
                    kind: Kind::Prefixed,
                    order: 2 + index as u32,
                });
            }
        }
    }
    if candidates.is_empty() {
        return text.to_string();
    }
    // Same-start ties resolve by ascending kind order; overlapping candidates
    // join the earliest one and take its mask.
    candidates.sort_by_key(|c| (c.start, c.order));
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    let mut index = 0;
    while index < candidates.len() {
        let start = candidates[index].start;
        let mut end = candidates[index].end;
        let kind = candidates[index].kind;
        index += 1;
        while index < candidates.len() && candidates[index].start < end {
            end = end.max(candidates[index].end);
            index += 1;
        }
        out.extend(&chars[cursor..start]);
        out.push_str(&masked(&chars, start, end, kind));
        cursor = end;
    }
    out.extend(&chars[cursor..]);
    out
}

fn starts_at(chars: &[char], at: usize, literal: &str) -> bool {
    at + literal.len() <= chars.len()
        && literal
            .bytes()
            .zip(&chars[at..])
            .all(|(b, c)| u32::from(*c) == u32::from(b))
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn run_end(chars: &[char], start: usize, run: Run) -> usize {
    let mut end = start;
    while end < chars.len() && run.contains(chars[end]) {
        end += 1;
    }
    end
}

/// End of the prefixed credential whose literal starts at `at`, or None.
fn prefixed_end(chars: &[char], at: usize, format: &Format) -> Option<usize> {
    if at > 0 && is_word(chars[at - 1]) {
        return None;
    }
    let start = at + format.literal.len();
    if format.shape == Shape::Sk {
        // At least 20 key characters, with a digit among the first 256.
        let end = run_end(chars, start, Run::Key);
        let window = &chars[start..(start + (end - start).min(256)).min(chars.len())];
        return (end - start >= format.min && window.iter().any(|c| c.is_ascii_digit()))
            .then_some(end);
    }
    let end = run_end(chars, start, format.run);
    let length = end - start;
    if length < format.min {
        return None;
    }
    match format.shape {
        Shape::Run => Some(end),
        // Exactly `min` characters; a longer run's tail stays plain.
        Shape::Google => Some(start + format.min),
        Shape::Bounded => {
            (length <= format.max && (end == chars.len() || !is_word(chars[end]))).then_some(end)
        }
        Shape::Jwt => {
            if length > format.max || !starts_at(chars, end, ".eyJ") {
                return None;
            }
            let payload_start = end + 4;
            let payload_end = run_end(chars, payload_start, Run::Key);
            if payload_end - payload_start < format.min || chars.get(payload_end) != Some(&'.') {
                return None;
            }
            let signature_end = run_end(chars, payload_end + 1, Run::Key);
            (signature_end - (payload_end + 1) >= format.min).then_some(signature_end)
        }
        Shape::Sk => unreachable!(),
    }
}

/// Offset after `[A-Z0-9 ]{0,40}PRIVATE KEY-----` at `start`, or None; reads at most 52 characters.
fn label_end(chars: &[char], start: usize) -> Option<usize> {
    let mut index = start;
    while index < chars.len()
        && index < start + 52
        && (chars[index].is_ascii_uppercase()
            || chars[index].is_ascii_digit()
            || chars[index] == ' ')
    {
        index += 1;
    }
    let tail = index.checked_sub("PRIVATE KEY".len())?;
    (index < start + 52 && tail >= start && starts_at(chars, tail, "PRIVATE KEY-----"))
        .then_some(tail + "PRIVATE KEY-----".len())
}

/// End of the `-----BEGIN [A-Z0-9 ]{0,40}PRIVATE KEY-----` block at `at`: after
/// its first complete `END` line, or the end of the text; None for an invalid header.
fn key_block_end(chars: &[char], at: usize, cache: &mut HashMap<usize, usize>) -> Option<usize> {
    let header = label_end(chars, at + "-----BEGIN ".len())?;
    if let Some(&end) = cache.get(&header) {
        return Some(end);
    }
    let mut end = chars.len();
    for line in header..chars.len() {
        if starts_at(chars, line, "-----END ")
            && let Some(found) = label_end(chars, line + "-----END ".len())
        {
            end = found;
            break;
        }
    }
    cache.insert(header, end);
    Some(end)
}

/// Whether `\b[a-z][a-z0-9+.-]{1,15}` ends at `at`; reads at most 17 characters back.
fn scheme_before(chars: &[char], at: usize) -> bool {
    let lowest = at.saturating_sub(16);
    for start in lowest..at {
        if at - start < 2 {
            continue;
        }
        let first = chars[start];
        if !first.is_ascii_lowercase() || (start > 0 && is_word(chars[start - 1])) {
            continue;
        }
        if chars[start + 1..at]
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-'))
        {
            return true;
        }
    }
    false
}

/// JavaScript `\s`, including the wide spaces above ASCII.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// The password in `\b[a-z][a-z0-9+.-]{1,15}://[^\s/:@?#]{0,256}:[^\s/@?#]+@`
/// for the `://` at `at`, as a `(start, end)` range; neither part crosses `?` or `#`.
fn address_password(chars: &[char], at: usize) -> Option<(usize, usize)> {
    if !scheme_before(chars, at) {
        return None;
    }
    let user_start = at + 3;
    let mut user_end = user_start;
    while user_end < chars.len()
        && !is_js_space(chars[user_end])
        && !matches!(chars[user_end], '/' | ':' | '@' | '?' | '#')
    {
        user_end += 1;
    }
    if user_end - user_start > 256 || chars.get(user_end) != Some(&':') {
        return None;
    }
    let start = user_end + 1;
    let mut end = start;
    while end < chars.len()
        && !is_js_space(chars[end])
        && !matches!(chars[end], '/' | '@' | '?' | '#')
    {
        end += 1;
    }
    (end > start && chars.get(end) == Some(&'@')).then_some((start, end))
}

/// `chars[start..end]` with every character except line breaks replaced by one mark.
fn range_mask(chars: &[char], start: usize, end: usize) -> String {
    let mut out = String::new();
    for &c in &chars[start..end] {
        out.push(if c == '\n' || c == '\r' { c } else { MASK });
    }
    out
}

fn masked(chars: &[char], start: usize, end: usize, kind: Kind) -> String {
    match kind {
        Kind::Address => range_mask(chars, start, end),
        Kind::Prefixed => {
            let keep = (start + VISIBLE_PREFIX).min(end);
            let mut out: String = chars[start..keep].iter().collect();
            out.push_str(&range_mask(chars, keep, end));
            out
        }
        Kind::KeyBlock => {
            // Keep the BEGIN line, the END line when present, and every line break;
            // a block written on one line is masked whole.
            let body_start = (start..end)
                .find(|&i| chars[i] == '\n')
                .map_or(start, |i| i + 1);
            let mut body_end = end;
            if end >= body_start + 9 {
                for index in (body_start..=end - 9).rev() {
                    if chars[index] == '\n' && starts_at(chars, index + 1, "-----END") {
                        body_end = index;
                        break;
                    }
                }
            }
            let mut out: String = chars[start..body_start].iter().collect();
            out.push_str(&range_mask(chars, body_start, body_end));
            out.extend(&chars[body_end..end]);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Samples are assembled at run time so the source holds no literal in a credential format.
    fn hex(length: usize) -> String {
        "0123456789abcdef".repeat(8).chars().take(length).collect()
    }
    fn mixed(length: usize) -> String {
        "a1B2c3D4e5F6g7H8i9J0"
            .repeat(8)
            .chars()
            .take(length)
            .collect()
    }
    fn stars(length: usize) -> String {
        MASK.to_string().repeat(length)
    }
    fn masked_prefixed(value: &str) -> String {
        let keep: String = value.chars().take(VISIBLE_PREFIX).collect();
        format!("{keep}{}", stars(value.chars().count() - VISIBLE_PREFIX))
    }
    fn dashes() -> String {
        "-".repeat(5)
    }
    fn begin_line(label: &str) -> String {
        if label.is_empty() {
            format!("{}BEGIN PRIVATE KEY{}", dashes(), dashes())
        } else {
            format!("{}BEGIN {label} PRIVATE KEY{}", dashes(), dashes())
        }
    }
    fn end_line(label: &str) -> String {
        if label.is_empty() {
            format!("{}END PRIVATE KEY{}", dashes(), dashes())
        } else {
            format!("{}END {label} PRIVATE KEY{}", dashes(), dashes())
        }
    }

    #[test]
    fn recognizes_each_format_inside_a_sentence() {
        let samples: Vec<(&str, String)> = vec![
            ("model-service key", format!("sk-{}", hex(32))),
            (
                "project-scoped model-service key",
                format!("sk-proj-{}", mixed(48)),
            ),
            ("Google API key", format!("AIza{}", mixed(35))),
            ("GitHub classic token", format!("ghp_{}", mixed(36))),
            ("GitHub oauth token", format!("gho_{}", mixed(36))),
            ("GitHub user-to-server token", format!("ghu_{}", mixed(36))),
            (
                "GitHub server-to-server token",
                format!("ghs_{}", mixed(36)),
            ),
            ("GitHub refresh token", format!("ghr_{}", mixed(36))),
            (
                "GitHub fine-grained token",
                format!("github_pat_{}_{}", mixed(22), mixed(59)),
            ),
            ("GitLab token", format!("glpat-{}", mixed(20))),
            ("npm token", format!("npm_{}", mixed(36))),
            ("Hugging Face token", format!("hf_{}", mixed(34))),
            ("AWS access key ID", format!("AKIA{}", "ABCDEFGHIJ234567")),
            (
                "temporary AWS access key ID",
                format!("ASIA{}", "ABCDEFGHIJ234567"),
            ),
            ("Alibaba Cloud AccessKey ID", format!("LTAI{}", mixed(20))),
            ("Tencent Cloud SecretId", format!("AKID{}", mixed(32))),
            ("Slack token", format!("xoxb-1234567890-{}", mixed(24))),
            ("Slack app token", format!("xoxa-{}", mixed(24))),
            ("Stripe secret key", format!("sk_live_{}", mixed(24))),
            ("Stripe test secret key", format!("sk_test_{}", mixed(24))),
            ("Stripe restricted key", format!("rk_test_{}", mixed(24))),
            ("Stripe webhook secret", format!("whsec_{}", mixed(32))),
            (
                "JSON Web Token",
                format!("eyJ{}.eyJ{}.{}", mixed(17), mixed(30), mixed(43)),
            ),
        ];
        for (name, sample) in &samples {
            let text = format!("用 {sample} 试试");
            assert_eq!(
                mask_secrets(&text),
                format!("用 {} 试试", masked_prefixed(sample)),
                "{name}"
            );
        }
    }

    #[test]
    fn leaves_text_without_credentials_unchanged() {
        let cases: Vec<String> = vec![
            String::new(),
            "   \n\n  ".to_string(),
            "把密码改一下，token 用量也看看，password=hunter2".to_string(),
            "sk-button-primary-large-rounded".to_string(),
            "sk-12345".to_string(),
            format!("task-{}", hex(32)),
            hex(40),
            "123e4567-e89b-12d3-a456-426614174000".to_string(),
            "https://example.com:8080/a@b https://user@example.com/x git@github.com:o/r.git".to_string(),
            "https://example.com:8443?email=alice@example.org https://example.com:8443#alice@example.org".to_string(),
            format!("HTTPS://user:{}@host", "p4ss".to_string()),
            format!("a://u:{}@h", "p4ss".to_string()),
            format!("postgres://{}:{}@db", "u".repeat(257), "p4ss"),
            format!("postgres://u:{}@db", "p?ss"),
            // Seventeen upper-alnum characters after AKIA: over the bounded length.
            format!("AKIA{} ", "ABCDEFGHIJ2345678"),
            // Sixteen, but a word character follows, so there is no boundary.
            format!("AKIA{}a", "ABCDEFGHIJ234567"),
            format!("AKID{} ", mixed(40)),
        ];
        for text in &cases {
            assert_eq!(mask_secrets(text), *text, "{text:?}");
        }
    }

    #[test]
    fn masks_a_key_and_keeps_eight_characters() {
        let key = format!("sk-{}", hex(32));
        assert_eq!(
            mask_secrets(&format!("{key}用这个")),
            format!("{}用这个", masked_prefixed(&key))
        );
        // The e2e golden shape: a seeded user message carrying one credential.
        let prompt = format!("{key} is the key for this task.");
        assert_eq!(
            mask_secrets(&prompt),
            format!("{} is the key for this task.", masked_prefixed(&key))
        );
    }

    #[test]
    fn masks_only_the_password_of_an_address() {
        let password = "p4ss-W0rd";
        let text = format!("postgres://admin:{password}@db.internal:5432/app");
        assert_eq!(
            mask_secrets(&text),
            format!("postgres://admin:{}@db.internal:5432/app", stars(9))
        );
        // No user name at all.
        let text = format!("redis://:{password}@cache:6379/0");
        assert_eq!(
            mask_secrets(&text),
            format!("redis://:{}@cache:6379/0", stars(9))
        );
        // A token used as the password is masked completely, not to eight characters.
        let token = format!("ghp_{}", mixed(36));
        let text = format!("git clone https://x-access-token:{token}@github.com/o/r.git");
        assert_eq!(
            mask_secrets(&text),
            format!(
                "git clone https://x-access-token:{}@github.com/o/r.git",
                stars(token.chars().count())
            )
        );
        // One mark per code point: an astral character is one mark.
        let text = format!("postgres://u:p{}x@db", "🙂");
        assert_eq!(mask_secrets(&text), format!("postgres://u:{}@db", stars(3)));
        // A 256-character user name is still an address; 257 is not (covered above).
        let text = format!("postgres://{}:p4ss@db", "u".repeat(256));
        assert_eq!(
            mask_secrets(&text),
            format!("postgres://{}:{}@db", "u".repeat(256), stars(4))
        );
    }

    #[test]
    fn masks_a_key_in_an_address_user_name_and_the_password_separately() {
        let key = format!("sk-{}", hex(32));
        let token = format!("ghp_{}", mixed(36));
        let text = format!("https://{key}:p4ss-W0rd@api.example.com {token}");
        let expected = format!(
            "https://{}:{}@api.example.com {}",
            masked_prefixed(&key),
            stars(9),
            masked_prefixed(&token)
        );
        assert_eq!(mask_secrets(&text), expected);
    }

    #[test]
    fn joins_overlapping_matches_under_the_earliest_mask() {
        let slack = "xoxb-1234567890-".to_string();
        let key = format!("sk-abc_{}", mixed(20));
        let merged = format!("{slack}{key}");
        assert_eq!(
            mask_secrets(&format!("{merged} 完")),
            format!("{} 完", masked_prefixed(&merged))
        );
        // LTAI bounded run swallows the following AIza text at a word boundary.
        let text = format!("LTAI{} ", "zaa1B2c3D4e5F6");
        assert_eq!(
            mask_secrets(&text),
            format!("{} ", masked_prefixed("LTAIzaa1B2c3D4e5F6"))
        );
    }

    #[test]
    fn google_key_matches_exactly_35_characters() {
        let sample = format!("AIza{}", mixed(36));
        let head: String = sample.chars().take(39).collect();
        let tail: String = sample.chars().skip(39).collect();
        assert_eq!(
            mask_secrets(&sample),
            format!("{}{tail}", masked_prefixed(&head))
        );
    }

    #[test]
    fn masks_private_key_bodies_and_keeps_header_and_footer_lines() {
        let begin = begin_line("OPENSSH");
        let end = end_line("OPENSSH");
        let block = [
            begin.clone(),
            "b3BlbnNzaC1rZXk".into(),
            "AAAAB3NzaC1yc2E=".into(),
            end.clone(),
        ]
        .join("\n");
        let text = format!("私钥在这\n{block}\n帮我配一下");
        let expected_masked = [begin.clone(), stars(15), stars(16), end.clone()].join("\n");
        assert_eq!(
            mask_secrets(&text),
            format!("私钥在这\n{expected_masked}\n帮我配一下")
        );

        // CRLF line endings keep their carriage returns.
        let begin = begin_line("");
        let end = end_line("");
        let text = [begin.clone(), "MIIEvQIBADANBgkq".into(), end.clone()].join("\r\n");
        assert_eq!(
            mask_secrets(&text),
            [begin.clone(), stars(16), end.clone()].join("\r\n")
        );

        // A block cut off before its END line masks to the end of the text.
        let begin = begin_line("RSA");
        let text = format!("{begin}\nMIIEowIBAAKCAQEA");
        assert_eq!(mask_secrets(&text), format!("{begin}\n{}", stars(16)));

        // Body lines count one mark per code point.
        let body: String = ["a", "🙂", "b", "🙂", "c", "🙂", "x", "🙂"].concat();
        let text = [begin_line(""), body, end_line("")].join("\n");
        assert_eq!(
            mask_secrets(&text),
            [begin_line(""), stars(8), end_line("")].join("\n")
        );
    }

    #[test]
    fn masks_one_line_and_long_private_key_blocks() {
        let begin = begin_line("");
        let end = end_line("");
        let block = format!("{begin}abcd{end}");
        let masked_block = stars(block.chars().count());
        assert_eq!(mask_secrets(&block), masked_block);
        assert_eq!(
            mask_secrets(&format!("{block} {block} 完")),
            format!("{masked_block} {masked_block} 完")
        );
        // Body lines longer than four thousand characters, before either line break.
        let text = format!(
            "{begin}\n{}\r\n{}\nC\n{end}",
            "A".repeat(5_000),
            "B".repeat(5_000)
        );
        let expected = format!(
            "{begin}\n{}\r\n{}\n{}\n{end}",
            stars(5_000),
            stars(5_000),
            stars(1)
        );
        assert_eq!(mask_secrets(&text), expected);
    }

    #[test]
    fn finds_a_private_key_block_after_a_key_prefix_stub() {
        let begin = begin_line("RSA");
        let end = end_line("RSA");
        let block = [begin.clone(), "MIIEowIBAAKCAQEA".into(), end.clone()].join("\n");
        let masked_block = [begin, stars(16), end].join("\n");
        for prefix in ["sk-", "glpat-", "xoxb-"] {
            let stub = &prefix[..prefix.len() - 1];
            assert_eq!(
                mask_secrets(&format!("x{stub}{block}")),
                format!("x{stub}{masked_block}"),
                "{prefix}"
            );
        }
    }

    #[test]
    fn joins_a_private_key_block_inside_a_key_and_hides_addresses_in_blocks() {
        let key = format!("sk-{}", hex(20));
        let block = [begin_line("RSA"), "MIIE".into(), end_line("RSA")].join("\r\n");
        let text = format!("{key}{block}");
        let tail: String = text
            .chars()
            .skip(8)
            .collect::<String>()
            .split("\r\n")
            .map(|line| stars(line.chars().count()))
            .collect::<Vec<_>>()
            .join("\r\n");
        let head: String = text.chars().take(8).collect();
        assert_eq!(mask_secrets(&text), format!("{head}{tail}"));

        // An address inside a block is masked as part of the block.
        let inner_key = format!("sk-{}", hex(32));
        let block = [
            begin_line(""),
            "https://u:p4ss@host".into(),
            inner_key.clone(),
            end_line(""),
        ]
        .join("\n");
        let expected = [
            begin_line(""),
            stars(19),
            stars(inner_key.chars().count()),
            end_line(""),
        ]
        .join("\n");
        assert_eq!(
            mask_secrets(&format!("{block}\n用这个")),
            format!("{expected}\n用这个")
        );
    }

    #[test]
    fn masks_a_key_longer_than_four_thousand_characters() {
        let key = format!("sk-{}{}", hex(16), "a".repeat(5_000));
        assert_eq!(
            mask_secrets(&format!("{key} 完")),
            format!("{} 完", masked_prefixed(&key))
        );
    }
}
