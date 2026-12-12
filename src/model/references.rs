//! Pure @reference segmentation for rendered user text.

/// One run of user text: plain prose or a known file reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Ordinary text, kept exactly as written.
    Text(String),
    /// A known workspace path named with an @ prefix (without the @).
    Reference(String),
}

/// Split text into plain and reference segments.
///
/// A reference is an @ at a word boundary followed by a known path; trailing
/// sentence punctuation stays with the following plain text.
pub fn reference_segments(text: &str, known_paths: &[String]) -> Vec<Segment> {
    if known_paths.is_empty() || !text.contains('@') {
        return vec![Segment::Text(text.to_string())];
    }
    let mut segments = Vec::new();
    let mut plain = String::new();
    let mut chars = text.char_indices().peekable();
    let mut at_boundary = true;
    while let Some((index, ch)) = chars.next() {
        if ch == '@' && at_boundary {
            let rest = &text[index + 1..];
            let token_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let token = &rest[..token_end];
            let trimmed = token.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
            if !trimmed.is_empty() && known_paths.iter().any(|path| path == trimmed) {
                if !plain.is_empty() {
                    segments.push(Segment::Text(std::mem::take(&mut plain)));
                }
                segments.push(Segment::Reference(trimmed.to_string()));
                let consumed = trimmed.chars().count();
                for _ in 0..consumed {
                    chars.next();
                }
                at_boundary = false;
                continue;
            }
        }
        plain.push(ch);
        at_boundary = ch.is_whitespace();
    }
    if !plain.is_empty() || segments.is_empty() {
        segments.push(Segment::Text(plain));
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_known_references_and_keeps_punctuation() {
        let known = vec!["src/a.rs".to_string(), "src/b.rs".to_string()];
        let segments = reference_segments(
            "check @src/a.rs, then @src/b.rs. also @unknown.rs and mail@src/a.rs",
            &known,
        );
        assert_eq!(
            segments,
            vec![
                Segment::Text("check ".to_string()),
                Segment::Reference("src/a.rs".to_string()),
                Segment::Text(", then ".to_string()),
                Segment::Reference("src/b.rs".to_string()),
                Segment::Text(". also @unknown.rs and mail@src/a.rs".to_string()),
            ]
        );
    }

    #[test]
    fn no_known_paths_keeps_one_plain_segment() {
        assert_eq!(
            reference_segments("@src/a.rs", &[]),
            vec![Segment::Text("@src/a.rs".to_string())]
        );
    }
}
