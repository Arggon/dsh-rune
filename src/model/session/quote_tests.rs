use super::*;

fn draft_quote(offset: u32, text: &str) -> DraftQuote {
    DraftQuote {
        offset,
        length: utf16_len(&format_quote_text(text)),
        text: text.to_string(),
        summary: None,
    }
}

#[test]
fn single_line() {
    assert_eq!(format_quote_text("hello"), "> hello");
}

#[test]
fn multi_line_prefixes_every_line() {
    assert_eq!(format_quote_text("a\nb\nc"), "> a\n> b\n> c");
}

#[test]
fn trailing_newline_yields_a_final_bare_prefix() {
    assert_eq!(format_quote_text("a\n"), "> a\n> ");
}

#[test]
fn empty_lines_inside_get_a_bare_prefix() {
    assert_eq!(format_quote_text("a\n\nb"), "> a\n> \n> b");
}

#[test]
fn empty_string_is_one_bare_prefix() {
    assert_eq!(format_quote_text(""), "> ");
}

#[test]
fn lines_already_starting_with_gt_are_double_prefixed() {
    assert_eq!(format_quote_text("> quoted"), "> > quoted");
    assert_eq!(format_quote_text(">a\n>>b"), "> >a\n> >>b");
}

#[test]
fn crlf_and_cr_normalize_to_lf() {
    assert_eq!(format_quote_text("a\r\nb\rc"), "> a\n> b\n> c");
    assert_eq!(format_quote_text("a\r\n"), "> a\n> ");
}

#[test]
fn utf16_len_counts_astral_chars_as_two_units() {
    assert_eq!(utf16_len(""), 0);
    assert_eq!(utf16_len("abc"), 3);
    assert_eq!(utf16_len("é"), 1);
    assert_eq!(utf16_len("😀"), 2);
    assert_eq!(utf16_len("a😀b"), 4);
}

#[test]
fn draft_slice_resolves_utf16_ranges_including_astral() {
    let draft = "a😀> hi";
    assert_eq!(draft_slice(draft, 0, 1), Some("a"));
    assert_eq!(draft_slice(draft, 1, 3), Some("😀"));
    assert_eq!(draft_slice(draft, 3, 7), Some("> hi"));
    assert_eq!(draft_slice(draft, 7, 7), Some(""));
    assert_eq!(draft_slice(draft, 2, 3), None, "inside a surrogate pair");
    assert_eq!(draft_slice(draft, 0, 99), None, "past the text");
    assert_eq!(draft_slice(draft, 5, 4), None, "inverted range");
}

#[test]
fn byte_at_unit_maps_utf16_offsets_to_bytes() {
    let draft = "a😀b";
    assert_eq!(byte_at_unit(draft, 0), Some(0));
    assert_eq!(byte_at_unit(draft, 1), Some(1));
    assert_eq!(byte_at_unit(draft, 2), None, "inside a surrogate pair");
    assert_eq!(byte_at_unit(draft, 3), Some(5));
    assert_eq!(byte_at_unit(draft, 4), Some(6));
    assert_eq!(byte_at_unit(draft, 5), None);
}

#[test]
fn quote_matches_only_its_exact_slice() {
    let draft = "hi > one\n> two tail";
    let quote = draft_quote(3, "one\ntwo");
    assert!(quote.matches(draft));
    let shifted = DraftQuote {
        offset: 4,
        ..quote.clone()
    };
    assert!(!shifted.matches(draft), "off-by-one span is stale");
    let edited = "hi > one\n> TWO tail";
    assert!(!quote.matches(edited), "edited bytes invalidate the span");
}

#[test]
fn quote_preview_is_the_clipped_first_nonempty_line() {
    assert_eq!(draft_quote(0, "hello\nworld").preview(), "hello");
    assert_eq!(draft_quote(0, "\n\n  spaced  \nrest").preview(), "spaced");
    assert_eq!(
        draft_quote(0, &"x".repeat(80)).preview(),
        format!("{}…", "x".repeat(48))
    );
    assert_eq!(draft_quote(0, "").preview(), "");
}

#[test]
fn shift_quotes_shifts_after_and_drops_overlapping() {
    // Draft: "> a" (0..3) then " mid " then "> b" (8..11).
    let mut quotes = vec![draft_quote(0, "a"), draft_quote(8, "b")];
    // Insert two chars at offset 3 (right after the first quote):
    // the first span ends exactly at the edit start and survives;
    // the second shifts by +2.
    shift_quotes(&mut quotes, 3, 3, 2);
    assert_eq!(quotes.len(), 2);
    assert_eq!(quotes[0].offset, 0);
    assert_eq!(quotes[1].offset, 10);
    // Deleting inside the first span drops it; the second shifts -1.
    shift_quotes(&mut quotes, 1, 2, -1);
    let remaining: Vec<u32> = quotes.iter().map(|q| q.offset).collect();
    assert_eq!(remaining, [9], "overlap dropped, later span shifted");
    // An edit covering a span wholesale drops it too.
    shift_quotes(&mut quotes, 0, 20, -20);
    assert!(quotes.is_empty());
}

#[test]
fn valid_quotes_drops_mismatched_spans() {
    let good = draft_quote(0, "a");
    let bad = draft_quote(0, "b");
    let valid = valid_quotes("> a", &[good.clone(), bad]);
    assert_eq!(valid, vec![good]);
}

#[test]
fn draft_quote_serde_round_trips_and_summary_is_optional() {
    let quote = draft_quote(4, "one\ntwo");
    let text = serde_json::to_string(&quote).expect("serialize");
    let loaded: DraftQuote = serde_json::from_str(&text).expect("round trip");
    assert_eq!(loaded, quote);
    assert!(
        !text.contains("summary"),
        "absent summary stays out of the wire"
    );
    let bare: DraftQuote =
        serde_json::from_str(r#"{"offset":1,"length":2,"text":"x"}"#).expect("legacy");
    assert_eq!(bare.summary, None);
}
