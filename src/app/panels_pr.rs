//! Pull-request loading, diffs, and review submission.

use std::sync::mpsc;

use rune::{TextEdit, Tx};

use super::types::*;

use super::App;

impl App {
    /// Load open pull/merge requests for the repository on a worker thread.
    ///
    /// The forge kind comes from the readiness probe (`gh` for GitHub,
    /// `glab` for GitLab, GitHub when no readiness is known yet); both
    /// kinds run their list command in the repository root through
    /// `mr_list_command` and land on the same `PullRequest` rows.
    pub fn load_pull_requests(&mut self) {
        if self.prs_busy {
            return;
        }
        let kind = self
            .forge_readiness
            .as_ref()
            .map(crate::forge::ForgeReadiness::kind)
            .unwrap_or(crate::forge::ForgeKind::GitHub);
        let command = crate::forge::mr_list_command(kind);
        let (tx, rx) = mpsc::channel();
        self.prs_rx = Some(rx);
        self.prs_busy = true;
        self.prs_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let program = command.program;
        let _ = std::thread::Builder::new()
            .name("dsh-pull-requests".into())
            .spawn(move || {
                let output = std::process::Command::new(program)
                    .args(&command.args)
                    .current_dir(&repo)
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => match kind {
                        crate::forge::ForgeKind::GitHub => {
                            serde_json::from_slice::<serde_json::Value>(&output.stdout)
                                .map(|value| crate::review::parse_pull_requests(&value))
                                .map_err(|error| format!("cannot parse gh output: {error}"))
                        }
                        crate::forge::ForgeKind::GitLab => {
                            crate::forge::parse_glab_mr_list(&output.stdout)
                        }
                    },
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(crate::t!("notify.cannot_run_gh", error = error)),
                };
                let _ = tx.send(result);
                wake();
            });
    }

    /// Load one pull request's unified diff and open it.
    pub fn open_pull_diff(&mut self, number: u64, tx: &mut Tx) {
        if self.pr_diff_rx.is_some() {
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_diff_rx = Some(rx);
        self.pr_diff_number = Some(number);
        self.pr_diff = None;
        self.pr_diff_error = None;
        self.overlay = Overlay::PullDiff;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-diff".into())
            .spawn(move || {
                let output = std::process::Command::new("gh")
                    .args(["pr", "diff", &number.to_string()])
                    .current_dir(&repo)
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
                    }
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(crate::t!("notify.cannot_run_gh", error = error)),
                };
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(crate::t!("notify.loading_diff", number = number), tx);
    }

    /// Open the approve or comment review dialog for one pull request.
    pub fn open_pr_review(&mut self, number: u64, approve: bool, tx: &mut Tx) {
        self.pr_review_body = TextEdit::new("");
        self.overlay = Overlay::PrReview { number, approve };
        if !approve {
            tx.focus("pr-review-body", true);
        }
    }

    /// Submit the pending PR review with `gh pr review`.
    pub fn submit_pr_review(&mut self, number: u64, approve: bool, tx: &mut Tx) {
        if self.pr_review_busy || self.pr_review_rx.is_some() {
            return;
        }
        let body = self.pr_review_body.text.trim().to_string();
        if !approve && body.is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_review_rx = Some(rx);
        self.pr_review_busy = true;
        self.overlay = Overlay::None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-review".into())
            .spawn(move || {
                let mut command = std::process::Command::new("gh");
                command.args(["pr", "review", &number.to_string()]);
                if approve {
                    command.arg("--approve");
                } else {
                    command.args(["--comment", "--body", &body]);
                }
                let result = match command.current_dir(&repo).output() {
                    Ok(output) if output.status.success() => Ok(()),
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(crate::t!("notify.cannot_run_gh", error = error)),
                };
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(
            if approve {
                crate::t!("notify.approving_pr", number = number)
            } else {
                crate::t!("notify.commenting_pr", number = number)
            },
            tx,
        );
    }

    /// Open the inline review-comment dialog for one pull request.
    pub fn open_pr_inline(&mut self, number: u64, tx: &mut Tx) {
        self.pr_inline_body = TextEdit::new("");
        self.pr_inline_path = TextEdit::new("");
        self.pr_inline_line = TextEdit::new("");
        self.overlay = Overlay::PrInline { number };
        tx.focus("pr-inline-body", true);
    }

    /// Open the inline editor prefilled from a diff line.
    pub fn open_pr_inline_at(&mut self, number: u64, path: &str, line: u64, tx: &mut Tx) {
        self.open_pr_inline(number, tx);
        self.pr_inline_path = TextEdit::new(path);
        self.pr_inline_line = TextEdit::new(line.to_string());
    }

    /// Submit one line-level review comment through the GitHub API.
    pub fn submit_pr_inline(&mut self, number: u64, tx: &mut Tx) {
        if self.pr_inline_busy || self.pr_inline_rx.is_some() {
            return;
        }
        let body = self.pr_inline_body.text.trim().to_string();
        let path = self.pr_inline_path.text.trim().to_string();
        let line = self.pr_inline_line.text.trim().parse::<u64>();
        if body.is_empty() || path.is_empty() {
            self.notify(crate::t!("notify.enter_path_comment"), tx);
            return;
        }
        let Ok(line) = line else {
            self.notify(crate::t!("notify.line_positive_number"), tx);
            return;
        };
        if line == 0 {
            self.notify(crate::t!("notify.line_positive_number"), tx);
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_inline_rx = Some(rx);
        self.pr_inline_busy = true;
        self.overlay = Overlay::None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-inline".into())
            .spawn(move || {
                let output = |args: &[&str]| {
                    std::process::Command::new("gh")
                        .args(args)
                        .current_dir(&repo)
                        .output()
                };
                let result = (|| -> Result<(), String> {
                    let sha = output(&[
                        "pr",
                        "view",
                        &number.to_string(),
                        "--json",
                        "headRefOid",
                        "--jq",
                        ".headRefOid",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if !sha.status.success() {
                        return Err(String::from_utf8_lossy(&sha.stderr).trim().to_string());
                    }
                    let sha = String::from_utf8_lossy(&sha.stdout).trim().to_string();
                    let repo_name = output(&[
                        "repo",
                        "view",
                        "--json",
                        "nameWithOwner",
                        "--jq",
                        ".nameWithOwner",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if !repo_name.status.success() {
                        return Err(String::from_utf8_lossy(&repo_name.stderr)
                            .trim()
                            .to_string());
                    }
                    let repo_name = String::from_utf8_lossy(&repo_name.stdout)
                        .trim()
                        .to_string();
                    let path_arg = format!("repos/{repo_name}/pulls/{number}/comments");
                    let line_arg = line.to_string();
                    let created = output(&[
                        "api",
                        &path_arg,
                        "-f",
                        &format!("body={body}"),
                        "-f",
                        &format!("commit_id={sha}"),
                        "-f",
                        &format!("path={path}"),
                        "-F",
                        &format!("line={line_arg}"),
                        "-f",
                        "side=RIGHT",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if created.status.success() {
                        Ok(())
                    } else {
                        Err(String::from_utf8_lossy(&created.stderr).trim().to_string())
                    }
                })();
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(
            crate::t!("notify.adding_inline_comment", number = number),
            tx,
        );
    }

    /// Open a pull request in the desktop browser.
    pub fn open_pull_request(&self, url: &str) {
        if !url.is_empty() {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    /// Start a session asking the agent to review one pull request.
    pub fn review_pull_request(&mut self, number: u64, title: &str) {
        self.new_session();
        self.draft = TextEdit::new(format!(
            "Review GitHub pull request #{number} ({title}). Check the diff for correctness, edge cases, and tests. List findings by file with severity."
        ));
        self.view = View::Session;
    }
}
