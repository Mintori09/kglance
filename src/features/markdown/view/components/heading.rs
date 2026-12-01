use super::style::{STYLE, divider_line_style, heading_layout};
use crate::app::Message;
use crate::features::epub::parser::css::BlockStyle;
use crate::features::markdown::view::components::inline::{
    InlineStyleOptions, render_inlines_with_options,
};
use crate::parsers::markdown::Inline;
use crate::ui::types::RenderContext;
use iced::font::Weight;
use iced::widget::{column, container, text};
use iced::{Element, Length, Padding};

pub(crate) fn render_heading<'a>(
    level: u8,
    content: &'a [Inline],
    style: Option<&BlockStyle>,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let layout = heading_layout(level, ctx.font_size);
    let color = Some(ctx.palette.markdown.heading);
    // Penpot Modern: H1 700, H2-H6 600, line height rising with level.
    let (default_weight, default_line_height) = match (ctx.modern, level) {
        (None, 1 | 2) => (Weight::Bold, 1.25),
        (None, 3) => (Weight::Semibold, 1.25),
        (None, _) => (Weight::Medium, 1.25),
        (Some(_), 1) => (Weight::Bold, 1.25),
        (Some(_), 2) => (Weight::Semibold, 1.30),
        (Some(_), 3) => (Weight::Semibold, 1.35),
        (Some(_), _) => (Weight::Semibold, 1.40),
    };
    let weight = if style.is_some_and(|s| s.is_bold) {
        Some(Weight::Bold)
    } else {
        Some(default_weight)
    };
    let align_x = style
        .map(|s| s.align.to_horizontal_align())
        .unwrap_or(iced::alignment::Horizontal::Left);

    let effective_content = content;

    let (is_italic, is_underline, is_strikethrough) = style
        .map(|s| (s.is_italic, s.is_underline, s.is_strikethrough))
        .unwrap_or((false, false, false));

    let base_style = if is_italic {
        Some(iced::font::Style::Italic)
    } else {
        None
    };

    let color = if ctx.is_epub {
        // Enforce user rule: in EPUB, text colors follow the configured theme, not EPUB CSS
        color
    } else {
        style
            .and_then(|s| s.color)
            .map(|[r, g, b, a]| iced::Color::from_rgba8(r, g, b, a as f32 / 255.0))
            .or(color)
    };

    // Clamp heading line-height to maintain tight typography and prevent excessive vertical spacing on wrapped lines
    let heading_line_height = style
        .and_then(|s| s.line_height)
        .map(|lh| lh.clamp(1.15, 1.35))
        .or(Some(default_line_height));

    let opts = InlineStyleOptions {
        base_weight: weight,
        base_style,
        base_color: color,
        align_x,
        prefix_text: None,
        base_underline: is_underline,
        base_strikethrough: is_strikethrough,
        line_height: heading_line_height,
        font_family: style.and_then(|s| s.font_family.as_deref()),
    };

    let heading_content =
        render_inlines_with_options(effective_content, layout.font_size, opts, ctx);
    let (extra_ml, extra_mr, extra_mt, extra_mb) = match style {
        Some(s) => (
            s.effective_margin_left(),
            s.effective_margin_right(),
            s.effective_margin_top(),
            s.effective_margin_bottom().min(24.0),
        ),
        None => (0.0, 0.0, 0.0, 0.0),
    };

    let heading = container(heading_content)
        .padding(Padding {
            top: layout.padding_top + extra_mt,
            right: extra_mr,
            bottom: layout.padding_bottom + extra_mb,
            left: extra_ml,
        })
        .width(Length::Fill);

    if (level == 1 || level == 2) && ctx.show_heading_divider {
        let palette = ctx.palette;
        let divider = container(text(""))
            .style(move |_: &iced::Theme| divider_line_style(palette))
            .height(STYLE.general.divider_height)
            .width(Length::Fill);
        column![heading, divider]
            .spacing(STYLE.general.section_spacing)
            .into()
    } else {
        heading.into()
    }
}
