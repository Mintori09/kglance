use iced::widget::{button, container, row, text};
use iced::{Border, Color, Element, Font, Length, Shadow};

use crate::core::types::EpubState;
use crate::features::epub::view::constants::{
    HEADER_SPACING, RESIZE_BUTTON_FONT_SIZE, SIDEBAR_HEADER_PADDING_HORIZONTAL,
    SIDEBAR_HEADER_PADDING_VERTICAL, SIDEBAR_RESIZE_STEP,
};
use crate::ui::theme::color::primitive;
use kglance_messages::Message;

pub(super) fn build_sidebar_header<'a>(
    state: &'a EpubState,
    text_color: Color,
    main_font: Font,
    main_font_bold: Font,
) -> Element<'a, Message> {
    use crate::features::epub::types::EpubSidebarTab;

    let is_toc = state.sidebar_tab == EpubSidebarTab::Toc;
    let is_gallery = state.sidebar_tab == EpubSidebarTab::Gallery;

    let toc_btn =
        button(
            text("Contents")
                .size(11)
                .font(if is_toc { main_font_bold } else { main_font }),
        )
        .on_press(kglance_messages::EpubMsg::SidebarTabChanged(EpubSidebarTab::Toc).into())
        .padding([3, 8])
        .style(move |_, status| {
            let bg = if is_toc {
                Some(Color::from_rgba(1.0, 1.0, 1.0, 0.1).into())
            } else if matches!(status, button::Status::Hovered) {
                Some(Color::from_rgba(1.0, 1.0, 1.0, 0.05).into())
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: if is_toc {
                    text_color
                } else {
                    Color::from_rgba(0.7, 0.75, 0.8, 0.7)
                },
                border: Border {
                    radius: 4.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                shadow: Shadow::default(),
                snap: false,
            }
        });

    let gallery_btn = button(text("Images").size(11).font(if is_gallery {
        main_font_bold
    } else {
        main_font
    }))
    .on_press(kglance_messages::EpubMsg::SidebarTabChanged(EpubSidebarTab::Gallery).into())
    .padding([3, 8])
    .style(move |_, status| {
        let bg = if is_gallery {
            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.1).into())
        } else if matches!(status, button::Status::Hovered) {
            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.05).into())
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if is_gallery {
                text_color
            } else {
                Color::from_rgba(0.7, 0.75, 0.8, 0.7)
            },
            border: Border {
                radius: 4.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: false,
        }
    });

    let current_width = state.sidebar_width;

    container(
        row![
            row![toc_btn, gallery_btn].spacing(4),
            iced::widget::Space::new().width(Length::Fill),
            build_resize_button(
                "−",
                "Decrease sidebar width",
                current_width - SIDEBAR_RESIZE_STEP,
                main_font,
            ),
            build_resize_button(
                "+",
                "Increase sidebar width",
                current_width + SIDEBAR_RESIZE_STEP,
                main_font,
            ),
        ]
        .spacing(HEADER_SPACING)
        .align_y(iced::Alignment::Center)
        .padding([
            SIDEBAR_HEADER_PADDING_VERTICAL,
            SIDEBAR_HEADER_PADDING_HORIZONTAL,
        ]),
    )
    .into()
}

fn build_resize_button<'a>(
    label: &'a str,
    tooltip_label: &'a str,
    new_width: f32,
    main_font: Font,
) -> Element<'a, Message> {
    let btn = button(text(label).size(RESIZE_BUTTON_FONT_SIZE).font(main_font))
        .on_press(kglance_messages::EpubMsg::SidebarResized(new_width).into())
        .padding([1, 4])
        .style(|_, _| button::Style {
            background: None,
            text_color: primitive::SIDEBAR_DARK_ARROW_TEXT,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        });

    iced::widget::tooltip(
        btn,
        text(tooltip_label).size(crate::ui::theme::tokens::typography::CAPTION),
        iced::widget::tooltip::Position::Bottom,
    )
    .style(crate::ui::theme::default_tooltip)
    .into()
}
