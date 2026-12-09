use super::*;

/// Load one session log into a transcript ready to render.
///
/// Events replay through [`apply_event`]; unknown event types are counted by
/// the reducer rather than failing the load, and malformed or truncated tail
/// lines are skipped (a crashed runtime can leave a partial frame). The result
/// always reports [`RunStatus::Idle`] with `id`, `workspace`, and a derived
/// title filled in.
///
/// # Errors
/// [`HistoryError`] when the file is missing, unreadable, not a session header,
/// of another format version, or not a decodable frame.
pub fn load(path: &Path) -> Result<Session, HistoryError> {
    let mut reader = LogReader::open(path, LOAD_BYTE_BUDGET, LOAD_LINE_BUDGET)?;
    let header = read_header(&mut reader, path)?;

    let mut session = Session::default();
    session.id = header.id.clone();
    session.workspace = header.workspace.clone();

    loop {
        match reader.next_line() {
            NextLine::Line(line) => {
                // A single bad line (or a truncated tail) must not lose the
                // rest of the transcript.
                if let Ok(event) = serde_json::from_str::<Value>(&line)
                    && event.is_object()
                {
                    let _ = apply_event(&mut session, &event);
                }
            }
            NextLine::End | NextLine::Failed(_) => break,
        }
    }

    session.workspace = if session.workspace.is_empty() {
        header.workspace
    } else {
        session.workspace
    };
    session.status = RunStatus::Idle;
    session.ensure_title();
    Ok(session)
}

/// Parsed session header.
pub(super) struct Header {
    pub(super) id: String,
    pub(super) workspace: String,
    pub(super) created_at: u64,
}

/// Build a summary from one session directory, or `None` when it holds no
/// readable v4 log.

/// Read the first non-blank line and validate it as a v4 session header.
pub(super) fn read_header(reader: &mut LogReader, path: &Path) -> Result<Header, HistoryError> {
    loop {
        match reader.next_line() {
            NextLine::Line(line) => {
                let value: Value = serde_json::from_str(&line)
                    .map_err(|_| HistoryError::MissingHeader(path.to_path_buf()))?;
                if value.get("type").and_then(Value::as_str) != Some("session") {
                    return Err(HistoryError::MissingHeader(path.to_path_buf()));
                }
                let version = value.get("version").and_then(Value::as_u64).unwrap_or(0);
                if version != SESSION_FORMAT_VERSION {
                    return Err(HistoryError::UnsupportedVersion {
                        path: path.to_path_buf(),
                        version,
                    });
                }
                let id = value
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| HistoryError::MissingHeader(path.to_path_buf()))?;
                return Ok(Header {
                    id: id.to_owned(),
                    workspace: value
                        .get("cwd")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    created_at: value.get("createdAt").and_then(Value::as_u64).unwrap_or(0),
                });
            }
            NextLine::End => return Err(HistoryError::MissingHeader(path.to_path_buf())),
            NextLine::Failed(source) => {
                return Err(HistoryError::Corrupt {
                    path: path.to_path_buf(),
                    message: source.to_string(),
                });
            }
        }
    }
}

/// Find a title for the session list: the first `session/title`, else the first
/// human prompt's first line.
pub(super) fn probe_title(reader: &mut LogReader) -> Option<String> {
    loop {
        let NextLine::Line(line) = reader.next_line() else {
            return None;
        };
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let kind = event.get("type").and_then(Value::as_str).unwrap_or_default();
        let data = event.get("data").unwrap_or(&Value::Null);
        match kind {
            "session/title" => {
                let title = data.get("title").and_then(Value::as_str).unwrap_or_default();
                let title = title.trim();
                if !title.is_empty() {
                    return Some(clip(title, TITLE_FALLBACK_CHARS));
                }
            }
            "user/message" => {
                let source = data
                    .get("source")
                    .and_then(|source| source.get("kind"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if source != "user" {
                    continue;
                }
                if let Some(text) = first_text_block(data.get("content")) {
                    let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or(&text);
                    return Some(clip(line.trim(), TITLE_FALLBACK_CHARS));
                }
            }
            _ => {}
        }
    }
}

/// First non-empty `text` block of a content-block array.
pub(super) fn first_text_block(content: Option<&Value>) -> Option<String> {
    content?
        .as_array()?
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .find(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

/// Clip to `max` characters, appending an ellipsis when shortened.
pub(super) fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

/// One bounded read attempt from a session log.
pub(super) enum NextLine {
    /// A non-blank line, without its terminator.
    Line(String),
    /// The budget or the file ended, or only a truncated tail remained.
    End,
    /// Reading failed; callers decide whether that is fatal.
    Failed(std::io::Error),
}

/// Bounded line reader over a decoded session log.
///
/// The byte budget is enforced on decompressed bytes, so a small compressed
/// file cannot expand into unbounded work.
pub(super) struct LogReader {
    pub(super) reader: BufReader<CappedReader<Box<dyn Read>>>,
    pub(super) lines_read: usize,
    pub(super) line_budget: usize,
}

impl LogReader {
    /// Open a log, selecting Zstandard or plain decoding by file name.
    pub(super) fn open(path: &Path, byte_budget: u64, line_budget: usize) -> Result<LogReader, HistoryError> {
        let compressed = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".zstd"));
        let inner: Box<dyn Read> = if compressed {
            let bytes = read_compressed(path)?;
            if bytes.is_empty() {
                // No header and no frame; the header reader reports it.
                Box::new(Cursor::new(bytes))
            } else {
                let mut frames = Frames::new(bytes);
                if !frames.open_next() {
                    return Err(HistoryError::Corrupt {
                        path: path.to_path_buf(),
                        message: "no Zstandard frame at the start of the log".to_owned(),
                    });
                }
                Box::new(frames)
            }
        } else {
            Box::new(File::open(path).map_err(|source| {
                if source.kind() == std::io::ErrorKind::NotFound {
                    HistoryError::NotFound(path.to_path_buf())
                } else {
                    HistoryError::Io {
                        path: path.to_path_buf(),
                        source,
                    }
                }
            })?)
        };
        Ok(LogReader {
            reader: BufReader::new(CappedReader {
                inner,
                remaining: byte_budget,
            }),
            lines_read: 0,
            line_budget,
        })
    }

    /// Read the next non-blank line within the budgets.
    pub(super) fn next_line(&mut self) -> NextLine {
        loop {
            if self.lines_read >= self.line_budget {
                return NextLine::End;
            }
            match self.read_one() {
                Ok(Some(line)) => {
                    self.lines_read += 1;
                    if line.trim().is_empty() {
                        continue;
                    }
                    return NextLine::Line(line);
                }
                Ok(None) => return NextLine::End,
                Err(error) => return NextLine::Failed(error),
            }
        }
    }

    /// Read one newline-terminated line. `Ok(None)` means the stream ended; a
    /// final line without a newline is a truncated tail and is dropped.
    /// Oversized lines are skipped and returned as empty strings.
    pub(super) fn read_one(&mut self) -> std::io::Result<Option<String>> {
        let mut line: Vec<u8> = Vec::new();
        let mut oversized = false;
        loop {
            let available = self.reader.fill_buf()?;
            if available.is_empty() {
                return Ok(None);
            }
            if let Some(newline) = available.iter().position(|byte| *byte == b'\n') {
                if !oversized && line.len() + newline > MAX_LINE_BYTES {
                    oversized = true;
                    line = Vec::new();
                }
                if !oversized {
                    line.extend_from_slice(&available[..newline]);
                }
                self.reader.consume(newline + 1);
                if oversized {
                    return Ok(Some(String::new()));
                }
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if !oversized && line.len() + available.len() > MAX_LINE_BYTES {
                oversized = true;
                line = Vec::new();
            }
            let consumed = available.len();
            if !oversized {
                line.extend_from_slice(available);
            }
            self.reader.consume(consumed);
        }
    }
}

/// Read a compressed log's bytes, bounded before allocation.
pub(super) fn read_compressed(path: &Path) -> Result<Vec<u8>, HistoryError> {
    let file = File::open(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            HistoryError::NotFound(path.to_path_buf())
        } else {
            HistoryError::Io {
                path: path.to_path_buf(),
                source,
            }
        }
    })?;
    let size = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    if size > MAX_COMPRESSED_BYTES {
        return Err(HistoryError::Corrupt {
            path: path.to_path_buf(),
            message: format!("compressed log is larger than {MAX_COMPRESSED_BYTES} bytes"),
        });
    }
    let mut bytes = Vec::with_capacity(size as usize);
    BufReader::new(file)
        .read_to_end(&mut bytes)
        .map_err(|source| HistoryError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(bytes)
}

/// Zstandard log reader across concatenated frames.
///
/// The DSH JSONL writer appends one Zstandard frame per flush, so a session log
/// is hundreds of frames, not one. A single [`ruzstd::decoding::StreamingDecoder`]
/// stops at the first frame; this adapter decodes each frame in turn and hands
/// them out as one continuous stream.
pub(super) struct Frames {
    pub(super) source: Cursor<Vec<u8>>,
    pub(super) decoder: Option<ruzstd::decoding::StreamingDecoder<Cursor<Vec<u8>>, ruzstd::decoding::FrameDecoder>>,
}

impl Frames {
    pub(super) fn new(bytes: Vec<u8>) -> Frames {
        Frames {
            source: Cursor::new(bytes),
            decoder: None,
        }
    }

    /// Start the next frame; `false` when the input is exhausted or the next
    /// bytes are not a decodable frame (a truncated tail keeps the prefix).
    pub(super) fn open_next(&mut self) -> bool {
        if self.source.position() >= self.source.get_ref().len() as u64 {
            return false;
        }
        let source = std::mem::replace(&mut self.source, Cursor::new(Vec::new()));
        match ruzstd::decoding::StreamingDecoder::new(source) {
            Ok(decoder) => {
                self.decoder = Some(decoder);
                true
            }
            Err(_) => false,
        }
    }
}

impl Read for Frames {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.decoder.is_none() && !self.open_next() {
                return Ok(0);
            }
            let read = match self.decoder.as_mut() {
                Some(decoder) => decoder.read(buffer)?,
                None => return Ok(0),
            };
            if read > 0 {
                return Ok(read);
            }
            // Frame finished: recover the shared cursor and continue with the
            // next frame, if any.
            if let Some(mut finished) = self.decoder.take() {
                self.source = std::mem::replace(finished.get_mut(), Cursor::new(Vec::new()));
            }
        }
    }
}

/// Reader adapter that stops the stream once a byte budget is exhausted.
pub(super) struct CappedReader<R: Read> {
    pub(super) inner: R,
    pub(super) remaining: u64,
}

impl<R: Read> Read for CappedReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 || buffer.is_empty() {
            return Ok(0);
        }
        let allowed = buffer.len().min(self.remaining as usize);
        let read = self.inner.read(&mut buffer[..allowed])?;
        self.remaining -= read as u64;
        Ok(read)
    }
}
