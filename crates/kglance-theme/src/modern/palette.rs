use iced::Color;

use crate::AppTheme;
use crate::color::primitive;

/// Which of the two Modern colour tables applies to an [`AppTheme`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModernTone {
    Light,
    Dark,
}

impl ModernTone {
    pub const fn for_theme(theme: AppTheme) -> Self {
        if theme.is_dark() {
            Self::Dark
        } else {
            Self::Light
        }
    }

    pub const fn palette(self) -> &'static ModernPalette {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
        }
    }

    /// Classic theme whose syntax highlighting and sidebar colours Modern reuses.
    pub const fn base_theme(self) -> AppTheme {
        match self {
            Self::Light => AppTheme::Light,
            Self::Dark => AppTheme::Dark,
        }
    }
}

/// Colours of one callout kind (Penpot: "Alert: Note" and siblings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlertTone {
    /// Left accent bar and icon.
    pub accent: Color,
    pub title: Color,
    pub bg: Color,
    pub border: Color,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModernAlerts {
    pub note: AlertTone,
    pub tip: AlertTone,
    pub important: AlertTone,
    pub warning: AlertTone,
    pub caution: AlertTone,
}

/// Semantic colour tokens, one value per Penpot token (see docs/plans/modern-ui).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModernPalette {
    pub bg_canvas: Color,
    pub bg_surface: Color,
    pub bg_code: Color,
    pub border_hairline: Color,
    pub text_primary: Color,
    pub text_body: Color,
    pub text_muted: Color,
    pub accent_link: Color,
    pub alerts: ModernAlerts,
    pub code_block_bg: Color,
    pub code_bar_bg: Color,
    pub quote_bar: Color,
    pub list_marker: Color,
    pub task_done: Color,
    pub task_border: Color,
    pub scrollbar_thumb: Color,
    /// Status bar button at rest.
    pub chip_bg: Color,
    /// Status bar toggle while its panel is shown.
    pub chip_active_bg: Color,
}

const fn hex(rgb: u32) -> Color {
    Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn alert(accent: u32, title: u32, bg: u32, border: u32) -> AlertTone {
    AlertTone {
        accent: hex(accent),
        title: hex(title),
        bg: hex(bg),
        border: hex(border),
    }
}

const TASK_DONE: Color = hex(0x10B981);

pub const LIGHT: ModernPalette = ModernPalette {
    bg_canvas: hex(0xFFFFFF),
    bg_surface: hex(0xF9FAFB),
    bg_code: hex(0xF3F4F6),
    border_hairline: hex(0xE5E7EB),
    text_primary: hex(0x111827),
    text_body: hex(0x374151),
    text_muted: hex(0x6B7280),
    accent_link: hex(0x2563EB),
    alerts: ModernAlerts {
        note: alert(0x2563EB, 0x1D4ED8, 0xEFF6FF, 0xBFDBFE),
        tip: alert(0x16A34A, 0x15803D, 0xF0FDF4, 0xBBF7D0),
        important: alert(0x7C3AED, 0x6D28D9, 0xF5F3FF, 0xDDD6FE),
        warning: alert(0xD97706, 0xB45309, 0xFFFBEB, 0xFDE68A),
        caution: alert(0xDC2626, 0xB91C1C, 0xFEF2F2, 0xFECACA),
    },
    code_block_bg: hex(0xF8FAFC),
    code_bar_bg: hex(0xF1F5F9),
    quote_bar: hex(0xD1D5DB),
    list_marker: hex(0x9CA3AF),
    task_done: TASK_DONE,
    task_border: hex(0xD1D5DB),
    scrollbar_thumb: hex(0xD1D5DB),
    chip_bg: hex(0xFFFFFF),
    chip_active_bg: hex(0xE5E7EB),
};

// The Dark scrollbar and status bar chip values are provisional: the Dark
// Reader board was not measured.
pub const DARK: ModernPalette = ModernPalette {
    bg_canvas: primitive::DARK_BG,
    bg_surface: primitive::DARK_SURFACE,
    bg_code: primitive::DARK_SURFACE_RAISED,
    border_hairline: primitive::DARK_BORDER,
    text_primary: primitive::DARK_TEXT,
    text_body: hex(0xD4D4D4),
    text_muted: primitive::DARK_TEXT_DIM,
    accent_link: hex(0x60A5FA),
    alerts: ModernAlerts {
        note: alert(0x60A5FA, 0x93C5FD, 0x142038, 0x1E3A6E),
        tip: alert(0x22C55E, 0x86EFAC, 0x11261B, 0x165B33),
        important: alert(0xA78BFA, 0xC4B5FD, 0x1E1833, 0x3B2F63),
        warning: alert(0xF59E0B, 0xFCD34D, 0x291E0E, 0x664315),
        caution: alert(0xEF4444, 0xFCA5A5, 0x2B1416, 0x692328),
    },
    code_block_bg: primitive::DARK_SURFACE,
    code_bar_bg: primitive::DARK_SURFACE_RAISED,
    quote_bar: hex(0x3F3F3F),
    list_marker: primitive::DARK_TEXT_DIM,
    task_done: TASK_DONE,
    task_border: hex(0x3F3F3F),
    scrollbar_thumb: hex(0x3A3A3A),
    chip_bg: primitive::DARK_SURFACE,
    chip_active_bg: primitive::DARK_SURFACE_RAISED,
};

struct LightModernSpec {
    base: Color,
    mantle: Color,
    surface0: Color,
    surface1: Color,
    text: Color,
    subtext: Color,
    accent: Color,
    secondary: Color,
    green: Color,
    yellow: Color,
    red: Color,
}

const fn light_modern(s: LightModernSpec) -> ModernPalette {
    ModernPalette {
        bg_canvas: s.base,
        bg_surface: s.mantle,
        bg_code: s.surface0,
        border_hairline: s.surface1,
        text_primary: s.text,
        text_body: s.text,
        text_muted: s.subtext,
        accent_link: s.accent,
        alerts: tinted_alerts(
            s.base,
            AlertHues {
                note: s.accent,
                tip: s.green,
                important: s.secondary,
                warning: s.yellow,
                caution: s.red,
            },
            s.text,
            0.20,
        ),
        code_block_bg: s.mantle,
        code_bar_bg: s.surface0,
        quote_bar: s.surface1,
        list_marker: s.subtext,
        task_done: s.green,
        task_border: s.surface1,
        scrollbar_thumb: s.surface1,
        chip_bg: s.mantle,
        chip_active_bg: s.surface0,
    }
}

pub const TOKYO_NIGHT_DAY: ModernPalette = light_modern(LightModernSpec {
    base: primitive::TOKYO_DAY_BG,
    mantle: primitive::TOKYO_DAY_MANTLE,
    surface0: primitive::TOKYO_DAY_SURFACE0,
    surface1: primitive::TOKYO_DAY_SURFACE1,
    text: primitive::TOKYO_DAY_TEXT,
    subtext: primitive::TOKYO_DAY_TEXT_DIM,
    accent: primitive::TOKYO_DAY_BLUE,
    secondary: primitive::TOKYO_DAY_MAGENTA,
    green: primitive::TOKYO_DAY_GREEN,
    yellow: primitive::TOKYO_DAY_YELLOW,
    red: primitive::TOKYO_DAY_RED,
});

pub const GRUVBOX_LIGHT: ModernPalette = light_modern(LightModernSpec {
    base: primitive::GRUVBOX_LIGHT_BASE,
    mantle: primitive::GRUVBOX_LIGHT_MANTLE,
    surface0: primitive::GRUVBOX_LIGHT_SURFACE0,
    surface1: primitive::GRUVBOX_LIGHT_SURFACE1,
    text: primitive::GRUVBOX_LIGHT_TEXT,
    subtext: primitive::GRUVBOX_LIGHT_SUBTEXT,
    accent: primitive::GRUVBOX_LIGHT_BLUE,
    secondary: primitive::GRUVBOX_LIGHT_PURPLE,
    green: primitive::GRUVBOX_LIGHT_GREEN,
    yellow: primitive::GRUVBOX_LIGHT_YELLOW,
    red: primitive::GRUVBOX_LIGHT_RED,
});

pub const NORD_LIGHT: ModernPalette = light_modern(LightModernSpec {
    base: primitive::NORD6,
    mantle: primitive::NORD5,
    surface0: primitive::NORD_LIGHT_SURFACE0,
    surface1: primitive::NORD_LIGHT_SURFACE1,
    text: primitive::NORD_LIGHT_TEXT,
    subtext: primitive::NORD_LIGHT_SUBTEXT,
    accent: primitive::NORD10,
    secondary: primitive::NORD_LIGHT_PURPLE,
    green: primitive::NORD_LIGHT_GREEN,
    yellow: primitive::NORD_LIGHT_YELLOW,
    red: primitive::NORD11,
});

pub const SOLARIZED_LIGHT: ModernPalette = light_modern(LightModernSpec {
    base: primitive::SOLARIZED_BASE3,
    mantle: primitive::SOLARIZED_BASE2,
    surface0: primitive::SOLARIZED_SURFACE0,
    surface1: primitive::SOLARIZED_SURFACE1,
    text: primitive::SOLARIZED_BASE01,
    subtext: primitive::SOLARIZED_BASE0,
    accent: primitive::SOLARIZED_BLUE,
    secondary: primitive::SOLARIZED_VIOLET,
    green: primitive::SOLARIZED_GREEN,
    yellow: primitive::SOLARIZED_YELLOW,
    red: primitive::SOLARIZED_RED,
});

/// Returns the Modern palette for the given [`AppTheme`].
pub const fn palette_for(theme: AppTheme) -> &'static ModernPalette {
    match theme {
        AppTheme::Dark => &DARK,
        AppTheme::Light => &LIGHT,
        AppTheme::CatppuccinMocha => &CATPPUCCIN_MOCHA,
        AppTheme::CatppuccinLatte => &CATPPUCCIN_LATTE,
        AppTheme::TokyoNight => &TOKYO_NIGHT,
        AppTheme::TokyoNightDay => &TOKYO_NIGHT_DAY,
        AppTheme::GruvboxDark => &GRUVBOX_DARK,
        AppTheme::GruvboxLight => &GRUVBOX_LIGHT,
        AppTheme::Nord => &NORD,
        AppTheme::NordLight => &NORD_LIGHT,
        AppTheme::Dracula => &DRACULA,
        AppTheme::ProperDark => &PROPER_DARK,
        AppTheme::SolarizedLight => &SOLARIZED_LIGHT,
    }
}

const fn mix(fg: Color, bg: Color, t: f32) -> Color {
    Color {
        r: bg.r + (fg.r - bg.r) * t,
        g: bg.g + (fg.g - bg.g) * t,
        b: bg.b + (fg.b - bg.b) * t,
        a: 1.0,
    }
}

const fn tinted_alert(accent: Color, title: Color, canvas: Color) -> AlertTone {
    AlertTone {
        accent,
        title,
        bg: mix(accent, canvas, 0.10),
        border: mix(accent, canvas, 0.28),
    }
}

struct AlertHues {
    note: Color,
    tip: Color,
    important: Color,
    warning: Color,
    caution: Color,
}

const fn tinted_alerts(
    canvas: Color,
    hues: AlertHues,
    title_mix: Color,
    title_tint: f32,
) -> ModernAlerts {
    ModernAlerts {
        note: tinted_alert(hues.note, mix(title_mix, hues.note, title_tint), canvas),
        tip: tinted_alert(hues.tip, mix(title_mix, hues.tip, title_tint), canvas),
        important: tinted_alert(
            hues.important,
            mix(title_mix, hues.important, title_tint),
            canvas,
        ),
        warning: tinted_alert(
            hues.warning,
            mix(title_mix, hues.warning, title_tint),
            canvas,
        ),
        caution: tinted_alert(
            hues.caution,
            mix(title_mix, hues.caution, title_tint),
            canvas,
        ),
    }
}

pub const CATPPUCCIN_MOCHA: ModernPalette = ModernPalette {
    bg_canvas: primitive::MOCHA_BASE,
    bg_surface: primitive::MOCHA_MANTLE,
    bg_code: primitive::MOCHA_SURFACE0,
    border_hairline: primitive::MOCHA_SURFACE1,
    text_primary: primitive::MOCHA_TEXT,
    text_body: primitive::MOCHA_TEXT,
    text_muted: primitive::MOCHA_SUBTEXT0,
    accent_link: primitive::MOCHA_BLUE,
    alerts: tinted_alerts(
        primitive::MOCHA_BASE,
        AlertHues {
            note: primitive::MOCHA_BLUE,
            tip: primitive::MOCHA_GREEN,
            important: primitive::MOCHA_MAUVE,
            warning: primitive::MOCHA_YELLOW,
            caution: primitive::MOCHA_RED,
        },
        primitive::MOCHA_TEXT,
        0.25,
    ),
    code_block_bg: primitive::MOCHA_MANTLE,
    code_bar_bg: primitive::MOCHA_SURFACE0,
    quote_bar: primitive::MOCHA_SURFACE1,
    list_marker: primitive::MOCHA_SUBTEXT0,
    task_done: primitive::MOCHA_GREEN,
    task_border: primitive::MOCHA_SURFACE1,
    scrollbar_thumb: primitive::MOCHA_SURFACE1,
    chip_bg: primitive::MOCHA_SURFACE0,
    chip_active_bg: primitive::MOCHA_SURFACE1,
};

pub const CATPPUCCIN_LATTE: ModernPalette = ModernPalette {
    bg_canvas: primitive::LATTE_BASE,
    bg_surface: primitive::LATTE_MANTLE,
    bg_code: primitive::LATTE_SURFACE0,
    border_hairline: primitive::LATTE_SURFACE1,
    text_primary: primitive::LATTE_TEXT,
    text_body: primitive::LATTE_TEXT,
    text_muted: primitive::LATTE_SUBTEXT0,
    accent_link: primitive::LATTE_BLUE,
    alerts: tinted_alerts(
        primitive::LATTE_BASE,
        AlertHues {
            note: primitive::LATTE_BLUE,
            tip: primitive::LATTE_GREEN,
            important: primitive::LATTE_LAVENDER,
            warning: primitive::LATTE_YELLOW,
            caution: primitive::LATTE_RED,
        },
        primitive::LATTE_TEXT,
        0.20,
    ),
    code_block_bg: primitive::LATTE_MANTLE,
    code_bar_bg: primitive::LATTE_SURFACE0,
    quote_bar: primitive::LATTE_SURFACE1,
    list_marker: primitive::LATTE_SUBTEXT0,
    task_done: primitive::LATTE_GREEN,
    task_border: primitive::LATTE_SURFACE1,
    scrollbar_thumb: primitive::LATTE_SURFACE1,
    chip_bg: primitive::LATTE_MANTLE,
    chip_active_bg: primitive::LATTE_SURFACE0,
};

pub const TOKYO_NIGHT: ModernPalette = ModernPalette {
    bg_canvas: primitive::TOKYO_BG,
    bg_surface: primitive::TOKYO_SURFACE,
    bg_code: primitive::TOKYO_SURFACE_RAISED,
    border_hairline: primitive::TOKYO_BORDER,
    text_primary: primitive::TOKYO_TEXT,
    text_body: primitive::TOKYO_TEXT,
    text_muted: primitive::TOKYO_TEXT_DIM,
    accent_link: primitive::TOKYO_BLUE,
    alerts: tinted_alerts(
        primitive::TOKYO_BG,
        AlertHues {
            note: primitive::TOKYO_BLUE,
            tip: primitive::TOKYO_GREEN,
            important: primitive::TOKYO_PURPLE,
            warning: primitive::TOKYO_YELLOW,
            caution: primitive::TOKYO_RED,
        },
        primitive::TOKYO_TEXT,
        0.25,
    ),
    code_block_bg: primitive::TOKYO_SURFACE,
    code_bar_bg: primitive::TOKYO_SURFACE_RAISED,
    quote_bar: primitive::TOKYO_BORDER,
    list_marker: primitive::TOKYO_TEXT_DIM,
    task_done: primitive::TOKYO_GREEN,
    task_border: primitive::TOKYO_BORDER,
    scrollbar_thumb: primitive::TOKYO_BORDER,
    chip_bg: primitive::TOKYO_SURFACE,
    chip_active_bg: primitive::TOKYO_SURFACE_RAISED,
};

pub const GRUVBOX_DARK: ModernPalette = ModernPalette {
    bg_canvas: primitive::GRUVBOX_BG,
    bg_surface: primitive::GRUVBOX_SURFACE,
    bg_code: primitive::GRUVBOX_SURFACE_RAISED,
    border_hairline: primitive::GRUVBOX_BORDER,
    text_primary: primitive::GRUVBOX_TEXT,
    text_body: primitive::GRUVBOX_TEXT,
    text_muted: primitive::GRUVBOX_TEXT_DIM,
    accent_link: primitive::GRUVBOX_AQUA,
    alerts: tinted_alerts(
        primitive::GRUVBOX_BG,
        AlertHues {
            note: primitive::GRUVBOX_AQUA,
            tip: primitive::GRUVBOX_GREEN,
            important: primitive::GRUVBOX_PURPLE,
            warning: primitive::GRUVBOX_YELLOW,
            caution: primitive::GRUVBOX_RED,
        },
        primitive::GRUVBOX_TEXT,
        0.25,
    ),
    code_block_bg: primitive::GRUVBOX_SURFACE,
    code_bar_bg: primitive::GRUVBOX_SURFACE_RAISED,
    quote_bar: primitive::GRUVBOX_BORDER,
    list_marker: primitive::GRUVBOX_TEXT_DIM,
    task_done: primitive::GRUVBOX_GREEN,
    task_border: primitive::GRUVBOX_BORDER,
    scrollbar_thumb: primitive::GRUVBOX_BORDER,
    chip_bg: primitive::GRUVBOX_SURFACE,
    chip_active_bg: primitive::GRUVBOX_SURFACE_RAISED,
};

pub const NORD: ModernPalette = ModernPalette {
    bg_canvas: primitive::NORD0,
    bg_surface: primitive::NORD1,
    bg_code: primitive::NORD2,
    border_hairline: primitive::NORD3,
    text_primary: primitive::NORD4,
    text_body: primitive::NORD4,
    text_muted: primitive::NORD_TEXT_DIM,
    accent_link: primitive::NORD8,
    alerts: tinted_alerts(
        primitive::NORD0,
        AlertHues {
            note: primitive::NORD8,
            tip: primitive::NORD14,
            important: primitive::NORD15,
            warning: primitive::NORD13,
            caution: primitive::NORD11,
        },
        primitive::NORD4,
        0.25,
    ),
    code_block_bg: primitive::NORD1,
    code_bar_bg: primitive::NORD2,
    quote_bar: primitive::NORD3,
    list_marker: primitive::NORD_TEXT_DIM,
    task_done: primitive::NORD14,
    task_border: primitive::NORD3,
    scrollbar_thumb: primitive::NORD3,
    chip_bg: primitive::NORD1,
    chip_active_bg: primitive::NORD2,
};

pub const DRACULA: ModernPalette = ModernPalette {
    bg_canvas: primitive::DRACULA_BG,
    bg_surface: primitive::DRACULA_SURFACE,
    bg_code: primitive::DRACULA_SURFACE_RAISED,
    border_hairline: primitive::DRACULA_BORDER,
    text_primary: primitive::DRACULA_TEXT,
    text_body: primitive::DRACULA_TEXT,
    text_muted: primitive::DRACULA_TEXT_DIM,
    accent_link: primitive::DRACULA_CYAN,
    alerts: tinted_alerts(
        primitive::DRACULA_BG,
        AlertHues {
            note: primitive::DRACULA_CYAN,
            tip: primitive::DRACULA_GREEN,
            important: primitive::DRACULA_PURPLE,
            warning: primitive::DRACULA_YELLOW,
            caution: primitive::DRACULA_RED,
        },
        primitive::DRACULA_TEXT,
        0.25,
    ),
    code_block_bg: primitive::DRACULA_SURFACE,
    code_bar_bg: primitive::DRACULA_SURFACE_RAISED,
    quote_bar: primitive::DRACULA_BORDER,
    list_marker: primitive::DRACULA_TEXT_DIM,
    task_done: primitive::DRACULA_GREEN,
    task_border: primitive::DRACULA_BORDER,
    scrollbar_thumb: primitive::DRACULA_BORDER,
    chip_bg: primitive::DRACULA_SURFACE,
    chip_active_bg: primitive::DRACULA_SURFACE_RAISED,
};

pub const PROPER_DARK: ModernPalette = ModernPalette {
    bg_canvas: primitive::PROPER_DARK_BG,
    bg_surface: primitive::PROPER_DARK_SURFACE,
    bg_code: primitive::PROPER_DARK_SURFACE_RAISED,
    border_hairline: primitive::PROPER_DARK_BORDER,
    text_primary: primitive::PROPER_DARK_TEXT,
    text_body: primitive::PROPER_DARK_TEXT,
    text_muted: primitive::PROPER_DARK_TEXT_DIM,
    accent_link: primitive::PROPER_DARK_LAVENDER,
    alerts: tinted_alerts(
        primitive::PROPER_DARK_BG,
        AlertHues {
            note: primitive::PROPER_DARK_BLUE,
            tip: primitive::PROPER_DARK_GREEN,
            important: primitive::PROPER_DARK_LAVENDER,
            warning: primitive::PROPER_DARK_AMBER,
            caution: primitive::PROPER_DARK_RED,
        },
        primitive::PROPER_DARK_TEXT,
        0.25,
    ),
    code_block_bg: primitive::PROPER_DARK_SURFACE,
    code_bar_bg: primitive::PROPER_DARK_SURFACE_RAISED,
    quote_bar: mix(
        primitive::PROPER_DARK_TEXT_DIM,
        primitive::PROPER_DARK_BG,
        0.35,
    ),
    list_marker: primitive::PROPER_DARK_TEXT_DIM,
    task_done: primitive::PROPER_DARK_GREEN,
    task_border: mix(
        primitive::PROPER_DARK_TEXT_DIM,
        primitive::PROPER_DARK_BG,
        0.45,
    ),
    scrollbar_thumb: mix(
        primitive::PROPER_DARK_TEXT_DIM,
        primitive::PROPER_DARK_BG,
        0.35,
    ),
    chip_bg: primitive::PROPER_DARK_SURFACE,
    chip_active_bg: primitive::PROPER_DARK_SURFACE_RAISED,
};

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
