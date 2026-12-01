//! Design tokens for the "Modern" interface style (Penpot: Kglance Modern Reader).

pub mod chrome;
pub mod color_palette;
pub mod palette;

pub use palette::{ModernPalette, ModernTone};

use crate::core::config::UiStyle;
use crate::ui::theme::tokens::spacing;
use crate::ui::theme::{AppTheme, ColorPalette};

/// Markdown `max_text_width` used when none is configured: the 720px Penpot
/// reading column plus the content padding on both sides.
pub const READER_MAX_WIDTH: f32 = 720.0 + 2.0 * spacing::XL;

/// Modern tokens for the active style, or `None` in Classic.
pub fn tokens_for(style: UiStyle, theme: AppTheme) -> Option<&'static ModernPalette> {
    match style {
        UiStyle::Classic => None,
        UiStyle::Modern => Some(ModernTone::for_theme(theme).palette()),
    }
}

impl ModernTone {
    pub const fn color_palette(self) -> &'static ColorPalette {
        match self {
            Self::Light => &color_palette::MODERN_LIGHT_PALETTE,
            Self::Dark => &color_palette::MODERN_DARK_PALETTE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_follow_style_and_tone() {
        let tokens = |style, theme| tokens_for(style, theme).copied();
        assert_eq!(
            [
                tokens(UiStyle::Classic, AppTheme::Light),
                tokens(UiStyle::Modern, AppTheme::Light),
                tokens(UiStyle::Modern, AppTheme::Nord),
            ],
            [None, Some(palette::LIGHT), Some(palette::DARK)]
        );
    }

    #[test]
    fn modern_palette_maps_penpot_tokens() {
        let t = &palette::LIGHT;
        let p = ModernTone::Light.color_palette();
        assert_eq!(
            (
                p.base.bg,
                p.base.text,
                p.base.text_dim,
                p.base.border,
                p.markdown.heading,
                p.markdown.inline_code_bg,
                p.roles.link,
            ),
            (
                t.bg_canvas,
                t.text_body,
                t.text_muted,
                t.border_hairline,
                t.text_primary,
                t.bg_code,
                t.accent_link,
            )
        );
    }
}
