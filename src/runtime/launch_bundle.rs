//! Compiled-bundle launch for the DSH runtime subprocess.
//!
//! A bundle root is a deployed `node_modules` tree (see
//! `docs/self-host-runtime.md` §3 and §6.1): launching it needs no `tsx`
//! loader and no source patch, only the shipped `lib/bin.js` entry and
//! absolute patch paths. Source-checkout launching stays in
//! [`super::launch`]; this module owns the bundle predicate, the implicit
//! bundle candidates, the bundled argv, and the bundled environment.

use std::path::{Path, PathBuf};

use super::Options;
use super::launch::{Environment, LaunchError};

/// Environment variable naming an explicit bundle root.
pub const BUNDLED_HOST_ENV: &str = "DSH_RUNE_BUNDLED_HOST";

/// A launch root resolved for auxiliary `node` invocations (profile dumps,
/// connector reads, plugin changes): either a source checkout or a compiled
/// bundle, discovered with the same precedence the runtime bridge uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxRoot {
    /// Root path (checkout or bundle).
    pub root: PathBuf,
    /// Whether `root` is a compiled bundle (`lib/bin.js` launch).
    pub bundle: bool,
}

impl AuxRoot {
    /// Node argv prefix for the CLI entry inside this root: the bundled
    /// `lib/bin.js` for a bundle, the `tsx` source entry for a checkout.
    pub fn cli_args(&self) -> Vec<String> {
        if self.bundle {
            vec![self.root.join(BUNDLE_ENTRY).to_string_lossy().into_owned()]
        } else {
            vec![
                "--import".to_owned(),
                "tsx/esm".to_owned(),
                super::launch::CLI_ENTRY.to_owned(),
            ]
        }
    }

    /// Environment additions for running the CLI from this root. Bundles
    /// must not inherit `TSX_TSCONFIG_PATH` (there is no TypeScript source
    /// for a loader to compile); checkouts pin it at their own tsconfig.
    pub fn env_additions(&self) -> Vec<(String, String)> {
        if self.bundle {
            Vec::new()
        } else {
            vec![(
                "TSX_TSCONFIG_PATH".to_owned(),
                self.root.join(super::launch::TSCONFIG).to_string_lossy().into_owned(),
            )]
        }
    }

    /// Patch arguments every auxiliary composition must carry, mirroring the
    /// runtime launch: for a checkout the source patch plus the Rune patch;
    /// for a bundle the Rune patch plus the four preset patches, all
    /// absolute. The per-profile Rune overlay is appended by callers.
    pub fn patch_args(&self) -> Vec<String> {
        let rune_patch = super::launch::rune_patch_arg(&self.root);
        let mut args = Vec::new();
        if self.bundle {
            args.push("--patch".to_owned());
            args.push(rune_patch);
            for name in BUNDLE_PRESET_NAMES {
                args.push("--patch".to_owned());
                args.push(bundle_preset(&self.root, name).to_string_lossy().into_owned());
            }
        } else {
            args.push("--patch".to_owned());
            args.push(super::launch::SOURCE_PATCH.to_owned());
            args.push("--patch".to_owned());
            args.push(rune_patch);
        }
        args
    }

    /// Apply this root's environment additions to a command.
    pub fn apply_env(&self, command: &mut std::process::Command) {
        for (key, value) in self.env_additions() {
            command.env(key, value);
        }
    }

    /// Shell launcher for the installed `dsh` command: bundled
    /// `lib/bin.js` needs no loader; a checkout keeps the `tsx` source
    /// entry with its tsconfig pinned.
    pub fn launcher_script(&self) -> String {
        if self.bundle {
            let entry = self.root.join(BUNDLE_ENTRY);
            format!(
                "#!/bin/sh\n# Installed by DSH Rune.\nexec node \"{}\" \"$@\"\n",
                entry.display()
            )
        } else {
            let repo = self.root.display();
            format!(
                "#!/bin/sh\n# Installed by DSH Rune.\nTSX_TSCONFIG_PATH=\"{repo}/apps/cli/tsconfig.json\" exec node --import tsx/esm \"{repo}/apps/cli/src/bin.ts\" \"$@\"\n"
            )
        }
    }

    /// `node <cli> --profile <profile> <patch args...> <tail...>` argument
    /// vector for one auxiliary dump-style invocation.
    pub fn profile_args(&self, profile: &str, tail: &[&str]) -> Vec<String> {
        let mut args = self.cli_args();
        args.push("--profile".to_owned());
        args.push(profile.to_owned());
        args.extend(self.patch_args());
        args.extend(tail.iter().map(|arg| (*arg).to_owned()));
        args
    }
}
/// Directory name of the vendored bundle inside an installation or crate root.
pub const RUNTIME_HOST_DIR: &str = "runtime-host";
/// Compiled `dsh` entry inside a bundle, relative to its root.
pub const BUNDLE_ENTRY: &str = "node_modules/@deepseek-ai/dsh/lib/bin.js";
/// Preset stems shipped in the web-app package, in launch order.
pub const BUNDLE_PRESET_NAMES: [&str; 4] = ["standard", "ptc", "minimal", "cordis"];
/// Paths a complete bundle must contain, in first-missing reporting order.
pub const BUNDLE_REQUIRED: [&str; 6] = [
    "node_modules/@deepseek-ai/dsh/package.json",
    BUNDLE_ENTRY,
    "node_modules/@deepseek-ai/dsh-web-app/presets/standard.patch.yml",
    "node_modules/@deepseek-ai/dsh-web-app/presets/ptc.patch.yml",
    "node_modules/@deepseek-ai/dsh-web-app/presets/minimal.patch.yml",
    "node_modules/@deepseek-ai/dsh-web-app/presets/cordis.patch.yml",
];

/// A resolved launch root: a source checkout or a compiled bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedRoot {
    /// Source checkout root (the `tsx` source launch).
    Checkout(PathBuf),
    /// Compiled bundle root (the `lib/bin.js` launch).
    Bundle(PathBuf),
}

impl ResolvedRoot {
    /// The root path, whichever kind it is.
    pub fn path(&self) -> &Path {
        match self {
            ResolvedRoot::Checkout(path) | ResolvedRoot::Bundle(path) => path,
        }
    }

    /// Whether this root is a compiled bundle rather than a source checkout.
    pub fn is_bundle(&self) -> bool {
        matches!(self, ResolvedRoot::Bundle(_))
    }
}

/// Whether `path` is a complete bundle.
pub fn is_bundle(path: &Path) -> bool {
    missing_bundle_part(path).is_none()
}

/// First required path missing from a candidate bundle, or `None` when the
/// bundle is complete.
pub fn missing_bundle_part(path: &Path) -> Option<&'static str> {
    BUNDLE_REQUIRED
        .into_iter()
        .find(|relative| !path.join(relative).exists())
}

/// Absolute path of one shipped preset patch inside a bundle, by stem name
/// (for example `"standard"` -> `.../presets/standard.patch.yml`).
pub fn bundle_preset(root: &Path, name: &str) -> PathBuf {
    root.join("node_modules/@deepseek-ai/dsh-web-app/presets")
        .join(format!("{name}.patch.yml"))
}

/// Bundled-launch argv for a bundle at `root`: the compiled entry, the Rune
/// overlay patch, then the four preset patches, all absolute (the caller
/// passes the Rune patch already resolved to an absolute path). No `tsx`
/// import and no source patch, unlike [`super::launch::runtime_args_for`].
pub fn bundle_args(root: &Path, rune_patch: &str) -> Vec<String> {
    let mut args = vec![
        root.join(BUNDLE_ENTRY).to_string_lossy().into_owned(),
        "--profile".to_owned(),
        "sdk".to_owned(),
        "--patch".to_owned(),
        rune_patch.to_owned(),
    ];
    for name in BUNDLE_PRESET_NAMES {
        args.push("--patch".to_owned());
        args.push(bundle_preset(root, name).to_string_lossy().into_owned());
    }
    args
}

/// Environment additions for a bundled launch: only `DSH_HOME` when set.
/// There is no `TSX_TSCONFIG_PATH` because a bundle has no TypeScript source
/// for a loader to compile.
pub fn bundle_env(options: &Options) -> Vec<(String, String)> {
    match &options.dsh_home {
        Some(home) => vec![("DSH_HOME".to_owned(), home.to_string_lossy().into_owned())],
        None => Vec::new(),
    }
}

/// `<exe_dir>/runtime-host`: the bundle shipped beside an installed binary.
pub fn exe_adjacent_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.parent().map(|dir| dir.join(RUNTIME_HOST_DIR))
}

/// `<crate root>/runtime-host`: the bundle generated for `cargo run` development.
pub fn manifest_bundle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(RUNTIME_HOST_DIR)
}

/// Implicit bundle candidates in resolution order: exe-adjacent first (the
/// installed-binary layout), then the crate-root bundle (`cargo run`).
pub fn implicit_bundle_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = exe_adjacent_bundle() {
        candidates.push(dir);
    }
    candidates.push(manifest_bundle());
    candidates
}

/// Resolve a bundle root from the explicit environment override and the
/// implicit candidates, in design §6.1 order (steps 2-4).
///
/// The explicit override (`DSH_RUNE_BUNDLED_HOST`) must be complete: when it
/// names an incomplete directory the error names the first missing part.
/// Implicit candidates that are absent or incomplete fall through silently.
/// `tried` records every candidate considered, for diagnostics.
pub fn resolve_bundle_root(
    environment: &dyn Environment,
    implicit: &[PathBuf],
    tried: &mut Vec<PathBuf>,
) -> Result<Option<PathBuf>, LaunchError> {
    // 2. Explicit bundle override.
    if let Some(value) = environment.var(BUNDLED_HOST_ENV) {
        let candidate = PathBuf::from(&value);
        if let Some(missing) = missing_bundle_part(&candidate) {
            return Err(LaunchError::BundleIncomplete {
                root: candidate,
                missing: missing.to_owned(),
            });
        }
        return Ok(Some(candidate));
    }
    // 3-4. Implicit exe-adjacent / manifest bundles.
    for candidate in implicit {
        if is_bundle(candidate) {
            return Ok(Some(candidate.clone()));
        }
        tried.push(candidate.clone());
    }
    Ok(None)
}

/// Resolve the launch root for auxiliary node invocations from a caller
/// hint (usually the persisted runtime config), using the same precedence
/// as [`super::launch::resolve`]: complete hint checkout → explicit bundle
/// env → implicit bundles → `DSH_RUNE_REPO` → `DSH_INSTALL_DIR` parent →
/// ancestor walk. Auxiliary panels must not hardcode the source launch:
/// with no checkout reachable they previously spawned
/// `node --import tsx/esm` inside the rune tree itself and died with
/// `ERR_MODULE_NOT_FOUND: Cannot find package 'tsx'`, which cascaded the
/// profile inventory to empty defaults. Returns the typed launch error
/// (naming the first missing part) when no root resolves.
pub fn resolve_aux_root(
    hint: &Path,
    cwd: &Path,
    environment: &dyn Environment,
) -> Result<AuxRoot, super::launch::LaunchError> {
    let options = Options {
        repo_root: hint.to_path_buf(),
        provider: String::new(),
        model: String::new(),
        cwd: cwd.to_path_buf(),
        reasoning_effort: None,
        dsh_home: None,
    };
    let spec = super::launch::resolve_with_bundles(
        &options,
        environment,
        &implicit_bundle_candidates(),
    )?;
    Ok(AuxRoot {
        root: spec.cwd,
        bundle: spec.bundle,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::launch::{
        CLI_ENTRY, LaunchError, PRESET_PATCHES, RUNE_PATCH, RUNE_PATCH_FILE, SOURCE_PATCH,
        TSCONFIG, resolve_with_bundles, runtime_args_for,
    };
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Test bundle with the required files; removed on drop.
    struct Bundle {
        root: PathBuf,
    }

    impl Bundle {
        fn new() -> Bundle {
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("dsh-rune-bundle-{}-{unique}", std::process::id()));
            for relative in BUNDLE_REQUIRED {
                let path = root.join(relative);
                std::fs::create_dir_all(path.parent().expect("fixture parent"))
                    .expect("create fixture");
                std::fs::write(path, "{}\n").expect("write fixture");
            }
            Bundle { root }
        }
    }

    impl Drop for Bundle {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// Test checkout with the required files; removed on drop.
    struct Checkout {
        root: PathBuf,
    }

    impl Checkout {
        fn new() -> Checkout {
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "dsh-rune-bundle-checkout-{}-{unique}",
                std::process::id()
            ));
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

    /// Expected bundled argv: the fixture has no vendored `apps/rune` patch,
    /// so `rune_patch_arg` resolves the shipped crate-root copy.
    fn expected_bundle_args(root: &Path) -> Vec<String> {
        let rune_patch = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(RUNE_PATCH_FILE)
            .to_string_lossy()
            .into_owned();
        bundle_args(root, &rune_patch)
    }

    #[test]
    fn missing_part_names_first_missing_in_order() {
        let bundle = Bundle::new();
        assert_eq!(missing_bundle_part(&bundle.root), None);
        assert!(is_bundle(&bundle.root));
        std::fs::remove_file(bundle.root.join(BUNDLE_ENTRY)).expect("remove entry");
        assert_eq!(missing_bundle_part(&bundle.root), Some(BUNDLE_ENTRY));
        std::fs::remove_file(bundle.root.join(BUNDLE_REQUIRED[0])).expect("remove manifest");
        assert_eq!(missing_bundle_part(&bundle.root), Some(BUNDLE_REQUIRED[0]));
    }

    #[test]
    fn bundle_preset_paths_match_the_required_parts() {
        let root = Path::new("/bundle-root");
        for (index, name) in BUNDLE_PRESET_NAMES.iter().enumerate() {
            assert_eq!(
                bundle_preset(root, name),
                root.join(BUNDLE_REQUIRED[2 + index])
            );
        }
        assert_eq!(
            bundle_preset(root, "standard"),
            root.join("node_modules/@deepseek-ai/dsh-web-app/presets/standard.patch.yml")
        );
    }

    #[test]
    fn bundled_argv_is_exact_and_env_omits_tsconfig() {
        let root = Path::new("/bundle");
        assert_eq!(
            bundle_args(root, "/abs/sdk-rune.cordis.patch.yml"),
            vec![
                "/bundle/node_modules/@deepseek-ai/dsh/lib/bin.js",
                "--profile",
                "sdk",
                "--patch",
                "/abs/sdk-rune.cordis.patch.yml",
                "--patch",
                "/bundle/node_modules/@deepseek-ai/dsh-web-app/presets/standard.patch.yml",
                "--patch",
                "/bundle/node_modules/@deepseek-ai/dsh-web-app/presets/ptc.patch.yml",
                "--patch",
                "/bundle/node_modules/@deepseek-ai/dsh-web-app/presets/minimal.patch.yml",
                "--patch",
                "/bundle/node_modules/@deepseek-ai/dsh-web-app/presets/cordis.patch.yml",
            ]
        );
        let mut options = options(root, root);
        options.dsh_home = Some(PathBuf::from("/tmp/dsh-home"));
        assert_eq!(
            bundle_env(&options),
            vec![("DSH_HOME".to_owned(), "/tmp/dsh-home".to_owned())]
        );
        options.dsh_home = None;
        assert!(bundle_env(&options).is_empty());
    }

    #[test]
    fn bundled_launch_resolves_via_env_without_source_mode_parts() {
        let bundle = Bundle::new();
        let home = bundle.root.join("home");
        let mut options = options(Path::new("/nonexistent"), Path::new("/nonexistent"));
        options.dsh_home = Some(home.clone());
        let mut map = node_on_path().expect("node");
        map.insert(
            BUNDLED_HOST_ENV.to_owned(),
            bundle.root.to_string_lossy().into_owned(),
        );
        let spec = resolve_with_bundles(&options, &map, &[]).expect("resolve");
        assert!(spec.bundle);
        assert_eq!(spec.cwd, bundle.root);
        assert_eq!(spec.args, expected_bundle_args(&bundle.root));
        assert!(
            !spec
                .args
                .iter()
                .any(|arg| arg == "tsx/esm" || arg == SOURCE_PATCH)
        );
        assert_eq!(
            spec.env,
            vec![("DSH_HOME".to_owned(), home.to_string_lossy().into_owned())]
        );
    }

    #[test]
    fn bundled_launch_appends_overlay_when_present() {
        let bundle = Bundle::new();
        let home = bundle.root.join("home");
        let mut options = options(Path::new("/nonexistent"), Path::new("/nonexistent"));
        options.dsh_home = Some(home.clone());
        let mut map = node_on_path().expect("node");
        map.insert(
            BUNDLED_HOST_ENV.to_owned(),
            bundle.root.to_string_lossy().into_owned(),
        );
        let overlay = crate::profile_config::rune_overlay_path(&home, "sdk");
        std::fs::create_dir_all(overlay.parent().expect("overlay dir")).expect("create dirs");
        std::fs::write(&overlay, "[]\n").expect("write overlay");
        let spec = resolve_with_bundles(&options, &map, &[]).expect("resolve");
        let mut expected = expected_bundle_args(&bundle.root);
        expected.push("--patch".to_owned());
        expected.push(overlay.to_string_lossy().into_owned());
        assert_eq!(spec.args, expected);
    }

    #[test]
    fn hint_checkout_beats_bundle_env() {
        let checkout = Checkout::new();
        let bundle = Bundle::new();
        let mut map = node_on_path().expect("node");
        map.insert(
            BUNDLED_HOST_ENV.to_owned(),
            bundle.root.to_string_lossy().into_owned(),
        );
        let spec = resolve_with_bundles(&options(&checkout.root, &checkout.root), &map, &[])
            .expect("resolve");
        assert!(!spec.bundle);
        assert_eq!(spec.cwd, checkout.root);
        assert_eq!(spec.args, runtime_args_for(&checkout.root));
    }

    #[test]
    fn bundle_env_beats_repo_env_checkout() {
        let checkout = Checkout::new();
        let bundle = Bundle::new();
        let mut map = node_on_path().expect("node");
        map.insert(
            BUNDLED_HOST_ENV.to_owned(),
            bundle.root.to_string_lossy().into_owned(),
        );
        map.insert(
            "DSH_RUNE_REPO".to_owned(),
            checkout.root.to_string_lossy().into_owned(),
        );
        let spec = resolve_with_bundles(
            &options(Path::new("/nonexistent"), Path::new("/nonexistent")),
            &map,
            &[],
        )
        .expect("resolve");
        assert!(spec.bundle);
        assert_eq!(spec.cwd, bundle.root);
    }

    #[test]
    fn implicit_bundle_beats_repo_env_and_ancestor_checkout() {
        let checkout = Checkout::new();
        let bundle = Bundle::new();
        let nested = checkout.root.join("apps/cli/src");
        let mut map = node_on_path().expect("node");
        map.insert(
            "DSH_RUNE_REPO".to_owned(),
            checkout.root.to_string_lossy().into_owned(),
        );
        let spec = resolve_with_bundles(
            &options(Path::new("/nonexistent"), &nested),
            &map,
            std::slice::from_ref(&bundle.root),
        )
        .expect("resolve");
        assert!(spec.bundle);
        assert_eq!(spec.cwd, bundle.root);
    }

    #[test]
    fn incomplete_implicit_bundle_falls_through_to_ancestor_checkout() {
        let checkout = Checkout::new();
        let bundle = Bundle::new();
        std::fs::remove_file(bundle.root.join(BUNDLE_ENTRY)).expect("remove entry");
        let nested = checkout.root.join("apps/cli/src");
        let spec = resolve_with_bundles(
            &options(Path::new("/nonexistent"), &nested),
            &node_on_path().expect("node"),
            std::slice::from_ref(&bundle.root),
        )
        .expect("resolve");
        assert!(!spec.bundle);
        assert_eq!(spec.cwd, checkout.root);
    }

    #[test]
    fn explicit_incomplete_bundle_env_is_a_typed_error() {
        let bundle = Bundle::new();
        std::fs::remove_file(bundle.root.join(BUNDLE_ENTRY)).expect("remove entry");
        let mut map = node_on_path().expect("node");
        map.insert(
            BUNDLED_HOST_ENV.to_owned(),
            bundle.root.to_string_lossy().into_owned(),
        );
        let error = resolve_with_bundles(
            &options(Path::new("/nonexistent"), Path::new("/nonexistent")),
            &map,
            &[],
        )
        .expect_err("must fail");
        let text = error.to_string();
        assert!(
            text.contains(&format!(
                "DSH bundle {} is incomplete: missing {BUNDLE_ENTRY}",
                bundle.root.display()
            )),
            "got {text}"
        );
        assert_eq!(
            error,
            LaunchError::BundleIncomplete {
                root: bundle.root.clone(),
                missing: BUNDLE_ENTRY.to_owned(),
            }
        );
    }

    #[test]
    fn aux_root_prefers_bundle_over_non_checkout_hint() {
        // Regression: with no DSH_INSTALL_DIR / DSH_RUNE_REPO the persisted
        // hint falls back to the rune tree itself (not a checkout). Aux
        // launches must resolve the manifest bundle instead of spawning
        // `tsx` there (ERR_MODULE_NOT_FOUND) and emptying the inventory.
        let bundle = Bundle::new();
        let hint = Path::new("/nonexistent-dsh-rune-tree");
        // The fixture bundle wins via explicit env (production implicit
        // candidates include the real manifest bundle; `resolve` supplies
        // them, this test drives `resolve_aux_root`'s env step directly).
        let mut map = node_on_path().expect("node");
        map.insert(
            BUNDLED_HOST_ENV.to_owned(),
            bundle.root.to_string_lossy().into_owned(),
        );
        let aux = resolve_aux_root(hint, hint, &map).expect("resolve via env");
        assert!(aux.bundle);
        assert_eq!(aux.root, bundle.root);
        let args = aux.profile_args("sdk", &["--dump-config"]);
        assert_eq!(args[0], bundle.root.join(BUNDLE_ENTRY).to_string_lossy().into_owned());
        assert!(!args.iter().any(|arg| arg == "tsx/esm" || arg == SOURCE_PATCH));
        assert!(args.iter().any(|arg| arg.contains("presets/standard.patch.yml")));
        assert!(aux.env_additions().is_empty());
    }

    #[test]
    fn aux_root_checkout_keeps_source_shape() {
        let checkout = Checkout::new();
        let aux = resolve_aux_root(
            &checkout.root,
            &checkout.root,
            &node_on_path().expect("node"),
        )
        .expect("resolve");
        assert!(!aux.bundle);
        assert_eq!(aux.root, checkout.root);
        assert_eq!(
            aux.cli_args(),
            vec![
                "--import".to_owned(),
                "tsx/esm".to_owned(),
                CLI_ENTRY.to_owned()
            ]
        );
        assert_eq!(aux.env_additions().len(), 1);
    }

    #[test]
    fn implicit_candidates_are_exe_adjacent_then_manifest() {
        let candidates = implicit_bundle_candidates();
        assert_eq!(candidates.last(), Some(&manifest_bundle()));
        assert_eq!(
            manifest_bundle(),
            Path::new(env!("CARGO_MANIFEST_DIR")).join(RUNTIME_HOST_DIR)
        );
        assert!(
            candidates
                .iter()
                .all(|path| path.ends_with(RUNTIME_HOST_DIR))
        );
        if let Some(exe_adjacent) = exe_adjacent_bundle() {
            assert!(candidates.contains(&exe_adjacent));
        }
    }
}
