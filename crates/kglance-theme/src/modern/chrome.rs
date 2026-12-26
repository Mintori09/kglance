//! Widget styles for the Modern window chrome: status bar, its chips, and the
//! document scrollbar (Penpot: Kglance Modern Reader).

use iced::widget::{button, container, scrollable};
use iced::{Border, Color, Shadow};

use super::ModernPalette;
use crate::tokens::radius;

pub const STATUSBAR_HEIGHT: f32 = 28.0;
pub const STATUSBAR_PADDING_X: f32 = 14.0;
pub const STATUS_TEXT_SIZE: f32 = 11.5;
pub const TITLEBAR_HEIGHT: f32 = 36.0;
pub const TITLEBAR_PADDING_LEFT: f32 = 12.0;
pub const TITLEBAR_PADDING_RIGHT: f32 = 6.0;
pub const TITLEBAR_TEXT_SIZE: f32 = 12.5;
pub const CLOSE_HOVER_COLOR: Color = Color::from_rgb8(229, 83, 75);
pub const SCROLLBAR_WIDTH: f32 = 5.0;
pub const SCROLLBAR_MARGIN: f32 = 3.0;

pub fn status_bar_style(m: &ModernPalette) -> container::Style {
    container::Style {
        background: Some(m.bg_surface.into()),
        text_color: Some(m.text_muted),
        ..Default::default()
    }
}

pub fn title_bar_style(m: &ModernPalette) -> container::Style {
    container::Style {
        background: Some(m.bg_surface.into()),
        text_color: Some(m.text_primary),
        ..Default::default()
    }
}

pub fn window_btn_style(m: &ModernPalette, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = if hovered {
        Some(m.chip_active_bg.into())
    } else {
        None
    };
    button::Style {
        background,
        text_color: m.text_primary,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius::SM.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn close_btn_style(m: &ModernPalette, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: if hovered {
            Some(
                Color {
                    a: 0.16,
                    ..CLOSE_HOVER_COLOR
                }
                .into(),
            )
        } else {
            None
        },
        text_color: if hovered {
            CLOSE_HOVER_COLOR
        } else {
            m.text_primary
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius::SM.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn divider_style(m: &ModernPalette) -> container::Style {
    container::Style {
        background: Some(m.border_hairline.into()),
        ..Default::default()
    }
}

pub fn chip_button_style(m: &ModernPalette, status: button::Status, active: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = if active || hovered {
        m.chip_active_bg
    } else {
        m.chip_bg
    };
    button::Style {
        background: Some(background.into()),
        text_color: if active { m.text_primary } else { m.text_muted },
        border: Border {
            color: m.border_hairline,
            width: 1.0,
            radius: radius::SM.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn scrollable_style(m: &ModernPalette, status: scrollable::Status) -> scrollable::Style {
    let thumb = match status {
        scrollable::Status::Dragged { .. } => m.text_muted,
        scrollable::Status::Hovered { .. } => Color {
            a: 0.8,
            ..m.text_muted
        },
        scrollable::Status::Active { .. } => m.scrollbar_thumb,
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: thumb.into(),
            border: Border {
                radius: (SCROLLBAR_WIDTH / 2.0).into(),
                ..Default::default()
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: m.bg_surface.into(),
            border: Border {
                radius: radius::SM.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            icon: m.text_muted,
        },
    }
}
