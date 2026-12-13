use super::*;

/// A pending approval for the snapshot scene.
pub fn approval() -> ApprovalRequest {
    ApprovalRequest {
        rpc: crate::runtime::RpcId::Num(7),
        tool_name: "bash".into(),
        call_id: Some("call-3".into()),
        reason: Some(
            "Runs `git status --porcelain` and `pnpm test event-stream` in /work/lumen".into(),
        ),
    }
}

/// A pending structured question for the snapshot scene.
pub fn question() -> QuestionRequest {
    QuestionRequest {
        rpc: crate::runtime::RpcId::Num(9),
        request_id: "question-fixture".into(),
        questions: vec![Question {
            id: "timeout".into(),
            question: "Which silence threshold should the watchdog use?".into(),
            detail: Some(
                "The server sends a heartbeat every 10 seconds; a lower threshold reconnects sooner \
                 but risks dropping a healthy stream on a slow link."
            .into()),
            header: Some("Watchdog".into()),
            options: vec![
                QuestionOption {
                    label: "15 seconds".into(),
                    description: Some("Faster recovery, more false positives".into()),
                },
                QuestionOption {
                    label: "25 seconds".into(),
                    description: Some("Two missed heartbeats (recommended)".into()),
                },
                QuestionOption {
                    label: "45 seconds".into(),
                    description: Some("Fewer reconnects, slower recovery".into()),
                },
            ],
            multi: false,
            selected: Vec::new(),
        }],
    }
}

/// Sample configured market indexes for the `extensions-discover` scene.
pub fn market_indexes() -> Vec<crate::market::MarketIndex> {
    vec![crate::market::MarketIndex {
        url: "https://example.com/index.json".into(),
        title: "Community plugins".into(),
        error: None,
    }]
}

/// Sample market search page for the `extensions-discover` scene.
pub fn market_page() -> crate::market::MarketPage {
    crate::market::MarketPage {
        title: "Community plugins".into(),
        total: 2,
        categories: vec![
            crate::market::MarketFilter {
                id: "tools".into(),
                title: "Tools".into(),
            },
            crate::market::MarketFilter {
                id: "connectors".into(),
                title: "Connectors".into(),
            },
        ],
        entries: vec![
            crate::market::MarketEntry {
                name: "@acme/dsh-notion".into(),
                title: "Notion tools".into(),
                description: "Read and update Notion pages from a session.".into(),
                version: Some("0.4.1".into()),
                install_spec: Some("@acme/dsh-notion@0.4.1".into()),
                status: "not-installed".into(),
                installed_version: None,
                category: Some("tools".into()),
                labels: vec!["official".into()],
            },
            crate::market::MarketEntry {
                name: "@acme/dsh-linear".into(),
                title: "Linear issues".into(),
                description: "Browse and triage Linear issues.".into(),
                version: Some("1.0.0".into()),
                install_spec: None,
                status: "installed".into(),
                installed_version: Some("1.0.0".into()),
                category: Some("connectors".into()),
                labels: vec![],
            },
        ],
    }
}

/// Sample market detail document for the `extensions-discover-detail` scene.
pub fn market_detail() -> crate::market::MarketDetail {
    crate::market::MarketDetail {
        name: "@acme/dsh-notion".into(),
        markdown: "# Notion tools\n\nRead and update Notion pages from a session.\n\n## Tools\n\n- `notion_search` — find pages by title.\n- `notion_update` — append blocks to a page.\n\nInstall with `dsh plugin add @acme/dsh-notion`.\n".into(),
        origin: "readme".into(),
    }
}

/// Sample pull requests for the review scene.
pub fn pull_requests() -> Vec<crate::review::PullRequest> {
    vec![
        crate::review::PullRequest {
            number: 412,
            title: "Fix reconnect backoff on half-open streams".into(),
            author: "arggondev".into(),
            head_ref: "fix/reconnect-backoff".into(),
            draft: false,
            review: Some("APPROVED".into()),
            url: "https://github.com/example/repo/pull/412".into(),
            head_sha: "a".repeat(40),
        },
        crate::review::PullRequest {
            number: 409,
            title: "Add attachment uploads".into(),
            author: "arggondev".into(),
            head_ref: "feat/attachments".into(),
            draft: true,
            review: None,
            url: "https://github.com/example/repo/pull/409".into(),
            head_sha: "b".repeat(40),
        },
    ]
}
