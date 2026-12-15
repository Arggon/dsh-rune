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

fn leading_ws_end(text: &str) -> usize {
    text.char_indices()
        .find(|(_, ch)| !is_whitespace(*ch))
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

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

fn find_separator(text: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        let lf = if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i + 1
        } else if bytes[i] == b'\n' {
            i
        } else {
            i += 1;
            continue;
        };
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
        assert_eq!(
            reasoning_fragments("a\n\n\n \t\nb", false, 4_000),
            vec![f("a", "\n\n\n \t\n", true), f("b", "", true)]
        );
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
        assert_eq!(
            reasoning_fragments("abcdefghijklmno", false, 10),
            vec![f("abcdefghij", "", true), f("klmno", "", true)]
        );
        assert_eq!(
            reasoning_fragments(" abcdefghijkl", false, 10),
            vec![f(" abcdefghi", "", true), f("jkl", "", true)]
        );
    }

    #[test]
    fn astral_chars_count_two_units_and_never_split() {
        let text = "\u{1F600}".repeat(6);
        let frags = reasoning_fragments(&text, false, 10);
        assert_eq!(frags.len(), 2);
        assert_eq!(frags[0].text.chars().count(), 5);
        assert_eq!(frags[0].suffix, "");
        assert!(frags[0].complete);
        assert_eq!(frags[1].text.chars().count(), 1);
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
