//! Interactive PTY terminal session for the inspector.
//!
//! The session owns the native PTY, a reader thread that streams output into a
//! shared [`vt100`] parser, and the screen snapshots the UI draws. The UI
//! renders [`Screen`] values and forwards keystrokes through
//! [`TerminalSession::write`].

use std::io::{ErrorKind, Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use vt100::{Callbacks, Parser};

/// Smallest accepted terminal width in columns.
const MIN_COLS: u16 = 2;
/// Largest accepted terminal width in columns.
const MAX_COLS: u16 = 400;
/// Smallest accepted terminal height in rows.
const MIN_ROWS: u16 = 2;
/// Largest accepted terminal height in rows.
const MAX_ROWS: u16 = 200;

/// How long [`TerminalSession::close`] waits for the shell to exit after a hangup.
const CHILD_EXIT_WAIT: Duration = Duration::from_millis(300);
/// How long [`TerminalSession::close`] waits for the reader thread to finish.
const READER_EXIT_WAIT: Duration = Duration::from_millis(500);
/// Poll interval while waiting for the shell or the reader thread.
const POLL_INTERVAL: Duration = Duration::from_millis(5);

/// One terminal colour, as reported by the parser for a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TermColor {
    /// The terminal default colour.
    #[default]
    Default,
    /// An indexed colour (0-255).
    Idx(u8),
    /// A direct RGB colour.
    Rgb(u8, u8, u8),
}

/// A run of consecutive cells sharing one set of attributes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellRun {
    /// Character offset of this run within its row in `Screen::lines`.
    pub start: usize,
    /// The run text, exactly as it appears in the row string.
    pub text: String,
    /// Foreground colour.
    pub fg: TermColor,
    /// Background colour.
    pub bg: TermColor,
    /// Whether the cells are bold.
    pub bold: bool,
    /// Whether the cells are dim.
    pub dim: bool,
    /// Whether the cells are italic.
    pub italic: bool,
    /// Whether the cells are underlined.
    pub underline: bool,
    /// Whether foreground and background are swapped.
    pub inverse: bool,
}

/// One rendered frame of the terminal screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    /// Visible rows, top to bottom, each with trailing spaces trimmed.
    ///
    /// Always contains exactly the terminal height in strings; empty rows are
    /// empty strings.
    pub lines: Vec<String>,
    /// Colour runs parallel to `lines`; each inner vec covers its row up to the
    /// last non-space character. Empty for a row with no visible text.
    pub runs: Vec<Vec<CellRun>>,
    /// Cursor position as `(row, col)` within [`Screen::lines`], or `None`
    /// while the shell hides the cursor.
    pub cursor: Option<(u16, u16)>,
    /// Window title the shell last requested, or empty when it set none.
    pub title: String,
    /// Rows scrolled above the live screen.
    pub scrollback: usize,
    /// Retained scrollback rows.
    pub scrollback_len: usize,
}

/// A live shell attached to the native PTY, with a parsed screen snapshot.
///
/// The reader thread feeds a [`vt100`] parser and calls the wake callback after
/// each parsed chunk, so the UI thread never blocks on the PTY. Screen access
/// is serialized through a mutex and scoped to the visible rows; scrollback is
/// not parsed.
pub struct TerminalSession {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    parser: Arc<Mutex<TerminalParser>>,
    dirty: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    child: Option<Box<dyn Child + Send + Sync>>,
    reader: Option<JoinHandle<()>>,
}

/// Parser callbacks that capture the shell's requested window title.
#[derive(Default)]
struct TerminalCallbacks {
    title: String,
}

impl Callbacks for TerminalCallbacks {
    fn set_window_title(&mut self, _screen: &mut vt100::Screen, title: &[u8]) {
        self.title = String::from_utf8_lossy(title).into_owned();
    }
}

type TerminalParser = Parser<TerminalCallbacks>;

impl TerminalSession {
    /// Spawn `shell` (or `$SHELL`, falling back to `/bin/sh`) in `cwd` on a new
    /// PTY of `cols` x `rows`.
    ///
    /// Dimensions are clamped with the same bounds as [`TerminalSession::resize`].
    /// `wake` runs after each chunk of output has been parsed into the shared
    /// screen and again when the reader reaches end of file.
    ///
    /// # Errors
    ///
    /// Returns a message when `cwd` is not a directory, the PTY cannot be
    /// opened, or the shell cannot be spawned.
    pub fn spawn(
        cwd: &Path,
        shell: Option<&str>,
        cols: u16,
        rows: u16,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        Self::spawn_configured(cwd, shell, cols, rows, 5_000, wake)
    }

    /// Spawn a shell retaining `scrollback` lines.
    ///
    /// # Errors
    ///
    /// Same failures as [`TerminalSession::spawn`].
    pub fn spawn_configured(
        cwd: &Path,
        shell: Option<&str>,
        cols: u16,
        rows: u16,
        scrollback: usize,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        if !cwd.is_dir() {
            return Err(format!(
                "terminal working directory is not available: {}",
                cwd.display()
            ));
        }
        let cols = clamp_cols(cols);
        let rows = clamp_rows(rows);
        let pty_system = native_pty_system();
        let pty = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("failed to open pty: {error}"))?;
        let portable_pty::PtyPair { slave, master } = pty;
        let program = resolve_shell(shell);
        let mut command = CommandBuilder::new(&program);
        command.cwd(cwd);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let mut child = slave
            .spawn_command(command)
            .map_err(|error| format!("failed to spawn shell {program}: {error}"))?;
        drop(slave);
        let reader = match master.try_clone_reader() {
            Ok(reader) => reader,
            Err(error) => {
                stop_child(&mut child, CHILD_EXIT_WAIT);
                return Err(format!("failed to read from pty: {error}"));
            }
        };
        let writer = match master.take_writer() {
            Ok(writer) => writer,
            Err(error) => {
                stop_child(&mut child, CHILD_EXIT_WAIT);
                return Err(format!("failed to write to pty: {error}"));
            }
        };
        let parser = Arc::new(Mutex::new(new_parser(rows, cols, scrollback)));
        let dirty = Arc::new(AtomicBool::new(false));
        let closed = Arc::new(AtomicBool::new(false));
        let thread_parser = Arc::clone(&parser);
        let thread_dirty = Arc::clone(&dirty);
        let thread_closed = Arc::clone(&closed);
        let reader_thread = thread::Builder::new()
            .name("dsh-rune-terminal-reader".to_string())
            .spawn(move || read_loop(reader, thread_parser, thread_dirty, thread_closed, wake))
            .map_err(|error| {
                stop_child(&mut child, CHILD_EXIT_WAIT);
                format!("failed to start terminal reader: {error}")
            })?;
        Ok(Self {
            master: Mutex::new(Some(master)),
            writer: Mutex::new(Some(writer)),
            parser,
            dirty,
            closed,
            child: Some(child),
            reader: Some(reader_thread),
        })
    }

    /// Send bytes to the PTY.
    ///
    /// Empty writes are a no-op, including after the session closed.
    ///
    /// # Errors
    ///
    /// Returns a message when the shell exited or the PTY rejects the write.
    pub fn write(&self, bytes: &[u8]) -> Result<(), String> {
        if bytes.is_empty() {
            return Ok(());
        }
        if self.closed.load(Ordering::Acquire) {
            return Err("terminal is closed".to_string());
        }
        let mut writer = lock(&self.writer);
        let Some(writer) = writer.as_mut() else {
            return Err("terminal is closed".to_string());
        };
        writer
            .write_all(bytes)
            .map_err(|error| format!("failed to write to terminal: {error}"))?;
        writer
            .flush()
            .map_err(|error| format!("failed to flush terminal input: {error}"))
    }

    /// Resize the PTY and the parser.
    ///
    /// Width clamps to 2..=400 columns and height to 2..=200 rows.
    pub fn resize(&self, cols: u16, rows: u16) {
        let cols = clamp_cols(cols);
        let rows = clamp_rows(rows);
        {
            let master = lock(&self.master);
            if let Some(master) = master.as_ref() {
                let _ = master.resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                });
            }
        }
        lock(&self.parser)
            .screen_mut()
            .set_size(nonzero(rows), nonzero(cols));
    }

    /// Snapshot the current visible screen.
    ///
    /// The returned rows exclude scrollback and trailing blank cells.
    pub fn screen(&self) -> Screen {
        snapshot(&lock(&self.parser))
    }

    /// Scroll one terminal view to a retained older row count.
    pub fn set_scrollback(&self, rows: usize) {
        lock(&self.parser).screen_mut().set_scrollback(rows);
    }

    /// Whether output arrived since the last call.
    ///
    /// Drains the flag, so a second call without new output returns `false`.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }

    /// Ask the shell to exit, then reap it with a bounded wait.
    ///
    /// The reader thread is joined when it finishes within
    /// [`READER_EXIT_WAIT`]; otherwise it is detached. Safe to call twice.
    pub fn close(&mut self) {
        if let Some(mut child) = self.child.take() {
            stop_child(&mut child, CHILD_EXIT_WAIT);
        }
        if let Some(writer) = lock(&self.writer).take() {
            drop(writer);
        }
        if let Some(master) = lock(&self.master).take() {
            drop(master);
        }
        if let Some(reader) = self.reader.take() {
            let deadline = Instant::now() + READER_EXIT_WAIT;
            while !reader.is_finished() && Instant::now() < deadline {
                thread::sleep(POLL_INTERVAL);
            }
            if reader.is_finished() {
                let _ = reader.join();
            }
        }
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        self.close();
    }
}

/// Read PTY output until end of file, parsing each chunk and waking the UI.
fn read_loop(
    mut reader: Box<dyn Read + Send>,
    parser: Arc<Mutex<TerminalParser>>,
    dirty: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                lock(&parser).process(&buffer[..read]);
                dirty.store(true, Ordering::Release);
                wake();
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    closed.store(true, Ordering::Release);
    wake();
}

/// Build a parser retaining the last few thousand lines for scrolling.
fn new_parser(rows: u16, cols: u16, scrollback: usize) -> TerminalParser {
    Parser::new_with_callbacks(
        nonzero(rows),
        nonzero(cols),
        scrollback.min(50_000),
        TerminalCallbacks::default(),
    )
}

/// Build one snapshot row plus its colour runs from the parser cells.
fn snapshot_row(vt: &vt100::Screen, row: u16, cols: u16) -> (String, Vec<CellRun>) {
    let mut line = String::new();
    let mut runs: Vec<CellRun> = Vec::new();
    let mut char_pos = 0usize;
    for col in 0..cols {
        let Some(cell) = vt.cell(row, col) else {
            continue;
        };
        if cell.is_wide_continuation() {
            continue;
        }
        let text = if cell.has_contents() {
            cell.contents()
        } else {
            " "
        };
        let run = CellRun {
            start: char_pos,
            text: text.to_string(),
            fg: term_color(cell.fgcolor()),
            bg: term_color(cell.bgcolor()),
            bold: cell.bold(),
            dim: cell.dim(),
            italic: cell.italic(),
            underline: cell.underline(),
            inverse: cell.inverse(),
        };
        char_pos += run.text.chars().count();
        line.push_str(&run.text);
        match runs.last_mut() {
            Some(last) if same_attrs(last, &run) => {
                last.text.push_str(&run.text);
            }
            _ => runs.push(run),
        }
    }
    let trimmed_chars = line.trim_end().chars().count();
    let trimmed: String = line.chars().take(trimmed_chars).collect();
    truncate_runs(&mut runs, trimmed_chars);
    (trimmed, runs)
}

fn same_attrs(a: &CellRun, b: &CellRun) -> bool {
    a.fg == b.fg
        && a.bg == b.bg
        && a.bold == b.bold
        && a.dim == b.dim
        && a.italic == b.italic
        && a.underline == b.underline
        && a.inverse == b.inverse
}

fn truncate_runs(runs: &mut Vec<CellRun>, keep_chars: usize) {
    let mut remaining = keep_chars;
    runs.retain_mut(|run| {
        if run.start >= keep_chars {
            return false;
        }
        let count = run.text.chars().count();
        if count > remaining {
            run.text = run.text.chars().take(remaining).collect();
        }
        remaining = remaining.saturating_sub(count);
        !run.text.is_empty()
    });
}

fn term_color(color: vt100::Color) -> TermColor {
    match color {
        vt100::Color::Default => TermColor::Default,
        vt100::Color::Idx(index) => TermColor::Idx(index),
        vt100::Color::Rgb(r, g, b) => TermColor::Rgb(r, g, b),
    }
}

/// Render the visible parser screen into an owned snapshot.
fn snapshot(parser: &TerminalParser) -> Screen {
    let vt = parser.screen();
    let (rows, cols) = vt.size();
    let row_count = usize::from(rows.get());
    let mut lines: Vec<String> = Vec::with_capacity(row_count);
    let mut runs: Vec<Vec<CellRun>> = Vec::with_capacity(row_count);
    for row in 0..rows.get() {
        let (line, row_runs) = snapshot_row(vt, row, cols.get());
        lines.push(line);
        runs.push(row_runs);
    }
    let (cursor_row, cursor_col) = vt.cursor_position();
    let scrollback = vt.scrollback();
    let scrollback_len = vt.scrollback_len();
    let cursor = if vt.hide_cursor() || scrollback > 0 || usize::from(cursor_row) >= row_count {
        None
    } else {
        Some((cursor_row, cursor_col))
    };
    Screen {
        lines,
        runs,
        cursor,
        title: parser.callbacks().title.clone(),
        scrollback,
        scrollback_len,
    }
}

/// Ask the child to exit and poll for it without an unbounded wait.
fn stop_child(child: &mut Box<dyn Child + Send + Sync>, wait: Duration) {
    let _ = child.kill();
    let deadline = Instant::now() + wait;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => break,
            Ok(None) if Instant::now() >= deadline => break,
            Ok(None) => thread::sleep(POLL_INTERVAL),
        }
    }
}

/// Resolve the shell program from the explicit value, `$SHELL`, or `/bin/sh`.
fn resolve_shell(shell: Option<&str>) -> String {
    shell
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| {
            std::env::var("SHELL")
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or_else(|| "/bin/sh".to_string())
}

fn clamp_cols(cols: u16) -> u16 {
    cols.clamp(MIN_COLS, MAX_COLS)
}

fn clamp_rows(rows: u16) -> u16 {
    rows.clamp(MIN_ROWS, MAX_ROWS)
}

fn nonzero(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value).unwrap_or(NonZeroU16::MIN)
}

/// Lock a mutex, recovering the value when another thread panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::path::PathBuf;

    fn screen_from_bytes(cols: u16, rows: u16, bytes: &[u8]) -> Screen {
        let mut parser = new_parser(rows, cols, 5_000);
        parser.process(bytes);
        snapshot(&parser)
    }

    #[test]
    fn parser_snapshot_strips_escape_codes_and_tracks_cursor() {
        let screen = screen_from_bytes(
            40,
            6,
            b"\x1b]2;build shell\x07\x1b[31mred\x1b[0m plain\r\n\x1b[2;3H",
        );
        assert_eq!(screen.lines.len(), 6);
        assert_eq!(screen.lines[0], "red plain");
        assert_eq!(screen.cursor, Some((1, 2)));
        assert_eq!(screen.title, "build shell");
        assert!(
            screen.lines.iter().all(|line| !line.contains('\u{1b}')),
            "escape codes must not reach the snapshot: {:?}",
            screen.lines
        );
    }

    #[test]
    fn parser_snapshot_retains_cell_colors_and_attrs() {
        let screen = screen_from_bytes(
            40,
            4,
            b"\x1b[1;31mRED\x1b[0m \x1b[48;5;240;38;5;82mGRN\x1b[0m \x1b[38;2;10;20;30mRGB\x1b[0m",
        );
        assert_eq!(screen.lines[0], "RED GRN RGB");
        let runs = &screen.runs[0];
        let red = runs
            .iter()
            .find(|run| run.text.contains("RED"))
            .expect("red run");
        assert_eq!(red.fg, TermColor::Idx(1));
        assert!(red.bold);
        let grn = runs
            .iter()
            .find(|run| run.text.contains("GRN"))
            .expect("green run");
        assert_eq!(grn.fg, TermColor::Idx(82));
        assert_eq!(grn.bg, TermColor::Idx(240));
        let rgb = runs
            .iter()
            .find(|run| run.text.contains("RGB"))
            .expect("rgb run");
        assert_eq!(rgb.fg, TermColor::Rgb(10, 20, 30));
    }

    #[test]
    fn parser_snapshot_trims_runs_with_trailing_spaces() {
        let screen = screen_from_bytes(20, 3, b"hi   ");
        assert_eq!(screen.lines[0], "hi");
        let joined: String = screen.runs[0].iter().map(|run| run.text.as_str()).collect();
        assert_eq!(joined, "hi");
    }

    #[test]
    fn parser_snapshot_applies_carriage_return_and_clear() {
        let screen = screen_from_bytes(20, 4, b"hello\rbye");
        assert_eq!(screen.lines[0], "byelo");

        let screen = screen_from_bytes(20, 4, b"junk\x1b[2J\x1b[H");
        assert!(screen.lines.iter().all(String::is_empty));
        assert_eq!(screen.cursor, Some((0, 0)));
    }

    #[cfg(unix)]
    fn temp_dir(tag: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("dsh-rune-terminal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp directory");
        path
    }

    #[cfg(unix)]
    fn quiet_wake() -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(|| {})
    }

    #[cfg(unix)]
    #[test]
    fn pty_runs_shell_command() {
        let dir = temp_dir("smoke");
        let mut session = TerminalSession::spawn(&dir, Some("/bin/sh"), 80, 24, quiet_wake())
            .expect("spawn shell");
        session
            .write(b"printf 'hello-pty\\n'\n")
            .expect("write command");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut found = false;
        while Instant::now() < deadline {
            if session
                .screen()
                .lines
                .iter()
                .any(|line| line.trim() == "hello-pty")
            {
                found = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        session.close();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(found, "shell output never reached the screen");
    }

    #[cfg(unix)]
    #[test]
    fn dirty_flag_starts_clear_and_drains() {
        let dir = temp_dir("dirty");
        let mut session = TerminalSession::spawn(&dir, Some("/bin/cat"), 80, 24, quiet_wake())
            .expect("spawn cat");
        assert!(
            !session.take_dirty(),
            "a fresh session has no parsed output"
        );
        session.write(b"ping\n").expect("write input");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < deadline {
            if session.take_dirty() {
                observed = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(observed, "reader output must set the dirty flag");
        thread::sleep(Duration::from_millis(100));
        let _ = session.take_dirty();
        assert!(
            !session.take_dirty(),
            "take_dirty must drain the flag while the shell is idle"
        );
        session.close();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn resize_updates_screen_size_and_close_is_idempotent() {
        let dir = temp_dir("resize");
        let mut session = TerminalSession::spawn(&dir, Some("/bin/sh"), 80, 24, quiet_wake())
            .expect("spawn shell");
        session.resize(60, 10);
        assert_eq!(session.screen().lines.len(), 10);
        session.resize(1, 1);
        assert_eq!(session.screen().lines.len(), 2);
        session.close();
        session.close();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn spawn_rejects_missing_directory_and_shell() {
        let missing =
            std::env::temp_dir().join(format!("dsh-rune-terminal-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&missing);
        let result = TerminalSession::spawn(&missing, Some("/bin/sh"), 80, 24, quiet_wake());
        let Err(error) = result else {
            panic!("a missing working directory must fail");
        };
        assert!(error.contains("working directory"), "{error}");

        let dir = temp_dir("bad-shell");
        let result = TerminalSession::spawn(
            &dir,
            Some("/nonexistent/dsh-rune-shell"),
            80,
            24,
            quiet_wake(),
        );
        let Err(error) = result else {
            panic!("a missing shell must fail");
        };
        assert!(error.contains("failed to spawn"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
