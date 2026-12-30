use iced::widget::{button, column, container, row, text};
use iced::{Border, Color, Element, Font, Length, Shadow};

use crate::core::types::EpubState;
use crate::features::epub::view::constants::CHAPTER_LIST_PADDING;
use crate::ui::theme::AppTheme;
use kglance_messages::Message;
use kglance_ui::scroll_pane::scroll_pane;

pub(super) fn build_sidebar_gallery<'a>(
    state: &'a EpubState,
    theme: AppTheme,
    main_font: Font,
) -> Element<'a, Message> {
    let palette = theme.palette().base;
    let mut elements: Vec<Element<'a, Message>> = Vec::new();

    if state.gallery_image_paths.is_empty() {
        return container(
            text("No images found")
                .size(12)
                .font(main_font)
                .color(palette.text_dim),
        )
        .padding(16)
        .center_x(Length::Fill)
        .into();
    }

    let mut current_row: Vec<Element<'a, Message>> = Vec::new();

    for path in &state.gallery_image_paths {
        let path_clone = path.clone();
        let filename = std::path::Path::new(path.as_str())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path.as_str())
            .to_string();

        let thumb: Element<'a, Message> = if let Some(handle) = state
            .markdown_state
            .cached_image_handles
            .get(path.as_str())
            .or_else(|| {
                state
                    .markdown_state
                    .cached_image_handles
                    .get(filename.as_str())
            }) {
            iced::widget::image(handle.clone())
                .width(Length::Fixed(90.0))
                .height(Length::Fixed(90.0))
                .into()
        } else {
            container(text("IMG").size(11).font(main_font).color(palette.text_dim))
                .width(Length::Fixed(90.0))
                .height(Length::Fixed(90.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        };

        let caption = text(filename)
            .size(10)
            .font(main_font)
            .color(palette.text_dim);

        let card_content = column![thumb, caption]
            .spacing(4)
            .align_x(iced::Alignment::Center);

        let btn = button(card_content)
            .on_press(kglance_messages::EpubMsg::OpenImageLightbox(path_clone).into())
            .padding(6)
            .style(move |_, status| {
                let border_color = match status {
                    button::Status::Hovered => Color::from_rgba(0.4, 0.7, 1.0, 0.4),
                    button::Status::Pressed => Color::from_rgba(0.4, 0.7, 1.0, 0.7),
                    _ => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                };
                button::Style {
                    background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.03).into()),
                    border: Border {
                        radius: 6.0.into(),
                        width: 1.0,
                        color: border_color,
                    },
                    shadow: Shadow::default(),
                    text_color: Color::WHITE,
                    snap: false,
                }
            });

        current_row.push(btn.into());

        if current_row.len() == 2 {
            elements.push(row(std::mem::take(&mut current_row)).spacing(8).into());
        }
    }

    if !current_row.is_empty() {
        elements.push(row(current_row).spacing(8).into());
    }

    scroll_pane(
        "gallery_scroll",
        column(elements).spacing(8).padding(CHAPTER_LIST_PADDING),
    )
    .build()
}
