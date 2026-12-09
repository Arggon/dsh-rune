//! Workspace files and preview.

use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_theme_opencode::icons;
use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_UI, Theme};

use super::shared::{empty_hint};

pub(super) fn files(app: &App, t: &Theme) -> El {
    let mut tree = col().w_full().gap(1.0).padding(6.0);
    if app.files.is_empty() {
        tree = tree.child(empty_hint(
            t,
            if app.inspector_busy {
                "Scanning the workspace…"
            } else {
                "No files found"
            },
        ));
    } else {
        for (index, file) in app.files.iter().enumerate() {
            let selected = app.selected_file.as_deref() == Some(file.relative.as_str());
            let relative = file.relative.clone();
            let name = file.name.clone();
            let dir = file.dir;
            let mut row_el = row()
                .key(format!("file-{index}"))
                .w_full()
                .min_w(0.0)
                .h(22.0)
                .pl(6.0 + file.depth as f32 * 10.0)
                .pr(4.0)
                .gap(5.0)
                .center_y()
                .radius(4.0)
                .fill(if selected {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .child(
                    rune::icon(
                        if dir { &icons::FOLDER } else { &icons::FILE_DOCUMENT },
                        12.0,
                    )
                    .color(if dir { t.text_tertiary } else { t.text_faint }),
                )
                .child(
                    text(name)
                        .font(FONT_UI)
                        .color(if selected { t.text } else { t.text_secondary })
                        .single_line()
                        .truncate()
                        .min_w(0.0)
                        .grow(1.0),
                );
            if !dir {
                row_el = row_el
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(format!("Preview {}", relative))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.open_file(&relative));
            }
            tree = tree.child(row_el);
        }
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            col()
                .key("inspector-tree")
                .w_full()
                .h(240.0)
                .scroll(ScrollSpec::default())
                .child(tree),
        )
        .child(el().h(1.0).w_full().fill(t.hairline_weak))
        .child(preview(app, t))
}

fn preview(app: &App, t: &Theme) -> El {
    let Some(preview) = &app.file_preview else {
        return col()
            .w_full()
            .grow(1.0)
            .padding(16.0)
            .child(empty_hint(t, "Select a file to preview"));
    };
    let mut header = row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
        .child(
            text(preview.relative.clone())
                .font(FONT_CODE)
                .color(t.text_tertiary)
                .grow(1.0)
                .single_line()
                .truncate(),
        );
    if preview.truncated {
        header = header.child(
            text("truncated")
                .font(FONT_CAPTION)
                .color(t.warning),
        );
    }
    let open_relative = preview.relative.clone();
    header = header.child(
        row()
            .h(22.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(1.0, t.hairline_weak)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Open file")
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.open_inspector_file(&open_relative, tx);
            })
            .child(text("Open").font(FONT_CAPTION).color(t.text_tertiary)),
    );
    let save_relative = preview.relative.clone();
    header = header.child(
        row()
            .h(22.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(1.0, t.hairline_weak)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Save a copy")
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.save_inspector_file_as(&save_relative, tx);
            })
            .child(text("Save").font(FONT_CAPTION).color(t.text_tertiary)),
    );
    header = header.child(
        row()
            .h(22.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(1.0, t.hairline_weak)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Edit file")
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.open_file_editor(tx))
            .child(text("Edit").font(FONT_CAPTION).color(t.text_tertiary)),
    );
    let mut body = col()
        .key("inspector-preview")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(10.0);
    if let (Some(bytes), Some(cache)) = (&app.file_image, &app.image_cache) {
        let cache = cache.clone();
        let bytes = bytes.clone();
        body = body.child(
            el()
                .w_full()
                .max_w(app.inspector_width - 20.0)
                .child(
                    rune_kit::Markdown::new("![preview](preview.png)".to_string())
                        .images(move |_| Some(cache.load(bytes.clone())))
                        .build(t.kit()),
                ),
        );
    } else {
        body = body.child(
            text(preview.text.clone())
                .font(FONT_CODE)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(body)
}
