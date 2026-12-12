//! Per-profile Rune overlay patch: the writable layer above the Rune launch patch.
//!
//! The runtime composes bundle layers, the profile user patch, then launch
//! overlays, finishing with the shipped Rune patch
//! (`apps/rune/sdk-rune.cordis.patch.yml`). An override written to the user
//! patch therefore cannot retarget an entry that patch inserts: the
//! composer runs before the insert and skips the override as not found.
//! Overrides for entries the Rune patch defines go to
//! `rune.cordis.patch.yml` in the profile directory instead, which launch
//! passes after the Rune patch, so the id-targeted override applies the
//! same way a user-patch override does for a bundle-defined entry.

use super::apply::{apply_with_at, validate};
use super::entries::contains_entry;
use super::*;

use crate::runtime::launch::RUNE_PATCH;

/// Path of `profile`'s Rune overlay patch under `home`.
pub fn rune_overlay_path(home: &Path, profile: &str) -> PathBuf {
    home.join("profiles")
        .join(profile)
        .join(RUNE_OVERLAY_FILE_NAME)
}

/// Read `profile`'s Rune overlay patch; a missing file reads as empty.
pub fn read_rune_overlay(home: &Path, profile: &str) -> Result<Patch, String> {
    super::read_patch_at(&rune_overlay_path(home, profile))
}

/// Whether patch `text` defines an entry with loader `id`.
///
/// Covers top-level override rows and rows nested one level under an
/// `- insert:` row, which is how the Rune patch mounts its entries.
pub fn patch_defines_entry(text: &str, id: &str) -> bool {
    !id.is_empty() && contains_entry(text, id)
}

/// Validate and write one enable/disable override into the Rune overlay.
///
/// The entry is flipped in place when the overlay already carries it,
/// otherwise an id-targeted override row is appended. Writes go through
/// the same backup, dump validation, and rollback as [`apply`].
///
/// # Errors
///
/// Returns an error for an invalid id or package, when the overlay cannot
/// be read or written, or when dump validation rejects the new text.
pub fn apply_rune_override(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    id: &str,
    package: &str,
    enabled: bool,
) -> Result<Option<PathBuf>, String> {
    apply_rune_override_with(repo_root, home, profile, id, package, enabled, validate)
}

fn apply_rune_override_with(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    id: &str,
    package: &str,
    enabled: bool,
    validator: impl Fn(&Path, &Path, &str) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    let patch = read_rune_overlay(home, profile)?;
    let text = set_plugin_entry_enabled(&patch.text, id, package, enabled)?;
    apply_with_at(repo_root, home, profile, &patch.path, &text, validator)
}

/// Toggle one plugin by entry id, routing the override to the layer that
/// defines the entry.
///
/// Entries the shipped Rune patch defines are written to the per-profile
/// Rune overlay ([`apply_rune_override`]); every other entry keeps the
/// existing user-patch override ([`append_plugin_override`]). Both paths
/// validate through the config dump and roll back on rejection.
///
/// # Errors
///
/// Returns an error when the Rune patch or profile patch cannot be read,
/// the override cannot be built, or dump validation rejects the write.
pub fn apply_plugin_toggle(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    id: &str,
    package: &str,
    enabled: bool,
) -> Result<Option<PathBuf>, String> {
    apply_plugin_toggle_with(repo_root, home, profile, id, package, enabled, validate)
}

fn apply_plugin_toggle_with(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    id: &str,
    package: &str,
    enabled: bool,
    validator: impl Fn(&Path, &Path, &str) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    let rune_patch = fs::read_to_string(repo_root.join(RUNE_PATCH)).unwrap_or_default();
    if patch_defines_entry(&rune_patch, id) {
        return apply_rune_override_with(repo_root, home, profile, id, package, enabled, validator);
    }
    let patch = read_patch(home, profile)?;
    let text = append_plugin_override(&patch.text, id, package, enabled)?;
    apply_with_at(repo_root, home, profile, &patch.path, &text, validator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    /// Unique temp directory, removed when the test ends.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let counter = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "dsh-rune-overlay-{tag}-{}-{nanos}-{counter}",
                std::process::id()
            ));
            fs::create_dir_all(&root).expect("create temp dir");
            Self(root)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const RUNE_PATCH_FIXTURE: &str = "- insert:\n    - id: llm-zen-proxy\n      name: '@deepseek-ai/dsh-llm-zen-proxy'\n      disabled: true\n- id: agent-preset-registry\n  disabled: false\n";

    #[test]
    fn defines_entry_matches_insert_and_top_level_rows() {
        assert!(patch_defines_entry(RUNE_PATCH_FIXTURE, "llm-zen-proxy"));
        assert!(patch_defines_entry(
            RUNE_PATCH_FIXTURE,
            "agent-preset-registry"
        ));
        assert!(!patch_defines_entry(RUNE_PATCH_FIXTURE, "office-kit"));
        assert!(!patch_defines_entry(RUNE_PATCH_FIXTURE, ""));
    }

    #[test]
    fn rune_override_writes_flips_once_and_rolls_back() {
        let home = TempDir::new("override");
        let overlay = rune_overlay_path(home.path(), "sdk");
        let accepted = |_: &Path, _: &Path, _: &str| Ok(());
        let backup = apply_rune_override_with(
            Path::new("/repo"),
            home.path(),
            "sdk",
            "llm-zen-proxy",
            "@deepseek-ai/dsh-llm-zen-proxy",
            true,
            accepted,
        )
        .expect("enable in overlay");
        assert_eq!(backup, None);
        let text = fs::read_to_string(&overlay).expect("read overlay");
        assert!(text.contains("- id: llm-zen-proxy\n"), "{text}");
        assert!(text.contains("disabled: false\n"), "{text}");

        let backup = apply_rune_override_with(
            Path::new("/repo"),
            home.path(),
            "sdk",
            "llm-zen-proxy",
            "@deepseek-ai/dsh-llm-zen-proxy",
            false,
            accepted,
        )
        .expect("disable in overlay");
        assert_eq!(backup, Some(overlay.with_extension("yml.bak")));
        let text = fs::read_to_string(&overlay).expect("read overlay");
        assert_eq!(text.matches("- id: llm-zen-proxy").count(), 1, "{text}");
        assert!(text.contains("disabled: true\n"), "{text}");

        let rejected = apply_rune_override_with(
            Path::new("/repo"),
            home.path(),
            "sdk",
            "llm-zen-proxy",
            "@deepseek-ai/dsh-llm-zen-proxy",
            true,
            |_, _, _| Err("dump says no".to_owned()),
        )
        .expect_err("validation refusal");
        assert!(rejected.contains("dump says no"));
        assert_eq!(
            fs::read_to_string(&overlay).expect("read restored overlay"),
            text
        );
    }

    #[test]
    fn plugin_toggle_routes_rune_entries_to_the_overlay_only() {
        let repo = TempDir::new("repo");
        let home = TempDir::new("home");
        let rune_patch = repo.path().join(RUNE_PATCH);
        fs::create_dir_all(rune_patch.parent().expect("rune patch dir")).expect("create dirs");
        fs::write(&rune_patch, RUNE_PATCH_FIXTURE).expect("write rune patch");
        let accepted = |_: &Path, _: &Path, _: &str| Ok(());

        apply_plugin_toggle_with(
            repo.path(),
            home.path(),
            "sdk",
            "llm-zen-proxy",
            "@deepseek-ai/dsh-llm-zen-proxy",
            true,
            accepted,
        )
        .expect("toggle rune entry");
        let overlay_text =
            fs::read_to_string(rune_overlay_path(home.path(), "sdk")).expect("read overlay");
        assert!(overlay_text.contains("disabled: false\n"), "{overlay_text}");
        assert!(
            !patch_path(home.path(), "sdk").exists(),
            "user patch stays untouched"
        );

        apply_plugin_toggle_with(
            repo.path(),
            home.path(),
            "sdk",
            "office-kit",
            "@deepseek-ai/dsh-office-kit",
            false,
            accepted,
        )
        .expect("toggle profile entry");
        let user_text =
            fs::read_to_string(patch_path(home.path(), "sdk")).expect("read user patch");
        assert!(user_text.contains("- id: office-kit\n"), "{user_text}");
        assert!(user_text.contains("disabled: true\n"), "{user_text}");
        let overlay_text =
            fs::read_to_string(rune_overlay_path(home.path(), "sdk")).expect("read overlay");
        assert!(!overlay_text.contains("office-kit"), "{overlay_text}");
    }
}
