use super::mermaid::{DiagramCardParams, diagram_card};
use super::style::STYLE;
use crate::ui::theme::font::get_code_font;
use crate::ui::theme::scale_size;
use crate::ui::types::RenderContext;
use iced::widget::{container, text};
use iced::{Element, Length};
use kglance_messages::Message;

pub(crate) fn render_svg<'a>(
    index: usize,
    code: &'a str,
    state: &'a crate::core::MarkdownState,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let _fence_open = ctx.alloc_block_index();
    let _code_idx = ctx.alloc_block_index();
    let _fence_close = ctx.alloc_block_index();

    let handle = state.cached_svg_handles.get(&index);
    let show_source = state.diagram_source_blocks.contains(&index);
    let code_font = get_code_font(ctx.font_family_mono);

    let source_body: Element<'a, Message> = container(
        text(code)
            .font(code_font)
            .size(scale_size(STYLE.code.line_font_size, ctx.font_size)),
    )
    .padding(STYLE.code.padding)
    .width(Length::Fill)
    .into();

    diagram_card(
        DiagramCardParams {
            index,
            label: "SVG",
            lightbox_id: format!("svg:{index}"),
            lightbox_tooltip: "Open SVG in lightbox",
            copy_content: code.to_string(),
            handle,
            show_source,
            source_body,
        },
        ctx,
    )
}
