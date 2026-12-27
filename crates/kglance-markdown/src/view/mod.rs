pub mod components;
pub mod highlight;
pub mod window;

use iced::Length;
use kglance_messages::Message;
use kglance_theme::AppTheme;
use kglance_ui::selectable_text::{SelectableText, SelectionRange};

#[allow(clippy::too_many_arguments)]
pub fn build_selectable<'a>(
    spans: Vec<iced::widget::text::Span<'a, (), iced::Font>>,
    font_size: f32,
    block_index: Option<usize>,
    width: Length,
    default_text_color: iced::Color,
    selection_range: Option<SelectionRange>,
    drag_active: bool,
    result_popup: bool,
) -> SelectableText<'a, Message> {
    let widget = SelectableText::new(spans, font_size)
        .default_text_color(default_text_color)
        .width(width)
        .selection_range(selection_range)
        .drag_active(drag_active);

    attach_selection_callbacks(widget, block_index, result_popup)
}

fn attach_selection_callbacks<'a>(
    mut widget: SelectableText<'a, Message>,
    block_index: Option<usize>,
    result_popup: bool,
) -> SelectableText<'a, Message> {
    if let Some(blk) = block_index {
        widget = widget.block_index(blk);
        if result_popup {
            widget
                .on_selection_change(|s| {
                    kglance_messages::SelectionMenuMsg::ResultSelectionChanged(s).into()
                })
                .on_drag_start(|block, offset| {
                    kglance_messages::SelectionMenuMsg::ResultDragStart { block, offset }.into()
                })
                .on_drag_update(|block, offset| {
                    kglance_messages::SelectionMenuMsg::ResultDragUpdate { block, offset }.into()
                })
                .on_drag_end(|| kglance_messages::SelectionMenuMsg::ResultDragEnd.into())
                .on_clear_selection(|| {
                    kglance_messages::SelectionMenuMsg::ResultSelectionClear.into()
                })
        } else {
            widget
                .on_selection_change(|s| kglance_messages::MarkdownMsg::SelectionChanged(s).into())
                .on_drag_start(|block, offset| {
                    kglance_messages::MarkdownMsg::SelectionDragStart { block, offset }.into()
                })
                .on_drag_update(|block, offset| {
                    kglance_messages::MarkdownMsg::SelectionDragUpdate { block, offset }.into()
                })
                .on_drag_end(|| kglance_messages::MarkdownMsg::SelectionDragEnd.into())
                .on_clear_selection(|| kglance_messages::MarkdownMsg::SelectionClear.into())
        }
    } else {
        widget
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_selectable_with_links<'a>(
    spans: Vec<iced::widget::text::Span<'a, (), iced::Font>>,
    links: Vec<kglance_ui::selectable_text::TextLink>,
    rubies: Vec<kglance_ui::selectable_text::TextRuby>,
    tooltips: Vec<kglance_ui::selectable_text::TextTooltip>,
    font_size: f32,
    block_index: Option<usize>,
    width: Length,
    default_text_color: iced::Color,
    selection_range: Option<SelectionRange>,
    drag_active: bool,
    theme: AppTheme,
    result_popup: bool,
    align_x: iced::alignment::Horizontal,
    line_height: Option<f32>,
) -> SelectableText<'a, Message> {
    let widget = SelectableText::new(spans, font_size)
        .links(links)
        .rubies(rubies)
        .tooltips(tooltips)
        .app_theme(theme)
        .default_text_color(default_text_color)
        .width(width)
        .align_x(align_x)
        .line_height(line_height)
        .selection_range(selection_range)
        .drag_active(drag_active)
        .on_link_click(|url| kglance_messages::SystemMsg::OpenLink(url).into());

    attach_selection_callbacks(widget, block_index, result_popup)
}
