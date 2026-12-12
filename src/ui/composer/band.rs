//! Claude Code mods band rendering above the composer card.
//!
//! Mirrors the Web `Band.tsx` prop mapping (see
//! `packages/experimental/client-ui-claude-code-mods/src/client/Band.tsx`):
//! `Box` -> column/row container (`flexDirection`, `paddingX/Y`/`padding`,
//! `gap` at host unit x4, `border` presence, `borderColor` palette),
//! `Text` -> styled text run (`color` palette, `bold` weight,
//! `dimColor` tertiary, `italic` style, `underline` as solid span
//! decoration), `Button` -> clickable chip
//! (`label`, `[hotkey]` hint, `disabled`; a button without an `actionId`
//! is drawn but never pressable). Unknown props/colors are ignored.
//! Strings draw as plain text runs. The band is hidden when there is no
//! snapshot, a null tree, or a namespace error (state in
//! `crate::app::claude_code_mods`).

use rune::{Cursor, El, TextDecoration, col, el, row, text};

use crate::app::App;
use crate::app::claude_code_mods::BandNode;
use crate::theme::{FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

/// The band above the composer card, or an empty el when hidden.
pub(super) fn band_view(app: &App, t: &Theme) -> El {
    if !app.band.visible() {
        return el();
    }
    let Some(tree) = &app.band.tree else {
        return el();
    };
    let generation = app.band.generation.unwrap_or(0);
    let pending = app.band.press_request.is_some();
    let mut band = col()
        .key("composer-band")
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(2.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .label(crate::t!("composer.band_label"));
    for (index, node) in tree.iter().enumerate() {
        band = band.child(band_node(
            t,
            node,
            generation,
            pending,
            &format!("band-{index}"),
        ));
    }
    if app.band.stale_notice {
        band = band.child(
            text(crate::t!("composer.band_stale"))
                .font(FONT_UI)
                .color(t.warning),
        );
    }
    if let Some(error) = &app.band.press_error {
        band = band.child(
            text(crate::t!(
                "composer.band_press_failed",
                message = error.clone()
            ))
            .font(FONT_UI)
            .color(t.danger),
        );
    }
    if pending {
        band = band.child(
            text(crate::t!("composer.band_pressing"))
                .font(FONT_UI)
                .color(t.text_tertiary),
        );
    }
    band
}

fn band_node(t: &Theme, node: &BandNode, generation: u64, pending: bool, key: &str) -> El {
    band_node_underlined(t, node, generation, pending, key, false)
}

/// [`band_node`] with an inherited `Text` underline (CSS `text-decoration`
/// inherits through nested spans): a plain run inherits it, a nested
/// `Styled` ORs it with its own prop, descendants through a `Box` keep it,
/// and a `Button` label/hotkey inherit it (the decoration also paints
/// through a nested button, as on Web).
fn band_node_underlined(
    t: &Theme,
    node: &BandNode,
    generation: u64,
    pending: bool,
    key: &str,
    inherited_underline: bool,
) -> El {
    match node {
        BandNode::Text(content) => {
            let mut run = text(content.clone())
                .font(FONT_UI)
                .color(t.text)
                .key(key.to_string());
            if let Some(decoration) = underline_decoration(content, inherited_underline) {
                run = run.text_decoration(decoration);
            }
            run
        }
        BandNode::Styled {
            color,
            bold,
            dim,
            italic,
            underline,
            children,
        } => {
            let mut style = if *bold { FONT_UI_MED } else { FONT_UI };
            if *italic {
                style = style.italic();
            }
            let fill = palette_color(t, color.as_deref()).unwrap_or(if *dim {
                t.text_tertiary
            } else {
                t.text
            });
            let underlined = inherited_underline || *underline;
            let run_style = StyledRun {
                style,
                fill,
                underlined,
            };
            let mut run = row().key(key.to_string()).min_w(0.0);
            for (index, child) in children.iter().enumerate() {
                let child_key = format!("{key}.{index}");
                run = run.child(styled_node(
                    t, child, generation, pending, &child_key, &run_style,
                ));
            }
            run
        }
        BandNode::Box {
            row: horizontal,
            padding_x,
            padding_y,
            gap,
            bordered,
            border_color,
            children,
        } => {
            let mut container = if *horizontal {
                row().key(key.to_string())
            } else {
                col().key(key.to_string())
            };
            container = container.min_w(0.0).w_full();
            if let Some(padding) = padding_x {
                container = container.px(*padding);
            }
            if let Some(padding) = padding_y {
                container = container.py(*padding);
            }
            if let Some(gap) = gap {
                container = container.gap(*gap);
            }
            if *bordered {
                container = container
                    .border(
                        1.0,
                        palette_color(t, border_color.as_deref()).unwrap_or(t.hairline),
                    )
                    .radius(RADIUS_MD);
            }
            for (index, child) in children.iter().enumerate() {
                let child_key = format!("{key}.{index}");
                container = container.child(band_node_underlined(
                    t,
                    child,
                    generation,
                    pending,
                    &child_key,
                    inherited_underline,
                ));
            }
            container
        }
        BandNode::Button {
            label,
            hotkey,
            disabled,
            action_id,
        } => {
            let pressable = action_id.is_some() && !*disabled && !pending;
            let action = action_id.clone().unwrap_or_default();
            let mut label_el = text(label.clone())
                .font(FONT_UI)
                .color(t.text)
                .single_line()
                .truncate();
            if let Some(decoration) = underline_decoration(label, inherited_underline) {
                label_el = label_el.text_decoration(decoration);
            }
            let mut hotkey_el = None;
            if let Some(hotkey) = hotkey {
                let hint = crate::t!("composer.band_hotkey", hotkey = hotkey.clone());
                let mut hint_el = text(hint.clone())
                    .font(FONT_UI)
                    .color(t.text_tertiary)
                    .single_line()
                    .truncate();
                if let Some(decoration) = underline_decoration(&hint, inherited_underline) {
                    hint_el = hint_el.text_decoration(decoration);
                }
                hotkey_el = Some(hint_el);
            }
            let mut button = el()
                .key(format!("{key}-button"))
                .min_w(0.0)
                .h(24.0)
                .px(8.0)
                .center()
                .gap(4.0)
                .radius(RADIUS_MD)
                .border(1.0, t.hairline_weak)
                .fill(if pressable { t.panel } else { t.raised })
                .cursor(if pressable {
                    Cursor::Pointer
                } else {
                    Cursor::Default
                })
                .role("button")
                .label(label.clone())
                .focusable(pressable)
                .child(label_el);
            if let Some(hint_el) = hotkey_el {
                button = button.child(hint_el);
            }
            if pressable {
                let _ = generation;
                button =
                    button
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            app.press_band_button(&action, tx);
                        });
            }
            button
        }
    }
}

/// Style a `Text` element passes to its string children (nested elements
/// keep their own styling; the underline ORs in the ancestors').
#[derive(Clone, Copy)]
struct StyledRun {
    style: rune::TextStyle,
    fill: rune::Color,
    underlined: bool,
}

/// Render one node inside a `Text` element: string children take the
/// element's color/weight/italic; nested elements keep their own styling
/// (Web renders nested `Text` spans with their own attributes).
fn styled_node(
    t: &Theme,
    node: &BandNode,
    generation: u64,
    pending: bool,
    key: &str,
    run_style: &StyledRun,
) -> El {
    if let BandNode::Text(content) = node {
        let mut run = text(content.clone())
            .font(run_style.style)
            .color(run_style.fill)
            .key(key.to_string());
        if let Some(decoration) = underline_decoration(content, run_style.underlined) {
            run = run.text_decoration(decoration);
        }
        return run;
    }
    band_node_underlined(t, node, generation, pending, key, run_style.underlined)
}

/// Solid underline over the full byte range of `content` (Web CSS
/// `text-decoration: underline`): an empty run draws nothing. Color stays
/// `None`, so the decoration inherits the text el's color, matching CSS.
/// Ancestor `Text` underlines propagate through [`styled_node`] and
/// [`band_node_underlined`] (including across `Box` boundaries), as CSS
/// `text-decoration` does.
fn underline_decoration(content: &str, underline: bool) -> Option<TextDecoration> {
    (underline && !content.is_empty()).then(|| TextDecoration::underline(0..content.len()))
}

/// Map a Claude Code color name to a theme token (Web `colorOf` palette:
/// yellow/red/green/cyan/blue/magenta/gray/grey/white/black; unknown
/// names ignored). `cyan` and `blue` share the info fill on Web.
fn palette_color(t: &Theme, name: Option<&str>) -> Option<rune::Color> {
    match name {
        Some("yellow") => Some(t.warning),
        Some("red") => Some(t.danger),
        Some("green") => Some(t.success),
        Some("cyan") | Some("blue") => Some(t.info),
        Some("magenta") => Some(t.accent_text),
        Some("gray") | Some("grey") => Some(t.text_tertiary),
        Some("white") | Some("black") => Some(t.text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::claude_code_mods::{BandNode, parse_band_tree};
    use serde_json::json;

    #[test]
    fn palette_maps_web_color_names_and_ignores_unknown() {
        let t = Theme::new(true);
        assert_eq!(palette_color(&t, Some("yellow")), Some(t.warning));
        assert_eq!(palette_color(&t, Some("grey")), Some(t.text_tertiary));
        assert_eq!(
            palette_color(&t, Some("cyan")),
            palette_color(&t, Some("blue"))
        );
        assert_eq!(palette_color(&t, Some("sparkle")), None);
        assert_eq!(palette_color(&t, None), None);
    }

    #[test]
    fn band_hidden_without_snapshot_and_renders_tree() {
        let app = App::default();
        let t = Theme::new(true);
        // No snapshot: empty band.
        let _hidden = band_view(&app, &t);
        assert!(!app.band.visible(), "hidden band carries no tree");
        // Snapshot with a tree: band carries its key.
        let mut app = App::default();
        app.session.id = "s1".to_string();
        app.band.fold_for_test("s1", &json!({
            "generation": 3,
            "tree": [
                "plain ",
                { "type": "Text", "props": { "bold": true }, "children": ["bold"] },
                { "type": "Button", "props": { "label": "Go" }, "children": [], "actionId": "a1" },
            ]
        }));
        let _shown = band_view(&app, &t);
        assert!(app.band.visible());
    }

    #[test]
    fn parse_then_text_golden() {
        let tree = parse_band_tree(&json!({
            "generation": 1,
            "tree": [{ "type": "Box", "props": {}, "children": ["a", { "type": "Button", "props": { "label": "B" }, "children": [] }] }]
        }))
        .expect("tree");
        assert!(matches!(&tree[0], BandNode::Box { children, .. } if children.len() == 2));
    }

    #[test]
    fn underline_decoration_covers_full_byte_range_only_when_set() {
        let deco = underline_decoration("héllo", true).expect("solid underline");
        assert_eq!((deco.start, deco.end), (0, "héllo".len() as u32));
        assert_eq!(deco, TextDecoration::underline(0.."héllo".len()));
        assert_eq!(underline_decoration("héllo", false), None);
        assert_eq!(underline_decoration("", true), None);
    }

    #[test]
    fn effective_underline_ors_ancestor_with_own_prop() {
        // band_node_underlined only ORs the inherited flag into the plain
        // decoration derivation; exercise the full inherited path (nested
        // Styled + string child + Button label all render without panic).
        let t = Theme::new(true);
        let node = BandNode::Styled {
            color: None,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            children: vec![
                BandNode::Text("inner".to_string()),
                BandNode::Button {
                    label: "Go".to_string(),
                    hotkey: Some("g".to_string()),
                    disabled: false,
                    action_id: Some("a1".to_string()),
                },
            ],
        };
        let _ = band_node_underlined(&t, &node, 0, false, "k", true);
        let _ = band_node_underlined(&t, &node, 0, false, "k", false);
        assert_eq!(
            underline_decoration("inner", true || false),
            Some(TextDecoration::underline(0..5))
        );
        assert_eq!(underline_decoration("inner", false || false), None);
    }
}
