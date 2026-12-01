use super::modern;
use super::style::{STYLE, code_block_style, lightbox_button_style, mermaid_badge_style};
use crate::app::Message;
use crate::ui::theme::font::get_code_font;
use crate::ui::theme::scale_size;
use crate::ui::types::RenderContext;
use iced::widget::{button, column, container, image, text};
use iced::{Element, Length};

pub(crate) fn render_mermaid<'a>(
    index: usize,
    lines: &'a [String],
    state: &'a crate::core::MarkdownState,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let _fence_open = ctx.alloc_block_index();
    for _ in lines {
        let _ = ctx.alloc_block_index();
    }
    let _fence_close = ctx.alloc_block_index();

    let palette = ctx.palette;
    let modern_tokens = ctx.modern;
    let card_style = move |_: &iced::Theme| match modern_tokens {
        Some(m) => modern::code_card_style(m),
        None => code_block_style(palette),
    };
    let badge = container(
        text("Mermaid diagram").size(scale_size(STYLE.mermaid.badge_font_size, ctx.font_size)),
    )
    .padding(STYLE.mermaid.badge_padding)
    .style(move |_: &iced::Theme| mermaid_badge_style(palette));

    if let Some(handle) = state.cached_mermaid_handles.get(&index) {
        let image_container = container(
            image(handle.clone())
                .width(Length::Shrink)
                .height(Length::Shrink),
        )
        .center_x(Length::Fill)
        .width(Length::Fill)
        .padding(STYLE.mermaid.image_padding)
        .style(card_style);

        use crate::ui::theme::tokens::typography;

        let mermaid_id = format!("mermaid:{index}");
        let image_btn = button(image_container)
            .on_press(crate::app::messages::MarkdownMsg::OpenImageLightbox(mermaid_id).into())
            .style(move |_theme: &iced::Theme, status: button::Status| {
                let radius = match modern_tokens {
                    Some(_) => modern::CARD_RADIUS,
                    None => STYLE.code.border_radius,
                };
                lightbox_button_style(palette, status, radius)
            })
            .padding(0);

        let image_with_tooltip = iced::widget::tooltip(
            image_btn,
            text("Open diagram in lightbox").size(typography::CAPTION),
            iced::widget::tooltip::Position::Top,
        );

        column![badge, image_with_tooltip]
            .spacing(STYLE.general.section_spacing)
            .into()
    } else {
        let code_font = get_code_font(ctx.font_family_mono);
        let line_widgets = lines.iter().map(|line| {
            let display = if line.contains("-->") {
                line.replace("-->", " → ")
            } else if line.contains("==>") {
                line.replace("==>", " ⇒ ")
            } else if line.contains("---") {
                line.replace("---", " ── ")
            } else {
                line.clone()
            };
            text(display)
                .font(code_font)
                .size(scale_size(STYLE.code.line_font_size, ctx.font_size))
                .into()
        });

        let content = container(column(line_widgets).spacing(STYLE.general.item_spacing_small))
            .padding(STYLE.code.padding)
            .width(Length::Fill)
            .style(card_style);

        column![badge, content]
            .spacing(STYLE.general.section_spacing)
            .into()
    }
}
