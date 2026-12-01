//! Full [`ColorPalette`] for the Modern style, built from the Penpot tokens in
//! [`super::palette`]. Areas the Modern design does not cover yet (sidebar,
//! JSON, symbols, audio, overlays, search highlight) keep the Classic
//! Light/Dark values.

use iced::Color;

use super::palette::{
    CATPPUCCIN_LATTE, CATPPUCCIN_MOCHA, DARK, DRACULA, GRUVBOX_DARK, GRUVBOX_LIGHT, LIGHT,
    ModernPalette, NORD, NORD_LIGHT, PROPER_DARK, SOLARIZED_LIGHT, TOKYO_NIGHT, TOKYO_NIGHT_DAY,
};
use crate::ui::theme::AppTheme;
use crate::ui::theme::color::light::{
    GRUVBOX_LIGHT_PALETTE, NORD_LIGHT_PALETTE, SOLARIZED_LIGHT_PALETTE, TOKYO_NIGHT_DAY_PALETTE,
};
use crate::ui::theme::color::{
    AlertColors, AudioColors, BaseColors, CATPPUCCIN_LATTE_PALETTE, CATPPUCCIN_MOCHA_PALETTE,
    ColorPalette, DRACULA_PALETTE, GRUVBOX_DARK_PALETTE, JsonColors, MarkdownColors, NORD_PALETTE,
    OverlayColors, PROPER_DARK_PALETTE, RoleColors, SidebarColors, SymbolColors,
    TOKYO_NIGHT_PALETTE,
};

const fn base(t: &ModernPalette, classic: BaseColors) -> BaseColors {
    BaseColors {
        bg: t.bg_canvas,
        surface: t.bg_surface,
        surface_raised: t.bg_code,
        border: t.border_hairline,
        border_focus: t.accent_link,
        text: t.text_body,
        text_dim: t.text_muted,
        shadow: classic.shadow,
        rule: t.border_hairline,
    }
}

const fn roles(t: &ModernPalette, classic: RoleColors) -> RoleColors {
    RoleColors {
        accent: t.accent_link,
        link: t.accent_link,
        success: t.task_done,
        warning: t.alerts.warning.accent,
        danger: t.alerts.caution.accent,
        ..classic
    }
}

const fn markdown(t: &ModernPalette, classic: MarkdownColors) -> MarkdownColors {
    MarkdownColors {
        table_header_bg: t.bg_surface,
        table_header_text: t.text_primary,
        table_separator: t.border_hairline,
        table_border: t.border_hairline,
        inline_code_fg: t.text_primary,
        inline_code_bg: t.bg_code,
        inline_code_border: Some(t.border_hairline),
        html_fg: t.text_muted,
        math: t.text_body,
        heading: t.text_primary,
        quote_accent: t.quote_bar,
        quote_bg: Color::TRANSPARENT,
        ..classic
    }
}

pub static MODERN_LIGHT_PALETTE: ColorPalette = ColorPalette {
    base: base(&LIGHT, BaseColors::LIGHT),
    roles: roles(&LIGHT, RoleColors::LIGHT),
    sidebar: SidebarColors::LIGHT,
    json: JsonColors::LIGHT,
    markdown: markdown(&LIGHT, MarkdownColors::LIGHT),
    // Modern callouts read `ModernPalette::alerts` directly.
    alerts: AlertColors::LIGHT,
    symbols: SymbolColors::LIGHT,
    audio: AudioColors::LIGHT,
    overlay: OverlayColors::LIGHT,
};

pub static MODERN_DARK_PALETTE: ColorPalette = ColorPalette {
    base: base(&DARK, BaseColors::DARK),
    roles: roles(&DARK, RoleColors::DARK),
    sidebar: SidebarColors::DARK,
    json: JsonColors::DARK,
    markdown: markdown(&DARK, MarkdownColors::DARK),
    alerts: AlertColors::DARK,
    symbols: SymbolColors::DARK,
    audio: AudioColors::DARK,
    overlay: OverlayColors::DARK,
};

const fn modern_color_palette(t: &ModernPalette, classic: ColorPalette) -> ColorPalette {
    ColorPalette {
        base: base(t, classic.base),
        roles: roles(t, classic.roles),
        markdown: markdown(t, classic.markdown),
        ..classic
    }
}

pub static MODERN_CATPPUCCIN_MOCHA_PALETTE: ColorPalette =
    modern_color_palette(&CATPPUCCIN_MOCHA, CATPPUCCIN_MOCHA_PALETTE);
pub static MODERN_CATPPUCCIN_LATTE_PALETTE: ColorPalette =
    modern_color_palette(&CATPPUCCIN_LATTE, CATPPUCCIN_LATTE_PALETTE);
pub static MODERN_TOKYO_NIGHT_PALETTE: ColorPalette =
    modern_color_palette(&TOKYO_NIGHT, TOKYO_NIGHT_PALETTE);
pub static MODERN_GRUVBOX_DARK_PALETTE: ColorPalette =
    modern_color_palette(&GRUVBOX_DARK, GRUVBOX_DARK_PALETTE);
pub static MODERN_NORD_PALETTE: ColorPalette = modern_color_palette(&NORD, NORD_PALETTE);
pub static MODERN_DRACULA_PALETTE: ColorPalette = modern_color_palette(&DRACULA, DRACULA_PALETTE);
pub static MODERN_PROPER_DARK_PALETTE: ColorPalette =
    modern_color_palette(&PROPER_DARK, PROPER_DARK_PALETTE);
pub static MODERN_TOKYO_NIGHT_DAY_PALETTE: ColorPalette =
    modern_color_palette(&TOKYO_NIGHT_DAY, TOKYO_NIGHT_DAY_PALETTE);
pub static MODERN_GRUVBOX_LIGHT_PALETTE: ColorPalette =
    modern_color_palette(&GRUVBOX_LIGHT, GRUVBOX_LIGHT_PALETTE);
pub static MODERN_NORD_LIGHT_PALETTE: ColorPalette =
    modern_color_palette(&NORD_LIGHT, NORD_LIGHT_PALETTE);
pub static MODERN_SOLARIZED_LIGHT_PALETTE: ColorPalette =
    modern_color_palette(&SOLARIZED_LIGHT, SOLARIZED_LIGHT_PALETTE);

/// Returns the full [`ColorPalette`] for the given [`AppTheme`] in Modern style.
pub const fn color_palette_for(theme: AppTheme) -> &'static ColorPalette {
    match theme {
        AppTheme::Dark => &MODERN_DARK_PALETTE,
        AppTheme::Light => &MODERN_LIGHT_PALETTE,
        AppTheme::CatppuccinMocha => &MODERN_CATPPUCCIN_MOCHA_PALETTE,
        AppTheme::CatppuccinLatte => &MODERN_CATPPUCCIN_LATTE_PALETTE,
        AppTheme::TokyoNight => &MODERN_TOKYO_NIGHT_PALETTE,
        AppTheme::TokyoNightDay => &MODERN_TOKYO_NIGHT_DAY_PALETTE,
        AppTheme::GruvboxDark => &MODERN_GRUVBOX_DARK_PALETTE,
        AppTheme::GruvboxLight => &MODERN_GRUVBOX_LIGHT_PALETTE,
        AppTheme::Nord => &MODERN_NORD_PALETTE,
        AppTheme::NordLight => &MODERN_NORD_LIGHT_PALETTE,
        AppTheme::Dracula => &MODERN_DRACULA_PALETTE,
        AppTheme::ProperDark => &MODERN_PROPER_DARK_PALETTE,
        AppTheme::SolarizedLight => &MODERN_SOLARIZED_LIGHT_PALETTE,
    }
}
