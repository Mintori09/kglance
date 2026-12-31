use std::cell::Cell;

use iced::widget::container;
use iced::{Element, Length, Padding};
use kglance_core::config::EpubReadingMode;
use kglance_markdown::parser::BlockLayout;
use kglance_messages::{MarkdownMsg, Message};
use kglance_theme::color::BaseColors;
use kglance_theme::tokens::typography;
use kglance_ui::content_layout::scrollable_content;
use kglance_ui::measured::Measured;
use kglance_ui::render_context::RenderContext;

use crate::types::EpubState;
use crate::view::EpubMarkdownHost;
use crate::view::constants::CONTENT_SPACING;

pub const VIRTUAL_THRESHOLD: usize = 60;

pub(crate) fn build_epub_content<'a>(
    state: &'a EpubState,
    reading_mode: EpubReadingMode,
    ctx: &RenderContext<'_>,
    max_text_width: Option<f32>,
    host: &dyn EpubMarkdownHost,
) -> Element<'a, Message> {
    let chapter_blocks = state.active_blocks(reading_mode);
    if chapter_blocks.is_empty() {
        return container(
            iced::widget::text("No content in this chapter")
                .size(typography::BODY_LG)
                .style(|theme: &iced::Theme| {
                    let base = BaseColors::palette(theme);
                    iced::widget::text::Style {
                        color: Some(base.text_dim),
                    }
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    let offsets = &state.markdown_state.block_y_offsets;
    let use_virtual =
        chapter_blocks.len() > VIRTUAL_THRESHOLD && offsets.len() == chapter_blocks.len();

    let content_padding = CONTENT_SPACING;

    let render_block_item =
        |i: usize, block: &'a kglance_markdown::parser::Block| -> Element<'a, Message> {
            // Reserve a stride of 1000 per top-level block to isolate next_block_index ranges across virtualized blocks.
            const BLOCK_INDEX_STRIDE: usize = 1000;
            let block_cell = Cell::new(i * BLOCK_INDEX_STRIDE);
            let block_ctx = RenderContext {
                next_block_index: &block_cell,
                selection_range: state.markdown_state.selection_range,
                drag_active: state.markdown_state.is_dragging_selection
                    || state.markdown_state.is_mouse_held,
                ..*ctx
            };
            let inner = host.render_block(i, block, &state.markdown_state, &block_ctx);
            let margin_bottom =
                host.block_margin_with_next(block, chapter_blocks.get(i + 1), ctx.font_size);
            let block_widget = container(inner)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: margin_bottom,
                    left: 0.0,
                })
                .width(Length::Fill);
            Measured::new(
                block_widget,
                i,
                state
                    .markdown_state
                    .block_layouts
                    .get(i)
                    .map_or(0.0, BlockLayout::effective_height),
                |block_index, height| {
                    MarkdownMsg::BlockMeasured {
                        block_index,
                        height,
                    }
                    .into()
                },
            )
            .into()
        };

    let elements: Vec<Element<'a, Message>> = if use_virtual {
        let md_state = &state.markdown_state;
        let window = host.render_range(md_state, offsets);
        let (first_visible, last_visible) = (window.start, window.end);

        let padding_v = content_padding * 2.0;
        let blocks_total_height = (md_state.total_content_height - padding_v).max(0.0);

        let top_height = if first_visible > 0 {
            offsets.get(first_visible).copied().unwrap_or(0.0)
        } else {
            0.0
        };

        let bottom_height = if last_visible < chapter_blocks.len() {
            let last_offset = offsets
                .get(last_visible)
                .copied()
                .unwrap_or(blocks_total_height);
            (blocks_total_height - last_offset).max(0.0)
        } else {
            0.0
        };

        let visible_count = last_visible.saturating_sub(first_visible);
        let mut els: Vec<Element<'a, Message>> = Vec::with_capacity(visible_count + 2);

        els.push(
            iced::widget::Space::new()
                .width(Length::Fill)
                .height(top_height)
                .into(),
        );

        for (i, block) in chapter_blocks
            .iter()
            .enumerate()
            .skip(first_visible)
            .take(visible_count)
        {
            els.push(render_block_item(i, block));
        }

        els.push(
            iced::widget::Space::new()
                .width(Length::Fill)
                .height(bottom_height)
                .into(),
        );

        els
    } else {
        chapter_blocks
            .iter()
            .enumerate()
            .map(|(i, block)| render_block_item(i, block))
            .collect()
    };

    scrollable_content(elements, max_text_width, content_padding, "content_scroll")
        .filter_wheel(true)
        .on_wheel(|delta| MarkdownMsg::SmoothWheelScrolled(delta).into())
        .on_scroll(|v| {
            MarkdownMsg::Scrolled {
                y: v.absolute_offset().y,
                viewport_height: v.bounds().height,
                content_height: v.content_bounds().height,
            }
            .into()
        })
        .build()
}
