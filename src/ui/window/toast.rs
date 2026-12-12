//! Toast notifications stacked above the status bar.

use iced::{
    Alignment, Element, Font, Length, Padding,
    widget::{Space, button, column, container, row, text},
};

use crate::app::Message;
use crate::core::KglanceState;
use crate::core::types::{ToastAction, ToastInfo};
use crate::ui::theme::AppTheme;
use crate::ui::theme::color::primitive::OVERLAY_SHADOW;
use crate::ui::theme::tokens::{elevation, spacing, typography};

const PROGRESSBAR_HEIGHT: f32 = 2.5;
const PROGRESS_PORTIONS: u16 = 1000;

pub(super) fn toasts<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    if state.toasts.is_empty() {
        return container(text("")).padding(0).into();
    }

    let font = crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());

    column(state.toasts.iter().map(|toast| toast_item(toast, font)))
        .spacing(spacing::S)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 40.0,
            left: 0.0,
        })
        .width(Length::Shrink)
        .into()
}

fn toast_item<'a>(toast: &'a ToastInfo, font: Font) -> Element<'a, Message> {
    container(column![toast_header(toast, font), toast_progress(toast)].width(Length::Shrink))
        .padding([0, 5])
        .style(toast_pill_style)
        .into()
}

fn toast_progress<'a>(toast: &ToastInfo) -> Element<'a, Message> {
    let (fill_portion, empty_portion) = progress_portions(toast);

    container(progress_bar(fill_portion, empty_portion))
        .width(Length::Fill)
        .clip(true)
        .style(|_theme: &iced::Theme| iced::widget::container::Style {
            border: iced::Border {
                radius: iced::border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_left: 9.0,
                    bottom_right: 9.0,
                },
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

fn toast_header<'a>(toast: &'a ToastInfo, font: Font) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = vec![toast_message(toast, font)];

    if let Some(action) = &toast.action {
        items.push(undo_button(action, font));
    }

    items.push(close_button(toast.id, font));

    container(row(items).spacing(spacing::XS).align_y(Alignment::Center))
        .padding(Padding {
            top: 4.0,
            right: 6.0,
            bottom: 3.0,
            left: 10.0,
        })
        .into()
}

fn toast_message<'a>(toast: &'a ToastInfo, font: Font) -> Element<'a, Message> {
    text(&toast.message)
        .size(typography::BODY_MD)
        .font(font)
        .into()
}

fn undo_button<'a>(action: &ToastAction, font: Font) -> Element<'a, Message> {
    button(
        row![
            text("Undo").size(typography::BODY_LG).font(font),
            kbd_badge(font),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .on_press(Message::Trash(
        crate::app::messages::TrashMsg::ToastActionClicked(action.clone()),
    ))
    .style(undo_button_style)
    .padding([4, 8])
    .into()
}

fn kbd_badge<'a>(font: Font) -> Element<'a, Message> {
    container(text("Ctrl+Z").size(11).font(font))
        .padding([1, 5])
        .style(|theme: &iced::Theme| {
            let accent = theme.palette().primary;
            iced::widget::container::Style {
                background: Some(accent.scale_alpha(0.15).into()),
                text_color: Some(accent),
                border: iced::Border {
                    radius: 4.0.into(),
                    width: 1.0,
                    color: accent.scale_alpha(0.3),
                },
                ..Default::default()
            }
        })
        .into()
}

fn close_button<'a>(toast_id: u64, font: Font) -> Element<'a, Message> {
    button(text("×").size(15).font(font))
        .on_press(crate::app::messages::SystemMsg::ToastDismissed(toast_id).into())
        .style(close_button_style)
        .padding([1, 4])
        .into()
}

fn progress_portions(toast: &ToastInfo) -> (u16, u16) {
    let total_secs = toast.duration.as_secs_f32();
    let remaining = if total_secs > 0.0 {
        (1.0 - toast.created_at.elapsed().as_secs_f32() / total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let fill_portion = (remaining * f32::from(PROGRESS_PORTIONS)).round() as u16;
    let empty_portion = PROGRESS_PORTIONS.saturating_sub(fill_portion);

    (fill_portion, empty_portion)
}

fn progress_bar<'a, Message: 'a>(fill_portion: u16, empty_portion: u16) -> Element<'a, Message> {
    let bottom_radius = |left: f32, right: f32| iced::border::Radius {
        top_left: 0.0,
        top_right: 0.0,
        bottom_left: left,
        bottom_right: right,
    };

    let active_seg = |width: Length, r_left: f32, r_right: f32| {
        container(Space::new().width(Length::Fill).height(PROGRESSBAR_HEIGHT))
            .width(width)
            .style(move |theme: &iced::Theme| iced::widget::container::Style {
                background: Some(theme.palette().primary.into()),
                border: iced::Border {
                    radius: bottom_radius(r_left, r_right),
                    ..Default::default()
                },
                ..Default::default()
            })
    };

    let empty_seg = |width: Length, r_left: f32, r_right: f32| {
        container(Space::new().width(Length::Fill).height(PROGRESSBAR_HEIGHT))
            .width(width)
            .style(move |theme: &iced::Theme| iced::widget::container::Style {
                background: Some(theme.palette().primary.scale_alpha(0.15).into()),
                border: iced::Border {
                    radius: bottom_radius(r_left, r_right),
                    ..Default::default()
                },
                ..Default::default()
            })
    };

    if fill_portion == 0 {
        empty_seg(Length::Fill, 9.0, 9.0).into()
    } else if empty_portion == 0 {
        active_seg(Length::Fill, 9.0, 9.0).into()
    } else {
        row![
            active_seg(Length::FillPortion(fill_portion), 9.0, 0.0),
            empty_seg(Length::FillPortion(empty_portion), 0.0, 9.0),
        ]
        .width(Length::Fill)
        .into()
    }
}

fn toast_pill_style(theme: &iced::Theme) -> iced::widget::container::Style {
    let palette = AppTheme::from(theme).palette().base;

    iced::widget::container::Style {
        background: Some(palette.surface_raised.into()),
        text_color: Some(palette.text),
        border: iced::Border {
            radius: 10.0.into(),
            width: 1.0,
            color: palette.border,
        },
        shadow: elevation::floating_pill(OVERLAY_SHADOW),
        ..Default::default()
    }
}

fn undo_button_style(
    theme: &iced::Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    let accent = theme.palette().primary;
    let background = match status {
        iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed => {
            accent.scale_alpha(0.15)
        }
        iced::widget::button::Status::Active | iced::widget::button::Status::Disabled => {
            iced::Color::TRANSPARENT
        }
    };

    iced::widget::button::Style {
        background: Some(background.into()),
        text_color: accent,
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn close_button_style(
    theme: &iced::Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    let palette = AppTheme::from(theme).palette().base;
    let (background, text_color) = match status {
        iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed => {
            (palette.text.scale_alpha(0.08), palette.text)
        }
        iced::widget::button::Status::Active | iced::widget::button::Status::Disabled => {
            (iced::Color::TRANSPARENT, palette.text.scale_alpha(0.65))
        }
    };

    iced::widget::button::Style {
        background: Some(background.into()),
        text_color,
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "toast_tests.rs"]
mod tests;
