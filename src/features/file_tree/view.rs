use iced::widget::{Space, column, container, scrollable, text};
use iced::{Border, Element, Length, Padding, Shadow};

use super::types::{FileTreeNode, FileTreeState};
use super::view_chrome::{render_filter_bar, render_footer, render_header};
use super::view_row::render_node_row;
use crate::ui::theme::font::{get_main_font, get_main_font_medium};
use crate::ui::theme::tokens::{spacing, typography};
use crate::ui::theme::{AppTheme, default_scrollable};
use kglance_messages::FileTreeMsg;
use kglance_messages::Message;

const ROW_HEIGHT: f32 = 30.0;
const ROW_SPACING: f32 = 2.0;
const ROW_STRIDE: f32 = ROW_HEIGHT + ROW_SPACING;
const SCROLLBAR_WIDTH: f32 = 6.0;
const OVERSCAN_ROWS: usize = 8;
const DEFAULT_VIEWPORT_HEIGHT: f32 = 600.0;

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

    let has_dir: bool = visible_nodes.iter().any(|(node, _)| node.is_dir);

    for (node, force_expanded) in &visible_nodes[start..end] {
        entries.push(render_node_row(
            node,
            *force_expanded,
            current_file_path,
            theme,
            main_font,
            medium_font,
            has_dir,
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
