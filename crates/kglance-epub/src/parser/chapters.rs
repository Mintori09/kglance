use std::io::{Read, Seek};

use kglance_feature_common::parser::html::{
    convert_html_to_markdown, decode_html_entities, extract_chapter_title_from_html,
    extract_headings_from_html,
};
use kglance_markdown::parser::{Block, Inline, parse_to_blocks};

use super::anchor_match::{blocks_contain_meaningful_text, find_block_index};
use super::archive::read_archive_entry_string;
use super::image::extract_filename;
use super::loader::{parse_chapter_content, resolve_epub_media_blocks};
use super::ncx::NcxNavPoint;
use super::opf::resolve_relative_path;
use super::types::ParsedEpubChapter;

pub(super) fn build_lazy_chapters_from_ncx<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    ncx_entries: &[NcxNavPoint],
    spine_items: &[String],
    book_title: &str,
) -> Vec<ParsedEpubChapter> {
    let mut chapters = Vec::new();

    let first_ncx_file = ncx_entries.first().map(|e| e.2.as_str());
    let mut preamble_items: Vec<&str> = Vec::new();

    if let Some(first_file) = first_ncx_file {
        for spine_item in spine_items {
            let item_filename = extract_filename(spine_item);
            let first_filename = extract_filename(first_file);
            if spine_item == first_file || item_filename == first_filename {
                break;
            }
            preamble_items.push(spine_item.as_str());
        }
    }

    let has_preamble = !preamble_items.is_empty();

    for (idx, item_path) in preamble_items.into_iter().enumerate() {
        let is_first = idx == 0;
        let resolved_path = resolve_relative_path(opf_path, item_path);
        let html_opt = read_archive_entry_string(archive, &resolved_path).ok();
        let blocks = if is_first {
            let html = html_opt.as_deref().unwrap_or_default();
            let md = convert_html_to_markdown(html);
            parse_to_blocks(&md)
        } else {
            Vec::new()
        };

        let lower_path = item_path.to_ascii_lowercase();
        let title = html_opt
            .as_deref()
            .and_then(|html| extract_chapter_title_from_html(html, book_title))
            .filter(|t| {
                let lower = t.to_ascii_lowercase();
                !lower_path.contains("cover")
                    || (!lower.contains("untitled")
                        && !lower.contains("unknown")
                        && lower != "cover"
                        && !book_title.to_ascii_lowercase().contains(&lower))
            })
            .map(|t| decode_html_entities(&t))
            .unwrap_or_else(|| {
                if lower_path.contains("cover") {
                    "Cover".to_string()
                } else if lower_path.contains("titlepage") {
                    "Title Page".to_string()
                } else {
                    format!("Section {}", idx + 1)
                }
            });

        chapters.push((title, 1, None, item_path.to_string(), blocks));
    }

    for (index, entry) in ncx_entries.iter().enumerate() {
        let (label, level, file_part, anchor) = entry;
        let clean_title = decode_html_entities(label);

        // If no preamble existed, the first NCX entry is the initial chapter (load its blocks)
        let blocks = if !has_preamble && index == 0 {
            parse_chapter_content(archive, opf_path, file_part, anchor.as_deref())
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        chapters.push((
            clean_title,
            *level,
            anchor.clone(),
            file_part.clone(),
            blocks,
        ));
    }

    // If initial chapter (Chapter 0) lacks meaningful text (e.g. only cover image or empty anchors),
    // proactively load blocks for the first chapter with actual readable content
    // and share blocks across all chapters sharing the same HTML file.
    let needs_content = chapters
        .first()
        .map(|ch| !blocks_contain_meaningful_text(&ch.4))
        .unwrap_or(false);

    if needs_content {
        for ch in chapters.iter_mut() {
            if !ch.3.is_empty() {
                let resolved = resolve_relative_path(opf_path, &ch.3);
                if let Ok(html) = read_archive_entry_string(archive, &resolved) {
                    let md = convert_html_to_markdown(&html);
                    let mut blocks = parse_to_blocks(&md);
                    resolve_epub_media_blocks(&mut blocks, &resolved);
                    if blocks_contain_meaningful_text(&blocks) {
                        ch.4 = blocks;
                        break;
                    }
                }
            }
        }

        if let Some(found_idx) = chapters.iter().position(|ch| !ch.4.is_empty()) {
            let found_href = chapters[found_idx].3.clone();
            let found_blocks = std::mem::take(&mut chapters[found_idx].4);
            for (idx, target) in chapters.iter_mut().enumerate() {
                if idx != found_idx && target.3 == found_href {
                    target.4 = found_blocks.clone();
                }
            }
            chapters[found_idx].4 = found_blocks;
        }
    }

    chapters
}

pub(super) fn build_lazy_chapters_from_spine<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    spine_items: &[String],
    book_title: &str,
) -> Vec<ParsedEpubChapter> {
    let mut chapters = Vec::new();

    for (index, item_path) in spine_items.iter().enumerate() {
        if index == 0 {
            let resolved_path = resolve_relative_path(opf_path, item_path);
            if let Ok(html) = read_archive_entry_string(archive, &resolved_path) {
                let markdown_text = convert_html_to_markdown(&html);
                let blocks = parse_to_blocks(&markdown_text);
                let headings = extract_headings_from_html(&html);

                if !headings.is_empty() {
                    let total_headings = headings.len();
                    let mut last_end = 0;

                    for (h_idx, h) in headings.iter().enumerate() {
                        let start_idx =
                            find_block_index(&blocks[last_end..], h.id.as_deref(), Some(&h.title))
                                .map(|offset| last_end + offset)
                                .unwrap_or(last_end);

                        let end_idx = headings.get(h_idx + 1).and_then(|next_h| {
                            find_block_index(
                                &blocks[start_idx..],
                                next_h.id.as_deref(),
                                Some(&next_h.title),
                            )
                            .map(|offset| start_idx + offset)
                        });

                        let chapter_blocks = match end_idx {
                            Some(end) if end > start_idx => {
                                last_end = end;
                                blocks[start_idx..end].to_vec()
                            }
                            Some(_) => Vec::new(),
                            None if h_idx + 1 == total_headings => {
                                last_end = blocks.len();
                                blocks[start_idx..].to_vec()
                            }
                            None => Vec::new(),
                        };

                        chapters.push((
                            h.title.clone(),
                            h.level,
                            h.id.clone(),
                            item_path.clone(),
                            chapter_blocks,
                        ));
                    }
                } else {
                    let clean_title = extract_chapter_title_from_html(&html, book_title)
                        .map(|t| decode_html_entities(&t))
                        .unwrap_or_else(|| "Chapter 1".to_string());

                    chapters.push((clean_title, 1, None, item_path.clone(), blocks));
                }
            } else {
                chapters.push((
                    "Chapter 1".to_string(),
                    1,
                    None,
                    item_path.clone(),
                    Vec::new(),
                ));
            }
        } else {
            let clean_title = format!("Chapter {}", index + 1);
            chapters.push((clean_title, 1, None, item_path.clone(), Vec::new()));
        }
    }

    chapters
}

pub(super) fn create_fallback_chapter() -> ParsedEpubChapter {
    (
        "Chapter 1".to_string(),
        1,
        None,
        String::new(),
        vec![Block::Paragraph(vec![Inline::Text(
            "[No readable content found in EPUB]".to_string(),
        )])],
    )
}
