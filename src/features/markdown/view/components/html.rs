use crate::features::common::parser::css::{ComputedStyle, Display, TextAlign};
use crate::features::markdown::view::build_selectable;
use crate::features::markdown::view::components::style::STYLE;
use crate::parsers::markdown::is_empty_anchor_html;
use crate::ui::types::RenderContext;
use iced::alignment::Horizontal;
use iced::font::{Style as FontStyle, Weight};
use iced::widget::container;
use iced::{Border, Color, Element, Font, Length, Padding};
use kglance_messages::Message;

pub(crate) fn render_html<'a>(html: &'a str, ctx: &RenderContext<'_>) -> Element<'a, Message> {
    let trimmed = html.trim();

    if is_empty_anchor_html(trimmed) || (trimmed.starts_with("<!--") && trimmed.ends_with("-->")) {
        return iced::widget::Space::new().into();
    }

    let default_text_color = ctx.palette.base.text;
    let span = iced::widget::text::Span::new(html.to_string()).color(default_text_color);
    let blk = ctx.alloc_block_index();
    let selectable = build_selectable(
        vec![span],
        ctx.font_size,
        blk,
        Length::Fill,
        default_text_color,
        ctx.selection_range,
        ctx.drag_active,
        ctx.result_popup,
    );
    container(selectable)
        .padding(STYLE.paragraph.padding)
        .width(Length::Fill)
        .into()
}

pub(crate) fn render_styled_html<'a>(
    text: &'a str,
    computed: &'a ComputedStyle,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    if computed.display == Display::None || computed.is_hidden {
        return iced::widget::Space::new().into();
    }

    let text_color = computed
        .color
        .map(|[r, g, b, a]| Color::from_rgba8(r, g, b, a as f32 / 255.0))
        .unwrap_or(ctx.palette.base.text);

    let mut span = iced::widget::text::Span::new(text.to_string()).color(text_color);
    if computed.is_bold || computed.is_italic {
        span = span.font(Font {
            weight: if computed.is_bold {
                Weight::Bold
            } else {
                Weight::Normal
            },
            style: if computed.is_italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
            ..Font::DEFAULT
        });
    }
    if computed.is_underline {
        span = span.underline(true);
    }
    if computed.is_strikethrough {
        span = span.strikethrough(true);
    }

    let font_size = computed
        .font_scale
        .map(|s| (ctx.font_size * s).max(8.0))
        .unwrap_or(ctx.font_size);

    let blk = ctx.alloc_block_index();
    let selectable = build_selectable(
        vec![span],
        font_size,
        blk,
        Length::Fill,
        text_color,
        ctx.selection_range,
        ctx.drag_active,
        ctx.result_popup,
    )
    .align_x(match computed.align {
        TextAlign::Left | TextAlign::Justify => Horizontal::Left,
        TextAlign::Center => Horizontal::Center,
        TextAlign::Right => Horizontal::Right,
    })
    .line_height(computed.line_height);

    let default_v = STYLE.paragraph.padding[0] as f32;
    let default_h = STYLE.paragraph.padding[1] as f32;
    let padding = Padding {
        top: computed.padding.top.unwrap_or(default_v),
        right: computed.padding.right.unwrap_or(default_h),
        bottom: computed.padding.bottom.unwrap_or(default_v),
        left: computed.padding.left.unwrap_or(default_h),
    };

    let bg_color = computed
        .background_color
        .map(|[r, g, b, a]| Color::from_rgba8(r, g, b, a as f32 / 255.0));
    let border_width = computed.border.width.unwrap_or(0.0);
    let border_color = computed
        .border
        .color
        .map(|[r, g, b, a]| Color::from_rgba8(r, g, b, a as f32 / 255.0))
        .unwrap_or(Color::TRANSPARENT);
    let border_radius = computed.border.radius.unwrap_or(0.0);

    let align_x = match computed.align {
        TextAlign::Left | TextAlign::Justify => Horizontal::Left,
        TextAlign::Center => Horizontal::Center,
        TextAlign::Right => Horizontal::Right,
    };

    let inner = container(selectable)
        .padding(padding)
        .width(Length::Fill)
        .align_x(align_x)
        .style(move |_| container::Style {
            background: bg_color.map(Into::into),
            border: Border {
                color: border_color,
                width: border_width,
                radius: border_radius.into(),
            },
            ..Default::default()
        });

    let margin = Padding {
        top: computed.margin.top.unwrap_or(0.0).max(0.0),
        right: computed.margin.right.unwrap_or(0.0).max(0.0),
        bottom: computed.margin.bottom.unwrap_or(0.0).max(0.0),
        left: computed.margin.left.unwrap_or(0.0).max(0.0),
    };
    if margin.top > 0.0 || margin.right > 0.0 || margin.bottom > 0.0 || margin.left > 0.0 {
        container(inner).padding(margin).width(Length::Fill).into()
    } else {
        inner.into()
    }
}
