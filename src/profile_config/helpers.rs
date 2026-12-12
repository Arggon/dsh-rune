use super::*;

/// Path of `profile`'s patch under `home`.
pub(super) fn patch_path(home: &Path, profile: &str) -> PathBuf {
    home.join("profiles").join(profile).join(PATCH_FILE_NAME)
}

/// `home` as an absolute path, falling back to the caller's value when the
/// process directory cannot be read.
pub(super) fn absolute(home: &Path) -> PathBuf {
    if home.is_absolute() {
        home.to_path_buf()
    } else {
        std::path::absolute(home).unwrap_or_else(|_| home.to_path_buf())
    }
}

/// Run `command` with both streams drained concurrently, keeping only each
/// stream's tail so a runaway dump cannot exhaust memory or deadlock.
pub(super) fn run_bounded(mut command: Command) -> Result<CapturedOutput, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot run node --import tsx/esm: {error}"))?;
    let stdout = child
        .stdout
        .take()
        .map(|stream| thread::spawn(move || read_tail(stream)));
    let stderr = child
        .stderr
        .take()
        .map(|stream| thread::spawn(move || read_tail(stream)));
    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => {
            let _ = join_stream(stdout);
            let _ = join_stream(stderr);
            return Err(format!("cannot wait for node: {error}"));
        }
    };
    Ok(CapturedOutput {
        status,
        stdout: join_stream(stdout)?,
        stderr: join_stream(stderr)?,
    })
}

/// Drain one stream, retaining its last [`MAX_STREAM_TAIL_BYTES`] bytes.
pub(super) fn read_tail(mut stream: impl Read) -> io::Result<String> {
    let mut tail = Vec::new();
    let mut buffer = [0u8; 8 * 1024];
    loop {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        tail.extend_from_slice(&buffer[..count]);
        if tail.len() > MAX_STREAM_TAIL_BYTES {
            let excess = tail.len() - MAX_STREAM_TAIL_BYTES;
            tail.drain(..excess);
        }
    }
    Ok(String::from_utf8_lossy(&tail).into_owned())
}

/// Wait for a stream reader and return its lossy text.
pub(super) fn join_stream(
    handle: Option<JoinHandle<io::Result<String>>>,
) -> Result<String, String> {
    let Some(handle) = handle else {
        return Ok(String::new());
    };
    handle
        .join()
        .map_err(|_| "a node output reader panicked".to_owned())?
        .map_err(|error| format!("cannot read node output: {error}"))
}

/// Interpret a finished config dump. A successful dump that names any
/// given patch file in a warning is treated as a failure: the loader
/// skipped that patch.
pub(super) fn dump_result(
    success: bool,
    code: Option<i32>,
    patches: &[PathBuf],
    stdout: &str,
    stderr: &str,
) -> Result<(), String> {
    if !success {
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let code = code.map_or_else(|| "signal".to_owned(), |code| code.to_string());
        return Err(if detail.is_empty() {
            format!("the config dump failed (exit code {code})")
        } else {
            format!("{} (exit code {code})", truncate(detail, MAX_DETAIL_CHARS))
        });
    }
    let labels: Vec<String> = patches
        .iter()
        .map(|patch| format!("[{}]", patch.display()))
        .collect();
    if let Some(line) = stderr
        .lines()
        .find(|line| labels.iter().any(|label| line.contains(label)))
    {
        return Err(format!(
            "the config dump skipped a patch: {}",
            truncate(line.trim(), MAX_DETAIL_CHARS)
        ));
    }
    Ok(())
}

/// Previous patch bytes, or `None` when the file does not exist.
pub(super) fn read_previous(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => {
            if bytes.len() > MAX_PATCH_BYTES {
                return Err(format!(
                    "the existing {} is too large to back up: {} bytes (the limit is {} bytes)",
                    path.display(),
                    bytes.len(),
                    MAX_PATCH_BYTES
                ));
            }
            Ok(Some(bytes))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// Remove a file that may already be gone.
pub(super) fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot remove {}: {error}", path.display())),
    }
}

/// Truncate a diagnostic to `max_chars` characters.
pub(super) fn truncate(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
