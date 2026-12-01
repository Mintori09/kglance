//! Container styles for the Modern interface style (Penpot: Markdown Components).

use crate::ui::theme::modern::ModernPalette;
use crate::ui::theme::modern::palette::AlertTone;
use crate::ui::theme::tokens::radius;
use iced::widget::container;
use iced::{Border, Color};

/// Corner radius of callouts and code blocks (`radius.callout`).
pub(super) const CARD_RADIUS: f32 = radius::LG;
/// Corner radius of task checkboxes (Penpot: 4.5).
pub(super) const TASK_RADIUS: f32 = 4.5;
pub(super) const ACCENT_BAR_WIDTH: f32 = 3.0;
/// Card padding that keeps children inside the 1px border.
pub(super) const CARD_INSET: f32 = 1.0;
/// Vertical inset of the callout accent bar so it clears the rounded corners.
pub(super) const ACCENT_BAR_INSET: f32 = 6.0;

fn card(bg: Color, border: Color) -> container::Style {
    container::Style {
        background: Some(bg.into()),
        border: Border {
            color: border,
            width: 1.0,
            radius: CARD_RADIUS.into(),
        },
        ..Default::default()
    }
}

pub(super) fn alert_card_style(tone: AlertTone) -> container::Style {
    card(tone.bg, tone.border)
}

pub(super) fn code_card_style(m: &ModernPalette) -> container::Style {
    card(m.code_block_bg, m.border_hairline)
}

pub(super) fn code_bar_style(m: &ModernPalette) -> container::Style {
    container::Style {
        background: Some(m.code_bar_bg.into()),
        text_color: Some(m.text_muted),
        border: Border {
            radius: iced::border::Radius {
                top_left: CARD_RADIUS - CARD_INSET,
                top_right: CARD_RADIUS - CARD_INSET,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn fill_style(color: Color) -> container::Style {
    container::Style {
        background: Some(color.into()),
        ..Default::default()
    }
}
