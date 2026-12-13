//! Forge readiness for the pull-request surface: GitHub via `gh` and GitLab via `glab`,
//! probed as subprocesses (the recorded decision over mounting the experimental forge bundles),
//! with the forge host read from the repository git remote.

mod mr;
pub mod threads;

pub use mr::{mr_list_command, parse_glab_mr_list};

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
            ForgeReadiness::Ready { kind, host, .. } => {
                format!("{} ready · {host}", kind.display_name())
            }
            ForgeReadiness::Unauthenticated { kind, host } => {
                format!("{} sign-in needed · {host}", kind.display_name())
            }
            ForgeReadiness::Unavailable { kind, .. } => {
                format!("{} unavailable", kind.display_name())
            }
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
    let kind = readiness
        .map(ForgeReadiness::kind)
        .unwrap_or(ForgeKind::GitHub);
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
    unauthenticated_or_unavailable(
        &format!("{stdout}\n{stderr}"),
        ForgeKind::GitLab,
        host,
        "glab auth status failed",
    )
}

/// Pull-request title/body/head/base for one `pr create` / `mr create` call.
///
/// Title and body default from the head branch name when empty; `base`
/// falls back to the repository default when empty. Field set mirrors the
/// fields `parse_pull_requests` already reads (`title`, `headRefName`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateRequest {
    /// Pull-request title; empty falls back to the head branch name.
    pub title: String,
    /// Pull-request body.
    pub body: String,
    /// Head branch; empty uses the current branch.
    pub head: String,
    /// Base branch; empty omits `--base` (the CLI default applies).
    pub base: String,
}

/// Command line (`program` + `args`) for one local forge git write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForgeCommand {
    /// Binary to run (`git`, `gh`, or `glab`).
    pub program: &'static str,
    /// Arguments in invocation order, `--` before every pathspec.
    pub args: Vec<String>,
}

fn argv<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Vec<String> {
    items.into_iter().map(Into::into).collect()
}

/// `git add -- <paths>` — stage paths into the index.
pub fn stage_command(paths: &[&str]) -> ForgeCommand {
    let mut args = argv(["add", "--"]);
    args.extend(paths.iter().map(|path| (*path).to_string()));
    ForgeCommand {
        program: "git",
        args,
    }
}

/// `git restore --staged -- <paths>` — unstage paths from the index.
pub fn unstage_command(paths: &[&str]) -> ForgeCommand {
    let mut args = argv(["restore", "--staged", "--"]);
    args.extend(paths.iter().map(|path| (*path).to_string()));
    ForgeCommand {
        program: "git",
        args,
    }
}

/// `git restore -- <paths>` — discard working-tree changes (destructive).
pub fn discard_command(paths: &[&str]) -> ForgeCommand {
    let mut args = argv(["restore", "--"]);
    args.extend(paths.iter().map(|path| (*path).to_string()));
    ForgeCommand {
        program: "git",
        args,
    }
}

/// `gh pr create` / `glab mr create` for one request.
///
/// GitHub (`gh pr create --title <t> --body <b> [--head <h>] [--base <b>]`)
/// was verified against `gh pr create --help` (gh 2.107). GitLab
/// (`glab mr create --title <t> --description <b> --source-branch <h>
/// --target-branch <b>`) is pinned from `glab mr create` documentation
/// knowledge; `glab` is not installed in this environment, so its argv
/// shape is builder-tested but not live-verified. Empty title falls back
/// to the head branch (then the literal `Changes`); empty head/base omit
/// their flags.
pub fn create_command(kind: ForgeKind, request: &CreateRequest) -> ForgeCommand {
    let title = if !request.title.trim().is_empty() {
        request.title.trim().to_string()
    } else if !request.head.trim().is_empty() {
        request.head.trim().to_string()
    } else {
        "Changes".to_string()
    };
    match kind {
        ForgeKind::GitHub => {
            let mut args = argv(["pr", "create", "--title"]);
            args.push(title);
            args.push("--body".to_string());
            args.push(request.body.clone());
            if !request.head.trim().is_empty() {
                args.push("--head".to_string());
                args.push(request.head.trim().to_string());
            }
            if !request.base.trim().is_empty() {
                args.push("--base".to_string());
                args.push(request.base.trim().to_string());
            }
            ForgeCommand {
                program: "gh",
                args,
            }
        }
        ForgeKind::GitLab => {
            let mut args = argv(["mr", "create", "--title"]);
            args.push(title);
            args.push("--description".to_string());
            args.push(request.body.clone());
            if !request.head.trim().is_empty() {
                args.push("--source-branch".to_string());
                args.push(request.head.trim().to_string());
            }
            if !request.base.trim().is_empty() {
                args.push("--target-branch".to_string());
                args.push(request.base.trim().to_string());
            }
            ForgeCommand {
                program: "glab",
                args,
            }
        }
    }
}

/// `gh pr comment <n> --body <text>` / `glab mr note create <n> --message <text>`.
///
/// GitHub was verified against `gh pr comment --help` (usage
/// `gh pr comment [<number>|<url>|<branch>]`, `-b/--body`); GitLab
/// (`glab mr note create <iid> -m <message>`) is documentation-pinned and
/// not live-verified (`glab` absent here).
pub fn comment_command(kind: ForgeKind, number: u64, body: &str) -> ForgeCommand {
    match kind {
        ForgeKind::GitHub => ForgeCommand {
            program: "gh",
            args: argv(["pr", "comment", &number.to_string(), "--body", body]),
        },
        ForgeKind::GitLab => ForgeCommand {
            program: "glab",
            args: argv([
                "mr",
                "note",
                "create",
                &number.to_string(),
                "--message",
                body,
            ]),
        },
    }
}

/// Extract the created pull/merge-request URL from a create command's output.
///
/// `gh pr create` prints the new PR URL on stdout; `glab mr create` prints
/// the MR URL in its output. First `http(s)://` token with a `/pull/` or
/// `/merge_requests/` path segment wins; `None` when no such token appears.
pub fn parse_created_url(output: &str) -> Option<String> {
    output.split_whitespace().find_map(|token| {
        let token = token.trim_matches(|ch| matches!(ch, '"' | '\'' | '(' | ')' | '<' | '>' | ','));
        (token.starts_with("https://") || token.starts_with("http://"))
            .then(|| token.to_string())
            .filter(|url| url.contains("/pull/") || url.contains("/merge_requests/"))
    })
}

/// Extract the pull/merge-request number from a created URL
/// (`.../pull/42` or `.../merge_requests/7`).
#[allow(dead_code)]
pub fn number_from_created_url(url: &str) -> Option<u64> {
    for segment in ["pull", "merge_requests"] {
        if let Some(rest) = url.split(&format!("/{segment}/")).nth(1) {
            let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            if let Ok(number) = digits.parse::<u64>() {
                return Some(number);
            }
        }
    }
    None
}

/// Bounded first-line tail of a failed command's output (stderr, else
/// stdout), matching the error shape used across forge/PR failures.
pub fn stderr_tail(stderr: &str, stdout: &str) -> String {
    let source = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr
    };
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("command failed")
        .to_string()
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
        assert_eq!(
            forge_kind_from_host("gitlab.example.com"),
            ForgeKind::GitLab
        );
        assert_eq!(
            forge_kind_from_host("my-gitlab.internal"),
            ForgeKind::GitLab
        );
        assert_eq!(forge_kind_from_host("github.com"), ForgeKind::GitHub);
        assert_eq!(forge_kind_from_host("git.example.com"), ForgeKind::GitHub);
        assert_eq!(
            forge_kind_from_host("github.enterprise.local"),
            ForgeKind::GitHub
        );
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
        let unavailable =
            parse_gh_auth_status("", "unknown flag: --hostname\n", false, "github.com");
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
        let no_user = parse_glab_auth_status(
            "Logged in to gitlab.example.com\n",
            "",
            true,
            "gitlab.example.com",
        );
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
        let unavailable =
            parse_glab_auth_status("", "unknown flag: --bogus\n", false, "gitlab.com");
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
        let github = ForgeReadiness::Unauthenticated {
            kind: ForgeKind::GitHub,
            host: "github.com".into(),
        };
        assert_eq!(
            sign_in_command(Some(&github)),
            "gh auth login --hostname github.com --web\n"
        );
        let gitlab = ForgeReadiness::Unauthenticated {
            kind: ForgeKind::GitLab,
            host: "gitlab.example.com".into(),
        };
        assert_eq!(
            sign_in_command(Some(&gitlab)),
            "glab auth login --hostname gitlab.example.com\n"
        );
        assert_eq!(sign_in_command(None), "gh auth login --web\n");
        let down = ForgeReadiness::Unavailable {
            kind: ForgeKind::GitLab,
            reason: "no glab".into(),
        };
        assert_eq!(sign_in_command(Some(&down)), "glab auth login\n");
    }

    #[test]
    fn git_stage_unstage_discard_builders_pin_argv() {
        assert_eq!(
            stage_command(&["src/a.rs", "src/b.rs"]),
            ForgeCommand {
                program: "git",
                args: argv(["add", "--", "src/a.rs", "src/b.rs"]),
            }
        );
        assert_eq!(
            unstage_command(&["src/a.rs"]),
            ForgeCommand {
                program: "git",
                args: argv(["restore", "--staged", "--", "src/a.rs"]),
            }
        );
        assert_eq!(
            discard_command(&["src/a.rs"]),
            ForgeCommand {
                program: "git",
                args: argv(["restore", "--", "src/a.rs"]),
            }
        );
        // A leading-dash path can never become an option: `--` precedes it.
        assert_eq!(
            stage_command(&["--force"]).args,
            argv(["add", "--", "--force"])
        );
    }

    #[test]
    fn create_command_pins_gh_and_glab_shapes() {
        let request = CreateRequest {
            title: "Add forge writes".into(),
            body: "Slice body".into(),
            head: "feat/forge".into(),
            base: "main".into(),
        };
        assert_eq!(
            create_command(ForgeKind::GitHub, &request),
            ForgeCommand {
                program: "gh",
                args: argv([
                    "pr",
                    "create",
                    "--title",
                    "Add forge writes",
                    "--body",
                    "Slice body",
                    "--head",
                    "feat/forge",
                    "--base",
                    "main",
                ]),
            }
        );
        assert_eq!(
            create_command(ForgeKind::GitLab, &request),
            ForgeCommand {
                program: "glab",
                args: argv([
                    "mr",
                    "create",
                    "--title",
                    "Add forge writes",
                    "--description",
                    "Slice body",
                    "--source-branch",
                    "feat/forge",
                    "--target-branch",
                    "main",
                ]),
            }
        );
        // Empty head/base omit their flags; empty title falls back to head.
        let sparse = CreateRequest {
            title: String::new(),
            body: String::new(),
            head: "feat/x".into(),
            base: String::new(),
        };
        assert_eq!(
            create_command(ForgeKind::GitHub, &sparse).args,
            argv([
                "pr", "create", "--title", "feat/x", "--body", "", "--head", "feat/x"
            ])
        );
        assert_eq!(
            create_command(ForgeKind::GitLab, &CreateRequest::default()).args,
            argv(["mr", "create", "--title", "Changes", "--description", ""])
        );
    }

    #[test]
    fn comment_command_pins_gh_and_glab_shapes() {
        assert_eq!(
            comment_command(ForgeKind::GitHub, 42, "looks good"),
            ForgeCommand {
                program: "gh",
                args: argv(["pr", "comment", "42", "--body", "looks good"]),
            }
        );
        assert_eq!(
            comment_command(ForgeKind::GitLab, 7, "looks good"),
            ForgeCommand {
                program: "glab",
                args: argv(["mr", "note", "create", "7", "--message", "looks good"]),
            }
        );
    }

    #[test]
    fn created_url_and_number_parse_from_create_output() {
        let gh_out = "https://github.com/Arggon/dsh-rune/pull/42\n";
        assert_eq!(
            parse_created_url(gh_out).as_deref(),
            Some("https://github.com/Arggon/dsh-rune/pull/42")
        );
        assert_eq!(
            number_from_created_url("https://github.com/Arggon/dsh-rune/pull/42"),
            Some(42)
        );
        let glab_out = "Creating merge request for feat/x into main\nhttps://gitlab.example.com/g/p/-/merge_requests/7\n";
        assert_eq!(
            parse_created_url(glab_out).as_deref(),
            Some("https://gitlab.example.com/g/p/-/merge_requests/7")
        );
        assert_eq!(
            number_from_created_url("https://gitlab.example.com/g/p/-/merge_requests/7"),
            Some(7)
        );
        assert_eq!(parse_created_url("no url here"), None);
        assert_eq!(parse_created_url("see https://example.com/docs\n"), None);
        assert_eq!(
            number_from_created_url("https://github.com/o/r/issues/3"),
            None
        );
    }
}
