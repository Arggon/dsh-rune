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

/// One run of display text: literal text, or a credential with its masked
/// drawing and its original value (kept so an interactive surface can reveal
/// just this value, and so concatenation of the raw parts rebuilds the input).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaskSegment {
    Plain(String),
    Secret { masked: String, raw: String },
}

/// Return `text` with every recognized credential drawn masked.
/// Prod rendering uses `mask_segments` (reveal segments); this joined
/// form is the test oracle for segment equivalence.
#[cfg(test)]
pub fn mask_secrets(text: &str) -> String {
    mask_segments(text)
        .into_iter()
        .map(|segment| match segment {
            MaskSegment::Plain(text) => text,
            MaskSegment::Secret { masked, .. } => masked,
        })
        .collect()
}

/// Split `text` into plain and credential segments. Concatenating the plain
/// parts and the `raw` values in order reproduces `text` exactly.
pub fn mask_segments(text: &str) -> Vec<MaskSegment> {
    // Every literal begins with one of these bytes; without one, no format can match.
    if !text.bytes().any(|b| {
        matches!(
            b,
            b'-' | b':' | b's' | b'A' | b'g' | b'n' | b'h' | b'L' | b'x' | b'r' | b'w' | b'e'
        )
    }) {
        return vec![MaskSegment::Plain(text.to_string())];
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
        return vec![MaskSegment::Plain(text.to_string())];
    }
    // Same-start ties resolve by ascending kind order; overlapping candidates
    // join the earliest one and take its mask.
    candidates.sort_by_key(|c| (c.start, c.order));
    let mut segments = Vec::new();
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
        if cursor < start {
            segments.push(MaskSegment::Plain(chars[cursor..start].iter().collect()));
        }
        segments.push(MaskSegment::Secret {
            masked: masked(&chars, start, end, kind),
            raw: chars[start..end].iter().collect(),
        });
        cursor = end;
    }
    if cursor < chars.len() {
        segments.push(MaskSegment::Plain(chars[cursor..].iter().collect()));
    }
    segments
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
mod tests;
