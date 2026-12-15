use serde_json::Value;

use super::{ForgeCommand, ForgeKind};

fn argv<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Vec<String> {
    items.into_iter().map(Into::into).collect()
}

pub fn mr_list_command(kind: ForgeKind) -> ForgeCommand {
    match kind {
        ForgeKind::GitHub => ForgeCommand {
            program: "gh",
            args: argv([
                "pr",
                "list",
                "--json",
                "number,title,author,headRefName,headRefOid,isDraft,reviewDecision,url",
                "--limit",
                "30",
            ]),
        },
        ForgeKind::GitLab => ForgeCommand {
            program: "glab",
            args: argv(["mr", "list", "--output", "json", "--per-page", "30"]),
        },
    }
}

struct MrRow {
    iid: u64,
    title: String,
    author: String,
    source_branch: String,
    draft: bool,
    web_url: String,
    head_sha: String,
}

fn parse_mr_row(row: &Value) -> Option<MrRow> {
    Some(MrRow {
        iid: row.get("iid").and_then(Value::as_u64)?,
        title: row
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        author: row
            .get("author")
            .and_then(|author| author.get("username"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        source_branch: row
            .get("source_branch")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        draft: row
            .get("draft")
            .and_then(Value::as_bool)
            .or_else(|| row.get("work_in_progress").and_then(Value::as_bool))
            .unwrap_or(false),
        web_url: row
            .get("web_url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        head_sha: row
            .get("sha")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

pub fn parse_glab_mr_list(stdout: &[u8]) -> Result<Vec<crate::review::PullRequest>, String> {
    let value: Value = serde_json::from_slice(stdout)
        .map_err(|error| format!("cannot parse gh output: {error}"))?;
    let rows = value
        .as_array()
        .map(|rows| rows.iter().filter_map(parse_mr_row).collect::<Vec<_>>())
        .ok_or_else(|| {
            "cannot parse gh output: expected a JSON array of merge requests".to_string()
        })?;
    Ok(rows
        .into_iter()
        .map(|row| crate::review::PullRequest {
            number: row.iid,
            title: row.title,
            author: row.author,
            head_ref: row.source_branch,
            draft: row.draft,
            review: None,
            url: row.web_url,
            head_sha: row.head_sha,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mr_list_command_pins_gh_and_glab_argv() {
        assert_eq!(
            mr_list_command(ForgeKind::GitHub),
            ForgeCommand {
                program: "gh",
                args: argv([
                    "pr",
                    "list",
                    "--json",
                    "number,title,author,headRefName,headRefOid,isDraft,reviewDecision,url",
                    "--limit",
                    "30",
                ]),
            }
        );
        assert_eq!(
            mr_list_command(ForgeKind::GitLab),
            ForgeCommand {
                program: "glab",
                args: argv(["mr", "list", "--output", "json", "--per-page", "30"]),
            }
        );
    }

    #[test]
    fn glab_mr_list_parses_multiple_rows_including_draft() {
        let json = br#"[
          {"iid": 7, "title": "Add forge writes", "state": "opened",
           "source_branch": "feat/forge", "target_branch": "main",
           "web_url": "https://gitlab.example.com/g/p/-/merge_requests/7",
           "author": {"username": "gonza", "name": "Gonza"},
           "draft": false,
           "created_at": "2026-01-01T00:00:00.000Z", "updated_at": "2026-01-02T00:00:00.000Z"},
          {"iid": 8, "title": "Draft: spike", "state": "opened",
           "source_branch": "feat/spike", "target_branch": "main",
           "web_url": "https://gitlab.example.com/g/p/-/merge_requests/8",
           "author": {"username": "octocat"},
           "draft": true,
           "created_at": "2026-01-03T00:00:00.000Z", "updated_at": "2026-01-03T01:00:00.000Z"}
        ]"#;
        let prs = parse_glab_mr_list(json).expect("fixture parses");
        assert_eq!(prs.len(), 2);
        assert_eq!(
            prs[0],
            crate::review::PullRequest {
                number: 7,
                title: "Add forge writes".into(),
                author: "gonza".into(),
                head_ref: "feat/forge".into(),
                draft: false,
                review: None,
                url: "https://gitlab.example.com/g/p/-/merge_requests/7".into(),
                head_sha: String::new(),
            }
        );
        assert_eq!(prs[1].number, 8);
        assert_eq!(prs[1].title, "Draft: spike");
        assert!(prs[1].draft);
        assert_eq!(prs[1].author, "octocat");
        assert_eq!(prs[1].head_ref, "feat/spike");
        assert_eq!(prs[1].review, None);
    }

    #[test]
    fn glab_mr_list_tolerates_missing_optionals_and_old_draft_spelling() {
        let json = br#"[
          {"iid": 3},
          {"title": "no iid here"},
          {"iid": 4, "work_in_progress": true, "title": "legacy draft"}
        ]"#;
        let prs = parse_glab_mr_list(json).expect("missing optionals tolerated");
        assert_eq!(prs.len(), 2);
        assert_eq!(prs[0].number, 3);
        assert_eq!(prs[0].title, "");
        assert_eq!(prs[0].author, "");
        assert_eq!(prs[0].head_ref, "");
        assert!(!prs[0].draft);
        assert_eq!(prs[0].url, "");
        assert_eq!(prs[0].review, None);
        assert_eq!(prs[1].number, 4);
        assert!(prs[1].draft);
        assert_eq!(prs[1].title, "legacy draft");
        assert_eq!(parse_glab_mr_list(b"[]").expect("empty list"), Vec::new());
    }

    #[test]
    fn glab_mr_list_malformed_json_is_typed_error() {
        let err = parse_glab_mr_list(b"{not json").expect_err("malformed JSON rejected");
        assert!(
            err.starts_with("cannot parse gh output:"),
            "error mirrors the gh parse message, got: {err}"
        );
        let err = parse_glab_mr_list(br#"{"iid": 7}"#).expect_err("non-array rejected");
        assert_eq!(
            err,
            "cannot parse gh output: expected a JSON array of merge requests"
        );
    }
}
