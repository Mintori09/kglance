use std::collections::HashMap;
use std::io::{Read, Seek};

use kglance_feature_common::parser::epub_css as css;
use kglance_feature_common::parser::html::{RawHtmlBlockMeta, extract_html_blocks_meta};
use kglance_markdown::parser::{Block, flatten_inlines, is_standalone_anchor_block};

use super::archive::read_archive_entry_string;
use super::opf::{extract_css_items, resolve_relative_path};

pub fn load_all_stylesheets<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    opf_xml: &str,
) -> HashMap<String, css::BlockStyle> {
    let css_hrefs = extract_css_items(opf_xml);
    let mut combined = HashMap::new();
    for href in css_hrefs {
        let resolved = resolve_relative_path(opf_path, &href);
        match read_archive_entry_string(archive, &resolved) {
            Ok(css_text) => {
                let parsed = css::parse_stylesheet(&css_text);
                combined.extend(parsed);
            }
            Err(e) => {
                eprintln!("[kglance-epub] Failed to read stylesheet '{resolved}': {e}");
            }
        }
    }
    combined
}

pub fn extract_blocks_styles(
    html: &str,
    blocks: &[Block],
    stylesheet_map: &HashMap<String, css::BlockStyle>,
) -> HashMap<usize, css::BlockStyle> {
    let coalesced_storage;
    let html_input = if html.contains("chapterNumber") || html.contains("chapternumber") {
        coalesced_storage =
            kglance_feature_common::parser::html::converter::coalesce_chapter_number_and_title(
                html,
            );
        &coalesced_storage
    } else {
        html
    };

    let metas = extract_html_blocks_meta(html_input, Some(stylesheet_map));
    let non_empty_metas: Vec<_> = metas.into_iter().filter(|m| !m.is_empty).collect();
    let mut styles = HashMap::new();
    let mut meta_idx = 0usize;
    let body_style = stylesheet_map.get("body");
    let mut last_list_style: Option<css::BlockStyle> = None;

    for (b_idx, block) in blocks.iter().enumerate() {
        if is_standalone_anchor_block(block) {
            continue;
        }

        let consumed_count = match block {
            Block::Image { .. } => 0,
            Block::Alert { .. } => 0,
            Block::List { ordered, items, .. } => {
                // If the next meta is an actual ul/ol tag, consume all consecutive list tags
                // of the same type that were merged into this single Markdown Block::List.
                // If it is 'p', this list was synthesized from multiple custom bullet paragraphs (O'Reilly).
                // If it is neither (or a continuation of an already-split list), it consumes 0 tags.
                if let Some(next_meta) = non_empty_metas.get(meta_idx) {
                    if next_meta.tag == "ul" || next_meta.tag == "ol" {
                        let expected_tag = next_meta.tag.as_str();
                        let mut count = 0;
                        while let Some(m) = non_empty_metas.get(meta_idx + count) {
                            if m.tag == expected_tag {
                                count += 1;
                            } else {
                                break;
                            }
                        }
                        count
                    } else if !*ordered && next_meta.tag == "p" && next_meta.is_custom_bullet {
                        items.len().max(1)
                    } else {
                        0
                    }
                } else {
                    0
                }
            }
            Block::Quote(items) => items.len().max(1),
            _ => 1,
        };

        if let Some(meta) = non_empty_metas.get(meta_idx) {
            let is_heading = is_heading_candidate(meta, block, stylesheet_map);
            let mut style = css::BlockStyle::default();
            if let Some(body) = body_style {
                style.line_height = body.line_height;
                style.font_family = body.font_family.clone();
                if body.align != css::TextAlign::Left {
                    style.align = body.align;
                }
            }
            let is_compatible_tag = match block {
                Block::Paragraph(..) => {
                    matches!(
                        meta.tag.as_str(),
                        "p" | "blockquote" | "aside" | "dd" | "dt"
                    )
                }
                Block::Heading { .. } => matches!(
                    meta.tag.as_str(),
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p"
                ),
                Block::CodeBlock { .. } | Block::Svg { .. } => matches!(meta.tag.as_str(), "pre"),
                Block::List { .. } => {
                    if consumed_count > 0 {
                        matches!(meta.tag.as_str(), "ul" | "ol")
                            || (meta.tag == "p" && meta.is_custom_bullet)
                    } else {
                        false
                    }
                }
                Block::Table(..) => matches!(meta.tag.as_str(), "table"),
                _ => true,
            };

            let block_style = if is_compatible_tag {
                css::resolve_block_style(
                    Some(meta.tag.as_str()),
                    &meta.classes,
                    &meta.child_classes,
                    meta.id.as_deref(),
                    meta.inline_style.as_deref(),
                    stylesheet_map,
                    is_heading,
                )
            } else if consumed_count == 0 && matches!(block, Block::List { .. }) {
                last_list_style.clone().unwrap_or_default()
            } else {
                css::BlockStyle::default()
            };
            css::merge_block_style(&mut style, &block_style);
            if matches!(block, Block::List { .. }) && consumed_count > 0 {
                last_list_style = Some(style.clone());
            }
            if style != css::BlockStyle::default() {
                styles.insert(b_idx, style);
            }
        } else if consumed_count == 0
            && matches!(block, Block::List { .. })
            && let Some(ref l_style) = last_list_style
        {
            styles.insert(b_idx, l_style.clone());
        }
        meta_idx += consumed_count;
    }

    styles
}

fn is_heading_candidate(
    meta: &RawHtmlBlockMeta,
    block: &Block,
    stylesheet_map: &HashMap<String, css::BlockStyle>,
) -> bool {
    if matches!(meta.tag.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
        || matches!(block, Block::Heading { .. })
    {
        return true;
    }

    if let Block::Paragraph(inlines) = block {
        let text = flatten_inlines(inlines);
        let text_trimmed = text.trim();
        let text_len = text_trimmed.chars().count();
        if text_len == 0 || text_len > 120 {
            return false;
        }

        let is_centered = meta.classes.iter().any(|c| {
            stylesheet_map
                .get(c)
                .is_some_and(|s| s.align == css::TextAlign::Center)
        }) || meta
            .inline_style
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains("center"));

        if is_centered {
            return true;
        }

        let has_heading_class = meta.classes.iter().any(|c| {
            let lower = c.to_ascii_lowercase();
            lower.contains("title")
                || lower.contains("chapter")
                || lower.contains("heading")
                || lower.contains("header")
                || (lower.starts_with('h')
                    && !lower[1..].is_empty()
                    && lower[1..].chars().all(|ch| ch.is_ascii_digit()))
        });

        if has_heading_class {
            return true;
        }

        let has_child_heading_class = meta.child_classes.iter().any(|c| {
            let lower = c.to_ascii_lowercase();
            lower.contains("title")
                || lower.contains("chapter")
                || lower.contains("heading")
                || lower.contains("header")
        });

        if has_child_heading_class {
            return true;
        }
    }

    false
}
