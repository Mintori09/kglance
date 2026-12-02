//! Design tokens for the "Modern" interface style (Penpot: Kglance Modern Reader).

pub mod chrome;
pub mod color_palette;
pub mod palette;

pub use color_palette::color_palette_for;
pub use palette::{ModernPalette, ModernTone, palette_for};

use crate::ui::theme::ColorPalette;
use crate::ui::theme::tokens::spacing;

/// Markdown `max_text_width` used when none is configured: the 720px Penpot
/// reading column plus the content padding on both sides.
pub const READER_MAX_WIDTH: f32 = 720.0 + 2.0 * spacing::XL;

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
    use crate::ui::theme::AppTheme;

    #[test]
    fn palette_maps_each_theme() {
        assert_eq!(
            [
                *palette_for(AppTheme::Light),
                *palette_for(AppTheme::Nord),
                *palette_for(AppTheme::CatppuccinLatte),
            ],
            [palette::LIGHT, palette::NORD, palette::CATPPUCCIN_LATTE]
        );
    }

    #[test]
    fn modern_palette_maps_tokens_for_every_theme() {
        for theme in AppTheme::ALL {
            let t = palette_for(theme);
            let p = color_palette_for(theme);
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
}
