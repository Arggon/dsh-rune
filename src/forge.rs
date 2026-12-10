//! Forge readiness for the pull-request surface: GitHub via `gh` and GitLab via `glab`,
//! probed as subprocesses (the recorded decision over mounting the experimental forge bundles),
//! with the forge host read from the repository git remote.

/// Which forge CLI speaks for a repository, decided from its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForgeKind {
    /// GitHub, through the `gh` CLI.
    GitHub,
    /// GitLab (gitlab.com or a self-hosted host naming gitlab), through `glab`.
    GitLab,
}

impl ForgeKind {
    /// The CLI binary that probes and signs in to this forge.
    pub fn cli(self) -> &'static str {
        match self {
            ForgeKind::GitHub => "gh",
            ForgeKind::GitLab => "glab",
        }
    }

    /// Display name used by badge labels.
    pub fn display_name(self) -> &'static str {
        match self {
            ForgeKind::GitHub => "GitHub",
            ForgeKind::GitLab => "GitLab",
        }
    }
}

/// Decide the forge CLI from a remote host: a host naming gitlab (gitlab.com or a
/// self-hosted `gitlab.*` / `*gitlab*` host) uses `glab`; every other host keeps the
/// existing GitHub behavior.
pub fn forge_kind_from_host(host: &str) -> ForgeKind {
    if host.to_ascii_lowercase().contains("gitlab") {
        ForgeKind::GitLab
    } else {
        ForgeKind::GitHub
    }
}

/// Typed forge readiness for the pull-request surface, from the forge CLI auth status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForgeReadiness {
    /// The CLI reports a logged-in account on `host`.
    Ready {
        /// Forge the account belongs to.
        kind: ForgeKind,
        /// Forge host the account belongs to.
        host: String,
        /// Logged-in account name, empty when the output named none.
        user: String,
    },
    /// The CLI is installed but no account is logged in on `host`.
    Unauthenticated {
        /// Forge awaiting sign-in.
        kind: ForgeKind,
        /// Forge host awaiting sign-in.
        host: String,
    },
    /// Readiness could not be determined (no remote, no CLI, other failure).
    Unavailable {
        /// Forge whose probe failed; GitHub when no host was ever known.
        kind: ForgeKind,
        /// Human-readable reason.
        reason: String,
    },
}

impl ForgeReadiness {
    /// Short badge label for the pull-request header.
    pub fn badge_label(&self) -> String {
        match self {
            ForgeReadiness::Ready { kind, host, user } if !user.is_empty() => {
                format!("{} ready · {user}@{host}", kind.display_name())
            }
            ForgeReadiness::Ready { kind, host, .. } => format!("{} ready · {host}", kind.display_name()),
            ForgeReadiness::Unauthenticated { kind, host } => {
                format!("{} sign-in needed · {host}", kind.display_name())
            }
            ForgeReadiness::Unavailable { kind, .. } => format!("{} unavailable", kind.display_name()),
        }
    }

    /// Forge host named by the ready/unauthenticated states, for sign-in.
    pub fn host(&self) -> Option<&str> {
        match self {
            ForgeReadiness::Ready { host, .. } | ForgeReadiness::Unauthenticated { host, .. } => {
                Some(host)
            }
            ForgeReadiness::Unavailable { .. } => None,
        }
    }

    /// Forge CLI kind of this readiness state.
    pub fn kind(&self) -> ForgeKind {
        match self {
            ForgeReadiness::Ready { kind, .. }
            | ForgeReadiness::Unauthenticated { kind, .. }
            | ForgeReadiness::Unavailable { kind, .. } => *kind,
        }
    }
}

/// The terminal sign-in command for one readiness state.
///
/// GitHub signs in with the web flow (`gh auth login --hostname <host> --web`);
/// GitLab signs in with `glab auth login --hostname <host>`, which opens the
/// browser itself. Without a known host the command omits the hostname.
pub fn sign_in_command(readiness: Option<&ForgeReadiness>) -> String {
    let kind = readiness.map(ForgeReadiness::kind).unwrap_or(ForgeKind::GitHub);
    let host = readiness.and_then(ForgeReadiness::host);
    match (kind, host) {
        (ForgeKind::GitHub, Some(host)) => format!("gh auth login --hostname {host} --web\n"),
        (ForgeKind::GitHub, None) => "gh auth login --web\n".to_string(),
        (ForgeKind::GitLab, Some(host)) => format!("glab auth login --hostname {host}\n"),
        (ForgeKind::GitLab, None) => "glab auth login\n".to_string(),
    }
}

/// Extract the forge host from one git remote URL.
///
/// Accepts scp-like (`git@host:owner/repo`), `ssh://`, and `https://`
/// remotes, with optional ports and userinfo. Returns `None` for local
/// paths and anything without a plausible host.
pub fn forge_host_from_remote(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let host = if let Some(rest) = remote.split_once("://").map(|(_, rest)| rest) {
        let authority = rest.split('/').next()?;
        let hostport = authority.rsplit('@').next()?;
        if let Some(rest) = hostport.strip_prefix('[') {
            rest.split(']').next()?
        } else {
            hostport.split(':').next()?
        }
    } else {
        let (_, rest) = remote.split_once('@')?;
        rest.split(':').next()?
    };
    let host = host.trim().to_ascii_lowercase();
    let valid = !host.is_empty()
        && host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | ':'));
    valid.then_some(host)
}

/// Classify one `gh auth status --hostname <host>` invocation.
///
/// `gh` prints the logged-in summary to stderr on some versions and stdout
/// on others, so the account name is read from both streams. A failed run
/// whose output talks about logging in is unauthenticated; any other
/// failure is unavailable with the first output line as the reason.
pub fn parse_gh_auth_status(
    stdout: &str,
    stderr: &str,
    success: bool,
    host: &str,
) -> ForgeReadiness {
    if success {
        let combined = format!("{stdout}\n{stderr}");
        let user = combined
            .lines()
            .find_map(|line| {
                let (_, rest) = line.split_once("Logged in to")?;
                let (_, account) = rest.split_once("account ")?;
                account
                    .split_whitespace()
                    .next()
                    .map(|token| token.trim_matches(|ch| ch == '(' || ch == ')'))
            })
            .unwrap_or_default()
            .to_string();
        return ForgeReadiness::Ready {
            kind: ForgeKind::GitHub,
            host: host.to_string(),
            user,
        };
    }
    unauthenticated_or_unavailable(stderr, ForgeKind::GitHub, host, "gh auth status failed")
}

/// Classify one `glab auth status --hostname <host>` invocation.
///
/// `glab` prints a per-host summary block naming the account as
/// `Logged in to <host> as <user>`; the account name is read from both
/// streams like the `gh` parser. A failed run whose output talks about
/// logging in or missing credentials is unauthenticated; any other failure
/// is unavailable with the first output line as the reason.
pub fn parse_glab_auth_status(
    stdout: &str,
    stderr: &str,
    success: bool,
    host: &str,
) -> ForgeReadiness {
    if success {
        let combined = format!("{stdout}\n{stderr}");
        let user = combined
            .lines()
            .find_map(|line| {
                let (_, rest) = line.split_once("Logged in to")?;
                let (_, account) = rest.split_once(" as ")?;
                account
                    .split_whitespace()
                    .next()
                    .map(|token| token.trim_matches(|ch| ch == '(' || ch == ')'))
            })
            .unwrap_or_default()
            .to_string();
        return ForgeReadiness::Ready {
            kind: ForgeKind::GitLab,
            host: host.to_string(),
            user,
        };
    }
    unauthenticated_or_unavailable(&format!("{stdout}\n{stderr}"), ForgeKind::GitLab, host, "glab auth status failed")
}

/// Shared failure classification for both forge CLIs.
fn unauthenticated_or_unavailable(
    output: &str,
    kind: ForgeKind,
    host: &str,
    fallback_reason: &str,
) -> ForgeReadiness {
    let haystack = output.to_ascii_lowercase();
    if haystack.contains("not logged")
        || haystack.contains("log in")
        || haystack.contains("login")
        || haystack.contains("no credentials")
        || haystack.contains("unauthenticated")
    {
        return ForgeReadiness::Unauthenticated {
            kind,
            host: host.to_string(),
        };
    }
    let reason = output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(fallback_reason)
        .to_string();
    ForgeReadiness::Unavailable { kind, reason }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_host_parses_remote_url_forms() {
        assert_eq!(
            forge_host_from_remote("git@github.com:Arggon/dsh-rune.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            forge_host_from_remote("https://github.com/Arggon/dsh-rune.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            forge_host_from_remote("ssh://git@git.example.com:2222/owner/repo.git").as_deref(),
            Some("git.example.com")
        );
        assert_eq!(
            forge_host_from_remote("https://user@GitHub.Example.COM/owner/repo").as_deref(),
            Some("github.example.com")
        );
        assert_eq!(forge_host_from_remote("/local/path/repo"), None);
        assert_eq!(forge_host_from_remote(""), None);
        assert_eq!(forge_host_from_remote("../relative/path"), None);
    }

    #[test]
    fn kind_comes_from_gitlab_host_names() {
        assert_eq!(forge_kind_from_host("gitlab.com"), ForgeKind::GitLab);
        assert_eq!(forge_kind_from_host("gitlab.example.com"), ForgeKind::GitLab);
        assert_eq!(forge_kind_from_host("my-gitlab.internal"), ForgeKind::GitLab);
        assert_eq!(forge_kind_from_host("github.com"), ForgeKind::GitHub);
        assert_eq!(forge_kind_from_host("git.example.com"), ForgeKind::GitHub);
        assert_eq!(forge_kind_from_host("github.enterprise.local"), ForgeKind::GitHub);
    }

    #[test]
    fn gh_auth_status_parses_ready_unauthenticated_and_unavailable() {
        let ready = parse_gh_auth_status(
            "",
            "github.com\n  ✓ Logged in to github.com account octocat (keyring)\n  - Active account: true\n",
            true,
            "github.com",
        );
        assert_eq!(
            ready,
            ForgeReadiness::Ready {
                kind: ForgeKind::GitHub,
                host: "github.com".into(),
                user: "octocat".into()
            }
        );
        assert_eq!(ready.badge_label(), "GitHub ready · octocat@github.com");
        let no_user = parse_gh_auth_status(
            "Logged in to github.com in /home/u/.config/gh/hosts.yml (default)\n",
            "",
            true,
            "github.com",
        );
        assert_eq!(
            no_user,
            ForgeReadiness::Ready {
                kind: ForgeKind::GitHub,
                host: "github.com".into(),
                user: String::new()
            }
        );
        let unauthenticated = parse_gh_auth_status(
            "",
            "You are not logged into any GitHub hosts. To log in, run: gh auth login --hostname github.com\n",
            false,
            "github.com",
        );
        assert_eq!(
            unauthenticated,
            ForgeReadiness::Unauthenticated {
                kind: ForgeKind::GitHub,
                host: "github.com".into()
            }
        );
        assert_eq!(unauthenticated.host(), Some("github.com"));
        let unavailable = parse_gh_auth_status("", "unknown flag: --hostname\n", false, "github.com");
        assert!(matches!(unavailable, ForgeReadiness::Unavailable { .. }));
        assert_eq!(unavailable.badge_label(), "GitHub unavailable");
    }

    #[test]
    fn glab_auth_status_parses_ready_unauthenticated_and_unavailable() {
        let ready = parse_glab_auth_status(
            "gitlab.com\n  ✓ Logged in to gitlab.com as gonza (/home/u/.config/glab-cli/config.yml)\n  ✓ Git operations for gitlab.com configured to use https\n  ✓ API calls made over https\n",
            "",
            true,
            "gitlab.com",
        );
        assert_eq!(
            ready,
            ForgeReadiness::Ready {
                kind: ForgeKind::GitLab,
                host: "gitlab.com".into(),
                user: "gonza".into()
            }
        );
        assert_eq!(ready.badge_label(), "GitLab ready · gonza@gitlab.com");
        assert_eq!(ready.kind(), ForgeKind::GitLab);
        let no_user = parse_glab_auth_status("Logged in to gitlab.example.com\n", "", true, "gitlab.example.com");
        assert_eq!(
            no_user,
            ForgeReadiness::Ready {
                kind: ForgeKind::GitLab,
                host: "gitlab.example.com".into(),
                user: String::new()
            }
        );
        assert_eq!(no_user.badge_label(), "GitLab ready · gitlab.example.com");
        for output in [
            "You are not logged in. Run `glab auth login` to log in.\n",
            "No credentials found for host gitlab.com\n",
        ] {
            let unauthenticated = parse_glab_auth_status("", output, false, "gitlab.com");
            assert_eq!(
                unauthenticated,
                ForgeReadiness::Unauthenticated {
                    kind: ForgeKind::GitLab,
                    host: "gitlab.com".into()
                }
            );
        }
        let unavailable = parse_glab_auth_status("", "unknown flag: --bogus\n", false, "gitlab.com");
        assert_eq!(unavailable.badge_label(), "GitLab unavailable");
        let silent = parse_glab_auth_status("", "", false, "gitlab.com");
        assert_eq!(
            silent,
            ForgeReadiness::Unavailable {
                kind: ForgeKind::GitLab,
                reason: "glab auth status failed".into()
            }
        );
    }

    #[test]
    fn sign_in_command_matches_each_forge() {
        let github = ForgeReadiness::Unauthenticated { kind: ForgeKind::GitHub, host: "github.com".into() };
        assert_eq!(sign_in_command(Some(&github)), "gh auth login --hostname github.com --web\n");
        let gitlab = ForgeReadiness::Unauthenticated { kind: ForgeKind::GitLab, host: "gitlab.example.com".into() };
        assert_eq!(sign_in_command(Some(&gitlab)), "glab auth login --hostname gitlab.example.com\n");
        assert_eq!(sign_in_command(None), "gh auth login --web\n");
        let down = ForgeReadiness::Unavailable { kind: ForgeKind::GitLab, reason: "no glab".into() };
        assert_eq!(sign_in_command(Some(&down)), "glab auth login\n");
    }
}
