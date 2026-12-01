use iced::Color;

use crate::ui::theme::AppTheme;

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
    bg_canvas: hex(0x14161A),
    bg_surface: hex(0x181B20),
    bg_code: hex(0x1F242D),
    border_hairline: hex(0x2A303C),
    text_primary: hex(0xF9FAFB),
    text_body: hex(0xD1D5DB),
    text_muted: hex(0x9CA3AF),
    accent_link: hex(0x60A5FA),
    alerts: ModernAlerts {
        note: alert(0x60A5FA, 0x93C5FD, 0x142038, 0x1E3A6E),
        tip: alert(0x22C55E, 0x86EFAC, 0x11261B, 0x165B33),
        important: alert(0xA78BFA, 0xC4B5FD, 0x1E1833, 0x3B2F63),
        warning: alert(0xF59E0B, 0xFCD34D, 0x291E0E, 0x664315),
        caution: alert(0xEF4444, 0xFCA5A5, 0x2B1416, 0x692328),
    },
    code_block_bg: hex(0x181B22),
    code_bar_bg: hex(0x1F242E),
    quote_bar: hex(0x3B4252),
    list_marker: hex(0x6B7280),
    task_done: TASK_DONE,
    task_border: hex(0x3B4252),
    scrollbar_thumb: hex(0x3A414F),
    chip_bg: hex(0x1F242D),
    chip_active_bg: hex(0x2A303C),
};

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
