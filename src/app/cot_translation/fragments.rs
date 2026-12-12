//! Paragraph fragmentation for CoT translation (Web `reasoningFragments`).
//!
//! Faithful port of
//! `packages/experimental/client-ui-cot-translation/src/client/translation.ts:20-42`:
//! split at blank-line paragraph separators, then cut over-long paragraphs
//! at `maxTextChars` with whitespace backtracking. Every emitted fragment
//! keeps its original trailing whitespace in `suffix` so the display text
//! is fragments joined back with original separators.
//!
//! UTF-16 mapping: TS measures `maxTextChars` in UTF-16 code units and
//! cuts by UTF-16 index (trimming a trailing high surrogate so a pair is
//! never split). Rune strings are UTF-8, so lengths and cuts here track
//! UTF-16 code units while slicing only on char boundaries: a char counts
//! 1 unit when its code point is below U+10000 and 2 otherwise (surrogate
//! pair). The surrogate guard becomes "do not end a cut when its UTF-16
//! length would land inside a pair", which is exactly the boundary rule.

/// One source fragment and its untranslated separator whitespace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fragment {
    pub text: String,
    pub suffix: String,
    pub complete: bool,
}

fn utf16_len(text: &str) -> usize {
    text.chars()
        .map(|c| if (c as u32) >= 0x1_0000 { 2 } else { 1 })
        .sum()
}

/// Byte index ending the longest char-boundary prefix of `text` whose
/// UTF-16 length is <= `units`, plus the unit position of the next char.
fn prefix_byte_upto_units(text: &str, units: usize) -> (usize, usize) {
    let mut spent = 0usize;
    for (byte, ch) in text.char_indices() {
        let width = if (ch as u32) >= 0x1_0000 { 2 } else { 1 };
        if spent + width > units {
            return (byte, spent);
        }
        spent += width;
    }
    (text.len(), spent)
}

fn is_whitespace(ch: char) -> bool {
    ch.is_whitespace()
}

/// End of the leading whitespace run of `text` (byte index).
fn leading_ws_end(text: &str) -> usize {
    text.char_indices()
        .find(|(_, ch)| !is_whitespace(*ch))
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

/// Start of the last whitespace run within `prefix`, mirroring the JS
/// `/\s+\S*$/` search: the earliest index of a whitespace run from which
/// only non-whitespace follows to the end. `None` when there is none or
/// it starts at 0 (JS returns 0 and the `> 0` guard keeps the hard cut).
fn last_ws_run_start(prefix: &str) -> Option<usize> {
    let mut last: Option<usize> = None;
    let mut in_run = false;
    for (byte, ch) in prefix.char_indices() {
        if is_whitespace(ch) {
            if !in_run {
                last = Some(byte);
                in_run = true;
            }
        } else {
            in_run = false;
        }
    }
    last.filter(|byte| *byte > 0)
}

fn cut_oversize<'a>(remaining: &'a str, max_units: usize, out: &mut Vec<Fragment>) -> &'a str {
    let mut rest = remaining;
    while utf16_len(rest) > max_units {
        // Char-boundary cut at max_units: a pair straddling the limit is
        // excluded whole, matching the JS high-surrogate trim.
        let (byte, _) = prefix_byte_upto_units(rest, max_units);
        let prefix = &rest[..byte];
        let cut_byte = last_ws_run_start(prefix).unwrap_or(byte);
        let suffix_end = leading_ws_end(&rest[cut_byte..]) + cut_byte;
        out.push(Fragment {
            text: rest[..cut_byte].to_string(),
            suffix: rest[cut_byte..suffix_end].to_string(),
            complete: true,
        });
        rest = &rest[suffix_end..];
    }
    rest
}

/// Paragraph separator: a blank line, CRLF-tolerant
/// (`/\r?\n(?:[\t ]*\r?\n)+/`). Returns the absolute `(index, len)` of
/// the first match at or after `start`.
fn find_separator(text: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        // Match start: optional CR immediately before the first LF.
        let lf = if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i + 1
        } else if bytes[i] == b'\n' {
            i
        } else {
            i += 1;
            continue;
        };
        // One or more tab/space-only lines, each ending in LF (CRLF ok).
        let mut j = lf + 1;
        let mut lines = 0usize;
        loop {
            let mut k = j;
            while k < bytes.len() && (bytes[k] == b' ' || bytes[k] == b'\t') {
                k += 1;
            }
            if k + 1 < bytes.len() && bytes[k] == b'\r' && bytes[k + 1] == b'\n' {
                lines += 1;
                j = k + 2;
            } else if k < bytes.len() && bytes[k] == b'\n' {
                lines += 1;
                j = k + 1;
            } else {
                break;
            }
        }
        if lines > 0 {
            return Some((i, j - i));
        }
        i = lf + 1;
    }
    None
}

/// Split reasoning into completed paragraphs and request-sized fragments.
///
/// `running` marks a still-streaming reasoning: its last paragraph is
/// incomplete and never translated until the turn settles. `max_text_chars`
/// is the Host limit in UTF-16 code units (see module docs).
pub(crate) fn reasoning_fragments(text: &str, running: bool, max_text_chars: u64) -> Vec<Fragment> {
    let max_units = max_text_chars.max(1) as usize;
    let mut result: Vec<Fragment> = Vec::new();
    let mut start = 0usize;
    loop {
        let (para_end, sep_len) = find_separator(text, start).unwrap_or((text.len(), 0));
        let has_sep = para_end < text.len();
        let tail = cut_oversize(&text[start..para_end], max_units, &mut result);
        result.push(Fragment {
            text: tail.to_string(),
            suffix: text[para_end..para_end + sep_len].to_string(),
            complete: has_sep || !running,
        });
        if !has_sep {
            return result;
        }
        start = para_end + sep_len;
    }
}

/// Display text: translated fragments substituted where cached, original
/// text otherwise, suffixes always original (Web `emit` mapping).
pub(crate) fn emit_text(
    fragments: &[Fragment],
    cache: &std::collections::HashMap<String, String>,
) -> String {
    let mut out = String::new();
    for fragment in fragments {
        if fragment.complete {
            out.push_str(cache.get(&fragment.text).unwrap_or(&fragment.text));
        } else {
            out.push_str(&fragment.text);
        }
        out.push_str(&fragment.suffix);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(text: &str, suffix: &str, complete: bool) -> Fragment {
        Fragment {
            text: text.to_string(),
            suffix: suffix.to_string(),
            complete,
        }
    }

    #[test]
    fn splits_blank_line_paragraphs_preserving_separators() {
        assert_eq!(
            reasoning_fragments("one\n\ntwo\n\nthree", false, 4_000),
            vec![
                f("one", "\n\n", true),
                f("two", "\n\n", true),
                f("three", "", true),
            ]
        );
        // Multi-blank-line and tab/space-padded separators stay whole.
        assert_eq!(
            reasoning_fragments("a\n\n\n \t\nb", false, 4_000),
            vec![f("a", "\n\n\n \t\n", true), f("b", "", true)]
        );
        // Single newlines are not paragraph breaks.
        assert_eq!(
            reasoning_fragments("a\nb\nc", false, 4_000),
            vec![f("a\nb\nc", "", true)]
        );
    }

    #[test]
    fn crlf_separators_match_lf_ones() {
        assert_eq!(
            reasoning_fragments("one\r\n\r\ntwo", false, 4_000),
            vec![f("one", "\r\n\r\n", true), f("two", "", true)]
        );
        // Mixed line endings inside the separator run.
        assert_eq!(
            reasoning_fragments("one\r\n\n \r\ntwo", false, 4_000),
            vec![f("one", "\r\n\n \r\n", true), f("two", "", true)]
        );
        assert_eq!(
            reasoning_fragments("one\n\r\ntwo", false, 4_000),
            vec![f("one", "\n\r\n", true), f("two", "", true)]
        );
    }

    #[test]
    fn running_tail_is_incomplete_completed_is_not() {
        assert_eq!(
            reasoning_fragments("done\n\nstill going", true, 4_000),
            vec![f("done", "\n\n", true), f("still going", "", false)]
        );
        assert_eq!(
            reasoning_fragments("done\n\nstill going", false, 4_000),
            vec![f("done", "\n\n", true), f("still going", "", true)]
        );
        // A separator-terminated tail is complete even while running.
        assert_eq!(
            reasoning_fragments("done\n\n", true, 4_000),
            vec![f("done", "\n\n", true), f("", "", false)]
        );
    }

    #[test]
    fn oversize_cuts_backtrack_to_whitespace() {
        assert_eq!(
            reasoning_fragments("alpha beta gamma delta", false, 10),
            vec![
                f("alpha", " ", true),
                f("beta", " ", true),
                f("gamma", " ", true),
                f("delta", "", true),
            ]
        );
        // No whitespace in window: hard cut at the limit.
        assert_eq!(
            reasoning_fragments("abcdefghijklmno", false, 10),
            vec![f("abcdefghij", "", true), f("klmno", "", true)]
        );
        // Whitespace at position 0 does not backtrack (JS `> 0` guard):
        // the leading space stays inside the fragment text.
        assert_eq!(
            reasoning_fragments(" abcdefghijkl", false, 10),
            vec![f(" abcdefghi", "", true), f("jkl", "", true)]
        );
    }

    #[test]
    fn astral_chars_count_two_units_and_never_split() {
        // 6 emoji = 12 UTF-16 units; limit 10 cuts after 5 (JS trims the
        // high surrogate at unit 10, leaving 5 whole pairs).
        let text = "\u{1F600}".repeat(6);
        let frags = reasoning_fragments(&text, false, 10);
        assert_eq!(frags.len(), 2);
        assert_eq!(frags[0].text.chars().count(), 5);
        assert_eq!(frags[0].suffix, "");
        assert!(frags[0].complete);
        assert_eq!(frags[1].text.chars().count(), 1);
        // Backtrack with astral text (JS golden, limit 8 units): prefix
        // "😀😀 ab" backtracks to the last whitespace run, source
        // "😀😀 ab", suffix " ".
        assert_eq!(
            reasoning_fragments("\u{1F600}\u{1F600} ab cd", false, 8),
            vec![f("\u{1F600}\u{1F600} ab", " ", true), f("cd", "", true)]
        );
    }

    #[test]
    fn empty_and_whitespace_only_inputs_stay_whole() {
        assert_eq!(reasoning_fragments("", false, 4_000), vec![f("", "", true)]);
        assert_eq!(reasoning_fragments("", true, 4_000), vec![f("", "", false)]);
        assert_eq!(
            reasoning_fragments("   \n\n  ", false, 4_000),
            vec![f("   ", "\n\n", true), f("  ", "", true)]
        );
        assert_eq!(
            reasoning_fragments("\n\n\n", false, 4_000),
            vec![f("", "\n\n\n", true), f("", "", true)]
        );
    }

    #[test]
    fn emit_substitutes_only_complete_cached_fragments() {
        let frags = vec![
            f("one", "\n\n", true),
            f("two", "\n\n", true),
            f("tail", "", false),
        ];
        let mut cache = std::collections::HashMap::new();
        cache.insert("one".to_string(), "1".to_string());
        cache.insert("tail".to_string(), "IGNORED".to_string());
        assert_eq!(emit_text(&frags, &cache), "1\n\ntwo\n\ntail");
    }

    #[test]
    fn unit_helpers_keep_char_boundaries() {
        let text = "a\u{1F600}b"; // units: 1 + 2 + 1
        assert_eq!(utf16_len(text), 4);
        assert_eq!(prefix_byte_upto_units(text, 2), (1, 1)); // pair excluded
        assert_eq!(prefix_byte_upto_units(text, 3), (1 + 4, 3));
    }
}
