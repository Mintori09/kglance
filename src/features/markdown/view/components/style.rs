use crate::app::Message;
use crate::ui::theme::color::primitive;
use crate::ui::theme::scale_size;
use crate::ui::theme::tokens::{border, radius, spacing, tables, typography};
use iced::widget::{button, container, text, tooltip};
use iced::{Border, Color, Element, Shadow};

pub(crate) const STYLE: MarkdownStyle = MarkdownStyle {
    general: GeneralStyle {
        content_padding: spacing::XL,
        section_spacing: 6.0,
        item_spacing_small: spacing::XXS,
        divider_height: border::THIN,
        button_border_radius: radius::SMALL,
    },
    paragraph: ParagraphStyle { padding: [3, 0] },
    inline: InlineStyle {
        image_alt_color: primitive::GRAY_500,
    },
    code: CodeStyle {
        border_radius: radius::SMALL,
        padding: 10,
        line_font_size: 13.0,
        label_button_font_size: 11.0,
        top_bar_padding: [2, 8],
        button_padding: [2, 8],
    },
    table: TableStyle {
        border_radius: radius::MEDIUM,
        header_padding: [8, 12],
        cell_padding: [8, 12],
        header_font_size: tables::FONT_SIZE_HEADER,
        cell_font_size: tables::FONT_SIZE_BODY,
    },
    list: ListStyle {
        item_spacing: 4.0,
        item_padding: 2.0,
        sub_block_left_padding: 20.0,
    },
    quote: QuoteStyle {
        bar_width: 3.0,
        content_padding: [6, 14],
    },
    image: ImageStyle {
        max_width: 600.0,
        padding: [4, 0],
        border_radius: radius::MD,
    },
    mermaid: MermaidStyle {
        image_padding: spacing::M as u16,
        badge_font_size: typography::CAPTION,
        badge_padding: [spacing::XS as u16, spacing::S as u16],
    },
    hr: HrStyle { padding: [4, 0] },
    math: MathStyle {
        font_scale: 1.0,
        stroke_width: 0.35,
        padding: 8,
    },
    toc: TocStyle {
        indent_per_level: crate::ui::components::sidebar::INDENT_PER_LEVEL,
        entry_font_size: crate::ui::components::sidebar::SIDEBAR_ENTRY_FONT_SIZE,
        entry_padding: [
            crate::ui::components::sidebar::SIDEBAR_ENTRY_PADDING_V as u16,
            spacing::XS as u16,
        ],
        container_padding: spacing::S,
        item_spacing: crate::ui::components::sidebar::SIDEBAR_ITEM_SPACING,
        chevron_placeholder_width: 15.0,
    },
};

#[derive(Clone, Copy)]
pub(crate) struct MarkdownStyle {
    pub general: GeneralStyle,
    pub paragraph: ParagraphStyle,
    pub inline: InlineStyle,
    pub code: CodeStyle,
    pub table: TableStyle,
    pub list: ListStyle,
    pub quote: QuoteStyle,
    pub image: ImageStyle,
    pub mermaid: MermaidStyle,
    pub hr: HrStyle,
    pub math: MathStyle,
    pub toc: TocStyle,
}

#[derive(Clone, Copy)]
pub(crate) struct GeneralStyle {
    pub content_padding: f32,
    pub section_spacing: f32,
    pub item_spacing_small: f32,
    pub divider_height: f32,
    pub button_border_radius: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct ParagraphStyle {
    pub padding: [u16; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct InlineStyle {
    pub image_alt_color: Color,
}

#[derive(Clone, Copy)]
pub(crate) struct CodeStyle {
    pub border_radius: f32,
    pub padding: u16,
    pub line_font_size: f32,
    pub label_button_font_size: f32,
    pub top_bar_padding: [u16; 2],
    pub button_padding: [u16; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct TableStyle {
    pub border_radius: f32,
    pub header_padding: [u16; 2],
    pub cell_padding: [u16; 2],
    pub header_font_size: f32,
    pub cell_font_size: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct ListStyle {
    pub item_spacing: f32,
    pub item_padding: f32,
    pub sub_block_left_padding: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct QuoteStyle {
    pub bar_width: f32,
    pub content_padding: [u16; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct ImageStyle {
    pub max_width: f32,
    pub padding: [u16; 2],
    pub border_radius: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct MermaidStyle {
    pub image_padding: u16,
    pub badge_font_size: f32,
    pub badge_padding: [u16; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct HrStyle {
    pub padding: [u16; 2],
}

#[derive(Clone, Copy)]
pub(crate) struct MathStyle {
    pub font_scale: f32,
    pub stroke_width: f32,
    pub padding: u16,
}

#[derive(Clone, Copy)]
pub(crate) struct TocStyle {
    pub indent_per_level: f32,
    pub entry_font_size: f32,
    pub entry_padding: [u16; 2],
    pub container_padding: f32,
    pub item_spacing: f32,
    pub chevron_placeholder_width: f32,
}

pub(crate) use crate::parsers::markdown::layout_constants::heading_layout;

pub(super) fn code_block_style(palette: &'static ColorPalette) -> container::Style {
    let p = palette.base;
    container::Style {
        background: Some(p.surface.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: STYLE.code.border_radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub(super) fn copy_button_style(
    palette: &'static ColorPalette,
    status: button::Status,
) -> button::Style {
    let p = palette.base;
    button::Style {
        background: match status {
            button::Status::Hovered | button::Status::Pressed => {
                Some(iced::Background::Color(p.surface_raised))
            }
            _ => None,
        },
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => p.text,
            _ => p.text_dim,
        },
        border: Border {
            radius: STYLE.general.button_border_radius.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub(super) fn copy_button<'a>(
    code_font: iced::Font,
    copy_content: String,
    font_size: f32,
    tooltip_label: &'a str,
    palette: &'static ColorPalette,
) -> Element<'a, Message> {
    let btn = button(
        text("⎘")
            .font(code_font)
            .size(scale_size(STYLE.code.label_button_font_size, font_size)),
    )
    .on_press(crate::app::messages::ActionMsg::CopyText(copy_content).into())
    .style(move |_: &iced::Theme, status| copy_button_style(palette, status))
    .padding(STYLE.code.button_padding);

    tooltip(btn, tooltip_label, tooltip::Position::Left).into()
}

pub(super) fn lightbox_button_style(
    palette: &'static ColorPalette,
    status: button::Status,
    corner_radius: f32,
) -> button::Style {
    let accent = palette.roles.accent;
    let border_color = match status {
        button::Status::Hovered => Color { a: 0.45, ..accent },
        button::Status::Pressed => Color { a: 0.75, ..accent },
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: None,
        text_color: Color::TRANSPARENT,
        border: Border {
            width: border::THIN,
            color: border_color,
            radius: corner_radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub(super) fn language_label_style(palette: &'static ColorPalette) -> container::Style {
    let p = palette.base;
    container::Style {
        background: Some(p.bg.into()),
        text_color: Some(p.text_dim),
        ..Default::default()
    }
}

use crate::ui::theme::ColorPalette;

pub(super) fn divider_line_style(palette: &'static ColorPalette) -> container::Style {
    let p = palette.base;
    container::Style {
        background: Some(p.border.into()),
        ..Default::default()
    }
}

pub(super) fn table_header_style(
    palette: &'static ColorPalette,
    has_rows: bool,
) -> container::Style {
    let mp = palette.markdown;
    let r = STYLE.table.border_radius;
    let radius = if has_rows {
        iced::border::Radius {
            top_left: r,
            top_right: r,
            bottom_right: 0.0,
            bottom_left: 0.0,
        }
    } else {
        r.into()
    };
    container::Style {
        background: Some(mp.table_header_bg.into()),
        text_color: Some(mp.table_header_text),
        border: Border {
            radius,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn table_separator_style(palette: &'static ColorPalette) -> container::Style {
    let mp = palette.markdown;
    container::Style {
        background: Some(mp.table_separator.into()),
        ..Default::default()
    }
}

pub(super) fn table_row_background_style(
    palette: &'static ColorPalette,
    is_alternate: bool,
    is_last: bool,
) -> container::Style {
    let bg = if is_alternate {
        Some(palette.base.surface_raised.into())
    } else {
        None
    };
    let r = STYLE.table.border_radius;
    let radius = if is_last {
        iced::border::Radius {
            top_left: 0.0,
            top_right: 0.0,
            bottom_right: r,
            bottom_left: r,
        }
    } else {
        0.0.into()
    };
    container::Style {
        background: bg,
        border: Border {
            radius,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn table_toolbar_badge_style(palette: &'static ColorPalette) -> container::Style {
    let p = palette.base;
    container::Style {
        background: Some(p.bg.into()),
        text_color: Some(p.text_dim),
        border: Border {
            radius: STYLE.general.button_border_radius.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn table_border_style(palette: &'static ColorPalette) -> container::Style {
    let p = palette.base;
    let mp = palette.markdown;
    container::Style {
        background: Some(p.surface.into()),
        border: Border {
            color: mp.table_border,
            width: 1.0,
            radius: STYLE.table.border_radius.into(),
        },
        ..Default::default()
    }
}

pub(super) fn mermaid_badge_style(palette: &'static ColorPalette) -> container::Style {
    let p = palette.base;
    container::Style {
        background: Some(p.surface.into()),
        text_color: Some(p.text_dim),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: STYLE.code.border_radius.into(),
        },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::markdown::layout_constants as lc;

    #[test]
    fn test_layout_constants_match_visual_style() {
        assert_eq!(STYLE.general.content_padding, lc::CONTENT_PADDING);
        assert_eq!(STYLE.general.divider_height, lc::DIVIDER_HEIGHT);
        assert_eq!(STYLE.general.section_spacing, lc::SECTION_SPACING);
        assert_eq!(STYLE.paragraph.padding[0], lc::PARAGRAPH_PADDING_V);
        assert_eq!(
            STYLE.code.label_button_font_size,
            lc::CODE_LABEL_BUTTON_FONT_SIZE
        );
        assert_eq!(STYLE.code.line_font_size, lc::CODE_LINE_FONT_SIZE);
        assert_eq!(STYLE.code.padding, lc::CODE_PADDING);
        assert_eq!(STYLE.quote.content_padding[0], lc::QUOTE_CONTENT_PADDING_V);
        assert_eq!(STYLE.image.max_width, lc::IMAGE_MAX_WIDTH);
        assert_eq!(STYLE.image.padding[0], lc::IMAGE_PADDING_V);
        assert_eq!(STYLE.hr.padding[0], lc::HR_PADDING_V);
        assert_eq!(STYLE.math.font_scale, lc::MATH_FONT_SCALE);
        assert_eq!(STYLE.math.padding, lc::MATH_PADDING);
        assert_eq!(STYLE.list.item_padding, lc::LIST_ITEM_PADDING);
        assert_eq!(
            STYLE.list.sub_block_left_padding,
            lc::LIST_SUB_BLOCK_LEFT_PADDING
        );
    }
}
