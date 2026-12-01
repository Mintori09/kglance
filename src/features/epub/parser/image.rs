use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};

use super::ncx::decode_url_component;
use super::opf::resolve_relative_path;
use crate::features::markdown::parser::{Block, Inline};

pub fn extract_images_from_blocks(blocks: &[Block]) -> Vec<String> {
    let mut image_paths = Vec::new();
    collect_images_from_blocks(blocks, &mut image_paths);
    image_paths
}

fn collect_images_from_blocks(blocks: &[Block], paths: &mut Vec<String>) {
    for block in blocks {
        match block {
            Block::Image { path, .. } => {
                paths.push(path.clone());
            }
            Block::Paragraph(inlines)
            | Block::Heading {
                content: inlines, ..
            } => {
                collect_images_from_inlines(inlines, paths);
            }
            Block::Quote(sub_blocks)
            | Block::Alert {
                content: sub_blocks,
                ..
            }
            | Block::FootnoteDefinition {
                content: sub_blocks,
                ..
            } => {
                collect_images_from_blocks(sub_blocks, paths);
            }
            Block::List { items, .. } => {
                for item in items {
                    collect_images_from_inlines(&item.content, paths);
                    collect_images_from_blocks(&item.sub_blocks, paths);
                }
            }
            Block::Table(table) => {
                for header in &table.headers {
                    collect_images_from_inlines(&header.content, paths);
                }
                for row in &table.rows {
                    for cell in row {
                        collect_images_from_inlines(&cell.content, paths);
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_images_from_inlines(inlines: &[Inline], paths: &mut Vec<String>) {
    for inline in inlines {
        match inline {
            Inline::Image { url, .. } => {
                paths.push(url.clone());
            }
            Inline::Bold(subs)
            | Inline::Italic(subs)
            | Inline::Strikethrough(subs)
            | Inline::Underline(subs)
            | Inline::Link { text: subs, .. }
            | Inline::Styled { content: subs, .. } => {
                collect_images_from_inlines(subs, paths);
            }
            _ => {}
        }
    }
}

pub fn extract_selective_images<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    opf_path: &str,
    cover_href: Option<&str>,
    blocks: &[Block],
    chapter_file_href: Option<&str>,
) -> HashMap<String, Vec<u8>> {
    let mut images = HashMap::new();
    let mut target_names: HashSet<String> = HashSet::new();

    if let Some(href) = cover_href {
        let decoded = decode_url_component(href);
        let variations = if decoded != href {
            vec![href.to_string(), decoded]
        } else {
            vec![href.to_string()]
        };
        for h in variations {
            let resolved = resolve_relative_path(opf_path, &h);
            target_names.insert(resolved);
            target_names.insert(h.clone());
            target_names.insert(extract_filename(&h));
        }
    }

    let mut target_to_orig: HashMap<String, Vec<String>> = HashMap::new();
    let block_imgs = extract_images_from_blocks(blocks);
    for raw_img in block_imgs {
        let decoded_img = decode_url_component(&raw_img);
        let variations = if decoded_img != raw_img {
            vec![raw_img.clone(), decoded_img]
        } else {
            vec![raw_img.clone()]
        };

        for img in variations {
            if let Some(ch_href) = chapter_file_href {
                let ch_resolved = resolve_relative_path(ch_href, &img);
                let full_resolved = resolve_relative_path(opf_path, &ch_resolved);
                target_to_orig
                    .entry(full_resolved.clone())
                    .or_default()
                    .push(raw_img.clone());
                target_to_orig
                    .entry(ch_resolved.clone())
                    .or_default()
                    .push(raw_img.clone());
                target_names.insert(full_resolved);
                target_names.insert(ch_resolved);
            }
            let resolved = resolve_relative_path(opf_path, &img);
            target_to_orig
                .entry(resolved.clone())
                .or_default()
                .push(raw_img.clone());
            target_names.insert(resolved);
            let filename = extract_filename(&img);
            target_names.insert(filename);
            target_names.insert(img);
        }
    }

    let mut found_cover = cover_href.is_some();
    let file_names: Vec<String> = archive
        .file_names()
        .flatten()
        .filter(|name| is_image_extension(name))
        .map(|name| name.into_owned())
        .collect();

    for name in file_names {
        let filename_slice = name.rsplit_once('/').map_or(name.as_str(), |(_, f)| f);
        let matches_target =
            target_names.contains(&name) || target_names.contains(filename_slice);
        let matches_cover = !matches_target && is_potential_cover_image(&name, found_cover);

        if (matches_target || matches_cover)
            && let Ok(mut file) = archive.by_name(&name)
        {
            let mut buffer = Vec::with_capacity(file.size() as usize);
            if file.read_to_end(&mut buffer).is_ok() {
                if matches_cover && !found_cover {
                    found_cover = true;
                }
                if filename_slice != name {
                    images.insert(filename_slice.to_string(), buffer.clone());
                }
                if let Some(origs) = target_to_orig.get(&name) {
                    for orig in origs {
                        if orig != &name && orig != filename_slice {
                            images.insert(orig.clone(), buffer.clone());
                        }
                    }
                }
                images.insert(name, buffer);
            }
        }
    }

    images
}

pub fn is_potential_cover_image(name: &str, already_found_cover: bool) -> bool {
    !already_found_cover && name.to_ascii_lowercase().contains("cover")
}

pub fn is_image_extension(filename: &str) -> bool {
    filename.rsplit_once('.').is_some_and(|(_, ext)| {
        ext.eq_ignore_ascii_case("jpg")
            || ext.eq_ignore_ascii_case("jpeg")
            || ext.eq_ignore_ascii_case("png")
            || ext.eq_ignore_ascii_case("gif")
            || ext.eq_ignore_ascii_case("webp")
            || ext.eq_ignore_ascii_case("bmp")
            || ext.eq_ignore_ascii_case("svg")
    })
}

pub fn extract_filename(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(_, name)| name.to_string())
        .unwrap_or_else(|| path.to_string())
}
