//! Composer permission dropdown: current-session presets anchored to the chip,
//! plus the durable default for new sessions in the footer.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_kit::{Placement, Popover};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::settings_form;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};

use super::button;

/// Mount the permission dropdown popover anchored above the composer chip.
pub(super) fn permission_menu(app: &App, t: &Theme, layer: &mut Vec<El>) {
    Popover::new("permission-menu")
        .anchor_key("composer-permission")
        .label(crate::t!("composer.permission_label"))
        .placement(Placement::TopStart)
        .width(288.0)
        .padding(4.0)
        .open(true)
        .on_close(|app: &mut App| app.close_permission_menu())
        .child(body(app, t))
        .build_overlay(t.kit(), layer);
}

fn body(app: &App, t: &Theme) -> El {
    let current = current_session_preset(app);
    let mut menu = col().w_full().focus_group().gap(2.0);
    menu = menu.child(section_heading(
        t,
        crate::t!("settings.permissions.current_session"),
    ));
    for preset in settings_form::SHIPPED_PERMISSION_PRESETS {
        let selected = preset == current;
        menu = menu.child(preset_row(
            t,
            format!("permission-preset-{preset}"),
            preset,
            selected,
            selected,
            false,
            move |app: &mut App, tx: &mut Tx| {
                app.select_current_permission_preset(preset, tx);
            },
        ));
    }
    menu.child(separator(t)).child(default_section(app, t))
}

fn default_section(app: &App, t: &Theme) -> El {
    let mut section = col().w_full().gap(2.0);
    let Some(namespace) = app
        .settings_namespaces
        .as_deref()
        .and_then(settings_form::permission_namespace)
    else {
        section = section.child(
            text(if app.settings_loading() {
                crate::t!("settings.permissions.loading_defaults")
            } else {
                crate::t!("settings.permissions.defaults_not_served")
            })
            .font(FONT_SMALL)
            .color(t.text_faint)
            .px(8.0)
            .pt(4.0)
            .wrap(),
        );
        return section;
    };
    let current = settings_form::permission_current(namespace);
    let options = settings_form::permission_options(namespace);
    let base = settings_form::permission_base(namespace);
    let overridden = settings_form::permission_is_overridden(namespace);
    section = section.child(section_heading(
        t,
        &crate::t!(
            "settings.permissions.default_for_new",
            current = crate::i18n::permission_preset_label(&current)
        ),
    ));
    for option in &options {
        let selected = option == &current;
        let preset = option.clone();
        section = section.child(preset_row(
            t,
            format!("permission-default-{preset}"),
            option,
            selected,
            false,
            app.settings_busy,
            move |app: &mut App, tx: &mut Tx| {
                app.select_permission_default_from_menu(&preset, tx);
            },
        ));
    }
    if app.permission_confirm_danger {
        section = section
            .child(
                text(crate::t!("settings.permissions.danger_confirm_note"))
                    .font(FONT_SMALL)
                    .color(t.warning)
                    .px(8.0)
                    .pt(4.0)
                    .wrap(),
            )
            .child(
                row()
                    .gap(8.0)
                    .px(8.0)
                    .pt(4.0)
                    .child(
                        button(
                            t,
                            crate::t!("settings.permissions.confirm_danger"),
                            true,
                            app.settings_busy,
                        )
                        .key("permission-confirm-danger")
                        .disabled(app.settings_busy)
                        .on_press(|app: &mut App, tx: &mut Tx| {
                            app.select_permission_default_from_menu(
                                settings_form::DANGER_PERMISSION_PRESET,
                                tx,
                            );
                        }),
                    )
                    .child(
                        button(t, crate::t!("settings.permissions.cancel"), false, false)
                            .key("permission-cancel-danger")
                            .on_press(|app: &mut App| {
                                app.permission_confirm_danger = false;
                            }),
                    ),
            );
    }
    if overridden {
        section = section.child(
            row()
                .w_full()
                .gap(8.0)
                .px(8.0)
                .pt(4.0)
                .center_y()
                .child(
                    text(crate::t!("settings.permissions.overridden"))
                        .font(FONT_CAPTION)
                        .color(t.warning),
                )
                .child(
                    button(
                        t,
                        &crate::t!("settings.permissions.reset_to_base", base = base),
                        false,
                        app.settings_busy,
                    )
                    .key("permission-reset-base")
                    .disabled(app.settings_busy)
                    .on_press(|app: &mut App, tx: &mut Tx| {
                        app.reset_permission_default_from_menu(tx);
                    }),
                ),
        );
    }
    if let Some(error) = &app.settings_error {
        section = section.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .px(8.0)
                .pt(4.0)
                .wrap(),
        );
    }
    section.child(
        text(crate::t!("settings.permissions.applies_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .px(8.0)
            .pt(4.0)
            .pb(2.0)
            .wrap(),
    )
}

fn preset_row(
    t: &Theme,
    key: String,
    preset: &str,
    selected: bool,
    autofocus: bool,
    disabled: bool,
    on_select: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    let label = preset_label(preset);
    let mut row = row()
        .key(key)
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if selected {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(if disabled {
            Cursor::Default
        } else {
            Cursor::Pointer
        })
        .role("option")
        .label(label.clone())
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .disabled(disabled)
        .on_press(on_select)
        .child(rune::icon(&icons::SHIELD, 14.0).color(t.text_faint))
        .child(text(label).font(FONT_UI_MED).color(t.text))
        .child(el().grow(1.0))
        .child(if selected {
            rune::icon(&icons::CHECK, 14.0).color(t.accent)
        } else {
            el().size(14.0, 14.0)
        });
    if autofocus {
        row = row.autofocus();
    }
    row
}

fn section_heading(t: &Theme, label: &str) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
        .px(8.0)
        .pt(6.0)
        .pb(2.0)
        .single_line()
        .truncate()
}

fn separator(t: &Theme) -> El {
    el().w_full().h(1.0).fill(t.hairline_weak)
}

fn current_session_preset(app: &App) -> String {
    app.session
        .permission
        .clone()
        .or_else(|| app.session.sandbox.clone())
        .unwrap_or_else(|| "ask".to_string())
}

fn preset_label(preset: &str) -> String {
    crate::i18n::permission_preset_label(preset)
}

#[cfg(test)]
mod tests {
    use super::preset_label;

    #[test]
    fn shipped_presets_have_display_labels_and_custom_ids_pass_through() {
        assert_eq!(preset_label("read-only"), "Read Only");
        assert_eq!(preset_label("workspace-write"), "Workspace Write");
        assert_eq!(preset_label("danger-full-access"), "Full access");
        assert_eq!(preset_label("ops-only"), "ops-only");
    }
}
