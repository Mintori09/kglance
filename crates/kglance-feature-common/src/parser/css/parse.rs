use lightningcss::declaration::DeclarationBlock;
use lightningcss::properties::Property;
use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserOptions, PrinterOptions, StyleSheet};
use lightningcss::traits::ToCss;
use lightningcss::values::color::CssColor;
use lightningcss::values::length::{Length, LengthValue};
use lightningcss::values::percentage::DimensionPercentage;

use super::selector::parse_selector_list;
use super::style::{BorderStyle, BoxSpacing, Display, TextAlign, TextTransform, VerticalAlign};

/// A single parsed CSS rule with its selector list, declarations, and source order.
#[derive(Debug, Clone)]
pub struct ParsedRule {
    pub selectors: Vec<super::selector::ParsedSelector>,
    pub declarations: Vec<ParsedDeclaration>,
    pub source_order: usize,
}

/// A parsed CSS property declaration.
#[derive(Debug, Clone)]
pub struct ParsedDeclaration {
    pub property: CssProp,
    pub important: bool,
}

/// Supported CSS properties extracted from `lightningcss`.
#[derive(Debug, Clone)]
pub enum CssProp {
    Display(Display),
    TextAlign(TextAlign),
    TextIndent(f32),
    FontWeightBold(bool),
    FontStyleItalic(bool),
    TextTransform(TextTransform),
    TextDecoration {
        underline: bool,
        strikethrough: bool,
    },
    VisibilityHidden(bool),
    ListStyleNone(bool),
    FontScale(f32),
    LineHeight(f32),
    FontFamily(String),
    VerticalAlign(Option<VerticalAlign>),
    Margin(BoxSpacing),
    Padding(BoxSpacing),
    Border(BorderStyle),
    Width(f32),
    MaxWidth(f32),
    Height(f32),
    Color([u8; 4]),
    BackgroundColor([u8; 4]),
    WhiteSpaceNowrap(bool),
}

/// Parsed stylesheet containing ordered rules.
#[derive(Debug, Clone, Default)]
pub struct ParsedStylesheet {
    pub rules: Vec<ParsedRule>,
}

/// Parse a CSS stylesheet string, filtering `@media (prefers-color-scheme: ...)` by `is_dark`.
pub fn parse_stylesheet(css: &str, is_dark: bool) -> ParsedStylesheet {
    let options = ParserOptions {
        error_recovery: true,
        ..Default::default()
    };
    let Ok(sheet) = StyleSheet::parse(css, options) else {
        return ParsedStylesheet::default();
    };

    let mut rules = Vec::new();
    let mut order = 0;
    collect_rules(&sheet.rules.0, is_dark, &mut rules, &mut order);
    ParsedStylesheet { rules }
}

/// Parse an inline `style="..."` attribute string into declarations.
pub fn parse_inline_style(inline_css: &str) -> Vec<ParsedDeclaration> {
    let options = ParserOptions {
        error_recovery: true,
        ..Default::default()
    };
    let Ok(block) = DeclarationBlock::parse_string(inline_css, options) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for prop in &block.important_declarations {
        if let Some(p) = convert_property(prop) {
            out.push(ParsedDeclaration {
                property: p,
                important: true,
            });
        }
    }
    for prop in &block.declarations {
        if let Some(p) = convert_property(prop) {
            out.push(ParsedDeclaration {
                property: p,
                important: false,
            });
        }
    }
    out
}

fn collect_rules<'i>(
    css_rules: &[CssRule<'i>],
    is_dark: bool,
    out: &mut Vec<ParsedRule>,
    order: &mut usize,
) {
    for rule in css_rules {
        match rule {
            CssRule::Style(style_rule) => {
                let selectors = parse_selector_list(&style_rule.selectors);
                if selectors.is_empty() {
                    continue;
                }
                let mut declarations = Vec::new();
                for prop in &style_rule.declarations.important_declarations {
                    if let Some(p) = convert_property(prop) {
                        declarations.push(ParsedDeclaration {
                            property: p,
                            important: true,
                        });
                    }
                }
                for prop in &style_rule.declarations.declarations {
                    if let Some(p) = convert_property(prop) {
                        declarations.push(ParsedDeclaration {
                            property: p,
                            important: false,
                        });
                    }
                }
                if !declarations.is_empty() {
                    out.push(ParsedRule {
                        selectors,
                        declarations,
                        source_order: *order,
                    });
                    *order += 1;
                }
            }
            CssRule::Media(media_rule) if media_matches(&media_rule.query, is_dark) => {
                collect_rules(&media_rule.rules.0, is_dark, out, order);
            }
            _ => {}
        }
    }
}

fn media_matches<Q: ToCss>(query: &Q, is_dark: bool) -> bool {
    let cond_str = query
        .to_css_string(PrinterOptions::default())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if cond_str.contains("print")
        && !cond_str.contains("not print")
        && !cond_str.contains("screen")
        && !cond_str.contains("all")
    {
        return false;
    }
    if cond_str.contains("prefers-color-scheme") {
        if cond_str.contains("dark") {
            return is_dark;
        }
        if cond_str.contains("light") {
            return !is_dark;
        }
    }
    true
}

fn convert_property(prop: &Property<'_>) -> Option<CssProp> {
    match prop {
        Property::Color(c) => css_color_to_rgba(c).map(CssProp::Color),
        Property::BackgroundColor(c) => css_color_to_rgba(c).map(CssProp::BackgroundColor),
        Property::Background(bgs) => bgs
            .last()
            .and_then(|bg| css_color_to_rgba(&bg.color))
            .map(CssProp::BackgroundColor),
        Property::TextAlign(ta) => {
            use lightningcss::properties::text::TextAlign as LTextAlign;
            let mapped = match ta {
                LTextAlign::Left | LTextAlign::Start => TextAlign::Left,
                LTextAlign::Center => TextAlign::Center,
                LTextAlign::Right | LTextAlign::End => TextAlign::Right,
                LTextAlign::Justify | LTextAlign::JustifyAll => TextAlign::Justify,
                _ => TextAlign::Left,
            };
            Some(CssProp::TextAlign(mapped))
        }
        Property::TextIndent(ti) => {
            length_percentage_to_box_px(&ti.value, 16.0).map(CssProp::TextIndent)
        }
        Property::FontWeight(fw) => {
            use lightningcss::properties::font::{AbsoluteFontWeight, FontWeight as LFontWeight};
            let is_bold = match fw {
                LFontWeight::Absolute(AbsoluteFontWeight::Bold) => true,
                LFontWeight::Absolute(AbsoluteFontWeight::Weight(w)) => *w >= 600.0,
                LFontWeight::Bolder => true,
                _ => false,
            };
            Some(CssProp::FontWeightBold(is_bold))
        }
        Property::FontStyle(fs) => {
            use lightningcss::properties::font::FontStyle as LFontStyle;
            let is_italic = matches!(fs, LFontStyle::Italic | LFontStyle::Oblique(_));
            Some(CssProp::FontStyleItalic(is_italic))
        }
        Property::TextTransform(tt) => {
            use lightningcss::properties::text::TextTransformCase;
            let mapped = match tt.case {
                TextTransformCase::Uppercase => TextTransform::Uppercase,
                TextTransformCase::Lowercase => TextTransform::Lowercase,
                TextTransformCase::Capitalize => TextTransform::Capitalize,
                TextTransformCase::None => TextTransform::None,
            };
            Some(CssProp::TextTransform(mapped))
        }
        Property::FontSize(fs) => {
            use lightningcss::properties::font::FontSize as LFontSize;
            let scale = match fs {
                LFontSize::Length(lp) => length_percentage_to_px(lp, 16.0).map(|px| px / 16.0),
                LFontSize::Absolute(abs) => {
                    use lightningcss::properties::font::AbsoluteFontSize;
                    Some(match abs {
                        AbsoluteFontSize::XXSmall => 0.6,
                        AbsoluteFontSize::XSmall => 0.75,
                        AbsoluteFontSize::Small => 0.875,
                        AbsoluteFontSize::Medium => 1.0,
                        AbsoluteFontSize::Large => 1.2,
                        AbsoluteFontSize::XLarge => 1.5,
                        AbsoluteFontSize::XXLarge => 2.0,
                        _ => 1.0,
                    })
                }
                LFontSize::Relative(rel) => {
                    use lightningcss::properties::font::RelativeFontSize;
                    Some(match rel {
                        RelativeFontSize::Smaller => 0.85,
                        RelativeFontSize::Larger => 1.2,
                    })
                }
            };
            scale.map(CssProp::FontScale)
        }
        Property::LineHeight(lh) => {
            use lightningcss::properties::font::LineHeight as LLineHeight;
            let val = match lh {
                LLineHeight::Number(n) => Some(*n),
                LLineHeight::Length(lp) => length_percentage_to_px(lp, 16.0).map(|px| px / 16.0),
                LLineHeight::Normal => Some(1.4),
            };
            val.map(CssProp::LineHeight)
        }
        Property::FontFamily(families) => families.first().and_then(|f| {
            f.to_css_string(PrinterOptions::default())
                .ok()
                .map(|s| CssProp::FontFamily(s.trim_matches(['"', '\'']).to_string()))
        }),
        Property::Display(d) => {
            use lightningcss::properties::display::{
                Display as LDisplay, DisplayInside, DisplayOutside,
            };
            let mapped = match d {
                LDisplay::Keyword(kw) => match kw {
                    lightningcss::properties::display::DisplayKeyword::None => Display::None,
                    _ => Display::Block,
                },
                LDisplay::Pair(pair) => match (&pair.outside, &pair.inside) {
                    (DisplayOutside::Inline, DisplayInside::Flow) => Display::Inline,
                    (DisplayOutside::Inline, DisplayInside::FlowRoot) => Display::InlineBlock,
                    (_, DisplayInside::Flex(_)) => Display::Flex,
                    _ => Display::Block,
                },
            };
            Some(CssProp::Display(mapped))
        }
        Property::Margin(m) => Some(CssProp::Margin(BoxSpacing {
            top: length_percentage_or_auto_to_px(&m.top, 16.0),
            right: length_percentage_or_auto_to_px(&m.right, 16.0),
            bottom: length_percentage_or_auto_to_px(&m.bottom, 16.0),
            left: length_percentage_or_auto_to_px(&m.left, 16.0),
        })),
        Property::Padding(p) => Some(CssProp::Padding(BoxSpacing {
            top: length_percentage_or_auto_to_px(&p.top, 16.0),
            right: length_percentage_or_auto_to_px(&p.right, 16.0),
            bottom: length_percentage_or_auto_to_px(&p.bottom, 16.0),
            left: length_percentage_or_auto_to_px(&p.left, 16.0),
        })),
        Property::MarginTop(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Margin(BoxSpacing {
                top: Some(px),
                ..Default::default()
            })
        }),
        Property::MarginBottom(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Margin(BoxSpacing {
                bottom: Some(px),
                ..Default::default()
            })
        }),
        Property::MarginLeft(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Margin(BoxSpacing {
                left: Some(px),
                ..Default::default()
            })
        }),
        Property::MarginRight(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Margin(BoxSpacing {
                right: Some(px),
                ..Default::default()
            })
        }),
        Property::PaddingTop(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Padding(BoxSpacing {
                top: Some(px),
                ..Default::default()
            })
        }),
        Property::PaddingBottom(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Padding(BoxSpacing {
                bottom: Some(px),
                ..Default::default()
            })
        }),
        Property::PaddingLeft(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Padding(BoxSpacing {
                left: Some(px),
                ..Default::default()
            })
        }),
        Property::PaddingRight(v) => length_percentage_or_auto_to_px(v, 16.0).map(|px| {
            CssProp::Padding(BoxSpacing {
                right: Some(px),
                ..Default::default()
            })
        }),
        Property::Border(b) => Some(CssProp::Border(border_to_style(
            &b.width, &b.style, &b.color,
        ))),
        Property::BorderTop(b) => {
            side_border_to_style(&b.width, &b.style, &b.color).map(CssProp::Border)
        }
        Property::BorderRight(b) => {
            side_border_to_style(&b.width, &b.style, &b.color).map(CssProp::Border)
        }
        Property::BorderBottom(b) => {
            side_border_to_style(&b.width, &b.style, &b.color).map(CssProp::Border)
        }
        Property::BorderLeft(b) => {
            side_border_to_style(&b.width, &b.style, &b.color).map(CssProp::Border)
        }
        Property::Width(sz) => size_to_px(sz, 16.0).map(CssProp::Width),
        Property::MaxWidth(sz) => max_size_to_px(sz, 16.0).map(CssProp::MaxWidth),
        Property::Height(sz) => size_to_px(sz, 16.0).map(CssProp::Height),
        Property::BorderRadius(r, _) => {
            length_percentage_to_box_px(&r.top_left.0, 16.0).map(|rad| {
                CssProp::Border(BorderStyle {
                    radius: Some(rad),
                    ..Default::default()
                })
            })
        }
        Property::WhiteSpace(ws) => {
            use lightningcss::properties::text::WhiteSpace as LWhiteSpace;
            Some(CssProp::WhiteSpaceNowrap(matches!(
                ws,
                LWhiteSpace::NoWrap | LWhiteSpace::Pre
            )))
        }
        Property::ListStyleType(lst) => {
            let s = lst
                .to_css_string(PrinterOptions::default())
                .unwrap_or_default();
            Some(CssProp::ListStyleNone(s.eq_ignore_ascii_case("none")))
        }
        Property::ListStyle(ls) => {
            let s = ls
                .to_css_string(PrinterOptions::default())
                .unwrap_or_default();
            Some(CssProp::ListStyleNone(s.eq_ignore_ascii_case("none")))
        }
        Property::TextDecoration(td, _) => {
            let s = td
                .to_css_string(PrinterOptions::default())
                .unwrap_or_default()
                .to_ascii_lowercase();
            Some(CssProp::TextDecoration {
                underline: s.contains("underline"),
                strikethrough: s.contains("line-through"),
            })
        }
        Property::TextDecorationLine(tdl, _) => {
            let s = tdl
                .to_css_string(PrinterOptions::default())
                .unwrap_or_default()
                .to_ascii_lowercase();
            Some(CssProp::TextDecoration {
                underline: s.contains("underline"),
                strikethrough: s.contains("line-through"),
            })
        }
        Property::VerticalAlign(va) => {
            let s = va
                .to_css_string(PrinterOptions::default())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if s == "super" {
                Some(CssProp::VerticalAlign(Some(VerticalAlign::Super)))
            } else if s == "sub" {
                Some(CssProp::VerticalAlign(Some(VerticalAlign::Sub)))
            } else {
                None
            }
        }
        Property::Visibility(v) => {
            let s = v
                .to_css_string(PrinterOptions::default())
                .unwrap_or_default()
                .to_ascii_lowercase();
            Some(CssProp::VisibilityHidden(s == "hidden" || s == "collapse"))
        }
        _ => None,
    }
}

fn side_border_to_style(
    width: &lightningcss::properties::border::BorderSideWidth,
    line_style: &lightningcss::properties::border::LineStyle,
    color: &CssColor,
) -> Option<BorderStyle> {
    use lightningcss::properties::border::LineStyle;
    if matches!(line_style, LineStyle::None | LineStyle::Hidden) {
        return None;
    }
    Some(border_to_style(width, line_style, color))
}

fn border_to_style(
    width: &lightningcss::properties::border::BorderSideWidth,
    line_style: &lightningcss::properties::border::LineStyle,
    color: &CssColor,
) -> BorderStyle {
    use lightningcss::properties::border::LineStyle;
    if matches!(line_style, LineStyle::None | LineStyle::Hidden) {
        return BorderStyle {
            width: Some(0.0),
            color: None,
            radius: None,
        };
    }
    BorderStyle {
        width: match width {
            lightningcss::properties::border::BorderSideWidth::Thin => Some(1.0),
            lightningcss::properties::border::BorderSideWidth::Medium => Some(2.0),
            lightningcss::properties::border::BorderSideWidth::Thick => Some(4.0),
            lightningcss::properties::border::BorderSideWidth::Length(l) => length_to_px(l, 16.0),
        },
        color: css_color_to_rgba(color),
        radius: None,
    }
}

fn size_to_px(sz: &lightningcss::properties::size::Size, base_px: f32) -> Option<f32> {
    match sz {
        lightningcss::properties::size::Size::LengthPercentage(DimensionPercentage::Dimension(
            l,
        )) => length_value_to_px(l, base_px),
        _ => None,
    }
}

fn max_size_to_px(sz: &lightningcss::properties::size::MaxSize, base_px: f32) -> Option<f32> {
    match sz {
        lightningcss::properties::size::MaxSize::LengthPercentage(
            DimensionPercentage::Dimension(l),
        ) => length_value_to_px(l, base_px),
        _ => None,
    }
}

fn css_color_to_rgba(color: &CssColor) -> Option<[u8; 4]> {
    match color.to_rgb() {
        Ok(CssColor::RGBA(rgba)) => Some([rgba.red, rgba.green, rgba.blue, rgba.alpha]),
        _ => None,
    }
}

fn length_percentage_or_auto_to_px(
    v: &lightningcss::values::length::LengthPercentageOrAuto,
    base_px: f32,
) -> Option<f32> {
    match v {
        lightningcss::values::length::LengthPercentageOrAuto::LengthPercentage(lp) => {
            length_percentage_to_box_px(lp, base_px)
        }
        lightningcss::values::length::LengthPercentageOrAuto::Auto => None,
    }
}

fn length_percentage_to_box_px(lp: &DimensionPercentage<LengthValue>, base_px: f32) -> Option<f32> {
    match lp {
        DimensionPercentage::Dimension(l) => length_value_to_px(l, base_px),
        DimensionPercentage::Percentage(_) | DimensionPercentage::Calc(_) => None,
    }
}

fn length_percentage_to_px(lp: &DimensionPercentage<LengthValue>, base_px: f32) -> Option<f32> {
    match lp {
        DimensionPercentage::Dimension(l) => length_value_to_px(l, base_px),
        DimensionPercentage::Percentage(p) => Some(p.0 * base_px),
        DimensionPercentage::Calc(_) => None,
    }
}

fn length_to_px(l: &Length, base_px: f32) -> Option<f32> {
    match l {
        Length::Value(lv) => length_value_to_px(lv, base_px),
        Length::Calc(_) => None,
    }
}

fn length_value_to_px(lv: &LengthValue, base_px: f32) -> Option<f32> {
    match lv {
        LengthValue::Px(v) => Some(*v),
        LengthValue::Pt(v) => Some(*v * 96.0 / 72.0),
        LengthValue::Em(v) | LengthValue::Rem(v) => Some(*v * base_px),
        _ => None,
    }
}
