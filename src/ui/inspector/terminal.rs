use crate::app::App;
use crate::terminal::{CellRun, TermColor};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, Theme};
use rune::{Cursor, El, PhysicalInput, PhysicalKeyCode, ScrollSpec, TextStyle, col, row, text};

use super::shared::{empty_hint, scroll_body};

fn terminal_tabs(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .focus_group()
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for (index, _) in app.terminals.iter().enumerate() {
        let active = index == app.terminal_active;
        bar = bar.child(
            row()
                .key(format!("terminal-tab-{index}"))
                .h(22.0)
                .px(7.0)
                .gap(4.0)
                .center_y()
                .radius(crate::theme::RADIUS_SM)
                .fill(if active {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(crate::t!(
                    "inspector.terminal.shell_label",
                    number = index + 1
                ))
                .focusable(true)
                .focus_selected(active)
                .press_on_return()
                .on_press(move |app: &mut App| app.terminal_active = index)
                .child(
                    text(crate::t!(
                        "inspector.terminal.shell_label",
                        number = index + 1
                    ))
                    .font(FONT_CAPTION)
                    .color(if active { t.text } else { t.text_tertiary }),
                )
                .child(
                    rune::el()
                        .key(format!("terminal-tab-close-{index}"))
                        .size(14.0, 14.0)
                        .center()
                        .radius(3.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("inspector.terminal.close_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App| app.close_terminal(index))
                        .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    bar = bar.child(
        rune::el()
            .key("terminal-tab-new")
            .size(22.0, 22.0)
            .center()
            .radius(crate::theme::RADIUS_SM)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("inspector.terminal.new_label"))
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App| app.new_terminal())
            .child(text("+").font(FONT_UI).color(t.text_faint)),
    );
    bar
}

fn terminal_scroll_button(t: &Theme, label: &'static str, delta: i32) -> El {
    rune::el()
        .h(24.0)
        .px(9.0)
        .center()
        .radius(3.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            if let Some(terminal) = app.active_terminal() {
                let screen = terminal.screen();
                let next = if delta == 0 {
                    0
                } else {
                    (screen.scrollback as i32 - delta)
                        .max(0)
                        .min(screen.scrollback_len as i32) as usize
                };
                terminal.set_scrollback(next);
            }
        })
        .child(text(label).font(FONT_CAPTION).color(t.text_faint))
}

pub(super) fn terminal(app: &App, t: &Theme) -> El {
    if let Some(error) = &app.terminal_error {
        return scroll_body(
            t,
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .child(empty_hint(
                    t,
                    crate::t!("inspector.terminal.could_not_start"),
                ))
                .child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap())
                .child(
                    rune::el()
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("inspector.terminal.try_again"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(|app: &mut App| {
                            app.terminal_error = None;
                            app.ensure_terminal();
                        })
                        .child(
                            text(crate::t!("inspector.terminal.try_again"))
                                .font(FONT_UI)
                                .color(t.accent),
                        ),
                ),
        );
    }
    let screen = app
        .terminal_screen
        .clone()
        .or_else(|| app.active_terminal().map(|terminal| terminal.screen()));
    let Some(screen) = screen else {
        return scroll_body(
            t,
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .child(empty_hint(t, crate::t!("inspector.terminal.no_shell")))
                .child(
                    rune::el()
                        .h(28.0)
                        .px(10.0)
                        .center()
                        .radius(crate::theme::RADIUS_MD)
                        .fill(t.accent)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("inspector.terminal.start_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(|app: &mut App| app.ensure_terminal())
                        .child(
                            text(crate::t!("inspector.terminal.start_label"))
                                .font(FONT_UI_MED)
                                .color(t.on_accent),
                        ),
                ),
        );
    };
    let font = t.terminal_font;
    let mut grid = col().w_full().gap(0.0).padding(6.0);
    for (row_index, line) in screen.lines.iter().enumerate() {
        let cursor = screen
            .cursor
            .filter(|(row, _)| *row as usize == row_index)
            .map(|(_, col)| col as usize);
        let runs = screen.runs.get(row_index).map(Vec::as_slice).unwrap_or(&[]);
        grid = grid.child(terminal_line(t, font, line, runs, cursor));
    }
    let cwd = if app.session.workspace.is_empty() {
        app.config.workspace.display().to_string()
    } else {
        app.session.workspace.clone()
    };
    let copy_text = screen.lines.join("\n");
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
                .child(
                    text(cwd)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                )
                .child(
                    rune::el()
                        .h(24.0)
                        .px(9.0)
                        .center()
                        .radius(crate::theme::RADIUS_SM)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("inspector.terminal.copy_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            tx.copy(copy_text.clone());
                            app.notify(crate::t!("inspector.terminal.copied_screen"), tx);
                        })
                        .child(
                            text(crate::t!("inspector.terminal.copy"))
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        ),
                )
                .child(
                    rune::el()
                        .h(24.0)
                        .px(9.0)
                        .center()
                        .radius(crate::theme::RADIUS_SM)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("inspector.terminal.paste_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(|_app: &mut App, tx: &mut rune::Tx| {
                            tx.read_clipboard(
                                |app: &mut App,
                                 content: &rune::ClipboardContent,
                                 _tx: &mut rune::Tx| {
                                    if let Some(terminal) = app.active_terminal() {
                                        let _ = terminal.write(content.text().as_bytes());
                                    }
                                },
                            );
                        })
                        .child(
                            text(crate::t!("inspector.terminal.paste"))
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        ),
                )
                .child(terminal_scroll_button(
                    t,
                    crate::t!("inspector.terminal.older"),
                    -10,
                ))
                .child(terminal_scroll_button(
                    t,
                    crate::t!("inspector.terminal.newer"),
                    10,
                ))
                .child(terminal_scroll_button(
                    t,
                    crate::t!("inspector.terminal.live"),
                    0,
                ))
                .child(
                    text(crate::t!("inspector.terminal.pty_badge"))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        )
        .child(terminal_tabs(app, t))
        .child(
            col()
                .key("terminal-screen")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(t.code_bg)
                .focusable(true)
                .label(crate::t!("inspector.terminal.screen_label"))
                .on_physical_input(
                    |app: &mut App, input: &rune::PhysicalInput, _tx: &mut rune::Tx| {
                        if app.active_terminal().is_none() {
                            return false;
                        }
                        if let Some(bytes) = terminal_bytes(input) {
                            if let Some(terminal) = app.active_terminal() {
                                terminal.set_scrollback(0);
                                let _ = terminal.write(&bytes);
                            }
                            true
                        } else {
                            false
                        }
                    },
                )
                .scroll(ScrollSpec::default())
                .child(grid),
        )
}

fn terminal_line(
    t: &Theme,
    font: TextStyle,
    line: &str,
    runs: &[CellRun],
    cursor: Option<usize>,
) -> El {
    let mut chars: Vec<char> = line.chars().collect();
    if let Some(col) = cursor {
        while chars.len() <= col {
            chars.push(' ');
        }
    }
    let styles: Vec<Option<CellRun>> = chars
        .iter()
        .enumerate()
        .map(|(index, _)| {
            runs.iter()
                .find(|run| index >= run.start && index < run.start + run.text.chars().count())
                .cloned()
        })
        .collect();
    let mut row_el = row().w_full().h(13.0).min_w(0.0);
    let mut index = 0usize;
    while index < chars.len() {
        let is_cursor = cursor == Some(index);
        let style = styles[index].clone();
        let mut end = index + 1;
        while end < chars.len()
            && cursor != Some(end)
            && styles[end].as_ref().map(run_key) == style.as_ref().map(run_key)
        {
            end += 1;
        }
        let segment: String = chars[index..end].iter().collect();
        row_el = row_el.child(terminal_segment(
            t,
            font,
            segment,
            style.as_ref(),
            is_cursor,
        ));
        index = end;
    }
    row_el
}

fn run_key(run: &CellRun) -> (TermColor, TermColor, bool, bool, bool, bool, bool) {
    (
        run.fg,
        run.bg,
        run.bold,
        run.dim,
        run.italic,
        run.underline,
        run.inverse,
    )
}

fn terminal_segment(
    t: &Theme,
    font: TextStyle,
    segment: String,
    run: Option<&CellRun>,
    is_cursor: bool,
) -> El {
    if is_cursor {
        return rune::el()
            .fill(t.accent)
            .child(text(segment).font(font).color(t.on_accent).single_line());
    }
    let mut style = font;
    let (fg, bg) = match run {
        Some(run) => {
            if run.bold {
                style.weight = 700.0;
            }
            if run.dim {
                style.weight = 300.0;
            }
            if run.italic {
                style.italic = true;
            }
            (
                resolve_color(run.fg, t, true).unwrap_or(t.text_secondary),
                resolve_color(run.bg, t, false),
            )
        }
        None => (t.text_secondary, None),
    };
    if run.is_some_and(|run| run.inverse) {
        let bg_color = bg.unwrap_or(t.code_bg);
        let el = text(segment).font(style).color(bg_color).single_line();
        return rune::el().fill(fg).child(el);
    }
    let el = text(segment).font(style).color(fg).single_line();
    match bg {
        Some(bg) => rune::el().fill(bg).child(el),
        None => el,
    }
}

fn resolve_color(color: TermColor, t: &Theme, foreground: bool) -> Option<rune::Color> {
    match color {
        TermColor::Default => {
            if foreground {
                Some(t.text_secondary)
            } else {
                None
            }
        }
        TermColor::Rgb(r, g, b) => Some(hex_color(r, g, b)),
        TermColor::Idx(index) => Some(ansi_color(index)),
    }
}

fn hex_color(r: u8, g: u8, b: u8) -> rune::Color {
    rune::color::hex(&format!("#{r:02x}{g:02x}{b:02x}")).unwrap_or(rune::Color::WHITE)
}

fn ansi_color(index: u8) -> rune::Color {
    let (r, g, b): (u8, u8, u8) = match index {
        0 => (0x1b, 0x1b, 0x1b),
        1 => (0xcc, 0x33, 0x33),
        2 => (0x33, 0xaa, 0x33),
        3 => (0xcc, 0xaa, 0x33),
        4 => (0x33, 0x66, 0xcc),
        5 => (0xcc, 0x33, 0xaa),
        6 => (0x33, 0xaa, 0xaa),
        7 => (0xcc, 0xcc, 0xcc),
        8 => (0x66, 0x66, 0x66),
        9 => (0xff, 0x55, 0x55),
        10 => (0x55, 0xff, 0x55),
        11 => (0xff, 0xff, 0x55),
        12 => (0x55, 0x88, 0xff),
        13 => (0xff, 0x55, 0xff),
        14 => (0x55, 0xff, 0xff),
        15 => (0xee, 0xee, 0xee),
        16..=231 => {
            let value = index - 16;
            let levels = [0u8, 95, 135, 175, 215, 255];
            (
                levels[(value / 36) as usize],
                levels[((value / 6) % 6) as usize],
                levels[(value % 6) as usize],
            )
        }
        _ => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    };
    hex_color(r, g, b)
}

fn terminal_bytes(input: &PhysicalInput) -> Option<Vec<u8>> {
    let PhysicalInput::Key {
        key,
        mods,
        pressed: true,
        text,
        ..
    } = input
    else {
        return None;
    };
    if mods.cmd {
        match key {
            PhysicalKeyCode::KeyC => return Some(vec![0x03]),
            PhysicalKeyCode::KeyD => return Some(vec![0x04]),
            PhysicalKeyCode::KeyL => return Some(vec![0x0c]),
            _ => {}
        }
    }
    match key {
        PhysicalKeyCode::Enter => return Some(b"\r".to_vec()),
        PhysicalKeyCode::Backspace => return Some(vec![0x7f]),
        PhysicalKeyCode::Tab => return Some(b"\t".to_vec()),
        PhysicalKeyCode::Escape => return Some(vec![0x1b]),
        PhysicalKeyCode::ArrowUp => return Some(b"\x1b[A".to_vec()),
        PhysicalKeyCode::ArrowDown => return Some(b"\x1b[B".to_vec()),
        PhysicalKeyCode::ArrowRight => return Some(b"\x1b[C".to_vec()),
        PhysicalKeyCode::ArrowLeft => return Some(b"\x1b[D".to_vec()),
        PhysicalKeyCode::Home => return Some(b"\x1b[H".to_vec()),
        PhysicalKeyCode::End => return Some(b"\x1b[F".to_vec()),
        PhysicalKeyCode::Delete => return Some(b"\x1b[3~".to_vec()),
        PhysicalKeyCode::PageUp => return Some(b"\x1b[5~".to_vec()),
        PhysicalKeyCode::PageDown => return Some(b"\x1b[6~".to_vec()),
        _ => {}
    }
    text.as_ref()
        .filter(|text| !text.is_empty())
        .map(|text| text.as_bytes().to_vec())
}
