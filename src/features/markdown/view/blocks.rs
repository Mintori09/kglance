use crate::features::markdown::view::components::{
    render_alert, render_audio_card, render_code_block, render_footnote_definition,
    render_frontmatter, render_heading, render_horizontal_rule, render_html, render_inline_flow,
    render_inline_image, render_list, render_math_block, render_mermaid, render_paragraph,
    render_quote, render_styled_html, render_svg, render_table, render_video_card,
};
use crate::parsers::markdown::Block;
use crate::ui::types::RenderContext;
use iced::Element;
use kglance_messages::Message;

pub(crate) fn render_block<'a>(
    index: usize,
    block: &'a Block,
    state: &'a crate::core::MarkdownState,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let block_style = state.block_styles.get(&index);

    match block {
        Block::Frontmatter(entries) => render_frontmatter(entries, ctx),
        Block::Heading {
            level,
            content,
            align_center,
        } => render_heading(*level, content, *align_center, block_style, ctx),
        Block::Paragraph(content) => {
            if crate::parsers::markdown::is_standalone_anchor_block(block) {
                iced::widget::Space::new().into()
            } else {
                render_paragraph(content, block_style, ctx)
            }
        }
        Block::CodeBlock { lang, code, .. } => render_code_block(lang, code, ctx),
        Block::Table(table) => render_table(index, table, ctx),
        Block::Mermaid { lines, rendered: _ } => render_mermaid(index, lines, state, ctx),
        Block::Svg { code, rendered: _ } => render_svg(index, code, state, ctx),
        Block::Image {
            path,
            link_url,
            width,
            height,
            alt: _,
        } => render_inline_image(
            path,
            link_url.as_deref(),
            *width,
            *height,
            state,
            ctx.is_epub,
            ctx.palette,
        ),
        Block::InlineFlow {
            items,
            align_center,
        } => render_inline_flow(items, *align_center, state, ctx),
        Block::List {
            ordered,
            start_number,
            items,
        } => render_list(*ordered, *start_number, items, block_style, state, ctx),
        Block::Quote(blocks) => render_quote(blocks, state, ctx),
        Block::Alert { kind, content } => render_alert(*kind, content, state, ctx),
        Block::FootnoteDefinition { label, content } => {
            render_footnote_definition(label, content, state, ctx)
        }
        Block::HorizontalRule => render_horizontal_rule(ctx.palette, ctx.is_epub),
        Block::Html(html) => {
            if crate::parsers::markdown::is_empty_anchor_html(html) {
                iced::widget::Space::new().into()
            } else {
                render_html(html, ctx)
            }
        }
        Block::StyledHtml { text, style } => render_styled_html(text, style, ctx),
        Block::Math(latex) => render_math_block(latex, ctx),
        Block::Audio { src, title } => render_audio_card(index, src, title.as_deref(), ctx),
        Block::Video { src, title, poster } => {
            render_video_card(src, title.as_deref(), poster.as_deref(), ctx)
        }
    }
}

pub(crate) use crate::parsers::markdown::block_margin_with_next;
