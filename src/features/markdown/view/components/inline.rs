use crate::features::markdown::view::components::inline_spans::{
    SpanCtx, inlines_to_spans_with_links,
};
use crate::parsers::markdown::Inline;
use crate::ui::types::RenderContext;
use iced::Element;
use kglance_messages::Message;

#[derive(Clone, Copy)]
pub struct InlineStyleOptions<'a> {
    pub base_weight: Option<iced::font::Weight>,
    pub base_style: Option<iced::font::Style>,
    pub base_color: Option<iced::Color>,
    pub align_x: iced::alignment::Horizontal,
    pub prefix_text: Option<&'a str>,
    pub base_underline: bool,
    pub base_strikethrough: bool,
    pub line_height: Option<f32>,
    pub font_family: Option<&'a str>,
}

impl Default for InlineStyleOptions<'_> {
    fn default() -> Self {
        Self {
            base_weight: None,
            base_style: None,
            base_color: None,
            align_x: iced::alignment::Horizontal::Left,
            prefix_text: None,
            base_underline: false,
            base_strikethrough: false,
            line_height: None,
            font_family: None,
        }
    }
}

pub fn render_inlines_aligned<'a>(
    inlines: &[Inline],
    font_size: f32,
    base_weight: Option<iced::font::Weight>,
    base_color: Option<iced::Color>,
    align_x: iced::alignment::Horizontal,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    render_inlines_aligned_with_prefix(
        inlines,
        font_size,
        base_weight,
        base_color,
        align_x,
        None,
        ctx,
    )
}

pub fn render_inlines_aligned_with_prefix<'a>(
    inlines: &[Inline],
    font_size: f32,
    base_weight: Option<iced::font::Weight>,
    base_color: Option<iced::Color>,
    align_x: iced::alignment::Horizontal,
    prefix_text: Option<&str>,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let opts = InlineStyleOptions {
        base_weight,
        base_style: None,
        base_color,
        align_x,
        prefix_text,
        base_underline: false,
        base_strikethrough: false,
        line_height: None,
        font_family: None,
    };
    render_inlines_with_options(inlines, font_size, opts, ctx)
}

pub fn render_inlines_with_options<'a>(
    inlines: &[Inline],
    font_size: f32,
    opts: InlineStyleOptions<'_>,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let effective_font_family = if ctx.is_epub && ctx.epub_override_book_font {
        ctx.font_family
    } else {
        opts.font_family.or(ctx.font_family)
    };
    let span_ctx = SpanCtx {
        font_family: effective_font_family,
        font_family_mono: ctx.font_family_mono,
        search_query: ctx.search_query,
        active_match: ctx.active_match,
        counter: ctx.counter,
        palette: ctx.palette,
        base_weight: opts.base_weight,
        base_style: opts.base_style,
        base_color: opts.base_color,
        base_underline: opts.base_underline,
        base_strikethrough: opts.base_strikethrough,
        font_size,
        ruby_display_mode: ctx.ruby_display_mode,
        line_break_mode: ctx.line_break_mode,
        footnotes: ctx.footnotes,
    };
    let default_text_color = opts.base_color.unwrap_or(ctx.palette.base.text);
    let (mut spans, links, rubies, tooltips) = inlines_to_spans_with_links(inlines, &span_ctx);

    if let Some(prefix) = opts.prefix_text {
        let prefix_font = iced::Font {
            weight: opts.base_weight.unwrap_or(iced::font::Weight::Normal),
            style: opts.base_style.unwrap_or(iced::font::Style::Normal),
            ..crate::ui::theme::font::get_main_font(span_ctx.font_family)
        };
        spans.insert(
            0,
            iced::widget::text::Span::new(prefix.to_string())
                .font(prefix_font)
                .color(default_text_color)
                .size(iced::Pixels(font_size)),
        );
    }

    let blk = ctx.alloc_block_index();
    crate::features::markdown::view::build_selectable_with_links(
        spans,
        links,
        rubies,
        tooltips,
        font_size,
        blk,
        iced::Length::Fill,
        default_text_color,
        ctx.selection_range,
        ctx.drag_active,
        ctx.theme,
        ctx.result_popup,
        opts.align_x,
        opts.line_height,
    )
    .into()
}

/// Resolves the effective font size for body blocks (paragraphs, lists).
///
/// In EPUB mode, print CSS styles often specify rigid, minor sizing variations
/// (e.g. 10pt = 0.833, 10.5pt = 0.875, 11pt = 0.916, 14px = 0.875, 0.9em = 0.9)
/// that were intended for print paper layout rather than digital reading.
/// If `epub_override_book_font` is enabled or if the scale falls within the near-1.0
/// body band (0.80..=1.15), the size is normalized to `ctx.font_size` so that
/// body paragraphs and list items render consistently without jarring size jumps.
/// Structural font scales (e.g. footnotes/subscripts < 0.80, display callouts > 1.15)
/// are preserved.
#[inline]
pub(crate) fn resolve_body_font_size(font_scale: Option<f32>, ctx: &RenderContext<'_>) -> f32 {
    if let Some(scale) = font_scale {
        if ctx.is_epub && (ctx.epub_override_book_font || (0.80..=1.15).contains(&scale)) {
            ctx.font_size
        } else {
            (ctx.font_size * scale).round()
        }
    } else {
        ctx.font_size
    }
}
