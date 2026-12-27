use iced::widget::{button, container, row, svg, text, text_input};
use iced::{Alignment, Border, Color, Element, Length, Padding, Shadow, Theme};

use super::types::FileTreeState;
use crate::ui::theme::tokens::{radius, spacing, typography};
use crate::ui::theme::{AppTheme, icon_theme};
use kglance_messages::FileTreeMsg;
use kglance_messages::Message;

const HEADER_HEIGHT: f32 = 42.0;
const FOOTER_HEIGHT: f32 = 28.0;
const ICON_SIZE: f32 = 16.0;

const REFRESH_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>"#;
const COLLAPSE_ALL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="7 4 12 9 17 4"/><polyline points="7 20 12 15 17 20"/></svg>"#;

pub(super) fn render_header<'a>(
    state: &'a FileTreeState,
    theme: AppTheme,
    medium_font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let text_dim = palette.base.text_dim;
    let text_primary = palette.base.text;
    let hover_bg = palette.sidebar.hover_press;
    let rule_color = palette.base.rule;

    let root_icon: Element<'a, Message> = if let Some(svg_handle) =
        icon_theme::get_icon_handle("folder")
            .or_else(|| icon_theme::get_icon_handle("inode-directory"))
    {
        svg(svg_handle).width(ICON_SIZE).height(ICON_SIZE).into()
    } else {
        text("•").size(13).font(medium_font).into()
    };

    let root_label = row![
        root_icon,
        container(
            text(&state.root_name)
                .size(typography::TITLE_SM)
                .font(medium_font)
                .line_height(1.2)
                .color(text_primary)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .clip(true),
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let refresh_btn = header_icon_button(
        REFRESH_SVG,
        FileTreeMsg::Refresh.into(),
        text_dim,
        text_primary,
        hover_bg,
    );

    let collapse_btn = header_icon_button(
        COLLAPSE_ALL_SVG,
        FileTreeMsg::CollapseAll.into(),
        text_dim,
        text_primary,
        hover_bg,
    );

    container(
        row![root_label, refresh_btn, collapse_btn]
            .spacing(spacing::XXS)
            .align_y(Alignment::Center),
    )
    .height(Length::Fixed(HEADER_HEIGHT))
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 12.0,
    })
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        border: Border {
            color: rule_color,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn header_icon_button<'a>(
    svg_bytes: &'static [u8],
    on_press: Message,
    text_dim: Color,
    text_primary: Color,
    hover_bg: Color,
) -> Element<'a, Message> {
    button(
        container(
            svg(svg::Handle::from_memory(svg_bytes))
                .width(15.0)
                .height(15.0)
                .style(move |_theme: &Theme, _status| svg::Style {
                    color: Some(text_dim),
                }),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .on_press(on_press)
    .width(Length::Fixed(28.0))
    .height(Length::Fixed(28.0))
    .style(move |_, status| button::Style {
        background: match status {
            button::Status::Hovered | button::Status::Pressed => Some(hover_bg.into()),
            _ => None,
        },
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => text_primary,
            _ => text_dim,
        },
        border: Border {
            radius: radius::MD.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    })
    .into()
}

pub(super) fn render_filter_bar<'a>(
    state: &'a FileTreeState,
    theme: AppTheme,
    font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let surface = palette.base.surface;
    let border_color = palette.base.border;
    let accent = palette.roles.accent;
    let text_color = palette.base.text;
    let text_dim = palette.base.text_dim;

    let input = text_input("Filter files...", &state.filter_query)
        .on_input(|q| FileTreeMsg::FilterChanged(q).into())
        .size(typography::BODY)
        .font(font)
        .padding(Padding {
            top: 6.0,
            right: 10.0,
            bottom: 6.0,
            left: 10.0,
        })
        .style(move |_, status| text_input::Style {
            background: surface.into(),
            border: Border {
                color: match status {
                    text_input::Status::Focused { .. } => accent,
                    _ => border_color,
                },
                width: 1.0,
                radius: radius::MD.into(),
            },
            icon: text_dim,
            placeholder: text_dim,
            value: text_color,
            selection: accent,
        });

    container(input)
        .padding(Padding {
            top: 8.0,
            right: 10.0,
            bottom: 6.0,
            left: 10.0,
        })
        .into()
}

pub(super) fn render_footer<'a>(
    count: usize,
    is_filtering: bool,
    theme: AppTheme,
    font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let text_dim = palette.base.text_dim;
    let rule_color = palette.base.rule;

    let count_label = if is_filtering {
        format!("{count} matches")
    } else {
        format!("{count} items")
    };

    container(
        row![
            text(count_label)
                .size(typography::CAPTION)
                .font(font)
                .color(text_dim),
        ]
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(FOOTER_HEIGHT))
    .padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 12.0,
    })
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        border: Border {
            color: rule_color,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}
