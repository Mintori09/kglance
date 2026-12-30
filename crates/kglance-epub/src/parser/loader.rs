use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

use rayon::prelude::*;

use kglance_feature_common::parser::epub_css as css;
use kglance_feature_common::parser::html::{
    convert_html_to_markdown, convert_html_to_markdown_with_stylesheet,
};
use kglance_markdown::parser::{Block, parse_to_blocks};

use super::archive::{read_archive_entry_string, read_container_opf_path};
use super::image::{
    extract_filename, extract_images_from_blocks, extract_selective_images, is_image_extension,
    is_potential_cover_image,
};
use super::math::process_chapter_math_in_html;
use super::opf::resolve_relative_path;
use super::stylesheets::{extract_blocks_styles, load_all_stylesheets};
use super::types::{EpubParseError, LoadedAllChaptersContent, LoadedChapterContent};

pub fn parse_chapter_content<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    file_href: &str,
    _anchor: Option<&str>,
) -> Result<Vec<Block>, EpubParseError> {
    let resolved_path = resolve_relative_path(opf_path, file_href);
    let html = read_archive_entry_string(archive, &resolved_path)?;
    let html = process_chapter_math_in_html(&html, archive, &resolved_path);
    let md = convert_html_to_markdown(&html);
    let mut blocks = parse_to_blocks(&md);
    resolve_epub_media_blocks(&mut blocks, &resolved_path);
    Ok(blocks)
}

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
    EpubParseError,
> {
    let file = File::open(path).map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to open {}: {e}", path.display()))
    })?;
    let reader = BufReader::new(file);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to read archive {}: {e}", path.display()))
    })?;
    let opf_path = read_container_opf_path(&mut archive)?;

    let mut fallback_map = None;
    let stylesheet_map = if let Some(cached) = cached_stylesheets {
        cached
    } else {
        let opf_xml = match read_archive_entry_string(&mut archive, &opf_path) {
            Ok(xml) => xml,
            Err(e) => {
                eprintln!("[kglance-epub] Failed to read OPF '{opf_path}': {e}");
                String::new()
            }
        };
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

pub(super) fn resolve_epub_media_blocks(blocks: &mut [Block], chapter_path: &str) {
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
) -> Result<LoadedChapterContent, EpubParseError> {
    load_chapter_content_and_images_cached(path, file_href, anchor, None).map(|(c, _)| c)
}

pub fn load_chapter_from_epub(
    path: &Path,
    file_href: &str,
    anchor: Option<&str>,
) -> Result<Vec<Block>, EpubParseError> {
    let file = File::open(path).map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to open {}: {e}", path.display()))
    })?;
    let reader = BufReader::new(file);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to read archive {}: {e}", path.display()))
    })?;
    let opf_path = read_container_opf_path(&mut archive)?;
    parse_chapter_content(&mut archive, &opf_path, file_href, anchor)
}

pub fn load_all_chapters_and_images_from_epub(
    path: &Path,
    chapters: &[crate::types::EpubChapterInfo],
) -> Result<LoadedAllChaptersContent, EpubParseError> {
    let file = File::open(path).map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to open {}: {e}", path.display()))
    })?;
    let reader = BufReader::new(file);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to read archive {}: {e}", path.display()))
    })?;
    let opf_path = read_container_opf_path(&mut archive)?;
    let opf_xml = match read_archive_entry_string(&mut archive, &opf_path) {
        Ok(xml) => xml,
        Err(e) => {
            eprintln!("[kglance-epub] Failed to read OPF '{opf_path}': {e}");
            String::new()
        }
    };
    let stylesheet_map = load_all_stylesheets(&mut archive, &opf_path, &opf_xml);

    let mut needed_hrefs = HashSet::new();
    for ch in chapters {
        if !ch.file_href.is_empty() {
            needed_hrefs.insert(ch.file_href.clone());
        }
    }

    let mut raw_files: Vec<(String, String)> = Vec::with_capacity(needed_hrefs.len());
    for href in needed_hrefs {
        let resolved = resolve_relative_path(&opf_path, &href);
        match read_archive_entry_string(&mut archive, &resolved) {
            Ok(content) => {
                let processed_content =
                    process_chapter_math_in_html(&content, &mut archive, &resolved);
                raw_files.push((href, processed_content));
            }
            Err(e) => {
                eprintln!("[kglance-epub] Failed to read chapter '{resolved}': {e}");
            }
        }
    }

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

        loaded_chapters.push(crate::types::EpubChapterInfo {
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
    let (_, chapter_offsets) = crate::anchor::build_continuous_blocks(&loaded_chapters);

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

        let header_count = crate::anchor::chapter_header_blocks_count(&loaded_chapters, ch_idx);
        let block_start = start_idx + header_count;

        for (&local_idx, style) in chapter_styles {
            continuous_styles.insert(block_start + local_idx, style.clone());
        }
    }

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
