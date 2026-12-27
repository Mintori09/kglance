pub use kglance_feature_common::parser::epub_css as css;
mod html;
mod image;
pub use kglance_epub::parser::{math, ncx, opf};

pub use image::{
    extract_filename, extract_images_from_blocks, extract_selective_images, is_image_extension,
    is_potential_cover_image,
};
pub use math::{extract_latex_from_svg, process_chapter_math_in_html, replace_math_images_in_html};

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

use rayon::prelude::*;

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::{ParsedContent, ParsedEpubChapter};
use crate::features::markdown::parser::{
    Block, Inline, flatten_inlines, is_standalone_anchor_block, parse_to_blocks,
};

use html::{
    RawHtmlBlockMeta, convert_html_to_markdown, convert_html_to_markdown_with_stylesheet,
    decode_html_entities, extract_chapter_title_from_html, extract_headings_from_html,
    extract_html_blocks_meta, extract_tag_content,
};
use ncx::{NcxNavPoint, decode_url_component, extract_epub3_navpoints, extract_ncx_navpoints};
use opf::{
    extract_cover_image_href, extract_css_items, extract_nav_href, extract_ncx_href,
    extract_opf_path, extract_spine_items, resolve_relative_path,
};

const DEFAULT_TITLE: &str = "Unknown Title";
const DEFAULT_AUTHOR: &str = "Unknown Author";

pub struct EpubParser;

pub fn parse_chapter_content<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    file_href: &str,
    _anchor: Option<&str>,
) -> Result<Vec<Block>, ParseError> {
    let resolved_path = resolve_relative_path(opf_path, file_href);
    let html = read_archive_entry_string(archive, &resolved_path)?;
    let html = process_chapter_math_in_html(&html, archive, &resolved_path);
    let md = convert_html_to_markdown(&html);
    let mut blocks = parse_to_blocks(&md);
    resolve_epub_media_blocks(&mut blocks, &resolved_path);
    Ok(blocks)
}

pub type LoadedChapterContent = (
    Vec<Block>,
    HashMap<String, Vec<u8>>,
    HashMap<usize, css::BlockStyle>,
);

pub fn load_chapter_content_and_images_cached(
    path: &Path,
    file_href: &str,
    _anchor: Option<&str>,
    cached_stylesheets: Option<&HashMap<String, css::BlockStyle>>,
) -> Result<
    (
        LoadedChapterContent,
        Option<HashMap<String, css::BlockStyle>>,
    ),
    ParseError,
> {
    let file = File::open(path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let reader = BufReader::new(file);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let opf_path = read_container_opf_path(&mut archive)?;

    let mut fallback_map = None;
    let stylesheet_map = if let Some(cached) = cached_stylesheets {
        cached
    } else {
        let opf_xml = read_archive_entry_string(&mut archive, &opf_path).unwrap_or_default();
        fallback_map.insert(load_all_stylesheets(&mut archive, &opf_path, &opf_xml))
    };

    let resolved_path = resolve_relative_path(&opf_path, file_href);
    let html = read_archive_entry_string(&mut archive, &resolved_path)?;
    let html = process_chapter_math_in_html(&html, &mut archive, &resolved_path);
    let md = convert_html_to_markdown_with_stylesheet(&html, stylesheet_map);
    let mut blocks = parse_to_blocks(&md);
    resolve_epub_media_blocks(&mut blocks, &resolved_path);
    let styles = extract_blocks_styles(&html, &blocks, stylesheet_map);

    let images = extract_selective_images(&mut archive, &opf_path, None, &blocks, Some(file_href));
    Ok(((blocks, images, styles), fallback_map))
}

fn resolve_epub_media_blocks(blocks: &mut [Block], chapter_path: &str) {
    for block in blocks {
        match block {
            Block::Audio { src, .. } | Block::Video { src, .. } => {
                let trimmed = src.trim();
                if !trimmed.starts_with("http://")
                    && !trimmed.starts_with("https://")
                    && !trimmed.starts_with("HTTP://")
                    && !trimmed.starts_with("HTTPS://")
                    && !trimmed.starts_with("epub-media://")
                {
                    let resolved = resolve_relative_path(chapter_path, trimmed);
                    if !resolved.is_empty() && !resolved.starts_with("..") {
                        *src = format!("epub-media://{resolved}");
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn load_chapter_content_and_images_from_epub(
    path: &Path,
    file_href: &str,
    anchor: Option<&str>,
) -> Result<LoadedChapterContent, ParseError> {
    load_chapter_content_and_images_cached(path, file_href, anchor, None).map(|(c, _)| c)
}

pub fn load_chapter_from_epub(
    path: &Path,
    file_href: &str,
    anchor: Option<&str>,
) -> Result<Vec<Block>, ParseError> {
    let file = File::open(path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let reader = BufReader::new(file);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let opf_path = read_container_opf_path(&mut archive)?;
    parse_chapter_content(&mut archive, &opf_path, file_href, anchor)
}

pub type LoadedAllChaptersContent = (
    Vec<crate::core::types::EpubChapterInfo>,
    HashMap<String, Vec<u8>>,
    HashMap<usize, css::BlockStyle>,
);

pub fn load_all_stylesheets<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    opf_xml: &str,
) -> HashMap<String, css::BlockStyle> {
    let css_hrefs = extract_css_items(opf_xml);
    let mut combined = HashMap::new();
    for href in css_hrefs {
        let resolved = resolve_relative_path(opf_path, &href);
        if let Ok(css_text) = read_archive_entry_string(archive, &resolved) {
            let parsed = css::parse_stylesheet(&css_text);
            combined.extend(parsed);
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
            crate::features::common::parser::html::converter::coalesce_chapter_number_and_title(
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

pub fn load_all_chapters_and_images_from_epub(
    path: &Path,
    chapters: &[crate::core::types::EpubChapterInfo],
) -> Result<LoadedAllChaptersContent, ParseError> {
    let file = File::open(path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let reader = BufReader::new(file);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let opf_path = read_container_opf_path(&mut archive)?;
    let opf_xml = read_archive_entry_string(&mut archive, &opf_path).unwrap_or_default();
    let stylesheet_map = load_all_stylesheets(&mut archive, &opf_path, &opf_xml);

    // 1. Identify all unique file hrefs that need to be read/parsed
    let mut needed_hrefs = HashSet::new();
    for ch in chapters {
        if !ch.file_href.is_empty() {
            needed_hrefs.insert(ch.file_href.clone());
        }
    }

    // 2. Read distinct XHTML files in 1 sequential pass from the zip archive
    let mut raw_files: Vec<(String, String)> = Vec::with_capacity(needed_hrefs.len());
    for href in needed_hrefs {
        let resolved = resolve_relative_path(&opf_path, &href);
        if let Ok(content) = read_archive_entry_string(&mut archive, &resolved) {
            let processed_content = process_chapter_math_in_html(&content, &mut archive, &resolved);
            raw_files.push((href, processed_content));
        }
    }

    // 3. Parse HTML to markdown, blocks, and block styles in parallel using rayon
    let parsed_files: HashMap<String, (Vec<Block>, HashMap<usize, css::BlockStyle>)> = raw_files
        .into_par_iter()
        .map(|(href, html)| {
            let md = convert_html_to_markdown_with_stylesheet(&html, &stylesheet_map);
            let mut blocks = parse_to_blocks(&md);
            resolve_epub_media_blocks(&mut blocks, &href);
            let styles = extract_blocks_styles(&html, &blocks, &stylesheet_map);
            (href, (blocks, styles))
        })
        .collect();

    // 4. Construct the loaded chapter list, combined continuous styles, and collect all referenced images
    let mut loaded_chapters = Vec::with_capacity(chapters.len());
    let mut target_names: HashSet<String> = HashSet::new();
    let mut target_to_orig: HashMap<String, Vec<String>> = HashMap::new();
    let mut seen_image_files: HashSet<String> = HashSet::new();

    for ch in chapters {
        let blocks = if let Some((parsed_b, _)) = parsed_files.get(&ch.file_href) {
            parsed_b.clone()
        } else if !ch.blocks.is_empty() {
            ch.blocks.clone()
        } else {
            Vec::new()
        };

        if !blocks.is_empty() {
            let should_extract = if !ch.file_href.is_empty() {
                seen_image_files.insert(ch.file_href.clone())
            } else {
                true
            };

            if should_extract {
                let block_imgs = extract_images_from_blocks(&blocks);
                for img in block_imgs {
                    if !ch.file_href.is_empty() {
                        let ch_resolved = resolve_relative_path(&ch.file_href, &img);
                        let full_resolved = resolve_relative_path(&opf_path, &ch_resolved);
                        let origs = target_to_orig.entry(full_resolved.clone()).or_default();
                        if !origs.contains(&img) {
                            origs.push(img.clone());
                        }
                        let origs = target_to_orig.entry(ch_resolved.clone()).or_default();
                        if !origs.contains(&img) {
                            origs.push(img.clone());
                        }
                        target_names.insert(full_resolved);
                        target_names.insert(ch_resolved);
                    }
                    let resolved = resolve_relative_path(&opf_path, &img);
                    let origs = target_to_orig.entry(resolved.clone()).or_default();
                    if !origs.contains(&img) {
                        origs.push(img.clone());
                    }
                    target_names.insert(resolved);
                    let filename = extract_filename(&img);
                    target_names.insert(filename);
                    target_names.insert(img);
                }
            }
        }

        loaded_chapters.push(crate::core::types::EpubChapterInfo {
            title: ch.title.clone(),
            level: ch.level,
            anchor: ch.anchor.clone(),
            file_href: ch.file_href.clone(),
            blocks,
        });
    }

    // Map styles into continuous block offset coordinates matching build_continuous_blocks
    let mut continuous_styles: HashMap<usize, css::BlockStyle> = HashMap::new();
    let mut seen_file_offsets: HashSet<String> = HashSet::new();
    let (_, chapter_offsets) =
        crate::features::epub::state::build_continuous_blocks(&loaded_chapters);

    for (ch_idx, ch) in loaded_chapters.iter().enumerate() {
        if ch.blocks.is_empty() {
            continue;
        }
        if !ch.file_href.is_empty() && !seen_file_offsets.insert(ch.file_href.clone()) {
            continue;
        }

        let Some((_, chapter_styles)) = parsed_files.get(&ch.file_href) else {
            continue;
        };

        let Some(&start_idx) = chapter_offsets.get(ch_idx) else {
            continue;
        };

        let header_count =
            crate::features::epub::anchor::chapter_header_blocks_count(&loaded_chapters, ch_idx);
        let block_start = start_idx + header_count;

        for (&local_idx, style) in chapter_styles {
            continuous_styles.insert(block_start + local_idx, style.clone());
        }
    }

    // 5. Extract all matching images in a single pass over archive.file_names()
    let file_names: Vec<String> = archive
        .file_names()
        .flatten()
        .map(|name| name.into_owned())
        .collect();
    let mut all_images = HashMap::new();

    for name in file_names {
        let filename = extract_filename(&name);
        let matches_target = target_names.contains(&name) || target_names.contains(&filename);
        let matches_cover = is_potential_cover_image(&name, false);

        if is_image_extension(&name)
            && (matches_target || matches_cover)
            && let Ok(mut file) = archive.by_name(&name)
        {
            let mut buffer = Vec::new();
            if file.read_to_end(&mut buffer).is_ok() {
                if filename != name {
                    all_images
                        .entry(filename.clone())
                        .or_insert_with(|| buffer.clone());
                }
                if let Some(origs) = target_to_orig.get(&name) {
                    for orig in origs {
                        if orig != &name && orig != &filename {
                            all_images
                                .entry(orig.clone())
                                .or_insert_with(|| buffer.clone());
                        }
                    }
                }
                all_images.entry(name).or_insert(buffer);
            }
        }
    }

    Ok((loaded_chapters, all_images, continuous_styles))
}

pub fn load_images_for_blocks_from_epub(
    archive: &mut zip::ZipArchive<impl Read + Seek>,
    opf_path: &str,
    blocks: &[Block],
    chapter_file_href: Option<&str>,
) -> HashMap<String, Vec<u8>> {
    extract_selective_images(archive, opf_path, None, blocks, chapter_file_href)
}

pub const EXTENSIONS: &[&str] = &["epub"];

impl PreviewParser for EpubParser {
    fn supported_extensions(&self) -> &[&str] {
        EXTENSIONS
    }

    fn capabilities(&self) -> kglance_core::ParserCapabilities {
        kglance_core::ParserCapabilities {
            is_slow: false,
            max_file_size: 500 * kglance_core::storage::limit::MB,
            allow_preload: false,
        }
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let file = File::open(path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
        let reader = BufReader::new(file);
        let mut archive =
            zip::ZipArchive::new(reader).map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        let opf_path = read_container_opf_path(&mut archive)?;
        let opf_xml = read_archive_entry_string(&mut archive, &opf_path)?;

        let title =
            extract_tag_content(&opf_xml, "dc:title").unwrap_or_else(|| DEFAULT_TITLE.to_string());
        let author = extract_tag_content(&opf_xml, "dc:creator")
            .unwrap_or_else(|| DEFAULT_AUTHOR.to_string());

        let spine_items = extract_spine_items(&opf_xml);
        let ncx_href = extract_ncx_href(&opf_xml);
        let nav_href = extract_nav_href(&opf_xml);

        let mut nav_entries = ncx_href
            .and_then(|href| {
                let resolved = resolve_relative_path(&opf_path, &href);
                read_archive_entry_string(&mut archive, &resolved).ok()
            })
            .map(|xml| extract_ncx_navpoints(&xml))
            .unwrap_or_default();

        if nav_entries.is_empty()
            && let Some(ref href) = nav_href
        {
            let resolved = resolve_relative_path(&opf_path, href);
            if let Ok(xml) = read_archive_entry_string(&mut archive, &resolved) {
                nav_entries = extract_epub3_navpoints(&xml);
                for entry in &mut nav_entries {
                    if entry.2.is_empty() {
                        entry.2 = href.clone();
                    }
                }
            }
        }

        let mut chapters = if !nav_entries.is_empty() {
            build_lazy_chapters_from_ncx(
                &mut archive,
                &opf_path,
                &nav_entries,
                &spine_items,
                &title,
            )
        } else {
            build_lazy_chapters_from_spine(&mut archive, &opf_path, &spine_items, &title)
        };

        if chapters.is_empty() {
            chapters.push(create_fallback_chapter());
        }

        let cover_href = extract_cover_image_href(&opf_xml);
        let first_chapter = chapters.first();
        let initial_blocks = first_chapter.map(|ch| ch.4.as_slice()).unwrap_or(&[]);
        let first_chapter_href = first_chapter.map(|ch| ch.3.as_str());
        let mut images = extract_selective_images(
            &mut archive,
            &opf_path,
            cover_href.as_deref(),
            initial_blocks,
            first_chapter_href,
        );

        // Also extract images for any other chapters that have preloaded blocks
        for ch in chapters.iter().skip(1) {
            if !ch.4.is_empty() {
                let ch_images = extract_selective_images(
                    &mut archive,
                    &opf_path,
                    None,
                    &ch.4,
                    Some(ch.3.as_str()),
                );
                images.extend(ch_images);
            }
        }

        Ok(ParsedContent::Epub {
            title,
            author,
            chapters,
            images,
        })
    }
}

fn read_container_opf_path<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<String, ParseError> {
    let xml = read_archive_entry_string(archive, "META-INF/container.xml")
        .map_err(|_| ParseError::ParseFailed("Missing META-INF/container.xml".into()))?;

    extract_opf_path(&xml)
        .ok_or_else(|| ParseError::ParseFailed("Could not locate OPF file in container.xml".into()))
}

fn read_archive_entry_string<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    entry_name: &str,
) -> Result<String, ParseError> {
    let mut entry = archive
        .by_name(entry_name)
        .map_err(|_| ParseError::ParseFailed(format!("Missing file in archive: {entry_name}")))?;

    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
    }

    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

fn build_lazy_chapters_from_ncx<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    ncx_entries: &[NcxNavPoint],
    spine_items: &[String],
    book_title: &str,
) -> Vec<ParsedEpubChapter> {
    let mut chapters = Vec::new();

    // Identify preamble items in spine that appear before the first NCX entry
    let first_ncx_file = ncx_entries.first().map(|e| e.2.as_str());
    let mut preamble_items = Vec::new();

    if let Some(first_file) = first_ncx_file {
        for spine_item in spine_items {
            let item_filename = extract_filename(spine_item);
            let first_filename = extract_filename(first_file);
            if spine_item == first_file || item_filename == first_filename {
                break;
            }
            preamble_items.push(spine_item.clone());
        }
    }

    let has_preamble = !preamble_items.is_empty();

    // 1. Process preamble items
    for (idx, item_path) in preamble_items.into_iter().enumerate() {
        let is_first = idx == 0;
        let resolved_path = resolve_relative_path(opf_path, &item_path);
        let html_opt = read_archive_entry_string(archive, &resolved_path).ok();
        let blocks = if is_first {
            let html = html_opt.as_deref().unwrap_or_default();
            let md = convert_html_to_markdown(html);
            parse_to_blocks(&md)
        } else {
            Vec::new()
        };

        let title = if let Some(ref html) = html_opt {
            extract_chapter_title_from_html(html, book_title)
                .filter(|t| {
                    let lower = t.to_ascii_lowercase();
                    !item_path.to_ascii_lowercase().contains("cover")
                        || (!lower.contains("untitled")
                            && !lower.contains("unknown")
                            && lower != "cover"
                            && !book_title.to_ascii_lowercase().contains(&lower))
                })
                .map(|t| decode_html_entities(&t))
                .unwrap_or_else(|| {
                    if item_path.to_ascii_lowercase().contains("cover") {
                        "Cover".to_string()
                    } else if item_path.to_ascii_lowercase().contains("titlepage") {
                        "Title Page".to_string()
                    } else {
                        format!("Section {}", idx + 1)
                    }
                })
        } else if item_path.to_ascii_lowercase().contains("cover") {
            "Cover".to_string()
        } else if item_path.to_ascii_lowercase().contains("titlepage") {
            "Title Page".to_string()
        } else {
            format!("Section {}", idx + 1)
        };

        chapters.push((title, 1, None, item_path, blocks));
    }

    // 2. Process NCX entries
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
            let file_href = ch.3.clone();
            if !file_href.is_empty() {
                let resolved = resolve_relative_path(opf_path, &file_href);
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

        // Propagate the loaded blocks to all chapters sharing the same file_href
        if let Some((_, _, _, found_href, blocks)) =
            chapters.iter().find(|ch| !ch.4.is_empty()).cloned()
        {
            for target in chapters.iter_mut() {
                if target.3 == found_href {
                    target.4 = blocks.clone();
                }
            }
        }
    }

    chapters
}

fn build_lazy_chapters_from_spine<R: Read + Seek>(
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

                    for h_idx in 0..total_headings {
                        let h = &headings[h_idx];
                        let start_idx =
                            find_block_index(&blocks[last_end..], h.id.as_deref(), Some(&h.title))
                                .map(|offset| last_end + offset)
                                .unwrap_or(last_end);

                        let end_idx = if h_idx + 1 < total_headings {
                            let next_h = &headings[h_idx + 1];
                            find_block_index(
                                &blocks[start_idx..],
                                next_h.id.as_deref(),
                                Some(&next_h.title),
                            )
                            .map(|offset| start_idx + offset)
                        } else {
                            None
                        };

                        let chapter_blocks = match end_idx {
                            Some(end) if end > start_idx => {
                                last_end = end;
                                blocks[start_idx..end].to_vec()
                            }
                            Some(_) => {
                                // end <= start_idx: invalid or inverted offset, take slice until next valid boundary or start_idx
                                blocks[start_idx..start_idx].to_vec()
                            }
                            None if h_idx + 1 == total_headings => {
                                // Truly the last heading in file, consume to the end
                                last_end = blocks.len();
                                blocks[start_idx..].to_vec()
                            }
                            None => {
                                // Intermediate heading missing subsequent end_idx: preserve blocks for next headings
                                blocks[start_idx..start_idx].to_vec()
                            }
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

pub fn find_block_index(
    blocks: &[Block],
    anchor: Option<&str>,
    title: Option<&str>,
) -> Option<usize> {
    if let Some(anc) = anchor
        && !anc.is_empty()
    {
        let anc_trimmed = anc.trim_start_matches('#');
        let anc_decoded = decode_url_component(anc_trimmed);

        for (i, block) in blocks.iter().enumerate() {
            if block_contains_anchor(block, anc_trimmed)
                || (!anc_decoded.is_empty() && block_contains_anchor(block, &anc_decoded))
            {
                if is_standalone_anchor_block(block) && i + 1 < blocks.len() {
                    return Some(i + 1);
                }
                return Some(i);
            }
        }
    }

    if let Some(t) = title
        && !t.is_empty()
    {
        let t_norm = normalize_for_matching(t);
        if !t_norm.is_empty() {
            let mut substring_match = None;

            // Combined Heading pass: Check exact match first, record first substring match
            for (i, block) in blocks.iter().enumerate() {
                if let Block::Heading { content, .. } = block {
                    let h_text = normalize_for_matching(&flatten_inlines(content));
                    if h_text == t_norm {
                        return Some(i);
                    }
                    if substring_match.is_none()
                        && !h_text.is_empty()
                        && (h_text.contains(&t_norm) || t_norm.contains(&h_text))
                    {
                        substring_match = Some(i);
                    }
                }
            }

            if let Some(idx) = substring_match {
                return Some(idx);
            }

            // Pass 2: Fallback to non-heading blocks (e.g. bold paragraph pseudo-headings)
            for (i, block) in blocks.iter().enumerate() {
                if let Block::Paragraph(content) = block {
                    let p_text = normalize_for_matching(&flatten_inlines(content));
                    if p_text == t_norm || p_text.starts_with(&t_norm) {
                        return Some(i);
                    }
                }
            }
        }
    }

    None
}

pub(crate) fn normalize_for_matching(text: &str) -> String {
    let stripped = crate::parsers::markdown::strip_anchor_tags(text);
    let mut result = String::with_capacity(stripped.len());
    let mut words = stripped.split_whitespace();
    if let Some(first) = words.next() {
        for c in first.chars() {
            result.extend(c.to_lowercase());
        }
        for word in words {
            result.push(' ');
            for c in word.chars() {
                result.extend(c.to_lowercase());
            }
        }
    }
    result
}

fn contains_attr_value_case_insensitive(haystack: &str, attr_prefix: &str, value: &str) -> bool {
    let len = haystack.len();
    let val_len = value.len();
    let p_len = attr_prefix.len();
    if len < p_len + val_len + 3 {
        return false;
    }

    for (i, _) in haystack.match_indices(attr_prefix) {
        if i > 0 {
            let prev = haystack.as_bytes()[i - 1];
            if !prev.is_ascii_whitespace() && prev != b'<' {
                continue;
            }
        }
        let after = &haystack[i + p_len..];
        if after.starts_with("=\"") || after.starts_with("='") {
            let quote = after.as_bytes()[1];
            let val_part = &after[2..];
            if val_part.len() >= val_len
                && val_part.as_bytes().get(val_len) == Some(&quote)
                && val_part[..val_len].eq_ignore_ascii_case(value)
            {
                return true;
            }
        }
    }
    false
}

fn html_contains_anchor(html: &str, anchor: &str) -> bool {
    contains_attr_value_case_insensitive(html, "id", anchor)
        || contains_attr_value_case_insensitive(html, "xml:id", anchor)
        || contains_attr_value_case_insensitive(html, "name", anchor)
        || contains_attr_value_case_insensitive(html, "ID", anchor)
        || contains_attr_value_case_insensitive(html, "NAME", anchor)
}

fn block_contains_anchor(block: &Block, anchor: &str) -> bool {
    if anchor.is_empty() {
        return false;
    }
    match block {
        Block::Html(h) => html_contains_anchor(h, anchor),
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            let text = flatten_inlines(content);
            html_contains_anchor(&text, anchor)
        }
        Block::Quote(sub) | Block::Alert { content: sub, .. } => {
            sub.iter().any(|b| block_contains_anchor(b, anchor))
        }
        Block::List { items, .. } => items.iter().any(|item| {
            let text = flatten_inlines(&item.content);
            html_contains_anchor(&text, anchor)
                || item
                    .sub_blocks
                    .iter()
                    .any(|b| block_contains_anchor(b, anchor))
        }),
        Block::Table(table) => {
            table.headers.iter().any(|h| {
                let text = flatten_inlines(&h.content);
                html_contains_anchor(&text, anchor)
            }) || table.rows.iter().any(|row| {
                row.iter().any(|cell| {
                    let text = flatten_inlines(&cell.content);
                    html_contains_anchor(&text, anchor)
                })
            })
        }
        Block::Image {
            alt,
            path,
            link_url,
            ..
        } => {
            alt.contains(anchor)
                || path.contains(anchor)
                || link_url.as_deref().is_some_and(|u| u.contains(anchor))
        }
        _ => false,
    }
}

fn block_contains_meaningful_text(block: &Block) -> bool {
    if is_standalone_anchor_block(block) {
        return false;
    }
    match block {
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            let text = flatten_inlines(content);
            let trimmed = text.trim();
            !trimmed.is_empty() && !trimmed.starts_with("<a id=")
        }
        Block::List { items, .. } => items.iter().any(|item| {
            let text = flatten_inlines(&item.content);
            !text.trim().is_empty()
        }),
        Block::Quote(sub) | Block::Alert { content: sub, .. } => {
            sub.iter().any(block_contains_meaningful_text)
        }
        Block::Table(table) => table.rows.iter().any(|row| {
            row.iter().any(|cell| {
                let text = flatten_inlines(&cell.content);
                !text.trim().is_empty()
            })
        }),
        Block::CodeBlock { code, .. } | Block::Svg { code, .. } => !code.trim().is_empty(),
        _ => false,
    }
}

pub fn blocks_contain_meaningful_text(blocks: &[Block]) -> bool {
    let mut total_chars = 0;
    for block in blocks {
        if block_contains_meaningful_text(block) {
            match block {
                Block::Heading { content, .. } | Block::Paragraph(content) => {
                    let text = flatten_inlines(content);
                    total_chars += text.trim().chars().count();
                }
                Block::List { items, .. } => {
                    for item in items {
                        let text = flatten_inlines(&item.content);
                        total_chars += text.trim().chars().count();
                    }
                }
                Block::CodeBlock { code, .. } | Block::Svg { code, .. } => {
                    total_chars += code.trim().chars().count();
                }
                _ => {
                    total_chars += 20;
                }
            }
            if total_chars >= 20 {
                return true;
            }
        }
    }
    false
}

fn create_fallback_chapter() -> ParsedEpubChapter {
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

#[test]
fn test_standalone_anchor_block() {
    use crate::features::markdown::parser::is_empty_anchor_html;

    assert!(is_empty_anchor_html(r#"<a id="toc-C0"></a>"#));
    assert!(is_empty_anchor_html(r#"<a id="toc-C0"/>"#));

    assert!(!is_empty_anchor_html(r#"<a id="toc-C0">Chapter 1</a>"#));
}
