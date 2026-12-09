//! Embedded terminal panel.

use rune::{Cursor, El, PhysicalInput, PhysicalKeyCode, ScrollSpec, TextStyle, col, row, text};
use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, Theme};

use super::shared::{empty_hint, scroll_body};

fn terminal_tabs(app: &App, t: &Theme) -> El {
    let mut bar = row()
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
                .radius(4.0)
                .fill(if active { t.selected } else { rune::Color::TRANSPARENT })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(format!("Shell {}", index + 1))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.terminal_active = index)
                .child(
                    text(format!("Shell {}", index + 1))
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
                        .label("Close terminal")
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
            .radius(4.0)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("New terminal")
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App| app.new_terminal())
            .child(text("+").font(FONT_UI).color(t.text_faint)),
    );
    bar
}

fn terminal_scroll_button(t: &Theme, label: &'static str, delta: i32) -> El {
    rune::el()
        .h(18.0)
        .px(5.0)
        .center()
        .radius(3.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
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
                .child(empty_hint(t, "The shell could not start"))
                .child(
                    text(error.clone())
                        .font(FONT_SMALL)
                        .color(t.danger)
                        .wrap(),
                )
                .child(
                    rune::el()
                        .on_press(|app: &mut App| {
                            app.terminal_error = None;
                            app.ensure_terminal();
                        })
                        .child(
                            text("Try again")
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
                .child(empty_hint(t, "No shell running"))
                .child(
                    rune::el()
                        .h(28.0)
                        .px(10.0)
                        .center()
                        .radius(6.0)
                        .fill(t.accent)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Start terminal")
                        .on_press(|app: &mut App| app.ensure_terminal())
                        .child(
                            text("Start terminal")
                                .font(FONT_UI_MED)
                                .color(t.on_accent),
                        ),
                ),
        );
    };
    let font = TextStyle::new(10.5, 420.0).lh(13.0).mono();
    let mut grid = col().w_full().gap(0.0).padding(6.0);
    for (row_index, line) in screen.lines.iter().enumerate() {
        let cursor = screen
            .cursor
            .filter(|(row, _)| *row as usize == row_index)
            .map(|(_, col)| col as usize);
        grid = grid.child(terminal_line(t, font, line, cursor));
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
                        .h(20.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Copy terminal screen")
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            tx.copy(copy_text.clone());
                            app.notify("Copied terminal screen", tx);
                        })
                        .child(text("Copy").font(FONT_CAPTION).color(t.text_faint)),
                )
                .child(
                    rune::el()
                        .h(20.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Paste into terminal")
                        .on_press(|_app: &mut App, tx: &mut rune::Tx| {
                            tx.read_clipboard(|app: &mut App, content: &rune::ClipboardContent, _tx: &mut rune::Tx| {
                                if let Some(terminal) = app.active_terminal() {
                                    let _ = terminal.write(content.text().as_bytes());
                                }
                            });
                        })
                        .child(text("Paste").font(FONT_CAPTION).color(t.text_faint)),
                )
                .child(terminal_scroll_button(t, "Older", -10))
                .child(terminal_scroll_button(t, "Newer", 10))
                .child(terminal_scroll_button(t, "Live", 0))
                .child(
                    text("PTY 48×28")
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
    cursor: Option<usize>,
) -> El {
    let mut chars: Vec<char> = line.chars().collect();
    let col = cursor.unwrap_or(usize::MAX);
    if col != usize::MAX {
        while chars.len() <= col {
            chars.push(' ');
        }
    }
    let mut row_el = row().w_full().h(13.0).min_w(0.0);
    if col == usize::MAX || col >= chars.len() {
        return row_el.child(
            text(chars.into_iter().collect::<String>())
                .font(font)
                .color(t.text_secondary)
                .single_line(),
        );
    }
    let before: String = chars[..col].iter().collect();
    let at = chars[col];
    let after: String = chars[col + 1..].iter().collect();
    row_el = row_el.child(
        text(before)
            .font(font)
            .color(t.text_secondary)
            .single_line(),
    );
    row_el = row_el.child(
        rune::el()
            .fill(t.accent)
            .child(text(at.to_string()).font(font).color(t.on_accent)),
    );
    row_el.child(
        text(after)
            .font(font)
            .color(t.text_secondary)
            .single_line(),
    )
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
