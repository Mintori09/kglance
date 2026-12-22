use super::modern;
use super::style::{STYLE, copy_button, copy_button_style, lightbox_button_style};
use crate::app::Message;
use crate::ui::theme::font::get_code_font;
use crate::ui::theme::scale_size;
use crate::ui::theme::tokens::typography;
use crate::ui::types::RenderContext;
use iced::widget::{Space, button, column, container, image, row, text, tooltip};
use iced::{Element, Length};

pub(super) struct DiagramCardParams<'a> {
    pub index: usize,
    pub label: &'static str,
    pub lightbox_id: String,
    pub lightbox_tooltip: &'static str,
    pub copy_content: String,
    pub handle: Option<&'a image::Handle>,
    pub show_source: bool,
    pub source_body: Element<'a, Message>,
}

pub(super) fn diagram_card<'a>(
    params: DiagramCardParams<'a>,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let DiagramCardParams {
        index,
        label,
        lightbox_id,
        lightbox_tooltip,
        copy_content,
        handle,
        show_source,
        source_body,
    } = params;
    let palette = ctx.palette;
    let modern_tokens = ctx.modern;
    let code_font = get_code_font(ctx.font_family_mono);
    let font_size = ctx.font_size;

    let label_widget = container(
        text(label)
            .font(code_font)
            .size(scale_size(STYLE.code.label_button_font_size, font_size)),
    )
    .padding(STYLE.code.top_bar_padding)
    .style(move |_: &iced::Theme| container::Style {
        text_color: Some(modern_tokens.text_muted),
        ..Default::default()
    });

    let has_preview = handle.is_some();
    let toggle_label = if show_source { "Preview" } else { "Source" };
    let toggle_btn = button(
        text(toggle_label)
            .font(code_font)
            .size(scale_size(STYLE.code.label_button_font_size, font_size)),
    )
    .on_press(crate::app::messages::MarkdownMsg::ToggleDiagramSource { index }.into())
    .style(move |_: &iced::Theme, status| copy_button_style(palette, status))
    .padding(STYLE.code.button_padding);

    let copy_btn = copy_button(code_font, copy_content, font_size, "Copy code", palette);

    let actions: Element<'a, Message> = if has_preview {
        row![toggle_btn, copy_btn]
            .spacing(STYLE.general.item_spacing_small)
            .into()
    } else {
        copy_btn
    };

    let top_bar = row![
        label_widget,
        container(actions)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right),
    ]
    .align_y(iced::alignment::Vertical::Center);

    let bar = container(top_bar)
        .width(Length::Fill)
        .style(move |_: &iced::Theme| modern::code_bar_style(modern_tokens));
    let divider = container(Space::new())
        .width(Length::Fill)
        .height(STYLE.general.divider_height)
        .style(move |_: &iced::Theme| modern::fill_style(modern_tokens.border_hairline));

    let body: Element<'a, Message> = if !show_source && let Some(img_handle) = handle {
        let image_container = container(
            image(img_handle.clone())
                .width(Length::Shrink)
                .height(Length::Shrink),
        )
        .center_x(Length::Fill)
        .width(Length::Fill)
        .padding(STYLE.mermaid.image_padding);

        let image_btn = button(image_container)
            .on_press(crate::app::messages::MarkdownMsg::OpenImageLightbox(lightbox_id).into())
            .style(move |_theme: &iced::Theme, status: button::Status| {
                lightbox_button_style(palette, status, modern::CARD_RADIUS)
            })
            .padding(0);

        tooltip(
            image_btn,
            text(lightbox_tooltip).size(typography::CAPTION),
            tooltip::Position::Top,
        )
        .into()
    } else {
        source_body
    };

    container(column![bar, divider, body].spacing(0))
        .padding(modern::CARD_INSET)
        .width(Length::Fill)
        .style(move |_: &iced::Theme| modern::code_card_style(modern_tokens))
        .into()
}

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

    let handle = state.cached_mermaid_handles.get(&index);
    let show_source = state.diagram_source_blocks.contains(&index);
    let copy_content = lines.join("\n");

    let code_font = get_code_font(ctx.font_family_mono);
    let line_widgets = lines.iter().map(|line| {
        let display = if !show_source && handle.is_none() {
            if line.contains("-->") {
                line.replace("-->", " → ")
            } else if line.contains("==>") {
                line.replace("==>", " ⇒ ")
            } else if line.contains("---") {
                line.replace("---", " ── ")
            } else {
                line.clone()
            }
        } else {
            line.clone()
        };
        text(display)
            .font(code_font)
            .size(scale_size(STYLE.code.line_font_size, ctx.font_size))
            .into()
    });

    let source_body: Element<'a, Message> =
        container(column(line_widgets).spacing(STYLE.general.item_spacing_small))
            .padding(STYLE.code.padding)
            .width(Length::Fill)
            .into();

    diagram_card(
        DiagramCardParams {
            index,
            label: "Mermaid diagram",
            lightbox_id: format!("mermaid:{index}"),
            lightbox_tooltip: "Open diagram in lightbox",
            copy_content,
            handle,
            show_source,
            source_body,
        },
        ctx,
    )
}
