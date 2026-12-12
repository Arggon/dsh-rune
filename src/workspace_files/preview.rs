use super::*;

/// Read `relative` beneath `root` and return its text, capped at `max_bytes`.
///
/// The target is canonicalized and must stay inside `root`, so absolute paths,
/// `..` segments, and symlinks resolving outside the workspace are refused. Only
/// regular files are read; a NUL byte in the first 8 KiB is treated as binary.
/// A file cut mid-sequence by the byte cap loses that incomplete final character
/// instead of failing; any other invalid UTF-8 is refused rather than replaced.
///
/// # Arguments
///
/// * `root` - workspace root directory.
/// * `relative` - slash- or platform-separated path below `root`.
/// * `max_bytes` - maximum number of content bytes to decode.
///
/// # Returns
///
/// The bounded preview, or an error carrying a short user-facing reason.
pub fn read_preview(root: &Path, relative: &str, max_bytes: usize) -> Result<Preview, String> {
    let requested = Path::new(relative);
    if relative.is_empty() || requested.as_os_str().is_empty() {
        return Err("select a file".to_string());
    }
    if requested.is_absolute() {
        return Err("path escapes the workspace".to_string());
    }
    if requested.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err("path escapes the workspace".to_string());
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace folder is unavailable".to_string())?;
    let canonical_target = canonical_root
        .join(requested)
        .canonicalize()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => "file not found".to_string(),
            _ => "cannot read this file".to_string(),
        })?;
    if canonical_target == canonical_root || !canonical_target.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    let metadata = fs::metadata(&canonical_target).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "file not found".to_string(),
        _ => "cannot read this file".to_string(),
    })?;
    if !metadata.is_file() {
        return Err("not a file".to_string());
    }
    let extension = canonical_target
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension == "pdf" {
        return pdf_preview(&canonical_target, metadata.len(), max_bytes);
    }
    if matches!(
        extension.as_str(),
        "doc"
            | "docx"
            | "odt"
            | "rtf"
            | "xls"
            | "xlsx"
            | "ods"
            | "ppt"
            | "pptx"
            | "odp"
            | "html"
            | "htm"
    ) {
        return office_preview(&canonical_target, metadata.len(), max_bytes);
    }
    let read_limit = max_bytes.saturating_add(1).max(BINARY_SNIFF_BYTES) as u64;
    let file = File::open(&canonical_target).map_err(|_| "cannot read this file".to_string())?;
    let mut bytes = Vec::new();
    file.take(read_limit)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read this file".to_string())?;
    let sniffed = bytes.len().min(BINARY_SNIFF_BYTES);
    if bytes[..sniffed].contains(&0) {
        return Err("binary file".to_string());
    }
    let truncated = bytes.len() > max_bytes;
    if truncated {
        bytes.truncate(max_bytes);
    }
    let text = decode_text(&bytes, truncated)?;
    Ok(Preview {
        text,
        bytes: metadata.len(),
        truncated,
    })
}

/// Extract a bounded text preview from a PDF with `pdftotext`.
pub(super) fn pdf_preview(path: &Path, bytes: u64, max_bytes: usize) -> Result<Preview, String> {
    let output = Command::new("pdftotext")
        .args(["-layout", "-l", "10"])
        .arg(path)
        .arg("-")
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "pdftotext is not available".to_string())?;
    if !output.status.success() {
        return Err("cannot read this PDF".to_string());
    }
    let truncated = output.stdout.len() > max_bytes;
    let slice = &output.stdout[..output.stdout.len().min(max_bytes)];
    let text = clean_preview_text(&String::from_utf8_lossy(slice));
    Ok(Preview {
        text,
        bytes,
        truncated,
    })
}

/// Replace form feeds (page breaks) with newlines and drop other control
/// characters the pane would render as tofu.
fn clean_preview_text(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\u{f}' => Some('\n'),
            c if c.is_control() && !matches!(c, '\n' | '\r' | '\t') => None,
            c => Some(c),
        })
        .collect()
}

/// Convert an Office or HTML document to text with LibreOffice for a bounded preview.
pub(super) fn office_preview(path: &Path, bytes: u64, max_bytes: usize) -> Result<Preview, String> {
    let dir = std::env::temp_dir().join(format!(
        "dsh-rune-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    ));
    fs::create_dir_all(&dir).map_err(|_| "cannot prepare the preview".to_string())?;
    let output = Command::new("libreoffice")
        .args(["--headless", "--convert-to", "txt:Text", "--outdir"])
        .arg(&dir)
        .arg(path)
        .stdin(Stdio::null())
        .output();
    let result = (|| -> Result<Preview, String> {
        let output = output.map_err(|_| "LibreOffice is not available".to_string())?;
        if !output.status.success() {
            return Err("cannot read this document".to_string());
        }
        let converted = fs::read_dir(&dir)
            .map_err(|_| "cannot read the preview".to_string())?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|candidate| candidate.extension().is_some_and(|ext| ext == "txt"))
            .ok_or_else(|| "LibreOffice produced no text".to_string())?;
        let mut text = fs::read(&converted).map_err(|_| "cannot read the preview".to_string())?;
        let truncated = text.len() > max_bytes;
        text.truncate(max_bytes);
        Ok(Preview {
            text: clean_preview_text(String::from_utf8_lossy(&text).trim_start_matches('\u{feff}')),
            bytes,
            truncated,
        })
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

/// Read an image beneath `root`, refusing paths outside it or files over `max_bytes`.
pub fn read_image(root: &Path, relative: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    let requested = Path::new(relative);
    if relative.is_empty()
        || requested.is_absolute()
        || requested.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("path escapes the workspace".to_string());
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace folder is unavailable".to_string())?;
    let target = canonical_root
        .join(requested)
        .canonicalize()
        .map_err(|_| "file not found".to_string())?;
    if !target.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    let metadata = fs::metadata(&target).map_err(|_| "cannot read this file".to_string())?;
    if !metadata.is_file() {
        return Err("not a file".to_string());
    }
    if metadata.len() > max_bytes {
        return Err("image is too large to preview".to_string());
    }
    fs::read(&target).map_err(|_| "cannot read this file".to_string())
}

/// Replace one workspace file with UTF-8 text after checking that the path stays inside the root.
pub fn write_file(root: &Path, relative: &str, contents: &str) -> Result<(), String> {
    let requested = Path::new(relative);
    if relative.is_empty()
        || requested.is_absolute()
        || requested.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("path escapes the workspace".to_string());
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace folder is unavailable".to_string())?;
    let target = canonical_root.join(requested);
    let parent = target
        .parent()
        .ok_or_else(|| "file has no parent directory".to_string())?
        .canonicalize()
        .map_err(|_| "file directory is unavailable".to_string())?;
    if !parent.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    let temp = parent.join(format!(".rune-save-{}", std::process::id()));
    fs::write(&temp, contents)
        .and_then(|()| fs::rename(&temp, &target))
        .map_err(|error| {
            let _ = fs::remove_file(&temp);
            format!("could not save {relative}: {error}")
        })
}

/// Decode preview bytes, dropping only a character cut by the byte cap.
pub(super) fn decode_text(bytes: &[u8], truncated: bool) -> Result<String, String> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(strip_bom(text)),
        Err(error) if truncated && error.error_len().is_none() => {
            match std::str::from_utf8(&bytes[..error.valid_up_to()]) {
                Ok(text) => Ok(strip_bom(text)),
                Err(_) => Err("not valid UTF-8".to_string()),
            }
        }
        Err(_) => Err("not valid UTF-8".to_string()),
    }
}

/// Remove a leading UTF-8 byte-order mark.
pub(super) fn strip_bom(text: &str) -> String {
    text.strip_prefix('\u{feff}').unwrap_or(text).to_string()
}
