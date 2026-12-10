//! Forge readiness probing and sign-in for the pull-request surface.

use std::sync::mpsc;

use rune::Tx;

use super::types::InspectorTab;
use super::App;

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
                let readiness =
                    (|| -> crate::forge::ForgeReadiness {
                        use crate::forge::{ForgeKind, ForgeReadiness, forge_host_from_remote, forge_kind_from_host, parse_gh_auth_status, parse_glab_auth_status};
                        let run = |program: &str, args: &[&str]| {
                            std::process::Command::new(program)
                                .args(args)
                                .current_dir(&repo)
                                .output()
                        };
                        let remote_url = |args: &[&str]| {
                            run("git", args).ok().filter(|out| out.status.success()).map(|out| {
                                String::from_utf8_lossy(&out.stdout).trim().to_string()
                            })
                        };
                        let url = remote_url(&["remote", "get-url", "origin"])
                            .or_else(|| {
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
                                    ForgeKind::GitHub => parse_gh_auth_status(&stdout, &stderr, out.status.success(), &host),
                                    ForgeKind::GitLab => parse_glab_auth_status(&stdout, &stderr, out.status.success(), &host),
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

    /// Start the forge CLI sign-in flow in a terminal tab.
    pub fn forge_sign_in(&mut self, tx: &mut Tx) {
        let command = crate::forge::sign_in_command(self.forge_readiness.as_ref());
        let gitlab = self.forge_readiness.as_ref().is_some_and(|readiness| readiness.kind() == crate::forge::ForgeKind::GitLab);
        self.new_terminal();
        if let Some(terminal) = self.terminals.last() {
            let _ = terminal.write(command.as_bytes());
        }
        self.inspector_open = true;
        self.inspector_tab = InspectorTab::Terminal;
        self.notify(
            if gitlab { crate::t!("notify.complete_gitlab_terminal") } else { crate::t!("notify.complete_github_terminal") },
            tx,
        );
    }
}
