use super::helpers::*;
use super::*;
use crate::runtime::launch::{SOURCE_PATCH, rune_patch_arg};

/// Validate a profile by composing it with the CLI config dump.
///
/// Runs `node --import tsx/esm apps/cli/src/bin.ts --profile <profile>
/// --dump-config` with `repo_root` as the working directory and `DSH_HOME`
/// pointing at the absolute form of `home`, exactly like
/// `dsh_state::read_profile`. The dump carries the launch overlays (source
/// patch, Rune patch, and the per-profile Rune overlay when present) so an
/// edit is validated against the composition the runtime actually mounts.
/// A missing checkout, CLI, or `node` is an error. A dump that exits
/// successfully but reports a skipped patch in the profile patch or the
/// Rune overlay is also an error, because the edit would silently have
/// no effect.
///
/// # Errors
///
/// Returns an error when the command cannot start, exits unsuccessfully (with a
/// bounded tail of its output), or reports a warning for the profile patch.
pub fn validate(repo_root: &Path, home: &Path, profile: &str) -> Result<(), String> {
    let home = absolute(home);
    let user_patch = patch_path(&home, profile);
    let overlay = rune_overlay_path(&home, profile);
    let rune_patch = rune_patch_arg(repo_root);
    let mut args: Vec<String> = [
        "--import",
        "tsx/esm",
        CLI_ENTRY,
        "--profile",
        profile,
        "--patch",
        SOURCE_PATCH,
        "--patch",
        rune_patch.as_str(),
    ]
    .iter()
    .map(|arg| (*arg).to_owned())
    .collect();
    if overlay.exists() {
        args.push("--patch".to_owned());
        args.push(overlay.to_string_lossy().into_owned());
    }
    args.push("--dump-config".to_owned());
    let mut command = Command::new("node");
    command
        .args(&args)
        .current_dir(repo_root)
        .env("TSX_TSCONFIG_PATH", "apps/cli/tsconfig.json")
        .env("DSH_HOME", &home);
    let output = run_bounded(command)?;
    dump_result(
        output.status.success(),
        output.status.code(),
        &[user_patch, overlay],
        &output.stdout,
        &output.stderr,
    )
}

/// Write `text` to the patch, keep the previous contents as a backup, and
/// validate the profile.
///
/// Parent directories are created. The new text is written to
/// `cordis.patch.yml.tmp-<pid>` beside the patch and then renamed over it, so a
/// reader never sees a partial file. When a patch already exists it is copied
/// to `cordis.patch.yml.bak` before the rename, replacing any older backup. If
/// validation fails the exact previous bytes are restored (or a newly created
/// file is removed) and the validation message is returned.
///
/// # Errors
///
/// Returns an error when the text or an existing patch exceeds 4 MiB, when a
/// directory, backup, temporary write, or rename fails, or when validation
/// rejects the new text. A failed restore is reported alongside the validation
/// error.
pub fn apply(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    text: &str,
) -> Result<Option<PathBuf>, String> {
    apply_with(repo_root, home, profile, text, validate)
}

/// `apply` with its validator injected, so tests can exercise the write,
/// backup, and rollback path without a Node checkout.
pub(super) fn apply_with(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    text: &str,
    validator: impl Fn(&Path, &Path, &str) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    apply_with_at(
        repo_root,
        home,
        profile,
        &patch_path(home, profile),
        text,
        validator,
    )
}

/// `apply_with` writing to an explicit patch `path` instead of the profile
/// user patch; the backup keeps the patch file's own name plus `.bak`.
pub(super) fn apply_with_at(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    path: &Path,
    text: &str,
    validator: impl Fn(&Path, &Path, &str) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    if text.len() > MAX_PATCH_BYTES {
        return Err(format!(
            "the patch is too large: {} bytes (the limit is {} bytes)",
            text.len(),
            MAX_PATCH_BYTES
        ));
    }
    let path = path.to_path_buf();
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    let previous = read_previous(&path)?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;

    let file_name = path.file_name().map_or_else(
        || PATCH_FILE_NAME.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let temporary = parent.join(format!("{file_name}.tmp-{}", std::process::id()));
    if let Err(error) = fs::write(&temporary, text.as_bytes()) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot write {}: {error}", temporary.display()));
    }
    let backup = if file_name == PATCH_FILE_NAME {
        parent.join(BACKUP_FILE_NAME)
    } else {
        parent.join(format!("{file_name}.bak"))
    };
    if let Some(bytes) = &previous
        && let Err(error) = fs::write(&backup, bytes) {
            let _ = fs::remove_file(&temporary);
            return Err(format!("cannot write {}: {error}", backup.display()));
        }
    if let Err(error) = fs::rename(&temporary, &path) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot replace {}: {error}", path.display()));
    }

    match validator(repo_root, home, profile) {
        Ok(()) => Ok(previous.map(|_| backup)),
        Err(message) => {
            let detail = truncate(&message, MAX_DETAIL_CHARS);
            let restore = match previous {
                Some(bytes) => fs::write(&path, bytes)
                    .map_err(|error| format!("cannot restore {}: {error}", path.display())),
                None => remove_if_present(&path),
            };
            match restore {
                Ok(()) => Err(format!("the profile rejected the patch: {detail}")),
                Err(restore_error) => Err(format!(
                    "the profile rejected the patch: {detail}; the previous file could not be restored: {restore_error}"
                )),
            }
        }
    }
}
