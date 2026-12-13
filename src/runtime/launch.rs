//! Launch discovery for the DSH runtime subprocess.
//!
//! The bridge never uses a shell. This module resolves, in order, the
//! repository root that contains the `dsh` source entry, the Node executable,
//! and the exact argv the source launch requires, returning a typed error that
//! names the missing artifact.
//!
//! Resolution order for the launch root:
//! 1. [`Options::repo_root`] when it is a complete checkout (the caller's hint);
//! 2. `DSH_RUNE_BUNDLED_HOST` when it names a complete bundle (an incomplete
//!    explicit bundle fails with [`LaunchError::BundleIncomplete`]);
//! 3. the `runtime-host` directory beside the executable, when complete;
//! 4. the crate-root `runtime-host` directory, when complete;
//! 5. `DSH_RUNE_REPO` when it names a complete checkout;
//! 6. the parent of `DSH_INSTALL_DIR` when that directory ends in `apps/cli`;
//! 7. the nearest ancestor of [`Options::cwd`] that is a complete checkout.
//!
//! A complete checkout has `package.json`, `apps/cli/src/bin.ts`,
//! `apps/cli/tsconfig.json`, and installed `node_modules`. A complete bundle
//! has the deployed `@deepseek-ai/dsh` entry and the four web-app preset
//! patches under `node_modules` (see [`super::launch_bundle`]).

use std::path::{Path, PathBuf};
use std::process::Command;

use super::Options;
use super::launch_bundle::{
    ResolvedRoot, bundle_env, implicit_bundle_candidates, resolve_bundle_root,
};

/// Path of the `dsh` source entry inside a checkout, relative to its root.
pub const CLI_ENTRY: &str = "apps/cli/src/bin.ts";
/// Patch that disables build-generated modules a clean source checkout lacks.
pub const SOURCE_PATCH: &str = "apps/cli/src/sdk-source.cordis.patch.yml";
/// File name of Rune's additional overlay: a loopback HTTP server for MCP
/// OAuth callbacks. It ships in this crate's root, not in the Harness
/// checkout, so launch resolves it absolutely (see [`rune_patch_arg`]);
/// hand-checkouts that vendored it under `apps/rune` keep working through
/// the legacy relative path the resolver checks first.
pub const RUNE_PATCH_FILE: &str = "sdk-rune.cordis.patch.yml";
/// Legacy in-checkout location of the Rune overlay.
pub const RUNE_PATCH: &str = "apps/rune/sdk-rune.cordis.patch.yml";
/// Shipped preset declarations the Rune runtime exposes in its roster.
pub const PRESET_PATCHES: [&str; 4] = [
    "packages/bundle/web-app/presets/standard.patch.yml",
    "packages/bundle/web-app/presets/ptc.patch.yml",
    "packages/bundle/web-app/presets/minimal.patch.yml",
    "packages/bundle/web-app/presets/cordis.patch.yml",
];
/// TypeScript project the `tsx` loader compiles the entry against.
pub const TSCONFIG: &str = "apps/cli/tsconfig.json";

/// Absolute path to the Rune overlay shipped with this binary.
///
/// `cargo run` builds with the crate root at compile time, so the manifest
/// dir names the file directly. Installed binaries look beside the
/// executable and in the current directory, falling back to the legacy
/// in-checkout path relative to `repo_root` — resolved by the child, whose
/// working directory is the checkout root.
pub fn rune_patch_arg(repo_root: &Path) -> String {
    let legacy = repo_root.join(RUNE_PATCH);
    if legacy.exists() {
        return RUNE_PATCH.to_owned();
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join(RUNE_PATCH_FILE);
    if manifest.exists() {
        return manifest.to_string_lossy().into_owned();
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside = dir.join(RUNE_PATCH_FILE);
        if beside.exists() {
            return beside.to_string_lossy().into_owned();
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let here = cwd.join(RUNE_PATCH_FILE);
        if here.exists() {
            return here.to_string_lossy().into_owned();
        }
    }
    RUNE_PATCH.to_owned()
}

/// Read-only view of the process environment, injectable so resolution is
/// unit-testable without mutating global state.
pub trait Environment {
    /// Read one environment variable, treating an invalid or absent value as
    /// absent.
    fn var(&self, name: &str) -> Option<String>;
}

/// The real process environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessEnvironment;

impl Environment for ProcessEnvironment {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

impl<F> Environment for F
where
    F: Fn(&str) -> Option<String>,
{
    fn var(&self, name: &str) -> Option<String> {
        self(name)
    }
}

impl Environment for std::collections::HashMap<String, String> {
    fn var(&self, name: &str) -> Option<String> {
        self.get(name).cloned()
    }
}

/// Everything needed to spawn the runtime, without side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    /// Node executable (absolute path, or a bare name resolved through `PATH`).
    pub program: PathBuf,
    /// Arguments after the program, in order.
    pub args: Vec<String>,
    /// Child working directory: the checkout or bundle root.
    pub cwd: PathBuf,
    /// Whether `cwd` is a compiled bundle root (`lib/bin.js` launch) rather
    /// than a source checkout (`tsx` launch).
    pub bundle: bool,
    /// Environment additions applied on top of the inherited environment.
    pub env: Vec<(String, String)>,
}

impl LaunchSpec {
    /// Build the child command. The environment is inherited and the additions
    /// in [`LaunchSpec::env`] are merged over it.
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .current_dir(&self.cwd)
            .envs(self.env.iter().map(|(key, value)| (key, value)));
        command
    }
}

/// Why the runtime could not be launched.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LaunchError {
    /// No ancestor directory is a complete DSH checkout.
    #[error(
        "no DSH checkout found; set DSH_RUNE_REPO or run the app from a checkout with {CLI_ENTRY} and node_modules (searched: {searched})"
    )]
    RepoRootMissing {
        /// Comma-separated candidates that were tried.
        searched: String,
    },
    /// A candidate root is a checkout directory but lacks a required path.
    #[error("DSH checkout {root} is incomplete: missing {missing}")]
    RepoIncomplete {
        /// Candidate root that failed validation.
        root: PathBuf,
        /// Missing relative path.
        missing: String,
    },
    /// An explicitly configured bundle root lacks a required path.
    #[error("DSH bundle {root} is incomplete: missing {missing}")]
    BundleIncomplete {
        /// Candidate bundle root that failed validation.
        root: PathBuf,
        /// Missing relative path.
        missing: String,
    },
    /// The Node executable could not be found.
    #[error(
        "node executable {program:?} was not found ({origin}); set DSH_RUNE_NODE or DSH_NODE_EXECUTABLE, or add node to PATH"
    )]
    NodeMissing {
        /// Configured name or path.
        program: String,
        /// Where the candidate came from.
        origin: String,
    },
}

/// Resolve the full launch specification.
///
/// # Errors
/// Returns [`LaunchError`] naming the first missing artifact: the checkout, a
/// required file inside it, or the Node executable.
pub fn resolve(
    options: &Options,
    environment: &dyn Environment,
) -> Result<LaunchSpec, LaunchError> {
    resolve_with_bundles(options, environment, &implicit_bundle_candidates())
}

/// Bundle-aware resolution. `implicit_bundles` are the step 3-4 candidates in
/// order; tests inject fixtures. Production callers use [`resolve`], which
/// supplies the exe-adjacent and manifest candidates. This entry point is
/// crate-visible only so those fixture tests can drive resolution.
pub(crate) fn resolve_with_bundles(
    options: &Options,
    environment: &dyn Environment,
    implicit_bundles: &[PathBuf],
) -> Result<LaunchSpec, LaunchError> {
    let resolved = resolve_root(options, environment, implicit_bundles)?;
    let root = resolved.path().to_path_buf();
    let program = resolve_node(environment)?;
    let mut args = if resolved.is_bundle() {
        super::launch_bundle::bundle_args(&root, &rune_patch_arg(&root))
    } else {
        runtime_args_for(&root)
    };
    // The per-profile Rune overlay, when present, applies above every
    // launch patch: it carries overrides for Rune-patch entries.
    if let Some(home) = &options.dsh_home {
        let overlay = crate::profile_config::rune_overlay_path(home, "sdk");
        if overlay.exists() {
            args.push("--patch".to_owned());
            args.push(overlay.to_string_lossy().into_owned());
        }
    }
    Ok(LaunchSpec {
        program,
        args,
        cwd: root.clone(),
        bundle: resolved.is_bundle(),
        env: if resolved.is_bundle() {
            bundle_env(options)
        } else {
            runtime_env(options, &root)
        },
    })
}

fn runtime_args_with_patch(rune_patch: &str) -> Vec<String> {
    let mut args = vec![
        "--import".to_owned(),
        "tsx/esm".to_owned(),
        CLI_ENTRY.to_owned(),
        "--profile".to_owned(),
        "sdk".to_owned(),
        "--patch".to_owned(),
        SOURCE_PATCH.to_owned(),
        "--patch".to_owned(),
        rune_patch.to_owned(),
    ];
    for patch in PRESET_PATCHES {
        args.push("--patch".to_owned());
        args.push(patch.to_owned());
    }
    args
}

/// Source-launch argv for a checkout at `repo_root`, resolving the Rune
/// overlay against that checkout first and this crate second.
pub fn runtime_args_for(repo_root: &Path) -> Vec<String> {
    runtime_args_with_patch(&rune_patch_arg(repo_root))
}

/// Environment additions the runtime needs on top of the inherited environment.
pub fn runtime_env(options: &Options, repo_root: &Path) -> Vec<(String, String)> {
    let mut env = vec![(
        "TSX_TSCONFIG_PATH".to_owned(),
        repo_root.join(TSCONFIG).to_string_lossy().into_owned(),
    )];
    if let Some(home) = &options.dsh_home {
        env.push(("DSH_HOME".to_owned(), home.to_string_lossy().into_owned()));
    }
    env
}

/// Whether `path` is a complete DSH checkout.
pub fn is_checkout(path: &Path) -> bool {
    missing_checkout_part(path).is_none()
}

/// Nearest ancestor of `start` (including itself) that is a complete
/// checkout, or `None` when the walk reaches the filesystem root.
pub fn checkout_root_from(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|ancestor| is_checkout(ancestor))
        .map(Path::to_path_buf)
}

/// First required path missing from a candidate checkout, or `None` when the
/// checkout is complete.
pub fn missing_checkout_part(path: &Path) -> Option<&'static str> {
    const REQUIRED: [&str; 4] = ["package.json", CLI_ENTRY, TSCONFIG, "node_modules"];
    REQUIRED
        .into_iter()
        .find(|relative| !path.join(relative).exists())
}

fn resolve_root(
    options: &Options,
    environment: &dyn Environment,
    implicit_bundles: &[PathBuf],
) -> Result<ResolvedRoot, LaunchError> {
    let mut tried: Vec<PathBuf> = Vec::new();
    // Candidates the caller or environment named explicitly: only these produce
    // a "checkout is incomplete" error, because an ancestor walk can pass
    // through unrelated directories.
    let mut explicit: Vec<PathBuf> = Vec::new();

    // 1. Caller-provided hint (complete checkout).
    if is_checkout(&options.repo_root) {
        return Ok(ResolvedRoot::Checkout(options.repo_root.clone()));
    }
    tried.push(options.repo_root.clone());
    explicit.push(options.repo_root.clone());

    // 2-4. Bundled host: explicit env override, then the implicit
    // exe-adjacent / manifest candidates. An explicit-but-incomplete bundle
    // errors; incomplete implicit candidates fall through.
    if let Some(bundle) = resolve_bundle_root(environment, implicit_bundles, &mut tried)? {
        return Ok(ResolvedRoot::Bundle(bundle));
    }

    // 5. Explicit checkout override.
    if let Some(value) = environment.var("DSH_RUNE_REPO") {
        let candidate = PathBuf::from(&value);
        if is_checkout(&candidate) {
            return Ok(ResolvedRoot::Checkout(candidate));
        }
        tried.push(candidate.clone());
        explicit.push(candidate);
    }

    // 6. A packaged installation's parent checkout.
    if let Some(value) = environment.var("DSH_INSTALL_DIR") {
        let install = PathBuf::from(&value);
        if install.file_name().and_then(|name| name.to_str()) == Some("cli")
            && install
                .parent()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                == Some("apps")
            && let Some(root) = install.parent().and_then(Path::parent)
        {
            if is_checkout(root) {
                return Ok(ResolvedRoot::Checkout(root.to_path_buf()));
            }
            tried.push(root.to_path_buf());
            explicit.push(root.to_path_buf());
        }
    }

    // 7. Walk up from the requested working directory.
    for ancestor in options.cwd.ancestors() {
        if is_checkout(ancestor) {
            return Ok(ResolvedRoot::Checkout(ancestor.to_path_buf()));
        }
        tried.push(ancestor.to_path_buf());
    }

    // An explicitly named candidate that exists but is incomplete deserves a
    // precise error.
    if let Some(root) = explicit
        .iter()
        .find(|path| path.exists() && path.join("package.json").exists())
        && let Some(missing) = missing_checkout_part(root)
    {
        return Err(LaunchError::RepoIncomplete {
            root: root.clone(),
            missing: missing.to_owned(),
        });
    }

    Err(LaunchError::RepoRootMissing {
        searched: tried
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", "),
    })
}

fn resolve_node(environment: &dyn Environment) -> Result<PathBuf, LaunchError> {
    let explicit = [
        ("DSH_RUNE_NODE", "DSH_RUNE_NODE"),
        ("DSH_NODE_EXECUTABLE", "DSH_NODE_EXECUTABLE"),
    ];
    for (variable, origin) in explicit {
        if let Some(value) = environment.var(variable) {
            let candidate = PathBuf::from(&value);
            if candidate.is_absolute() || value.contains(std::path::MAIN_SEPARATOR_STR) {
                if candidate.exists() {
                    return Ok(candidate);
                }
                return Err(LaunchError::NodeMissing {
                    program: value,
                    origin: format!("from {origin}"),
                });
            }
            if let Some(found) = find_in_path(&value, environment) {
                return Ok(found);
            }
            return Err(LaunchError::NodeMissing {
                program: value,
                origin: format!("from {origin}"),
            });
        }
    }
    find_in_path("node", environment).ok_or_else(|| LaunchError::NodeMissing {
        program: "node".to_owned(),
        origin: "PATH fallback".to_owned(),
    })
}

fn find_in_path(name: &str, environment: &dyn Environment) -> Option<PathBuf> {
    if (name.contains(std::path::MAIN_SEPARATOR_STR) || name.contains('/'))
        && Path::new(name).is_file()
    {
        return Some(PathBuf::from(name));
    }
    let path = environment.var("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Test checkout with the required files; removed on drop.
    struct Checkout {
        root: PathBuf,
    }

    impl Checkout {
        fn new() -> Checkout {
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("dsh-rune-launch-{}-{unique}", std::process::id()));
            std::fs::create_dir_all(root.join("apps/cli/src")).expect("create fixture");
            std::fs::create_dir_all(root.join("apps/rune")).expect("create fixture");
            std::fs::create_dir_all(root.join("packages/bundle/web-app/presets"))
                .expect("create fixture");
            std::fs::create_dir_all(root.join("node_modules")).expect("create fixture");
            for relative in [
                "package.json",
                CLI_ENTRY,
                TSCONFIG,
                SOURCE_PATCH,
                RUNE_PATCH,
                PRESET_PATCHES[0],
                PRESET_PATCHES[1],
                PRESET_PATCHES[2],
                PRESET_PATCHES[3],
            ] {
                std::fs::write(root.join(relative), "{}\n").expect("write fixture");
            }
            Checkout { root }
        }
    }

    impl Drop for Checkout {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn options(root: &Path, cwd: &Path) -> Options {
        Options {
            repo_root: root.to_path_buf(),
            provider: "deepseek-official".to_owned(),
            model: "deepseek-flash".to_owned(),
            cwd: cwd.to_path_buf(),
            reasoning_effort: None,
            dsh_home: None,
        }
    }

    #[test]
    fn checkout_root_from_walks_up_from_app_subdir() {
        let checkout = Checkout::new();
        let subdir = checkout.root.join("apps/rune");
        assert_eq!(checkout_root_from(&subdir), Some(checkout.root.clone()));
        assert_eq!(
            checkout_root_from(&checkout.root),
            Some(checkout.root.clone())
        );
    }

    /// A PATH containing `/bin` so the `node` fallback resolves on Linux and
    /// macOS test hosts; skipped when `/bin` has no node.
    fn node_on_path() -> Option<HashMap<String, String>> {
        let found = std::env::split_paths("/bin:/usr/bin")
            .map(|directory| directory.join("node"))
            .find(|candidate| candidate.is_file())?;
        Some(env(&[(
            "PATH",
            found
                .parent()
                .expect("node has a parent")
                .to_str()
                .expect("utf8"),
        )]))
    }

    #[test]
    fn accepts_a_complete_checkout() {
        let checkout = Checkout::new();
        let spec = resolve(
            &options(&checkout.root, &checkout.root),
            &node_on_path().expect("node"),
        )
        .expect("resolve");
        assert_eq!(spec.cwd, checkout.root);
        assert_eq!(spec.args, runtime_args_for(&checkout.root));
    }

    #[test]
    fn argv_matches_the_source_launch() {
        assert_eq!(
            runtime_args_with_patch(RUNE_PATCH),
            vec![
                "--import",
                "tsx/esm",
                "apps/cli/src/bin.ts",
                "--profile",
                "sdk",
                "--patch",
                "apps/cli/src/sdk-source.cordis.patch.yml",
                "--patch",
                "apps/rune/sdk-rune.cordis.patch.yml",
                "--patch",
                "packages/bundle/web-app/presets/standard.patch.yml",
                "--patch",
                "packages/bundle/web-app/presets/ptc.patch.yml",
                "--patch",
                "packages/bundle/web-app/presets/minimal.patch.yml",
                "--patch",
                "packages/bundle/web-app/presets/cordis.patch.yml",
            ]
        );
    }

    #[test]
    fn rune_patch_arg_prefers_vendored_checkout_copy() {
        let checkout = Checkout::new();
        assert_eq!(rune_patch_arg(&checkout.root), RUNE_PATCH);
    }

    #[test]
    fn rune_patch_arg_falls_back_to_shipped_patch() {
        let checkout = Checkout::new();
        std::fs::remove_file(checkout.root.join(RUNE_PATCH)).expect("remove vendored patch");
        let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(RUNE_PATCH_FILE)
            .to_string_lossy()
            .into_owned();
        assert_eq!(rune_patch_arg(&checkout.root), expected);
    }

    #[test]
    fn resolve_adds_the_rune_overlay_only_when_present() {
        let checkout = Checkout::new();
        let home = checkout.root.join("home");
        let mut options = options(&checkout.root, &checkout.root);
        options.dsh_home = Some(home.clone());
        let spec = resolve(&options, &node_on_path().expect("node")).expect("resolve");
        assert_eq!(spec.args, runtime_args_for(&checkout.root));

        let overlay = crate::profile_config::rune_overlay_path(&home, "sdk");
        std::fs::create_dir_all(overlay.parent().expect("overlay dir")).expect("create dirs");
        std::fs::write(&overlay, "[]\n").expect("write overlay");
        let spec = resolve(&options, &node_on_path().expect("node")).expect("resolve");
        let mut expected = runtime_args_for(&checkout.root);
        expected.push("--patch".to_owned());
        expected.push(overlay.to_string_lossy().into_owned());
        assert_eq!(spec.args, expected);
    }

    #[test]
    fn rune_patch_mounts_liveshare_disabled_behind_env_flag() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("sdk-rune.cordis.patch.yml");
        let text = std::fs::read_to_string(&path).expect("read the rune patch");
        for needle in [
            "- id: liveshare-share-host",
            "name: '@deepseek-ai/dsh-experimental-liveshare'",
            "disabled: !!js process.env.DSH_RUNE_LIVESHARE !== '1'",
            "ownerIdentityProvider: !!js process.env.LIVESHARE_OWNER_PROVIDER_ID",
            "ownerStateFile: !!js process.env.LIVESHARE_OWNER_STATE_FILE",
        ] {
            assert!(text.contains(needle), "patch is missing {needle:?}");
        }
    }

    #[test]
    fn rune_patch_mounts_the_zen_proxy_disabled_with_its_config() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("sdk-rune.cordis.patch.yml");
        let text = std::fs::read_to_string(&path).expect("read the rune patch");
        for needle in [
            "- id: llm-zen-proxy",
            "name: '@deepseek-ai/dsh-llm-zen-proxy'",
            "disabled: true",
            "host: 127.0.0.1",
            "port: 8787",
            "upstreamBase: https://opencode.ai/inference/openai/v1",
            "modelsBase: https://opencode.ai/inference/v1",
            "credentialRef: OPENCODE_API_KEY",
        ] {
            assert!(text.contains(needle), "patch is missing {needle:?}");
        }
    }

    #[test]
    fn discovers_checkout_from_environment_override() {
        let checkout = Checkout::new();
        let outside = std::env::temp_dir();
        let map = node_on_path().expect("node");
        let mut map = map;
        map.insert(
            "DSH_RUNE_REPO".to_owned(),
            checkout.root.to_string_lossy().into_owned(),
        );
        let spec = resolve_with_bundles(&options(&outside, &outside), &map, &[]).expect("resolve");
        assert_eq!(spec.cwd, checkout.root);
    }

    #[test]
    fn discovers_checkout_by_walking_up_from_cwd() {
        let checkout = Checkout::new();
        let nested = checkout.root.join("apps/cli/src");
        let spec = resolve_with_bundles(
            &options(Path::new("/nonexistent"), &nested),
            &node_on_path().expect("node"),
            &[],
        )
        .expect("resolve");
        assert_eq!(spec.cwd, checkout.root);
    }

    #[test]
    fn discovers_checkout_below_install_dir() {
        let checkout = Checkout::new();
        let mut map = node_on_path().expect("node");
        map.insert(
            "DSH_INSTALL_DIR".to_owned(),
            checkout
                .root
                .join("apps/cli")
                .to_string_lossy()
                .into_owned(),
        );
        let outside = std::env::temp_dir();
        let spec = resolve_with_bundles(&options(&outside, &outside), &map, &[]).expect("resolve");
        assert_eq!(spec.cwd, checkout.root);
    }

    #[test]
    fn reports_missing_repository_root() {
        let outside = std::env::temp_dir().join("dsh-rune-definitely-missing");
        let error = resolve_with_bundles(
            &options(&outside, &outside),
            &node_on_path().expect("node"),
            &[],
        )
        .expect_err("must fail");
        assert!(
            matches!(error, LaunchError::RepoRootMissing { .. }),
            "got {error:?}"
        );
        assert!(error.to_string().contains("DSH_RUNE_REPO"));
    }

    #[test]
    fn names_the_missing_checkout_part() {
        let checkout = Checkout::new();
        std::fs::remove_file(checkout.root.join(CLI_ENTRY)).expect("remove entry");
        let error = resolve_with_bundles(
            &options(&checkout.root, &checkout.root),
            &node_on_path().expect("node"),
            &[],
        )
        .expect_err("must fail");
        match error {
            LaunchError::RepoIncomplete { missing, root } => {
                assert_eq!(missing, CLI_ENTRY);
                assert_eq!(root, checkout.root);
            }
            other => panic!("expected RepoIncomplete, got {other:?}"),
        }
    }

    #[test]
    fn prefers_explicit_node_over_path() {
        let checkout = Checkout::new();
        let node = node_on_path()
            .expect("node")
            .get("PATH")
            .map(|path| Path::new(path).join("node"))
            .expect("node path");
        let mut map = env(&[("DSH_RUNE_NODE", &node.to_string_lossy())]);
        map.extend(node_on_path().expect("node"));
        let spec = resolve(&options(&checkout.root, &checkout.root), &map).expect("resolve");
        assert_eq!(spec.program, node);
    }

    #[test]
    fn reports_missing_configured_node() {
        let checkout = Checkout::new();
        let map = env(&[("DSH_RUNE_NODE", "/nonexistent/node-binary")]);
        let error = resolve(&options(&checkout.root, &checkout.root), &map).expect_err("must fail");
        assert!(
            matches!(error, LaunchError::NodeMissing { .. }),
            "got {error:?}"
        );
        assert!(error.to_string().contains("DSH_RUNE_NODE"));
    }

    #[test]
    fn env_carries_tsconfig_and_optional_home() {
        let checkout = Checkout::new();
        let mut options = options(&checkout.root, &checkout.root);
        options.dsh_home = Some(PathBuf::from("/tmp/dsh-home"));
        let pairs = runtime_env(&options, &checkout.root);
        let tsconfig = pairs
            .iter()
            .find(|(key, _)| key == "TSX_TSCONFIG_PATH")
            .map(|(_, value)| value.clone())
            .expect("tsconfig");
        assert_eq!(tsconfig, checkout.root.join(TSCONFIG).to_string_lossy());
        assert!(
            pairs
                .iter()
                .any(|(key, value)| key == "DSH_HOME" && value == "/tmp/dsh-home")
        );
    }

    #[test]
    fn omits_dsh_home_when_unset() {
        let checkout = Checkout::new();
        let pairs = runtime_env(&options(&checkout.root, &checkout.root), &checkout.root);
        assert!(!pairs.iter().any(|(key, _)| key == "DSH_HOME"));
    }
}
