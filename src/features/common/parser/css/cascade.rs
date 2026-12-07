use super::parse::{CssProp, ParsedDeclaration, ParsedStylesheet};
use super::selector::{ElementNode, Specificity};
use super::style::{BorderStyle, BoxSpacing, ComputedStyle};

/// Resolve the `ComputedStyle` for an element given a stylesheet, optional parent style,
/// and optional inline declarations.
///
/// CSS Cascade order:
/// 1. Normal stylesheet declarations (sorted by specificity, then source order)
/// 2. Normal inline declarations
/// 3. `!important` stylesheet declarations (sorted by specificity, then source order)
/// 4. `!important` inline declarations
pub fn resolve_style(
    stylesheet: &ParsedStylesheet,
    node: &ElementNode<'_>,
    parent: Option<&ComputedStyle>,
    inline: &[ParsedDeclaration],
) -> ComputedStyle {
    let mut normal_sheet: Vec<(Specificity, usize, &ParsedDeclaration)> = Vec::new();
    let mut important_sheet: Vec<(Specificity, usize, &ParsedDeclaration)> = Vec::new();

    for rule in &stylesheet.rules {
        let best_spec = rule
            .selectors
            .iter()
            .filter(|s| s.matches(node))
            .map(|s| s.specificity)
            .max();

        if let Some(spec) = best_spec {
            for decl in &rule.declarations {
                if decl.important {
                    important_sheet.push((spec, rule.source_order, decl));
                } else {
                    normal_sheet.push((spec, rule.source_order, decl));
                }
            }
        }
    }

    normal_sheet.sort_by_key(|(spec, order, _)| (*spec, *order));
    important_sheet.sort_by_key(|(spec, order, _)| (*spec, *order));

    let mut style = ComputedStyle::default();
    if let Some(p) = parent {
        style.inherit_from(p);
    }

    for (_, _, decl) in normal_sheet {
        apply_prop(&mut style, &decl.property);
    }
    for decl in inline.iter().filter(|d| !d.important) {
        apply_prop(&mut style, &decl.property);
    }
    for (_, _, decl) in important_sheet {
        apply_prop(&mut style, &decl.property);
    }
    for decl in inline.iter().filter(|d| d.important) {
        apply_prop(&mut style, &decl.property);
    }

    style
}

fn apply_prop(style: &mut ComputedStyle, prop: &CssProp) {
    match prop {
        CssProp::Display(d) => style.display = *d,
        CssProp::TextAlign(ta) => style.align = *ta,
        CssProp::TextIndent(ti) => style.text_indent = *ti,
        CssProp::FontWeightBold(b) => style.is_bold = *b,
        CssProp::FontStyleItalic(i) => style.is_italic = *i,
        CssProp::TextTransform(tt) => style.text_transform = *tt,
        CssProp::TextDecoration {
            underline,
            strikethrough,
        } => {
            style.is_underline = *underline;
            style.is_strikethrough = *strikethrough;
        }
        CssProp::VisibilityHidden(h) => style.is_hidden = *h,
        CssProp::ListStyleNone(n) => style.list_style_type_none = *n,
        CssProp::FontScale(fs) => style.font_scale = Some(*fs),
        CssProp::LineHeight(lh) => style.line_height = Some(*lh),
        CssProp::FontFamily(ff) => style.font_family = Some(ff.clone()),
        CssProp::VerticalAlign(va) => style.vertical_align = *va,
        CssProp::Margin(m) => merge_spacing(&mut style.margin, m),
        CssProp::Padding(p) => merge_spacing(&mut style.padding, p),
        CssProp::Border(b) => merge_border(&mut style.border, b),
        CssProp::Width(w) => style.width = Some(*w),
        CssProp::MaxWidth(mw) => style.max_width = Some(*mw),
        CssProp::Height(h) => style.height = Some(*h),
        CssProp::Color(c) => style.color = Some(*c),
        CssProp::BackgroundColor(bg) => style.background_color = Some(*bg),
        CssProp::WhiteSpaceNowrap(nw) => style.white_space_nowrap = *nw,
    }
}

fn merge_spacing(target: &mut BoxSpacing, src: &BoxSpacing) {
    if src.top.is_some() {
        target.top = src.top;
    }
    if src.right.is_some() {
        target.right = src.right;
    }
    if src.bottom.is_some() {
        target.bottom = src.bottom;
    }
    if src.left.is_some() {
        target.left = src.left;
    }
}

fn merge_border(target: &mut BorderStyle, src: &BorderStyle) {
    if src.width.is_some() {
        target.width = src.width;
    }
    if src.color.is_some() {
        target.color = src.color;
    }
    if src.radius.is_some() {
        target.radius = src.radius;
    }
}
