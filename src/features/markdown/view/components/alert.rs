use super::modern;
use super::style::STYLE;
use crate::features::markdown::parser::AlertKind;
use crate::features::markdown::view::blocks::render_block;
use crate::parsers::markdown::Block;
use crate::ui::theme::modern::palette::{AlertTone, ModernAlerts};
use crate::ui::theme::tokens::spacing;
use crate::ui::types::RenderContext;
use iced::font::Weight;
use iced::widget::{column, container, row, text};
use iced::{Element, Font, Length, Padding};
use kglance_messages::Message;

fn modern_tone(kind: AlertKind, alerts: &ModernAlerts) -> AlertTone {
    match kind {
        AlertKind::Note => alerts.note,
        AlertKind::Tip => alerts.tip,
        AlertKind::Important => alerts.important,
        AlertKind::Warning => alerts.warning,
        AlertKind::Caution => alerts.caution,
    }
}

fn alert_title(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Note => "Note",
        AlertKind::Tip => "Tip",
        AlertKind::Important => "Important",
        AlertKind::Warning => "Warning",
        AlertKind::Caution => "Caution",
    }
}

pub(crate) fn render_alert<'a>(
    kind: AlertKind,
    blocks: &'a [Block],
    state: &'a crate::core::MarkdownState,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let tone = modern_tone(kind, &ctx.modern.alerts);
    let accent_color = tone.accent;
    let title_color = tone.title;
    let title_str = alert_title(kind);

    let header = text(title_str)
        .size(ctx.font_size * 0.95)
        .font(Font {
            weight: Weight::Semibold,
            ..Default::default()
        })
        .color(title_color);

    let inner: Element<'a, Message> = column(
        blocks
            .iter()
            .enumerate()
            .map(|(i, block)| render_block(i, block, state, ctx)),
    )
    .spacing(STYLE.general.section_spacing)
    .into();

    let content_col = column![header, inner].spacing(STYLE.general.section_spacing);

    let padded = container(content_col)
        .padding(Padding {
            top: spacing::M,
            right: spacing::L,
            bottom: spacing::M,
            left: spacing::L,
        })
        .width(Length::Fill);

    let bar = container(text(""))
        .width(modern::ACCENT_BAR_WIDTH)
        .height(Length::Fill)
        .style(move |_: &iced::Theme| modern::fill_style(accent_color));
    let bar = container(bar)
        .height(Length::Fill)
        .padding([modern::ACCENT_BAR_INSET, 0.0]);
    container(row![bar, padded].spacing(0))
        .padding(modern::CARD_INSET)
        .style(move |_: &iced::Theme| modern::alert_card_style(tone))
        .width(Length::Fill)
        .into()
}
