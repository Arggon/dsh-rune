//! Submitted plan preview dialog.

use rune::{El, col, row};
use rune_kit::Dialog;

use crate::app::Overlay;
use crate::theme::Theme;

use super::button;

pub(super) fn plan_preview(t: &Theme, title: &str, markdown: &str, layer: &mut Vec<El>) {
    let body = col()
        .w_full()
        .max_h(480.0)
        .padding(20.0)
        .gap(8.0)
        .scroll(rune::ScrollSpec::default())
        .child(
            rune_kit::Markdown::new(markdown.to_string())
                .selectable(true)
                .wrap_anywhere(true)
                .build(t.kit()),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(button(t, crate::t!("dialogs.common.close"), true, false).on_press(|app: &mut crate::app::App| app.overlay = Overlay::None));
    Dialog::new("plan-preview-dialog", title.to_string())
        .open(true)
        .modal(true)
        .width(640.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut crate::app::App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
