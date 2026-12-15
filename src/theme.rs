#![allow(dead_code)]

use rune::{Color, Family, TextStyle};
use rune_kit::Kit;

pub const SIDEBAR_W: f32 = 256.0;
pub const HEADER_H: f32 = 48.0;
pub const CONTENT_W: f32 = 696.0;
pub const DOCK_W: f32 = 720.0;
pub const PAGE_GUTTER: f32 = 12.0;
pub const PIPELINE_GUTTER: f32 = 24.0;
pub const RHYTHM_M: f32 = 20.0;
pub const RHYTHM_L: f32 = 32.0;
pub const COMPOSER_MAX_H: f32 = 180.0;
pub const BUBBLE_MAX_W: f32 = 570.0;

pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 6.0;
pub const RADIUS_LG: f32 = 8.0;
pub const RADIUS_XL: f32 = 10.0;
pub const RADIUS_CARD: f32 = 8.0;
pub const RADIUS_PANEL: f32 = 12.0;
pub const CTRL_H: f32 = 32.0;
pub const CHIP_H: f32 = 28.0;
pub const BTN_H: f32 = 32.0;
pub const SP_1: f32 = 4.0;
pub const SP_2: f32 = 8.0;
pub const SP_3: f32 = 12.0;
pub const SP_4: f32 = 16.0;
pub const SP_5: f32 = 20.0;
pub const SP_6: f32 = 24.0;
pub const SP_8: f32 = 32.0;
pub const CONTENT_W2: f32 = 720.0;
pub const DIALOG_BODY_PAD: f32 = 20.0;

pub fn spring_word() -> rune::Spring {
    rune::Spring::smooth(0.18, 0.0)
}

pub fn spring_reveal() -> rune::Spring {
    rune::Spring::bouncy(0.45, 0.08)
}

pub fn spring_composer() -> rune::Spring {
    rune::Spring::bouncy(0.26, 0.35)
}

pub fn spring_settle() -> rune::Spring {
    rune::Spring::smooth(0.3, 0.0)
}

pub const HAIRLINE: f32 = 0.5;

pub const FONT_UI: TextStyle = TextStyle::new(13.0, 440.0).lh(16.0).tracking(-0.04);
pub const FONT_UI_MED: TextStyle = TextStyle::new(13.0, 530.0).lh(16.0).tracking(-0.04);
pub const FONT_SMALL: TextStyle = TextStyle::new(12.0, 440.0).lh(16.0);
pub const FONT_CAPTION: TextStyle = TextStyle::new(11.0, 530.0).lh(12.0).tracking(0.05);
pub const FONT_BODY: TextStyle = TextStyle::new(14.0, 440.0).lh(22.4);
pub const FONT_DISPLAY: TextStyle = TextStyle::new(26.0, 560.0).lh(32.0).tracking(-0.5);
pub const FONT_HERO: TextStyle = TextStyle::new(34.0, 600.0).lh(40.0).tracking(-0.6);
pub const FONT_H2: TextStyle = TextStyle::new(15.0, 600.0).lh(24.0);
pub const FONT_H3: TextStyle = TextStyle::new(13.0, 600.0).lh(20.0);
pub const FONT_PROMPT: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).tracking(-0.04);
pub const FONT_THOUGHT: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0);
pub const FONT_CODE: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).mono();
pub const FONT_TOOL_CODE: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).mono().tracking(-0.04);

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

    pub text_font: TextStyle,
    pub code_font: TextStyle,
    pub terminal_font: TextStyle,

    pub syntax_keyword: Color,
    pub syntax_string: Color,
    pub syntax_type: Color,
    pub syntax_property: Color,
    pub syntax_constant: Color,
    pub syntax_comment: Color,
}

fn c(literal: &str) -> Color {
    rune::color::hex(literal).unwrap_or(Color::WHITE)
}

impl Theme {
    pub fn new(dark: bool) -> Self {
        let opencode = rune_theme_opencode::theme(dark);
        let token = |name: &str| opencode.color(name);
        if dark {
            Self {
                dark,
                page: c("#080808"),
                panel: c("#161616"),
                raised: c("#242424"),
                selected: c("#2e2e2e"),
                hover: c("#ffffff0f"),
                pressed: c("#ffffff17"),
                hairline: c("#ffffff14"),
                hairline_weak: c("#ffffff0d"),
                hairline_strong: c("#ffffff29"),
                text: c("#f2f2f2"),
                text_secondary: c("#dbdbdb"),
                text_tertiary: c("#aeaeae"),
                text_faint: c("#8a8a8a"),
                accent: c("#3b5cf6"),
                accent_hover: c("#7698fd"),
                accent_text: c("#a2bcff"),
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
                code_bg: c("#242424"),
                code_inline: c("#ffffff0f"),
                bubble: c("#2e2e2e"),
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
                page: c("#fafafa"),
                panel: c("#ffffff"),
                raised: c("#ffffff"),
                selected: c("#f2f2f2"),
                hover: c("#0000000d"),
                pressed: c("#00000014"),
                hairline: c("#0000001a"),
                hairline_weak: c("#00000012"),
                hairline_strong: c("#00000033"),
                text: c("#161616"),
                text_secondary: c("#5c5c5c"),
                text_tertiary: c("#8f8f8f"),
                text_faint: c("#aeaeae"),
                accent: c("#3b5cf6"),
                accent_hover: c("#0b34f4"),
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
                code_inline: c("#00000008"),
                bubble: c("#f2f2f2"),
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

    pub fn kit(&self) -> &'static Kit {
        rune_theme_opencode::kit(self.dark)
    }

    pub fn text_style(size: f32, family: Family) -> TextStyle {
        TextStyle::new(size, 440.0).lh(size * 1.6).family(family)
    }

    pub fn code_style(size: f32, family: Family) -> TextStyle {
        TextStyle::new(size, 440.0)
            .lh(size * 20.0 / 13.0)
            .family(family)
    }

    pub fn terminal_style(size: f32, family: Family) -> TextStyle {
        TextStyle::new(size, 420.0)
            .lh(size * 13.0 / 10.5)
            .family(family)
    }

    pub fn resolve(scheme: crate::model::ColorScheme, system_dark: bool) -> Self {
        Self::new(match scheme {
            crate::model::ColorScheme::Auto => system_dark,
            crate::model::ColorScheme::Light => false,
            crate::model::ColorScheme::Dark => true,
        })
    }
}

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
    fn resolve_family_maps_catalog_choices_and_falls_back() {
        assert_eq!(resolve_family("", Family::Mono), Family::Mono);
        assert_eq!(resolve_family("sans", Family::Mono), Family::Sans);
        assert_eq!(
            resolve_family("system-mono", Family::Sans),
            Family::SystemMono
        );
        assert_eq!(
            resolve_family("Inter", Family::Sans),
            Family::Named("Inter")
        );
        assert_eq!(resolve_family("Comic Sans", Family::Mono), Family::Mono);
    }

    #[test]
    fn role_styles_scale_line_height_with_size() {
        assert_eq!(Theme::text_style(20.0, Family::Sans).line_height, 32.0);
        assert_eq!(Theme::code_style(13.0, Family::Mono), FONT_CODE);
        assert_eq!(Theme::terminal_style(21.0, Family::Mono).line_height, 26.0);
    }
}
