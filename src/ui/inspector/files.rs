//! Workspace files and preview.

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, Theme};
use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_theme_opencode::icons;

use super::shared::empty_hint;

pub(super) fn files(app: &App, t: &Theme) -> El {
    let mut tree = col().w_full().gap(1.0).padding(6.0);
    if app.files.is_empty() {
        tree = tree.child(empty_hint(
            t,
            if app.inspector_busy {
                crate::t!("inspector.files.scanning")
            } else {
                crate::t!("inspector.files.no_files")
            },
        ));
    } else {
        let visible = crate::workspace_files::visible_entries(&app.files, &app.file_tree_expanded);
        for (index, visible) in visible.iter().enumerate() {
            let file = visible.entry;
            let expanded = visible.expanded;
            let selected = app.selected_file.as_deref() == Some(file.relative.as_str());
            let relative = file.relative.clone();
            let name = file.name.clone();
            let dir = file.dir;
            let name_row = row()
                .w_full()
                .min_w(0.0)
                .h(22.0)
                .pl(6.0 + file.depth as f32 * 10.0)
                .pr(4.0)
                .gap(5.0)
                .center_y()
                .child(if dir {
                    rune::icon(
                        if expanded {
                            &icons::CHEVRON_DOWN
                        } else {
                            &icons::CHEVRON_RIGHT
                        },
                        12.0,
                    )
                    .color(t.text_faint)
                } else {
                    el().w(12.0).h(12.0)
                })
                .child(
                    rune::icon(
                        if dir {
                            &icons::FOLDER
                        } else {
                            &icons::FILE_DOCUMENT
                        },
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
            let mut row_el = col()
                .key(format!("file-{index}"))
                .w_full()
                .min_w(0.0)
                .radius(4.0)
                .fill(if selected {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .child(name_row);
            if selected && !dir {
                let open_relative = relative.clone();
                let save_relative = relative.clone();
                let copy_absolute = app
                    .inspector_root
                    .as_ref()
                    .and_then(|root| crate::workspace_files::join_inside(root, &relative).ok())
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| relative.clone());
                let mut actions = row()
                    .w_full()
                    .min_w(0.0)
                    .flex_wrap()
                    .gap(4.0)
                    .pl(40.0 + file.depth as f32 * 10.0)
                    .pr(4.0)
                    .pt(1.0)
                    .pb(4.0)
                    .child(file_action(
                        t,
                        crate::t!("inspector.files.open"),
                        &format!("file-open-{index}"),
                        move |app: &mut App, tx: &mut rune::Tx| {
                            app.open_inspector_file(&open_relative.clone(), tx)
                        },
                    ))
                    .child(file_action(
                        t,
                        crate::t!("inspector.files.save_original"),
                        &format!("file-save-{index}"),
                        move |app: &mut App, tx: &mut rune::Tx| {
                            app.save_inspector_file_as(&save_relative.clone(), tx)
                        },
                    ))
                    .child(file_action(
                        t,
                        crate::t!("inspector.files.copy_path"),
                        &format!("file-copy-path-{index}"),
                        move |app: &mut App, tx: &mut rune::Tx| {
                            tx.copy(copy_absolute.clone());
                            app.notify(crate::t!("inspector.files.copied_path"), tx);
                        },
                    ));
                if is_image_relative(&relative) {
                    let image_relative = relative.clone();
                    actions = actions.child(file_action(
                        t,
                        crate::t!("inspector.files.copy_image"),
                        &format!("file-copy-image-{index}"),
                        move |app: &mut App, tx: &mut rune::Tx| {
                            app.copy_inspector_image(&image_relative.clone(), tx)
                        },
                    ));
                }
                row_el = row_el.child(actions);
            }
            // Every visible row is a focus-group item: arrows land on
            // folders too, and focus-follows presses the landed row, so a
            // folder press selects it (clearing any preview) and a file
            // press loads its preview. A pointer press is the exception:
            // press_point is Some only for pointer activation, so a click
            // toggles a folder while keyboard activation only selects it.
            row_el = row_el
                .cursor(Cursor::Pointer)
                .role("button")
                .label(if dir {
                    if expanded {
                        crate::t!(
                            "inspector.files.folder_expanded_label",
                            path = relative.clone()
                        )
                    } else {
                        crate::t!(
                            "inspector.files.folder_collapsed_label",
                            path = relative.clone()
                        )
                    }
                } else {
                    crate::t!("inspector.files.preview_label", path = relative)
                })
                .focusable(true)
                .focus_selected(selected)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    if dir && tx.press_point().is_some() {
                        app.toggle_file_folder(&relative);
                    } else {
                        app.open_file(&relative);
                    }
                });
            tree = tree.child(row_el);
        }
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            row()
                .key("inspector-files-header")
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
                .child(
                    text(crate::t!("inspector.files.header"))
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate()
                        .min_w(0.0),
                )
                .child(el().grow(1.0))
                .child(file_action(
                    t,
                    crate::t!("inspector.files.upload"),
                    "workspace-upload",
                    |app: &mut App, tx: &mut rune::Tx| app.upload_files(tx),
                )),
        )
        .child(
            col()
                .focus_group()
                .focus_follows()
                .role("tree")
                .key("inspector-tree")
                .w_full()
                .h(240.0)
                .scroll(ScrollSpec::default())
                .on_drop_files(
                    |app: &mut App, paths: &[std::path::PathBuf], tx: &mut rune::Tx| {
                        app.accept_dropped_workspace_paths(paths, tx)
                    },
                )
                .child(tree),
        )
        .child(el().h(1.0).w_full().fill(t.hairline_weak))
        .child(preview(app, t))
}

/// Whether a workspace-relative path names a raster image the clipboard can take.
fn is_image_relative(relative: &str) -> bool {
    let extension = std::path::Path::new(relative)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "avif"
    )
}

fn file_action(
    t: &Theme,
    label: &str,
    key: &str,
    on_press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    el().key(key.to_string())
        .h(18.0)
        .px(5.0)
        .center()
        .radius(3.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_tertiary)
                .single_line(),
        )
}

fn preview(app: &App, t: &Theme) -> El {
    let Some(preview) = &app.file_preview else {
        if let Some(error) = &app.file_preview_error
            && app.selected_file.as_deref() == Some(error.relative.as_str())
        {
            return col()
                .w_full()
                .grow(1.0)
                .padding(16.0)
                .gap(6.0)
                .child(
                    text(crate::t!("inspector.files.preview_failed"))
                        .font(FONT_UI_MED)
                        .color(t.danger),
                )
                .child(
                    text(error.message.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .w_full()
                        .min_w(0.0)
                        .wrap_anywhere(),
                )
                .child(
                    text(error.relative.clone())
                        .font(FONT_CODE)
                        .color(t.text_faint)
                        .w_full()
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                );
        }
        if app.selected_file.is_some() {
            return col()
                .w_full()
                .grow(1.0)
                .padding(16.0)
                .child(empty_hint(t, crate::t!("inspector.files.loading_preview")));
        }
        return col()
            .w_full()
            .grow(1.0)
            .padding(16.0)
            .child(empty_hint(t, crate::t!("inspector.files.select_hint")));
    };
    let mut header = row()
        .w_full()
        .flex_wrap()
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
                .min_w(0.0)
                .single_line()
                .truncate(),
        );
    if preview.truncated {
        header = header.child(
            text(crate::t!("inspector.files.truncated"))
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
            .label(crate::t!("inspector.files.open_label"))
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.open_inspector_file(&open_relative, tx);
            })
            .child(
                text(crate::t!("inspector.files.open"))
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
            ),
    );
    if crate::workspace_files::render_kind(std::path::Path::new(&preview.relative)).is_some() {
        let render_relative = preview.relative.clone();
        header = header.child(
            row()
                .key("preview-render")
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("inspector.files.render_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.render_inspector_file(&render_relative, tx)
                })
                .child(
                    text(crate::t!("inspector.files.render"))
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        );
    }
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
            .label(crate::t!("inspector.files.save_label"))
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.save_inspector_file_as(&save_relative, tx);
            })
            .child(
                text(crate::t!("inspector.files.save"))
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
            ),
    );
    if app.file_image.is_some() {
        header = header.child(
            row()
                .key("preview-copy-image")
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("inspector.files.copy_image"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.copy_preview_image(tx))
                .child(
                    text(crate::t!("inspector.files.copy_image"))
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        );
    }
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
            .label(crate::t!("inspector.files.edit_label"))
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.open_file_editor(tx))
            .child(
                text(crate::t!("inspector.files.edit"))
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
            ),
    );
    let mut body = col()
        .key("inspector-preview")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(10.0);
    let stored = app.file_image_handle.as_ref();
    let fallback = if stored.is_none() {
        match (&app.file_image, &app.image_cache) {
            (Some(bytes), Some(cache)) => Some(cache.load(bytes.clone())),
            _ => None,
        }
    } else {
        None
    };
    let image = stored
        .filter(|handle| handle.error().is_none())
        .or_else(|| {
            fallback
                .as_ref()
                .filter(|handle| handle.is_ready() && handle.error().is_none())
        });
    if let Some(image) = image {
        let pane_w = (app.inspector_width - 20.0).max(0.0);
        let max_w = image.size().map_or(pane_w, |[w, _]| (w as f32).min(pane_w));
        body = body.child(
            el().key("inspector-preview-image")
                .role("image")
                .label(crate::t!(
                    "inspector.files.preview_label",
                    path = preview.relative.clone()
                ))
                .w_full()
                .max_w(max_w)
                .pixels(image.pixels())
                .radius(4.0),
        );
    } else if stored.is_some_and(|handle| handle.error().is_some()) {
        body = body.child(empty_hint(
            t,
            crate::t!("inspector.files.image_unavailable"),
        ));
    } else if fallback.is_none() {
        // min_w(0) lets the text take the pane width instead of its
        // intrinsic longest-token width, and wrap_anywhere breaks inside
        // a token that alone would overflow, so long tokens wrap at the
        // pane edge instead of clipping (D4).
        body = body.child(
            text(preview.text.clone())
                .font(FONT_CODE)
                .color(t.text_secondary)
                .w_full()
                .min_w(0.0)
                .grow(1.0)
                .wrap_anywhere(),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(body)
}
