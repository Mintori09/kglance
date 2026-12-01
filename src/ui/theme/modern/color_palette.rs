//! Full [`ColorPalette`] for the Modern style, built from the Penpot tokens in
//! [`super::palette`]. Areas the Modern design does not cover yet (sidebar,
//! JSON, symbols, audio, overlays, search highlight) keep the Classic
//! Light/Dark values.

use iced::Color;

use super::palette::{DARK, LIGHT, ModernPalette};
use crate::ui::theme::color::{
    AlertColors, AudioColors, BaseColors, ColorPalette, JsonColors, MarkdownColors, OverlayColors,
    RoleColors, SidebarColors, SymbolColors,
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
