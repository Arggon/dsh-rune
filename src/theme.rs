//! Design tokens for DSH Rune.
//!
//! The neutral ramp and ink ladder are DSH's; semantic roles, state colours, and syntax come
//! from Rune's OpenCode theme. The accent is DeepSeek blue. Values and metrics follow
//! `.cache/research/design-spec.md`; controls built from `rune-kit` keep the OpenCode kit.
//!
//! The scale is intentionally complete: screens consume a subset, and a token that no view
//! reads yet is still the single place the next surface looks up its value.

#![allow(dead_code)]

use rune::{Color, Curve, Easing, Family, Spring, TextStyle};
use rune_kit::Kit;

/// Window page behind the inset content card.
pub const SIDEBAR_W: f32 = 256.0;
pub const SIDEBAR_MIN_W: f32 = 220.0;
pub const SIDEBAR_MAX_W: f32 = 320.0;
/// Header band inside the content card.
pub const HEADER_H: f32 = 48.0;
/// Width of the transcript column inside the card.
pub const CONTENT_W: f32 = 696.0;
/// Composer dock is the content column plus its side gutters.
pub const DOCK_W: f32 = 720.0;
pub const PAGE_GUTTER: f32 = 12.0;
pub const PIPELINE_GUTTER: f32 = 24.0;
pub const RHYTHM_S: f32 = 16.0;
pub const RHYTHM_M: f32 = 20.0;
pub const RHYTHM_L: f32 = 32.0;
pub const COMPOSER_MAX_H: f32 = 180.0;
pub const BUBBLE_MAX_W: f32 = 570.0;
pub const STATUS_BAR_H: f32 = 28.0;

pub const RADIUS_XS: f32 = 2.0;
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 6.0;
pub const RADIUS_LG: f32 = 8.0;
pub const RADIUS_XL: f32 = 10.0;

/// UI text: sidebar rows, chrome, buttons.
pub const FONT_UI: TextStyle = TextStyle::new(13.0, 440.0).lh(16.0).tracking(-0.04);
/// Selected rows, tool names, emphasized labels.
pub const FONT_UI_MED: TextStyle = TextStyle::new(13.0, 530.0).lh(16.0).tracking(-0.04);
/// Badges, timestamps, metadata.
pub const FONT_SMALL: TextStyle = TextStyle::new(12.0, 440.0).lh(16.0);
/// Capability captions and section labels.
pub const FONT_CAPTION: TextStyle = TextStyle::new(11.0, 530.0).lh(12.0).tracking(0.05);
/// Markdown body and assistant prose.
pub const FONT_BODY: TextStyle = TextStyle::new(14.0, 440.0).lh(22.4);
/// User message inside a bubble.
pub const FONT_BUBBLE: TextStyle = TextStyle::new(14.0, 440.0).lh(21.0);
/// Empty-state display line.
pub const FONT_DISPLAY: TextStyle = TextStyle::new(26.0, 560.0).lh(32.0).tracking(-0.5);
/// Markdown headings.
pub const FONT_H1: TextStyle = TextStyle::new(17.0, 600.0).lh(24.0);
pub const FONT_H2: TextStyle = TextStyle::new(15.0, 600.0).lh(24.0);
pub const FONT_H3: TextStyle = TextStyle::new(13.0, 600.0).lh(20.0);
/// Composer input.
pub const FONT_PROMPT: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).tracking(-0.04);
/// Reasoning disclosure.
pub const FONT_THOUGHT: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0);
/// Code blocks and tool output.
pub const FONT_CODE: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).mono();
/// Tool arguments and paths.
pub const FONT_TOOL_CODE: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).mono().tracking(-0.04);

pub const SPRING_OVERLAY: Spring = Spring::new(0.24, 0.0);
pub const SPRING_CONTROL: Spring = Spring::new(0.20, 0.0);
pub const SPRING_DISCLOSURE: Spring = Spring::new(0.30, 0.0);
pub const SPRING_PANEL: Spring = Spring::new(0.32, 0.0);
pub const HOVER_IN: Curve = Curve::tween(0.0, Easing::LINEAR);
pub const HOVER_OUT: Curve = Curve::tween(0.10, Easing::EASE_OUT);

/// Resolved colours for one appearance.
///
/// Every field is read during a view pass; constructing a `Theme` per frame is cheap (token
/// lookup only) and keeps light/dark switches free of cached state.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub dark: bool,

    pub page: Color,
    pub panel: Color,
    pub raised: Color,
    pub selected: Color,
    pub hover: Color,
    pub pressed: Color,

    pub hairline: Color,
    pub hairline_weak: Color,
    pub hairline_strong: Color,

    pub text: Color,
    pub text_secondary: Color,
    pub text_tertiary: Color,
    pub text_faint: Color,

    pub accent: Color,
    pub accent_hover: Color,
    pub accent_text: Color,
    pub on_accent: Color,
    pub focus: Color,

    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub info: Color,
    pub success_bg: Color,
    pub warning_bg: Color,
    pub danger_bg: Color,
    pub info_bg: Color,

    pub code_bg: Color,
    pub code_inline: Color,
    pub bubble: Color,
    pub scrim: Color,

    /// Conversation text style, from the per-role font settings.
    pub text_font: TextStyle,
    /// Code and tool-output style, from the per-role font settings.
    pub code_font: TextStyle,
    /// Sidebar terminal style, from the per-role font settings.
    pub terminal_font: TextStyle,

    pub syntax_keyword: Color,
    pub syntax_string: Color,
    pub syntax_type: Color,
    pub syntax_property: Color,
    pub syntax_constant: Color,
    pub syntax_comment: Color,
}

/// Parse a design-spec literal. Literals are compile-time review input, not user data.
fn c(literal: &str) -> Color {
    rune::color::hex(literal).unwrap_or(Color::WHITE)
}

impl Theme {
    /// Resolve the palette for `dark`.
    pub fn new(dark: bool) -> Self {
        let opencode = rune_theme_opencode::theme(dark);
        let token = |name: &str| opencode.color(name);
        if dark {
            Self {
                dark,
                page: c("#151517"),
                panel: c("#1b1b1c"),
                raised: c("#232324"),
                selected: c("#2c2c2e"),
                hover: c("#ffffff0f"),
                pressed: c("#ffffff1a"),
                hairline: c("#ffffff1a"),
                hairline_weak: c("#ffffff0f"),
                hairline_strong: c("#ffffff33"),
                text: c("#f9fafb"),
                text_secondary: c("#cfd3d6"),
                text_tertiary: c("#adb2b8"),
                text_faint: c("#81858c"),
                accent: c("#5686fe"),
                accent_hover: c("#7aaaff"),
                accent_text: c("#7aaaff"),
                on_accent: c("#161616"),
                focus: token("v2-border-border-focus"),
                success: token("v2-state-fg-success"),
                warning: token("v2-state-fg-warning"),
                danger: token("v2-state-fg-danger"),
                info: token("v2-state-fg-info"),
                success_bg: token("v2-state-bg-success"),
                warning_bg: token("v2-state-bg-warning"),
                danger_bg: token("v2-state-bg-danger"),
                info_bg: token("v2-state-bg-info"),
                code_bg: c("#232324"),
                code_inline: c("#ffffff0f"),
                bubble: c("#2c2c2e"),
                scrim: Color::BLACK.alpha(0.60),
                text_font: FONT_BODY,
                code_font: FONT_CODE,
                terminal_font: TextStyle::new(10.5, 420.0).lh(13.0).mono(),
                syntax_keyword: token("syntax-keyword"),
                syntax_string: token("syntax-string"),
                syntax_type: token("syntax-type"),
                syntax_property: token("syntax-property"),
                syntax_constant: token("syntax-constant"),
                syntax_comment: token("syntax-comment"),
            }
        } else {
            Self {
                dark,
                page: c("#f5f6f7"),
                panel: c("#ffffff"),
                raised: c("#fafafa"),
                selected: c("#edf0f4"),
                hover: c("#0000000d"),
                pressed: c("#00000014"),
                hairline: c("#0000001a"),
                hairline_weak: c("#0000000f"),
                hairline_strong: c("#00000033"),
                text: c("#0f1115"),
                text_secondary: c("#5c5c5c"),
                text_tertiary: c("#808080"),
                text_faint: c("#9a9fa6"),
                accent: c("#4176e6"),
                accent_hover: c("#2563eb"),
                accent_text: c("#2c47c8"),
                on_accent: c("#ffffff"),
                focus: token("v2-border-border-focus"),
                success: token("v2-state-fg-success"),
                warning: token("v2-state-fg-warning"),
                danger: token("v2-state-fg-danger"),
                info: token("v2-state-fg-info"),
                success_bg: token("v2-state-bg-success"),
                warning_bg: token("v2-state-bg-warning"),
                danger_bg: token("v2-state-bg-danger"),
                info_bg: token("v2-state-bg-info"),
                code_bg: c("#fafafa"),
                code_inline: c("#0000000d"),
                bubble: c("#edf0f4"),
                scrim: Color::BLACK.alpha(0.40),
                text_font: FONT_BODY,
                code_font: FONT_CODE,
                terminal_font: TextStyle::new(10.5, 420.0).lh(13.0).mono(),
                syntax_keyword: token("syntax-keyword"),
                syntax_string: token("syntax-string"),
                syntax_type: token("syntax-type"),
                syntax_property: token("syntax-property"),
                syntax_constant: token("syntax-constant"),
                syntax_comment: token("syntax-comment"),
            }
        }
    }

    /// The `rune-kit` component kit for this appearance.
    pub fn kit(&self) -> &'static Kit {
        rune_theme_opencode::kit(self.dark)
    }

    /// Conversation text style at one size and family.
    pub fn text_style(size: f32, family: Family) -> TextStyle {
        TextStyle::new(size, 440.0).lh(size * 1.6).family(family)
    }

    /// Code style at one size and family.
    pub fn code_style(size: f32, family: Family) -> TextStyle {
        TextStyle::new(size, 440.0).lh(size * 20.0 / 13.0).family(family)
    }

    /// Terminal style at one size and family.
    pub fn terminal_style(size: f32, family: Family) -> TextStyle {
        TextStyle::new(size, 420.0).lh(size * 13.0 / 10.5).family(family)
    }

    /// The appearance follows the window unless an explicit scheme is selected.
    pub fn resolve(scheme: crate::model::ColorScheme, system_dark: bool) -> Self {
        Self::new(match scheme {
            crate::model::ColorScheme::Auto => system_dark,
            crate::model::ColorScheme::Light => false,
            crate::model::ColorScheme::Dark => true,
        })
    }
}

/// Resolve a stored font-family choice to a framework family.
///
/// Named families need a static name in the framework, so only the catalog
/// choices resolve by name; anything else falls back to the role default.
pub fn resolve_family(stored: &str, fallback: Family) -> Family {
    match stored {
        "" => fallback,
        "sans" => Family::Sans,
        "mono" => Family::Mono,
        "system-mono" => Family::SystemMono,
        "Inter" => Family::Named("Inter"),
        "IBM Plex Mono" => Family::Named("IBM Plex Mono"),
        "JetBrains Mono" => Family::Named("JetBrains Mono"),
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_font_defaults_match_the_rune_baselines() {
        let theme = Theme::new(true);
        assert_eq!(theme.text_font, FONT_BODY);
        assert_eq!(theme.code_font, FONT_CODE);
        assert_eq!(theme.terminal_font.size, 10.5);
    }

    #[test]
    fn resolve_family_maps_catalog_choices_and_falls_back() {
        assert_eq!(resolve_family("", Family::Mono), Family::Mono);
        assert_eq!(resolve_family("sans", Family::Mono), Family::Sans);
        assert_eq!(resolve_family("system-mono", Family::Sans), Family::SystemMono);
        assert_eq!(resolve_family("Inter", Family::Sans), Family::Named("Inter"));
        assert_eq!(resolve_family("Comic Sans", Family::Mono), Family::Mono);
    }

    #[test]
    fn role_styles_scale_line_height_with_size() {
        assert_eq!(Theme::text_style(20.0, Family::Sans).line_height, 32.0);
        assert_eq!(Theme::code_style(13.0, Family::Mono), FONT_CODE);
        assert_eq!(Theme::terminal_style(21.0, Family::Mono).line_height, 26.0);
    }
}
