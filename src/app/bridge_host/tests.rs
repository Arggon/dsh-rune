use super::super::actions::market_snapshot_stale;
use super::super::types::MarketSearchSnapshot;

fn market_stale(url: Option<&str>, query: &str, category: Option<&str>) -> bool {
    let snap = MarketSearchSnapshot::new(
        "https://example.com/index".to_string(),
        "foo",
        Some("tools".to_string()),
    );
    market_snapshot_stale(Some(&snap), url, query, category)
}

#[test]
fn market_snapshot_stale_identical_is_fresh() {
    assert!(!market_stale(
        Some("https://example.com/index"),
        "foo",
        Some("tools")
    ));
}

#[test]
fn market_snapshot_stale_query_changed() {
    assert!(market_stale(
        Some("https://example.com/index"),
        "bar",
        Some("tools")
    ));
}

#[test]
fn market_snapshot_stale_url_changed() {
    assert!(market_stale(
        Some("https://example.com/other"),
        "foo",
        Some("tools")
    ));
}

#[test]
fn market_snapshot_stale_category_changed() {
    assert!(market_stale(
        Some("https://example.com/index"),
        "foo",
        Some("other")
    ));
}

#[test]
fn market_snapshot_stale_none_snapshot() {
    assert!(market_snapshot_stale(
        None,
        Some("https://example.com/index"),
        "foo",
        Some("tools")
    ));
}

#[test]
fn market_snapshot_stale_whitespace_only_difference_is_fresh() {
    assert!(!market_stale(
        Some("https://example.com/index"),
        "  foo  ",
        Some("tools")
    ));
}
