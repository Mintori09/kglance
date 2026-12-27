use iced::widget::{Space, button, container, row, svg, text};
use iced::{Alignment, Border, Color, Element, Length, Padding, Shadow, Theme};

use super::types::FileTreeNode;
use crate::features::folder::tree::{CHEVRON_DOWN_SVG, CHEVRON_RIGHT_SVG};
use crate::ui::theme::tokens::{radius, typography};
use crate::ui::theme::{AppTheme, icon_theme};
use kglance_messages::FileTreeMsg;
use kglance_messages::Message;

const ROW_HEIGHT: f32 = 30.0;
const INDENT_STEP: f32 = 16.0;
const CHEVRON_SIZE: f32 = 12.0;
const ICON_SIZE: f32 = 16.0;

fn render_indent_guides<'a>(depth: usize, guide_color: Color) -> Element<'a, Message> {
    if depth == 0 {
        return Space::new().width(Length::Fixed(0.0)).into();
    }
    let mut guides = Vec::with_capacity(depth);
    for _ in 0..depth {
        let line = container(Space::new().width(1.0).height(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(guide_color.into()),
                ..Default::default()
            }
        });
        guides.push(
            container(line)
                .width(Length::Fixed(INDENT_STEP))
                .height(Length::Fill)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: (INDENT_STEP - 1.0) / 2.0,
                })
                .into(),
        );
    }
    row(guides)
        .height(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}

pub(super) fn render_node_row<'a>(
    node: &'a FileTreeNode,
    force_expanded: bool,
    current_file_path: &std::path::Path,
    theme: AppTheme,
    font: iced::Font,
    medium_font: iced::Font,
    has_dir: bool,
) -> Element<'a, Message> {
    let is_active = !node.is_dir && node.path == current_file_path;
    let (guide_color, chevron_color, accent) = {
        let palette = theme.palette();
        (
            palette.base.rule,
            palette.sidebar.arrow_text,
            palette.roles.accent,
        )
    };

    let show_chevron = node.is_dir || has_dir;
    let show_prefix = node.depth > 0 || show_chevron;

    let tree_prefix = show_prefix.then(|| {
        row![render_indent_guides(node.depth, guide_color)]
            .push(show_chevron.then(|| render_chevron(node, force_expanded, chevron_color)))
            .spacing(0.0)
            .height(Length::Fill)
            .align_y(Alignment::Center)
    });

    let accent_bar = render_accent_bar(is_active, accent);
    let icon_element = render_tree_node_icon(node, force_expanded);
    let label_font = if is_active { medium_font } else { font };

    let content = row![accent_bar]
        .push(tree_prefix)
        .push(icon_element)
        .push(
            container(
                text(&node.name)
                    .size(typography::BODY_MD)
                    .font(label_font)
                    .line_height(1.2)
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .clip(true),
        )
        .spacing(6.0)
        .height(Length::Fill)
        .align_y(Alignment::Center);

    let on_press: Message = if node.is_dir {
        FileTreeMsg::ToggleFolder(node.path.clone()).into()
    } else {
        FileTreeMsg::SelectFile(node.path.clone()).into()
    };

    button(content)
        .on_press(on_press)
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 4.0,
        })
        .width(Length::Fill)
        .height(Length::Fixed(ROW_HEIGHT))
        .style(row_button_style(theme, is_active))
        .into()
}

fn render_chevron<'a>(
    node: &'a FileTreeNode,
    force_expanded: bool,
    color: iced::Color,
) -> Element<'a, Message> {
    let chevron_element: Element<'a, Message> = if node.is_dir {
        let chevron_bytes = if node.is_expanded || force_expanded {
            CHEVRON_DOWN_SVG
        } else {
            CHEVRON_RIGHT_SVG
        };
        svg(svg::Handle::from_memory(chevron_bytes))
            .width(CHEVRON_SIZE)
            .height(CHEVRON_SIZE)
            .style(move |_theme: &Theme, _status| svg::Style { color: Some(color) })
            .into()
    } else {
        Space::new().width(Length::Fixed(CHEVRON_SIZE)).into()
    };

    container(chevron_element)
        .width(Length::Fixed(INDENT_STEP))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

fn render_accent_bar<'a>(is_active: bool, accent: iced::Color) -> Element<'a, Message> {
    if is_active {
        container(Space::new().width(3.0).height(16.0))
            .style(move |_| container::Style {
                background: Some(accent.into()),
                border: Border {
                    radius: radius::XS.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    } else {
        Space::new().width(3.0).into()
    }
}

fn row_button_style(
    theme: AppTheme,
    is_active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let palette = theme.palette();
    let hover_bg = palette.sidebar.hover_press;
    let active_bg = palette.sidebar.active_bg;
    let active_text = palette.sidebar.active_text;
    let inactive_text = palette.sidebar.inactive_text;
    let text_primary = palette.base.text;

    move |_, status| button::Style {
        background: match status {
            button::Status::Hovered | button::Status::Pressed => Some(hover_bg.into()),
            _ if is_active => Some(active_bg.into()),
            _ => None,
        },
        text_color: if is_active {
            active_text
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => text_primary,
                _ => inactive_text,
            }
        },
        border: Border {
            radius: radius::MD.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

fn render_tree_node_icon<'a>(node: &FileTreeNode, force_expanded: bool) -> Element<'a, Message> {
    let icon_name = if node.is_dir {
        if node.is_expanded || force_expanded {
            "folder-open"
        } else {
            "folder"
        }
    } else {
        icon_theme::icon_for_entry(&node.name, false)
    };

    if let Some(svg_handle) = icon_theme::get_icon_handle(icon_name).or_else(|| {
        if node.is_dir {
            icon_theme::get_icon_handle("inode-directory")
                .or_else(|| icon_theme::get_icon_handle("folder"))
        } else {
            icon_theme::get_icon_handle("text-x-generic")
                .or_else(|| icon_theme::get_icon_handle("application-x-generic"))
        }
    }) {
        svg(svg_handle).width(ICON_SIZE).height(ICON_SIZE).into()
    } else {
        let fallback = if node.is_dir { "•" } else { "·" };
        text(fallback).size(13).into()
    }
}
