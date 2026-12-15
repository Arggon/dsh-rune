use super::helpers::*;
use super::*;
use crate::runtime::launch_bundle::resolve_aux_root;

pub fn validate(repo_root: &Path, home: &Path, profile: &str) -> Result<(), String> {
    let home = absolute(home);
    let user_patch = patch_path(&home, profile);
    let overlay = rune_overlay_path(&home, profile);
    let cwd = std::env::current_dir().unwrap_or_else(|_| repo_root.to_path_buf());
    let aux = resolve_aux_root(repo_root, &cwd, &crate::runtime::launch::ProcessEnvironment)
        .map_err(|error| error.to_string())?;
    let mut args = aux.profile_args(profile, &[]);
    if overlay.exists() {
        args.push("--patch".to_owned());
        args.push(overlay.to_string_lossy().into_owned());
    }
    args.push("--dump-config".to_owned());
    let mut command = Command::new("node");
    command
        .args(&args)
        .current_dir(&aux.root)
        .env("DSH_HOME", &home);
    aux.apply_env(&mut command);
    let output = run_bounded(command)?;
    dump_result(
        output.status.success(),
        output.status.code(),
        &[user_patch, overlay],
        &output.stdout,
        &output.stderr,
    )
}

pub fn apply(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    text: &str,
) -> Result<Option<PathBuf>, String> {
    apply_with(repo_root, home, profile, text, validate)
}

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
        && let Err(error) = fs::write(&backup, bytes)
    {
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
