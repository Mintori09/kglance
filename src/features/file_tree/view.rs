use iced::widget::{Space, button, column, container, row, scrollable, svg, text, text_input};
use iced::{Alignment, Border, Color, Element, Length, Padding, Shadow, Theme};

use super::types::{FileTreeNode, FileTreeState};
use crate::app::Message;
use crate::app::messages::FileTreeMsg;
use crate::features::folder::tree::{CHEVRON_DOWN_SVG, CHEVRON_RIGHT_SVG};
use crate::ui::theme::font::{get_main_font, get_main_font_medium};
use crate::ui::theme::tokens::{radius, spacing, typography};
use crate::ui::theme::{AppTheme, default_scrollable, icon_theme};

const HEADER_HEIGHT: f32 = 42.0;
const FOOTER_HEIGHT: f32 = 28.0;
const ROW_HEIGHT: f32 = 30.0;
const ROW_SPACING: f32 = 2.0;
const ROW_STRIDE: f32 = ROW_HEIGHT + ROW_SPACING;
const INDENT_STEP: f32 = 16.0;
const CHEVRON_SIZE: f32 = 12.0;
const ICON_SIZE: f32 = 16.0;
const SCROLLBAR_WIDTH: f32 = 6.0;
const OVERSCAN_ROWS: usize = 8;
const DEFAULT_VIEWPORT_HEIGHT: f32 = 600.0;

const REFRESH_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>"#;
const COLLAPSE_ALL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="7 4 12 9 17 4"/><polyline points="7 20 12 15 17 20"/></svg>"#;

fn compute_virtual_window(
    total: usize,
    scroll_y: f32,
    viewport_height: f32,
) -> (usize, usize, f32, f32) {
    if total == 0 {
        return (0, 0, 0.0, 0.0);
    }
    let effective_height = if viewport_height > 0.0 {
        viewport_height
    } else {
        DEFAULT_VIEWPORT_HEIGHT
    };
    let y = scroll_y.max(0.0);
    let raw_first = (y / ROW_STRIDE).floor() as usize;
    let visible_count = (effective_height / ROW_STRIDE).ceil() as usize + 1;

    let start = raw_first.saturating_sub(OVERSCAN_ROWS).min(total);
    let end = (raw_first + visible_count + OVERSCAN_ROWS).min(total);

    let top_spacer = if start > 0 {
        (start as f32 * ROW_STRIDE - ROW_SPACING).max(0.0)
    } else {
        0.0
    };
    let bottom_spacer = if end < total {
        ((total - end) as f32 * ROW_STRIDE - ROW_SPACING).max(0.0)
    } else {
        0.0
    };

    (start, end, top_spacer, bottom_spacer)
}

pub fn view_file_tree<'a>(
    state: &'a FileTreeState,
    current_file_path: &'a std::path::Path,
    theme: AppTheme,
    font_family: Option<&str>,
) -> Element<'a, Message> {
    let main_font = get_main_font(font_family);
    let medium_font = get_main_font_medium(font_family);
    let palette = theme.palette();

    let header = render_header(state, theme, medium_font);
    let filter_bar = render_filter_bar(state, theme, main_font);

    let query = state.filter_query.trim().to_lowercase();
    let mut visible_nodes = Vec::new();
    collect_visible_nodes(&state.nodes, &query, &mut visible_nodes);

    let total_visible = visible_nodes.len();
    let (start, end, top_spacer, bottom_spacer) =
        compute_virtual_window(total_visible, state.scroll_y, state.viewport_height);

    let mut entries: Vec<Element<'a, Message>> = Vec::with_capacity(end - start + 2);
    if top_spacer > 0.0 {
        entries.push(Space::new().height(top_spacer).into());
    }
    for (node, force_expanded) in &visible_nodes[start..end] {
        entries.push(render_node_row(
            node,
            *force_expanded,
            current_file_path,
            theme,
            main_font,
            medium_font,
        ));
    }
    if bottom_spacer > 0.0 {
        entries.push(Space::new().height(bottom_spacer).into());
    }

    let content_scroll: Element<'a, Message> = if total_visible == 0 {
        let empty_msg = if query.is_empty() {
            "No files in folder"
        } else {
            "No matching files"
        };
        container(
            text(empty_msg)
                .size(typography::BODY)
                .font(main_font)
                .color(palette.base.text_dim),
        )
        .padding(spacing::XL)
        .center_x(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        scrollable(column(entries).spacing(ROW_SPACING).padding(Padding {
            top: 2.0,
            right: 10.0,
            bottom: 8.0,
            left: 6.0,
        }))
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(SCROLLBAR_WIDTH)
                .scroller_width(SCROLLBAR_WIDTH),
        ))
        .style(default_scrollable)
        .on_scroll(|vp| FileTreeMsg::Scrolled(vp).into())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    let footer = render_footer(total_visible, !query.is_empty(), theme, main_font);

    let bg_color = palette.base.bg;
    let border_color = palette.base.border;

    container(column![header, filter_bar, content_scroll, footer])
        .width(Length::Fixed(state.sidebar_width))
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(bg_color.into()),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
            text_color: None,
        })
        .into()
}

fn render_header<'a>(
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

fn render_filter_bar<'a>(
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

fn render_footer<'a>(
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

fn node_matches_filter(node: &FileTreeNode, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if node.name.to_lowercase().contains(query) {
        return true;
    }
    node.is_dir
        && node
            .children
            .as_ref()
            .is_some_and(|children| children.iter().any(|c| node_matches_filter(c, query)))
}

fn collect_visible_nodes<'a>(
    nodes: &'a [FileTreeNode],
    query: &str,
    result: &mut Vec<(&'a FileTreeNode, bool)>,
) {
    for node in nodes {
        if !query.is_empty() && !node_matches_filter(node, query) {
            continue;
        }
        let has_matching_child = !query.is_empty()
            && node.is_dir
            && node
                .children
                .as_ref()
                .is_some_and(|children| children.iter().any(|c| node_matches_filter(c, query)));

        result.push((node, has_matching_child));
        if node.is_dir
            && (node.is_expanded || has_matching_child)
            && let Some(ref children) = node.children
        {
            collect_visible_nodes(children, query, result);
        }
    }
}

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

fn render_node_row<'a>(
    node: &'a FileTreeNode,
    force_expanded: bool,
    current_file_path: &std::path::Path,
    theme: AppTheme,
    font: iced::Font,
    medium_font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let is_active = !node.is_dir && node.path == current_file_path;
    let chevron_color = palette.sidebar.arrow_text;
    let guide_color = palette.base.rule;
    let accent = palette.roles.accent;

    let guides_element = render_indent_guides(node.depth, guide_color);

    let chevron_element: Element<'a, Message> = if node.is_dir {
        let chevron_bytes = if node.is_expanded || force_expanded {
            CHEVRON_DOWN_SVG
        } else {
            CHEVRON_RIGHT_SVG
        };
        svg(svg::Handle::from_memory(chevron_bytes))
            .width(CHEVRON_SIZE)
            .height(CHEVRON_SIZE)
            .style(move |_theme: &Theme, _status| svg::Style {
                color: Some(chevron_color),
            })
            .into()
    } else {
        Space::new().width(Length::Fixed(CHEVRON_SIZE)).into()
    };

    let chevron_box: Element<'a, Message> = container(chevron_element)
        .width(Length::Fixed(INDENT_STEP))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into();

    let tree_prefix = row![guides_element, chevron_box]
        .spacing(0.0)
        .height(Length::Fill)
        .align_y(Alignment::Center);

    let icon_element = render_tree_node_icon(node, force_expanded);

    let accent_bar: Element<'a, Message> = if is_active {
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
    };

    let label_font = if is_active { medium_font } else { font };

    let content = row![
        accent_bar,
        tree_prefix,
        icon_element,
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
    ]
    .spacing(6.0)
    .height(Length::Fill)
    .align_y(Alignment::Center);

    let on_press: Message = if node.is_dir {
        FileTreeMsg::ToggleFolder(node.path.clone()).into()
    } else {
        FileTreeMsg::SelectFile(node.path.clone()).into()
    };

    let hover_bg = palette.sidebar.hover_press;
    let active_bg = palette.sidebar.active_bg;
    let active_text = palette.sidebar.active_text;
    let inactive_text = palette.sidebar.inactive_text;
    let text_primary = palette.base.text;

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
        .style(move |_, status| button::Style {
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
        })
        .into()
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
