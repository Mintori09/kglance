use super::modern;
use super::style::STYLE;
use crate::app::Message;
use crate::features::markdown::parser::AlertKind;
use crate::features::markdown::view::blocks::render_block;
use crate::parsers::markdown::Block;
use crate::ui::theme::ColorPalette;
use crate::ui::theme::color::AlertGroup;
use crate::ui::theme::modern::palette::{AlertTone, ModernAlerts};
use crate::ui::theme::tokens::spacing;
use crate::ui::types::RenderContext;
use iced::font::Weight;
use iced::widget::{column, container, row, text};
use iced::{Element, Font, Length, Padding};

fn classic_group(kind: AlertKind, palette: &ColorPalette) -> AlertGroup {
    let alerts = palette.alerts;
    match kind {
        AlertKind::Note => alerts.note,
        AlertKind::Tip => alerts.tip,
        AlertKind::Important => alerts.info,
        AlertKind::Warning => alerts.warning,
        AlertKind::Caution => alerts.caution,
    }
}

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
    let tone = ctx.modern.map(|m| modern_tone(kind, &m.alerts));
    let (accent_color, title_color, title_weight, bg_color) = match tone {
        Some(t) => (t.accent, t.title, Weight::Semibold, t.bg),
        None => {
            let group = classic_group(kind, ctx.palette);
            (group.fg, group.fg, Weight::Bold, group.bg)
        }
    };
    let title_str = alert_title(kind);

    let header = text(title_str)
        .size(ctx.font_size * 0.95)
        .font(Font {
            weight: title_weight,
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

    let bar_width = match tone {
        Some(_) => modern::ACCENT_BAR_WIDTH,
        None => spacing::XS,
    };
    let bar = container(text(""))
        .width(bar_width)
        .height(Length::Fill)
        .style(move |_: &iced::Theme| modern::fill_style(accent_color));

    match tone {
        Some(t) => {
            let bar = container(bar)
                .height(Length::Fill)
                .padding([modern::ACCENT_BAR_INSET, 0.0]);
            container(row![bar, padded].spacing(0))
                .padding(modern::CARD_INSET)
                .style(move |_: &iced::Theme| modern::alert_card_style(t))
                .width(Length::Fill)
                .into()
        }
        None => {
            let content = padded.style(move |_: &iced::Theme| modern::fill_style(bg_color));
            row![bar, content].spacing(0).into()
        }
    }
}
