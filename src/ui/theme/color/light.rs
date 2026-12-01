//! Light theme palettes built from a compact set of named slots.
//!
//! Every light variant shares the token mapping used by Catppuccin Latte, so
//! only the raw colours differ between them.

use iced::Color;

use super::primitive as p;
use super::{
    AlertColors, AlertGroup, AudioColors, BaseColors, ColorPalette, JsonColors, MarkdownColors,
    OverlayColors, RoleColors, SidebarColors, SymbolColors,
};

struct LightSpec {
    base: Color,
    mantle: Color,
    crust: Color,
    surface0: Color,
    surface1: Color,
    text: Color,
    subtext: Color,
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,
    secondary: Color,
    green: Color,
    yellow: Color,
    red: Color,
    selection: Color,
}

const fn alert(fg: Color, bg: Color) -> AlertGroup {
    AlertGroup { fg, bg, border: fg }
}

const fn build(s: LightSpec) -> ColorPalette {
    ColorPalette {
        base: BaseColors {
            bg: s.base,
            surface: s.mantle,
            surface_raised: s.surface0,
            border: s.surface1,
            border_focus: s.accent,
            text: s.text,
            text_dim: s.subtext,
            shadow: p::LIGHT_SHADOW,
            rule: s.surface1,
        },
        roles: RoleColors {
            accent: s.accent,
            accent_hover: s.accent_hover,
            accent_pressed: s.accent_pressed,
            accent_text: p::WHITE,
            link: s.accent,
            success: s.green,
            warning: s.yellow,
            danger: s.red,
        },
        sidebar: SidebarColors {
            hover_press: s.surface0,
            active_bg: s.surface1,
            active_text: s.accent,
            inactive_text: s.text,
            resizing: s.accent,
            normal_drag: s.surface0,
            arrow_text: s.subtext,
        },
        json: JsonColors {
            string: s.green,
            number: s.yellow,
            boolean: s.secondary,
            null: s.red,
            object: s.accent_pressed,
            text: s.text,
            dim: s.subtext,
            link: s.accent,
            error: s.red,
            selection: s.surface0,
        },
        markdown: MarkdownColors {
            search_active_bg: s.yellow,
            search_inactive_bg: s.surface1,
            table_header_bg: s.surface1,
            table_header_text: s.text,
            table_separator: s.surface1,
            table_border: s.surface1,
            quote_accent: s.accent,
            quote_bg: s.surface0,
            inline_code_fg: s.accent,
            inline_code_bg: s.surface0,
            inline_code_border: None,
            html_fg: s.subtext,
            math: s.text,
            heading: s.text,
        },
        alerts: AlertColors {
            note: alert(s.accent, s.surface0),
            tip: alert(s.green, s.surface0),
            info: alert(s.secondary, s.surface0),
            warning: alert(s.yellow, s.surface0),
            caution: alert(s.red, s.surface0),
        },
        symbols: SymbolColors {
            function: s.accent,
            r#struct: s.yellow,
            class: s.yellow,
            r#enum: s.secondary,
            r#trait: s.accent_pressed,
            module: s.secondary,
            r#type: s.accent_hover,
        },
        audio: AudioColors {
            vinyl_bg: s.crust,
            vinyl_border: s.surface1,
            vinyl_shadow: p::LIGHT_SHADOW,
        },
        overlay: OverlayColors {
            floating_bg: s.base,
            floating_border: s.surface1,
            floating_fg: s.text,
            floating_text_dim: s.subtext,
            floating_text_muted: s.surface0,
            floating_shadow: p::LIGHT_SHADOW,
            selection_bg: s.selection,
            backdrop_modal: p::OVERLAY_BACKDROP,
        },
    }
}

pub static GRUVBOX_LIGHT_PALETTE: ColorPalette = build(LightSpec {
    base: p::GRUVBOX_LIGHT_BASE,
    mantle: p::GRUVBOX_LIGHT_MANTLE,
    crust: p::GRUVBOX_LIGHT_CRUST,
    surface0: p::GRUVBOX_LIGHT_SURFACE0,
    surface1: p::GRUVBOX_LIGHT_SURFACE1,
    text: p::GRUVBOX_LIGHT_TEXT,
    subtext: p::GRUVBOX_LIGHT_SUBTEXT,
    accent: p::GRUVBOX_LIGHT_BLUE,
    accent_hover: p::GRUVBOX_LIGHT_BLUE_SOFT,
    accent_pressed: p::GRUVBOX_LIGHT_AQUA,
    secondary: p::GRUVBOX_LIGHT_PURPLE,
    green: p::GRUVBOX_LIGHT_GREEN,
    yellow: p::GRUVBOX_LIGHT_YELLOW,
    red: p::GRUVBOX_LIGHT_RED,
    selection: p::SELECTION_GRUVBOX_LIGHT_BG,
});

pub static SOLARIZED_LIGHT_PALETTE: ColorPalette = build(LightSpec {
    base: p::SOLARIZED_BASE3,
    mantle: p::SOLARIZED_BASE2,
    crust: p::SOLARIZED_CRUST,
    surface0: p::SOLARIZED_SURFACE0,
    surface1: p::SOLARIZED_SURFACE1,
    text: p::SOLARIZED_BASE01,
    subtext: p::SOLARIZED_BASE0,
    accent: p::SOLARIZED_BLUE,
    accent_hover: p::SOLARIZED_BLUE_SOFT,
    accent_pressed: p::SOLARIZED_CYAN,
    secondary: p::SOLARIZED_VIOLET,
    green: p::SOLARIZED_GREEN,
    yellow: p::SOLARIZED_YELLOW,
    red: p::SOLARIZED_RED,
    selection: p::SELECTION_SOLARIZED_BG,
});

pub static TOKYO_NIGHT_DAY_PALETTE: ColorPalette = build(LightSpec {
    base: p::TOKYO_DAY_BG,
    mantle: p::TOKYO_DAY_MANTLE,
    crust: p::TOKYO_DAY_CRUST,
    surface0: p::TOKYO_DAY_SURFACE0,
    surface1: p::TOKYO_DAY_SURFACE1,
    text: p::TOKYO_DAY_TEXT,
    subtext: p::TOKYO_DAY_TEXT_DIM,
    accent: p::TOKYO_DAY_BLUE,
    accent_hover: p::TOKYO_DAY_CYAN,
    accent_pressed: p::TOKYO_DAY_TEAL,
    secondary: p::TOKYO_DAY_MAGENTA,
    green: p::TOKYO_DAY_GREEN,
    yellow: p::TOKYO_DAY_YELLOW,
    red: p::TOKYO_DAY_RED,
    selection: p::SELECTION_TOKYO_DAY_BG,
});

pub static NORD_LIGHT_PALETTE: ColorPalette = build(LightSpec {
    base: p::NORD6,
    mantle: p::NORD5,
    crust: p::NORD4,
    surface0: p::NORD_LIGHT_SURFACE0,
    surface1: p::NORD_LIGHT_SURFACE1,
    text: p::NORD_LIGHT_TEXT,
    subtext: p::NORD_LIGHT_SUBTEXT,
    accent: p::NORD10,
    accent_hover: p::NORD9,
    accent_pressed: p::NORD_LIGHT_FROST,
    secondary: p::NORD_LIGHT_PURPLE,
    green: p::NORD_LIGHT_GREEN,
    yellow: p::NORD_LIGHT_YELLOW,
    red: p::NORD11,
    selection: p::SELECTION_NORD_LIGHT_BG,
});
