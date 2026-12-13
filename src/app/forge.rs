//! Forge readiness probing and sign-in for the pull-request surface.

pub(super) mod threads;

use std::sync::mpsc;

use rune::Tx;

use super::App;
use super::types::InspectorTab;

impl App {
    /// Probe forge readiness on a worker thread.
    ///
    /// The forge host comes from the repository's git remote (`origin`
    /// first, then the first configured remote); a host naming gitlab
    /// probes `glab auth status --hostname <host>` and every other host
    /// probes `gh auth status --hostname <host>`. No network is required
    /// beyond what the CLI itself does for the status check.
    pub fn load_forge_readiness(&mut self) {
        if self.forge_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.forge_rx = Some(rx);
        let Some(wake) = self.wake.clone() else {
            self.forge_rx = None;
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-forge-readiness".into())
            .spawn(move || {
                let readiness = (|| -> crate::forge::ForgeReadiness {
                    use crate::forge::{
                        ForgeKind, ForgeReadiness, forge_host_from_remote, forge_kind_from_host,
                        parse_gh_auth_status, parse_glab_auth_status,
                    };
                    let run = |program: &str, args: &[&str]| {
                        std::process::Command::new(program)
                            .args(args)
                            .current_dir(&repo)
                            .output()
                    };
                    let remote_url = |args: &[&str]| {
                        run("git", args)
                            .ok()
                            .filter(|out| out.status.success())
                            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
                    };
                    let url = remote_url(&["remote", "get-url", "origin"]).or_else(|| {
                        let names = remote_url(&["remote"])?;
                        let first = names.lines().next()?.trim().to_string();
                        remote_url(&["remote", "get-url", &first])
                    });
                    let Some(url) = url.filter(|url| !url.is_empty()) else {
                        return ForgeReadiness::Unavailable {
                            kind: ForgeKind::GitHub,
                            reason: "No git remote is configured for this repository".into(),
                        };
                    };
                    let Some(host) = forge_host_from_remote(&url) else {
                        return ForgeReadiness::Unavailable {
                            kind: ForgeKind::GitHub,
                            reason: format!("Cannot determine the forge host from remote {url:?}"),
                        };
                    };
                    let kind = forge_kind_from_host(&host);
                    let cli = kind.cli();
                    match run(cli, &["auth", "status", "--hostname", &host]) {
                        Ok(out) => {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            let stderr = String::from_utf8_lossy(&out.stderr);
                            match kind {
                                ForgeKind::GitHub => parse_gh_auth_status(
                                    &stdout,
                                    &stderr,
                                    out.status.success(),
                                    &host,
                                ),
                                ForgeKind::GitLab => parse_glab_auth_status(
                                    &stdout,
                                    &stderr,
                                    out.status.success(),
                                    &host,
                                ),
                            }
                        }
                        Err(error) => ForgeReadiness::Unavailable {
                            kind,
                            reason: format!("cannot run {cli}: {error}"),
                        },
                    }
                })();
                let _ = tx.send(readiness);
                wake();
            });
    }

    fn forge_kind(&self) -> crate::forge::ForgeKind {
        self.forge_readiness
            .as_ref()
            .map(crate::forge::ForgeReadiness::kind)
            .unwrap_or(crate::forge::ForgeKind::GitHub)
    }

    /// Run one local forge command synchronously in the repository root.
    /// Stdin is nulled so a CLI prompt fails fast instead of hanging.
    fn run_forge_sync(&self, command: &crate::forge::ForgeCommand) -> Result<String, String> {
        let output = std::process::Command::new(command.program)
            .args(&command.args)
            .stdin(std::process::Stdio::null())
            .current_dir(&self.config.repo_root)
            .output()
            .map_err(|error| format!("cannot run {}: {error}", command.program))?;
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        if output.status.success() {
            Ok(stdout)
        } else {
            Err(crate::forge::stderr_tail(&stderr, &stdout))
        }
    }

    fn run_forge_write(&mut self, command: crate::forge::ForgeCommand, tx: &mut Tx, ok: &str) {
        match self.run_forge_sync(&command) {
            Ok(_) => self.notify(ok.to_string(), tx),
            Err(error) => self.notify(crate::t!("notify.error.forge_write", error = error), tx),
        }
    }

    /// Stage one reviewed path (`git add -- <path>`). Non-destructive.
    pub fn stage_review_file(&mut self, path: &str, tx: &mut Tx) {
        let command = crate::forge::stage_command(&[path]);
        self.run_forge_write(command, tx, &crate::t!("notify.forge_staged", path = path));
    }

    /// Unstage one reviewed path (`git restore --staged -- <path>`).
    pub fn unstage_review_file(&mut self, path: &str, tx: &mut Tx) {
        let command = crate::forge::unstage_command(&[path]);
        self.run_forge_write(
            command,
            tx,
            &crate::t!("notify.forge_unstaged", path = path),
        );
    }

    /// Discard working-tree changes for one path. The caller two-step arms
    /// first; this runs only after the second tap.
    pub fn discard_review_file(&mut self, path: &str, tx: &mut Tx) {
        let command = crate::forge::discard_command(&[path]);
        self.run_forge_write(
            command,
            tx,
            &crate::t!("notify.forge_discarded", path = path),
        );
    }

    /// Create a pull/merge request from the current branch. Synchronous
    /// like the git writes: stdin is nulled so an interactive `gh` prompt
    /// (e.g. pushing an unpushed branch) fails fast with its error instead
    /// of hanging the UI thread. Title/body/head come from the caller,
    /// never the draft; a created URL refreshes the PR list in place.
    pub fn create_pull_request(&mut self, title: String, body: String, head: String, tx: &mut Tx) {
        let command = crate::forge::create_command(
            self.forge_kind(),
            &crate::forge::CreateRequest {
                title,
                body,
                head,
                base: String::new(),
            },
        );
        match self.run_forge_sync(&command) {
            Ok(output) => match crate::forge::parse_created_url(&output) {
                Some(url) => {
                    self.notify(crate::t!("notify.forge_pr_created", url = url), tx);
                    self.load_pull_requests();
                }
                None => self.notify(crate::t!("notify.forge_write_done"), tx),
            },
            Err(error) => self.notify(crate::t!("notify.error.forge_write", error = error), tx),
        }
    }

    /// Post a plain comment on one pull/merge request.
    pub fn comment_pull_request(&mut self, number: u64, body: String, tx: &mut Tx) {
        if body.trim().is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let command = crate::forge::comment_command(self.forge_kind(), number, &body);
        self.run_forge_write(
            command,
            tx,
            &crate::t!("notify.forge_comment_done", number = number),
        );
    }

    /// Start the forge CLI sign-in flow in a terminal tab.
    pub fn forge_sign_in(&mut self, tx: &mut Tx) {
        let command = crate::forge::sign_in_command(self.forge_readiness.as_ref());
        let gitlab = self
            .forge_readiness
            .as_ref()
            .is_some_and(|readiness| readiness.kind() == crate::forge::ForgeKind::GitLab);
        self.new_terminal();
        if let Some(terminal) = self.terminals.last() {
            let _ = terminal.write(command.as_bytes());
        }
        self.inspector_open = true;
        self.inspector_tab = InspectorTab::Terminal;
        self.notify(
            if gitlab {
                crate::t!("notify.complete_gitlab_terminal")
            } else {
                crate::t!("notify.complete_github_terminal")
            },
            tx,
        );
    }
}
