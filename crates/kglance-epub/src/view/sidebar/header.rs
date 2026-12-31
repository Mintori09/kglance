use iced::widget::{button, container, row, text};
use iced::{Border, Color, Element, Font, Length, Shadow};
use kglance_messages::Message;
use kglance_theme::color::primitive;

use crate::types::{EpubSidebarTab, EpubState};
use crate::view::constants::{
    HEADER_SPACING, RESIZE_BUTTON_FONT_SIZE, SIDEBAR_HEADER_PADDING_HORIZONTAL,
    SIDEBAR_HEADER_PADDING_VERTICAL, SIDEBAR_RESIZE_STEP,
};

pub(super) fn build_sidebar_header<'a>(
    state: &'a EpubState,
    text_color: Color,
    main_font: Font,
    main_font_bold: Font,
) -> Element<'a, Message> {
    let toc_btn = build_tab_button(
        "Contents",
        EpubSidebarTab::Toc,
        state.sidebar_tab == EpubSidebarTab::Toc,
        text_color,
        main_font,
        main_font_bold,
    );
    let gallery_btn = build_tab_button(
        "Images",
        EpubSidebarTab::Gallery,
        state.sidebar_tab == EpubSidebarTab::Gallery,
        text_color,
        main_font,
        main_font_bold,
    );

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

fn build_tab_button<'a>(
    label: &'a str,
    tab: EpubSidebarTab,
    is_active: bool,
    text_color: Color,
    main_font: Font,
    main_font_bold: Font,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(11)
            .font(if is_active { main_font_bold } else { main_font }),
    )
    .on_press(kglance_messages::EpubMsg::SidebarTabChanged(tab).into())
    .padding([3, 8])
    .style(move |_, status| {
        let bg = if is_active {
            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.1).into())
        } else if matches!(status, button::Status::Hovered) {
            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.05).into())
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if is_active {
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
    })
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
        text(tooltip_label).size(kglance_theme::tokens::typography::CAPTION),
        iced::widget::tooltip::Position::Bottom,
    )
    .style(kglance_theme::default_tooltip)
    .into()
}
