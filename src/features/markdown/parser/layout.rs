use std::collections::HashMap;

use super::Block;
use super::flatten::flatten_inlines_toc;
use super::layout_constants::{self as lc, heading_layout, scale_size};
use crate::core::TocEntry;
use crate::core::config::MarkdownLineBreakMode;

pub fn inlines_metrics(inlines: &[super::Inline]) -> (usize, usize) {
    inlines_metrics_with_mode(inlines, MarkdownLineBreakMode::default())
}

pub fn inlines_metrics_with_mode(
    inlines: &[super::Inline],
    mode: MarkdownLineBreakMode,
) -> (usize, usize) {
    let mut visual_units = 0;
    let mut explicit_newlines = 0;
    count_inlines_metrics(inlines, mode, &mut visual_units, &mut explicit_newlines);
    (visual_units, explicit_newlines + 1)
}

fn count_inlines_metrics(
    inlines: &[super::Inline],
    mode: MarkdownLineBreakMode,
    visual_units: &mut usize,
    explicit_newlines: &mut usize,
) {
    use super::Inline;
    for inline in inlines {
        match inline {
            Inline::Text(t) => {
                count_str_metrics(t, visual_units, explicit_newlines, true);
            }
            Inline::Bold(c)
            | Inline::Italic(c)
            | Inline::Strikethrough(c)
            | Inline::Underline(c)
            | Inline::Styled { content: c, .. } => {
                count_inlines_metrics(c, mode, visual_units, explicit_newlines);
            }
            Inline::Code(t) => {
                *visual_units += 2;
                count_str_metrics(t, visual_units, explicit_newlines, false);
            }
            Inline::Link { text, .. } => {
                count_inlines_metrics(text, mode, visual_units, explicit_newlines);
            }
            Inline::Image { alt, .. } => {
                count_str_metrics(alt, visual_units, explicit_newlines, false);
            }
            Inline::InlineMath(latex) | Inline::DisplayMath(latex) => {
                count_str_metrics(latex, visual_units, explicit_newlines, false);
            }
            Inline::FootnoteReference(label) => {
                *visual_units += 3 + label.len();
            }
            Inline::SoftBreak => {
                *visual_units += 1;
                match mode {
                    MarkdownLineBreakMode::Newline => {
                        *explicit_newlines += 1;
                    }
                    MarkdownLineBreakMode::Space => {}
                }
            }
            Inline::HardBreak => {
                *visual_units += 1;
                *explicit_newlines += 1;
            }
            Inline::Ruby { text, .. } => {
                count_str_metrics(text, visual_units, explicit_newlines, false);
            }
        }
    }
}

fn count_str_metrics(
    s: &str,
    visual_units: &mut usize,
    explicit_newlines: &mut usize,
    strip_anchors: bool,
) {
    if strip_anchors
        && (s.contains("<a") || s.contains("<A") || s.contains("</a") || s.contains("</A"))
    {
        let stripped = super::flatten::strip_anchor_tags(s);
        count_str_metrics(&stripped, visual_units, explicit_newlines, false);
        return;
    }
    for c in s.chars() {
        if c == '\n' {
            *explicit_newlines += 1;
        } else if ('\u{2E80}'..='\u{9FFF}').contains(&c)
            || ('\u{3040}'..='\u{30FF}').contains(&c)
            || ('\u{AC00}'..='\u{D7AF}').contains(&c)
            || ('\u{FF01}'..='\u{FF60}').contains(&c)
        {
            *visual_units += 2;
        } else {
            *visual_units += 1;
        }
    }
}

pub fn intrinsic_block_height(
    block: &Block,
    font_size: f32,
    block_index: usize,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
) -> f32 {
    intrinsic_block_height_with_mode(
        block,
        font_size,
        block_index,
        image_sizes,
        content_width,
        MarkdownLineBreakMode::default(),
    )
}

pub fn intrinsic_block_height_with_mode(
    block: &Block,
    font_size: f32,
    _block_index: usize,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) -> f32 {
    let scale = |s: f32| scale_size(s, font_size);
    let line = font_size * 1.55;
    let effective_width = if content_width > 0.0 {
        content_width
    } else {
        800.0
    };

    match block {
        Block::Heading { level, content, .. } => {
            let layout = heading_layout(*level, font_size);
            let div = if *level == 1 || *level == 2 {
                lc::DIVIDER_HEIGHT + lc::SECTION_SPACING
            } else {
                0.0
            };
            let (visual_units, explicit_lines) =
                inlines_metrics_with_mode(content, line_break_mode);
            let available_w = effective_width.max(100.0);
            let chars_per_line = (available_w / (layout.font_size * 0.50)).max(10.0) as usize;
            let wrapped_lines = (visual_units as f32 / chars_per_line as f32)
                .ceil()
                .max(1.0) as usize;
            let num_lines = explicit_lines.max(wrapped_lines) as f32;
            let text_h = num_lines * layout.font_size * 1.5;
            layout.padding_top + text_h + layout.padding_bottom + div
        }
        Block::Paragraph(inlines) => {
            let (visual_units, explicit_lines) =
                inlines_metrics_with_mode(inlines, line_break_mode);
            let available_w = effective_width.max(100.0);
            let chars_per_line = (available_w / (font_size * 0.50)).max(15.0) as usize;
            let wrapped_lines = (visual_units as f32 / chars_per_line as f32)
                .ceil()
                .max(1.0) as usize;
            let num_lines = explicit_lines.max(wrapped_lines) as f32;
            let pad_v = (lc::PARAGRAPH_PADDING_V * 2) as f32;
            num_lines * line + pad_v
        }
        Block::CodeBlock { lang: _, code, .. } => {
            let n = code.lines().count().max(1) as f32;
            let button_font_h = scale_size(lc::CODE_LABEL_BUTTON_FONT_SIZE, font_size);
            let top_bar = button_font_h
                + (lc::CODE_BUTTON_PADDING_V * 2).max(lc::CODE_TOP_BAR_PADDING_V * 2) as f32;
            let code_font_size = scale_size(lc::CODE_LINE_FONT_SIZE, font_size);
            let code_line_h = code_font_size * 1.5;
            let pad_v = (lc::CODE_PADDING * 2) as f32;
            top_bar + pad_v + n * code_line_h
        }
        Block::Table(t) => {
            let num_cols = if t.headers.is_empty() {
                t.rows.first().map_or(1, |r| r.len())
            } else {
                t.headers.len()
            }
            .max(1);
            let available_w = effective_width.max(100.0);
            let char_width = font_size * 0.50;

            let total_weight: u16 = if t.column_weights.is_empty() {
                num_cols as u16
            } else {
                t.column_weights.iter().sum()
            };

            let get_col_width = |col_idx: usize| -> f32 {
                let weight = t.column_weights.get(col_idx).copied().unwrap_or(1);
                let w = if total_weight > 0 {
                    (weight as f32 / total_weight as f32) * available_w
                } else {
                    available_w / num_cols as f32
                };
                w.max(50.0)
            };

            let row_height = scale(36.0);
            let mut total_lines = 0.0;

            if !t.headers.is_empty() {
                let header_lines = t
                    .headers
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        let col_w = get_col_width(i);
                        let approx_col_chars = (col_w / char_width).max(8.0) as usize;
                        let len = inlines_metrics(&cell.content).0;
                        (len / approx_col_chars + 1) as f32
                    })
                    .fold(1.0, f32::max);
                total_lines += header_lines;
            }

            for row in &t.rows {
                let row_lines = row
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        let col_w = get_col_width(i);
                        let approx_col_chars = (col_w / char_width).max(8.0) as usize;
                        let len = inlines_metrics(&cell.content).0;
                        (len / approx_col_chars + 1) as f32
                    })
                    .fold(1.0, f32::max);
                total_lines += row_lines;
            }

            if total_lines == 0.0 {
                total_lines = 1.0;
            }

            let toolbar_h = scale(28.0);
            let separator_count = if !t.headers.is_empty() && !t.rows.is_empty() {
                t.rows.len()
            } else if t.rows.len() > 1 {
                t.rows.len() - 1
            } else {
                0
            };
            let separator_h = separator_count as f32 * lc::DIVIDER_HEIGHT;
            toolbar_h + total_lines * row_height + separator_h
        }
        Block::List { items, .. } => {
            let mut total_h = 0.0;
            let available_w = (effective_width - lc::LIST_SUB_BLOCK_LEFT_PADDING).max(100.0);
            let chars_per_line = (available_w / (font_size * 0.50)).max(15.0) as usize;
            for item in items {
                let has_direct_content = !item.content.is_empty()
                    || item.is_task.is_some()
                    || item.sub_blocks.is_empty();
                let mut item_h = if has_direct_content {
                    let (visual_units, explicit_lines) =
                        inlines_metrics_with_mode(&item.content, line_break_mode);
                    let wrapped_lines = (visual_units as f32 / chars_per_line as f32)
                        .ceil()
                        .max(1.0) as usize;
                    let n = explicit_lines.max(wrapped_lines) as f32;
                    let item_pad = lc::LIST_ITEM_PADDING * 2.0;
                    n * line + item_pad
                } else {
                    0.0
                };
                for sb in &item.sub_blocks {
                    item_h += intrinsic_block_height_with_mode(
                        sb,
                        font_size,
                        _block_index,
                        image_sizes,
                        available_w,
                        line_break_mode,
                    ) + lc::LIST_ITEM_PADDING * 2.0;
                }
                total_h += item_h;
            }
            if items.len() > 1 {
                total_h += (items.len() - 1) as f32 * lc::LIST_ITEM_SPACING;
            }
            total_h.max(line)
        }
        Block::Quote(b) => {
            let inner_w = (effective_width - 24.0).max(100.0);
            let h: f32 = b
                .iter()
                .map(|b| {
                    intrinsic_block_height_with_mode(
                        b,
                        font_size,
                        _block_index,
                        image_sizes,
                        inner_w,
                        line_break_mode,
                    )
                })
                .sum();
            let spacing = if b.len() > 1 {
                (b.len() - 1) as f32 * lc::SECTION_SPACING
            } else {
                0.0
            };
            let pad_v = (lc::QUOTE_CONTENT_PADDING_V * 2) as f32;
            h + spacing + pad_v
        }
        Block::Alert { content, .. } => {
            let inner_w = (effective_width - 32.0).max(100.0);
            let h: f32 = content
                .iter()
                .map(|b| {
                    intrinsic_block_height_with_mode(
                        b,
                        font_size,
                        _block_index,
                        image_sizes,
                        inner_w,
                        line_break_mode,
                    )
                })
                .sum();
            let spacing = if content.len() > 1 {
                (content.len() - 1) as f32 * lc::SECTION_SPACING
            } else {
                0.0
            };
            let header_h = font_size * 0.95 + 6.0;
            header_h + h + spacing + 20.0
        }
        Block::FootnoteDefinition { content, .. } => {
            let h: f32 = content
                .iter()
                .map(|b| {
                    intrinsic_block_height_with_mode(
                        b,
                        font_size,
                        _block_index,
                        image_sizes,
                        effective_width,
                        line_break_mode,
                    )
                })
                .sum();
            h + 8.0
        }
        Block::Frontmatter(entries) => {
            let n = entries.len() as f32;
            let pad_v = 24.0;
            pad_v + n * scale(20.0)
        }
        Block::HorizontalRule => {
            let pad_v = (lc::HR_PADDING_V * 2) as f32;
            lc::DIVIDER_HEIGHT + pad_v
        }
        Block::Image {
            path,
            width,
            height,
            ..
        } => {
            let pad_v = (lc::IMAGE_PADDING_V * 2) as f32;
            let cached_size = image_sizes.get(path).copied().or_else(|| {
                std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|f| image_sizes.get(f).copied())
            });
            let (_dw, dh) =
                lc::compute_image_display_size(cached_size, *width, *height, lc::IMAGE_MAX_WIDTH);
            dh.unwrap_or(0.0) + pad_v
        }
        Block::InlineFlow { items, .. } => {
            let pad_v = (lc::IMAGE_PADDING_V * 2) as f32;
            let img_count = items
                .iter()
                .filter(|i| matches!(i, super::FlowItem::Image(_)))
                .count()
                .max(1) as f32;
            let max_h = items
                .iter()
                .filter_map(|flow_item| match flow_item {
                    super::FlowItem::Image(item) => {
                        let cached_size = image_sizes.get(&item.path).copied().or_else(|| {
                            std::path::Path::new(&item.path)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .and_then(|f| image_sizes.get(f).copied())
                        });
                        let slot_max_w = match item.width_percent {
                            Some(pct) => (lc::IMAGE_MAX_WIDTH * (pct / 100.0)).max(1.0),
                            None => (lc::IMAGE_MAX_WIDTH / img_count).max(1.0),
                        };
                        let (_dw, dh) = lc::compute_image_display_size(
                            cached_size,
                            item.width,
                            item.height,
                            slot_max_w,
                        );
                        dh
                    }
                    super::FlowItem::Text(_) => Some(font_size * 1.5),
                })
                .fold(0.0_f32, f32::max);
            max_h + pad_v
        }
        Block::Audio { .. } => 56.0,
        Block::Video { .. } => 196.0,
        Block::Mermaid { .. } | Block::Svg { .. } => 250.0,
        Block::Html(_) => {
            if super::flatten::is_standalone_anchor_block(block) {
                0.0
            } else {
                let pad_v = (lc::PARAGRAPH_PADDING_V * 2) as f32;
                lc::HTML_FONT_SIZE * 1.5 + pad_v
            }
        }
        Block::StyledHtml { text, style } => {
            if style.display == crate::features::common::parser::css::Display::None
                || style.is_hidden
            {
                return 0.0;
            }
            let styled_font_size = style
                .font_scale
                .map(|s| (font_size * s).max(8.0))
                .unwrap_or(font_size);
            let default_v = lc::PARAGRAPH_PADDING_V as f32;
            let margin_top = style.margin.top.unwrap_or(0.0).max(0.0);
            let margin_bottom = style.margin.bottom.unwrap_or(0.0).max(0.0);
            let margin_left = style.margin.left.unwrap_or(0.0).max(0.0);
            let margin_right = style.margin.right.unwrap_or(0.0).max(0.0);
            let pad_top = style.padding.top.unwrap_or(default_v);
            let pad_bottom = style.padding.bottom.unwrap_or(default_v);
            let pad_left = style.padding.left.unwrap_or(0.0);
            let pad_right = style.padding.right.unwrap_or(0.0);
            let border_w = style.border.width.unwrap_or(0.0);

            let available_w = (effective_width
                - margin_left
                - margin_right
                - pad_left
                - pad_right
                - border_w * 2.0)
                .max(100.0);
            let mut visual_units = 0;
            let mut explicit_newlines = 0;
            count_str_metrics(text, &mut visual_units, &mut explicit_newlines, false);
            let explicit_lines = explicit_newlines + 1;
            let chars_per_line = (available_w / (styled_font_size * 0.50)).max(15.0) as usize;
            let wrapped_lines = (visual_units as f32 / chars_per_line as f32)
                .ceil()
                .max(1.0) as usize;
            let num_lines = explicit_lines.max(wrapped_lines) as f32;
            let line_h = style
                .line_height
                .map(|lh| (styled_font_size * lh).max(styled_font_size * 1.2))
                .unwrap_or(styled_font_size * 1.55);

            margin_top + margin_bottom + pad_top + pad_bottom + border_w * 2.0 + num_lines * line_h
        }
        Block::Math(latex) => {
            let n = latex.lines().count().max(1) as f32;
            let pad_v = (lc::MATH_PADDING * 2) as f32;
            let math_font_size = scale_size(font_size * lc::MATH_FONT_SCALE, font_size);
            let mut extra_h = 0.0;
            // Formulas with fractions, summations, integrals, matrices or cases need extra vertical clearance
            if latex.contains(r"\frac") || latex.contains(r"\dfrac") {
                extra_h += math_font_size * 0.8;
            }
            if latex.contains(r"\sum") || latex.contains(r"\int") || latex.contains(r"\prod") {
                extra_h += math_font_size * 0.6;
            }
            if latex.contains(r"\begin{cases}")
                || latex.contains(r"\begin{matrix}")
                || latex.contains(r"\begin{pmatrix}")
                || latex.contains(r"\begin{bmatrix}")
                || latex.contains(r"\begin{aligned}")
                || latex.contains(r"\begin{array}")
            {
                extra_h += math_font_size * 0.5;
            }
            pad_v + n * math_font_size * 1.5 + extra_h
        }
    }
}

pub fn estimated_block_height(
    block: &Block,
    font_size: f32,
    block_index: usize,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
) -> f32 {
    estimated_block_height_with_next(
        block,
        None,
        font_size,
        block_index,
        image_sizes,
        content_width,
    )
}

pub fn estimated_block_height_with_next(
    block: &Block,
    next_block: Option<&Block>,
    font_size: f32,
    block_index: usize,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
) -> f32 {
    estimated_block_height_with_next_and_mode(
        block,
        next_block,
        font_size,
        block_index,
        image_sizes,
        content_width,
        MarkdownLineBreakMode::default(),
    )
}

pub fn estimated_block_height_with_next_and_mode(
    block: &Block,
    next_block: Option<&Block>,
    font_size: f32,
    block_index: usize,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) -> f32 {
    let margin = block_margin_with_next(block, next_block, font_size);
    intrinsic_block_height_with_mode(
        block,
        font_size,
        block_index,
        image_sizes,
        content_width,
        line_break_mode,
    ) + margin
}

/// Checks whether a block is a caption paragraph.
///
/// A paragraph is recognized as a caption if:
/// 1. It contains exclusively italic text (e.g. `[Inline::Italic(_)]`), or
/// 2. Its plain text content starts with `"Figure "`, `"Hình "`, `"Ảnh "`, or `"Table "`.
pub fn is_caption_paragraph(block: &Block) -> bool {
    let Block::Paragraph(inlines) = block else {
        return false;
    };
    if inlines.is_empty() {
        return false;
    }

    if inlines.len() == 1 && matches!(inlines[0], super::Inline::Italic(_)) {
        return true;
    }

    let flat = super::flatten::flatten_inlines(inlines);
    let trimmed = flat.trim_start();
    trimmed.starts_with("Figure ")
        || trimmed.starts_with("Hình ")
        || trimmed.starts_with("Ảnh ")
        || trimmed.starts_with("Table ")
}

/// Returns the bottom margin for a block, matching the view-layer spacing.
///
/// Defined here (mirroring `view::blocks::block_margin`) so that the parser
/// can estimate block heights without importing from the UI layer.
pub fn block_margin(block: &Block, font_size: f32) -> f32 {
    block_margin_with_next(block, None, font_size)
}

/// Returns the bottom margin for a block considering the upcoming block.
///
/// Specifically caps the visual distance between an image and following caption/text
/// paragraphs so the total gap does not exceed design limits.
pub fn block_margin_with_next(block: &Block, next_block: Option<&Block>, font_size: f32) -> f32 {
    if super::flatten::is_standalone_anchor_block(block)
        || matches!(
            block,
            Block::StyledHtml { style, .. }
                if style.display == crate::features::common::parser::css::Display::None
                    || style.is_hidden
        )
    {
        return 0.0;
    }

    if matches!(block, Block::Image { .. } | Block::InlineFlow { .. })
        && matches!(next_block, Some(Block::Paragraph(_)))
    {
        let next = next_block.unwrap();
        let max_gap = if is_caption_paragraph(next) {
            scale_size(lc::MAX_IMAGE_CAPTION_GAP, font_size)
        } else {
            scale_size(lc::MAX_IMAGE_TEXT_GAP, font_size)
        };
        let pad_deduction = lc::IMAGE_PADDING_BOTTOM + lc::PARAGRAPH_PADDING_TOP;
        return (max_gap - pad_deduction).max(0.0);
    }

    let base = match block {
        Block::Heading { level, .. } => match level {
            1 => lc::MARGIN_HEADING_H1,
            2 => lc::MARGIN_HEADING_H2,
            _ => lc::MARGIN_HEADING_DEFAULT,
        },
        Block::HorizontalRule => lc::MARGIN_HORIZONTAL_RULE,
        Block::CodeBlock { .. } => lc::MARGIN_CODE,
        Block::Table(_) => lc::MARGIN_TABLE,
        Block::Quote(_) => lc::MARGIN_QUOTE,
        Block::Alert { .. } => lc::MARGIN_ALERT,
        Block::FootnoteDefinition { .. } => lc::MARGIN_FOOTNOTE,
        Block::Frontmatter(_) => lc::MARGIN_FRONTMATTER,
        Block::Image { .. }
        | Block::InlineFlow { .. }
        | Block::Audio { .. }
        | Block::Video { .. } => lc::MARGIN_IMAGE,
        Block::Mermaid { .. } | Block::Svg { .. } => lc::MARGIN_MERMAID,
        Block::List { .. } => lc::MARGIN_LIST,
        Block::Paragraph(_) => lc::MARGIN_PARAGRAPH,
        Block::Html(_) | Block::StyledHtml { .. } => lc::MARGIN_HTML,
        Block::Math(_) => lc::MARGIN_MATH,
    };
    scale_size(base, font_size)
}

pub fn slugify(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    let mut last_dash = false;
    for c in text.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
            last_dash = false;
        } else if (c == ' ' || c == '-' || c == '_') && !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    if slug.ends_with('-') {
        slug.pop();
    }
    if slug.starts_with('-') {
        slug.remove(0);
    }
    slug
}

pub fn extract_toc_from_offsets(blocks: &[Block], offsets: &[f32]) -> Vec<TocEntry> {
    let mut toc = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        if let Block::Heading { level, content, .. } = block {
            let text = flatten_inlines_toc(content);
            let y_offset = offsets.get(i).copied().unwrap_or(0.0) + lc::CONTENT_PADDING;
            toc.push(TocEntry {
                level: *level,
                text,
                block_index: i,
                y_offset,
            });
        }
    }
    toc
}

pub fn extract_toc(
    blocks: &[Block],
    font_size: f32,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
) -> Vec<TocEntry> {
    extract_toc_with_mode(
        blocks,
        font_size,
        image_sizes,
        content_width,
        MarkdownLineBreakMode::default(),
    )
}

pub fn extract_toc_with_mode(
    blocks: &[Block],
    font_size: f32,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) -> Vec<TocEntry> {
    let mut toc = Vec::new();
    let mut y: f32 = lc::CONTENT_PADDING;
    for (i, block) in blocks.iter().enumerate() {
        if let Block::Heading { level, content, .. } = block {
            let text = flatten_inlines_toc(content);
            toc.push(TocEntry {
                level: *level,
                text,
                block_index: i,
                y_offset: y,
            });
        }
        y += estimated_block_height_with_next_and_mode(
            block,
            blocks.get(i + 1),
            font_size,
            i,
            image_sizes,
            content_width,
            line_break_mode,
        );
    }
    toc
}

pub fn rescale_markdown_scroll_y(
    blocks: &[Block],
    old_scroll_y: f32,
    old_font_size: f32,
    new_font_size: f32,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
) -> f32 {
    rescale_markdown_scroll_y_with_mode(
        blocks,
        old_scroll_y,
        old_font_size,
        new_font_size,
        image_sizes,
        content_width,
        MarkdownLineBreakMode::default(),
    )
}

pub fn rescale_markdown_scroll_y_with_mode(
    blocks: &[Block],
    old_scroll_y: f32,
    old_font_size: f32,
    new_font_size: f32,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) -> f32 {
    if blocks.is_empty() || old_scroll_y <= 0.0 {
        return 0.0;
    }

    let mut current_y = 0.0;
    let mut target_block_idx = 0;
    let mut progress = 0.0;

    for (i, block) in blocks.iter().enumerate() {
        let h = estimated_block_height_with_next_and_mode(
            block,
            blocks.get(i + 1),
            old_font_size,
            i,
            image_sizes,
            content_width,
            line_break_mode,
        );
        if old_scroll_y < current_y + h || i == blocks.len() - 1 {
            target_block_idx = i;
            let offset_inside_block = (old_scroll_y - current_y).max(0.0);
            progress = if h > 0.0 {
                (offset_inside_block / h).clamp(0.0, 1.0)
            } else {
                0.0
            };
            break;
        }
        current_y += h;
    }

    let mut new_y = 0.0;
    for (i, block) in blocks.iter().enumerate() {
        let new_h = estimated_block_height_with_next_and_mode(
            block,
            blocks.get(i + 1),
            new_font_size,
            i,
            image_sizes,
            content_width,
            line_break_mode,
        );
        if i == target_block_idx {
            return (new_y + progress * new_h).max(0.0);
        }
        new_y += new_h;
    }

    new_y.max(0.0)
}

pub fn calculate_column_weights(
    headers: &[super::TableCell],
    rows: &[Vec<super::TableCell>],
) -> Vec<u16> {
    let n = headers.len();
    if n == 0 {
        return vec![];
    }

    let mut max_lens = vec![0usize; n];
    for (i, header) in headers.iter().enumerate() {
        max_lens[i] = inlines_metrics(&header.content).0;
    }
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(n) {
            max_lens[i] = max_lens[i].max(inlines_metrics(&cell.content).0);
        }
    }

    let total: usize = max_lens.iter().sum();
    if total == 0 {
        return vec![1; n];
    }

    max_lens
        .iter()
        .map(|&length| {
            let weight = ((length as f32 / total as f32) * 100.0).round() as u16;
            weight.max(1)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::markdown::parser::Inline;

    #[test]
    fn test_inlines_metrics_with_mode_soft_break() {
        let inlines = vec![
            Inline::Text("a".to_string()),
            Inline::SoftBreak,
            Inline::Text("b".to_string()),
        ];
        assert_eq!(
            inlines_metrics_with_mode(&inlines, MarkdownLineBreakMode::Newline),
            (3, 2)
        );
        assert_eq!(
            inlines_metrics_with_mode(&inlines, MarkdownLineBreakMode::Space),
            (3, 1)
        );
    }

    #[test]
    fn test_paragraph_height_scales_with_content_width() {
        let long_text = "This is a long test paragraph meant to test wrapping behavior across different container widths. ".repeat(5);
        let block = Block::Paragraph(vec![Inline::Text(long_text)]);
        let image_sizes = HashMap::new();

        let h_wide = estimated_block_height(&block, 14.0, 0, &image_sizes, 1200.0);
        let h_narrow = estimated_block_height(&block, 14.0, 0, &image_sizes, 300.0);

        // Narrow container must wrap more lines, resulting in a taller block
        assert!(
            h_narrow > h_wide,
            "Narrow height ({}) should be greater than wide height ({})",
            h_narrow,
            h_wide
        );
    }

    #[test]
    fn test_math_block_height_estimation() {
        let image_sizes = HashMap::new();
        let font_size = 14.0;

        let simple_math = Block::Math("E = mc^2".to_string());
        let h_simple = estimated_block_height(&simple_math, font_size, 0, &image_sizes, 800.0);

        let complex_fraction = Block::Math(r"\frac{a + b}{c + d}".to_string());
        let h_frac = estimated_block_height(&complex_fraction, font_size, 0, &image_sizes, 800.0);

        let complex_sum = Block::Math(r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}".to_string());
        let h_sum = estimated_block_height(&complex_sum, font_size, 0, &image_sizes, 800.0);

        let multiline_cases = Block::Math(
            "\\begin{cases}\n0 & \\text{if even} \\\\\n1 & \\text{if odd}\n\\end{cases}"
                .to_string(),
        );
        let h_cases = estimated_block_height(&multiline_cases, font_size, 0, &image_sizes, 800.0);

        // Complex formulas with fractions or summations should have greater estimated height than simple flat formulas
        assert!(
            h_frac > h_simple,
            "Fraction height ({h_frac}) should exceed simple height ({h_simple})"
        );
        assert!(
            h_sum > h_frac,
            "Summation + fraction height ({h_sum}) should exceed single fraction height ({h_frac})"
        );
        assert!(
            h_cases > h_simple,
            "Multiline cases height ({h_cases}) should exceed simple height ({h_simple})"
        );
    }

    #[test]
    fn test_image_block_height_filename_fallback() {
        let mut image_sizes = HashMap::new();
        image_sizes.insert("sample_photo.jpg".to_string(), (800, 600));

        let block = Block::Image {
            alt: "photo".into(),
            path: "/path/to/nested/vault/sample_photo.jpg".into(),
            width: None,
            height: None,
            link_url: None,
        };

        let h = estimated_block_height(&block, 14.0, 0, &image_sizes, 800.0);
        // Display height with 800x600 scaled to max_width 600 is 450 + padding (16) + margin (8) = 474
        assert_eq!(
            h, 474.0,
            "Image block height should resolve through filename fallback"
        );
    }

    #[test]
    fn test_image_row_height_uses_max_item_height() {
        let mut image_sizes = HashMap::new();
        image_sizes.insert("a.png".to_string(), (800, 400));
        image_sizes.insert("b.png".to_string(), (800, 600));

        let block = Block::InlineFlow {
            items: vec![
                super::super::FlowItem::Image(super::super::ImageRowItem {
                    alt: "A".into(),
                    path: "a.png".into(),
                    link_url: None,
                    width: None,
                    width_percent: Some(49.0),
                    height: None,
                }),
                super::super::FlowItem::Image(super::super::ImageRowItem {
                    alt: "B".into(),
                    path: "b.png".into(),
                    link_url: None,
                    width: None,
                    width_percent: Some(49.0),
                    height: None,
                }),
            ],
            align_center: true,
        };

        let h = estimated_block_height(&block, 14.0, 0, &image_sizes, 800.0);
        // slot_max_w = 600 * 0.49 = 294; b.png (800x600) scaled to 294 -> 220.5 + padding (16) + margin (8) = 244.5
        assert_eq!(h, 244.5);
    }

    #[test]
    fn test_styled_html_height_accounts_for_wrapping_padding_border_and_scale() {
        use crate::features::common::parser::css::{
            BorderStyle, BoxSpacing, ComputedStyle, Display,
        };

        let image_sizes = HashMap::new();
        let long_text =
            "Styled HTML block content that wraps across multiple lines in narrow viewports. "
                .repeat(4);
        let styled = Block::StyledHtml {
            text: long_text.clone(),
            style: Box::new(ComputedStyle {
                font_scale: Some(1.5),
                padding: BoxSpacing {
                    top: Some(20.0),
                    bottom: Some(20.0),
                    left: Some(16.0),
                    right: Some(16.0),
                },
                border: BorderStyle {
                    width: Some(2.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
        };

        let h_wide = estimated_block_height(&styled, 14.0, 0, &image_sizes, 1000.0);
        let h_narrow = estimated_block_height(&styled, 14.0, 0, &image_sizes, 320.0);
        assert!(
            h_narrow > h_wide,
            "narrow ({h_narrow}) should exceed wide ({h_wide})"
        );

        let plain_html = Block::Html(long_text);
        let h_plain = estimated_block_height(&plain_html, 14.0, 0, &image_sizes, 1000.0);
        assert!(
            h_wide > h_plain,
            "styled multiline ({h_wide}) should exceed single-line Html ({h_plain})"
        );

        let hidden = Block::StyledHtml {
            text: "hidden".to_string(),
            style: Box::new(ComputedStyle {
                display: Display::None,
                ..Default::default()
            }),
        };
        assert_eq!(
            estimated_block_height(&hidden, 14.0, 0, &image_sizes, 800.0),
            0.0
        );
    }
}
