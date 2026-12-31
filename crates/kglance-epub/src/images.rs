use std::collections::{HashMap, HashSet};

use iced::widget::image::Handle;
use kglance_markdown::parser::{Block, Inline};

use crate::types::EpubChapterInfo;

fn collect_image_entries<'a>(block: &'a Block, out: &mut Vec<(&'a str, Option<u32>, Option<u32>)>) {
    match block {
        Block::Image {
            path,
            width,
            height,
            ..
        } => {
            out.push((path.as_str(), *width, *height));
        }
        Block::Paragraph(inlines)
        | Block::Heading {
            content: inlines, ..
        } => {
            collect_image_entries_from_inlines(inlines, out);
        }
        Block::List { items, .. } => {
            for item in items {
                collect_image_entries_from_inlines(&item.content, out);
                for sb in &item.sub_blocks {
                    collect_image_entries(sb, out);
                }
            }
        }
        Block::Quote(blocks)
        | Block::Alert {
            content: blocks, ..
        }
        | Block::FootnoteDefinition {
            content: blocks, ..
        } => {
            for b in blocks {
                collect_image_entries(b, out);
            }
        }
        Block::Table(table) => {
            for header in &table.headers {
                collect_image_entries_from_inlines(&header.content, out);
            }
            for row in &table.rows {
                for cell in row {
                    collect_image_entries_from_inlines(&cell.content, out);
                }
            }
        }
        _ => {}
    }
}

fn collect_image_entries_from_inlines<'a>(
    inlines: &'a [Inline],
    out: &mut Vec<(&'a str, Option<u32>, Option<u32>)>,
) {
    for inline in inlines {
        match inline {
            Inline::Image {
                url, width, height, ..
            } => {
                out.push((url.as_str(), *width, *height));
            }
            Inline::Bold(sub)
            | Inline::Italic(sub)
            | Inline::Strikethrough(sub)
            | Inline::Underline(sub)
            | Inline::Link { text: sub, .. } => {
                collect_image_entries_from_inlines(sub, out);
            }
            _ => {}
        }
    }
}

fn is_svg_data(path: &str, bytes: &[u8]) -> bool {
    if path.ends_with(".svg") {
        return true;
    }
    let trimmed = bytes
        .iter()
        .position(|&b| !b.is_ascii_whitespace())
        .map(|i| &bytes[i..])
        .unwrap_or(bytes);
    trimmed.starts_with(b"<?xml") || trimmed.starts_with(b"<svg")
}

pub fn parse_svg_dimensions(svg_bytes: &[u8]) -> Option<(u32, u32)> {
    let header_len = svg_bytes.len().min(4096);
    let header = std::str::from_utf8(&svg_bytes[..header_len]).ok()?;
    let svg_tag_start = header.find("<svg")?;
    let rest = &header[svg_tag_start..];
    let tag_end = rest.find('>')?;
    let tag = &rest[..tag_end];

    fn extract_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
        let mut search = 0;
        while let Some(pos) = tag[search..].find(attr) {
            let abs_pos = search + pos;
            let is_boundary = abs_pos == 0
                || tag.as_bytes()[abs_pos - 1].is_ascii_whitespace()
                || tag.as_bytes()[abs_pos - 1] == b':';
            let after = &tag[abs_pos + attr.len()..].trim_start();
            if is_boundary && after.starts_with('=') {
                let val_part = after[1..].trim_start();
                let quote = val_part.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let rest_val = &val_part[1..];
                    let end = rest_val.find(quote)?;
                    return Some(&rest_val[..end]);
                }
            }
            search = abs_pos + attr.len();
        }
        None
    }

    fn parse_num(s: &str) -> Option<f32> {
        let trimmed = s.trim();
        let end_idx = trimmed
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(trimmed.len());
        trimmed[..end_idx].parse::<f32>().ok()
    }

    if let (Some(w_str), Some(h_str)) = (extract_attr(tag, "width"), extract_attr(tag, "height"))
        && let (Some(w), Some(h)) = (parse_num(w_str), parse_num(h_str))
        && w > 0.0
        && h > 0.0
    {
        return Some((w.round() as u32, h.round() as u32));
    }

    if let Some(vb) = extract_attr(tag, "viewBox") {
        let parts: Vec<f32> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|p| p.parse().ok())
            .collect();
        if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
            return Some((parts[2].round() as u32, parts[3].round() as u32));
        }
    }

    None
}

pub fn rasterize_svg_to_png(svg_bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    let opt = resvg::usvg::Options::default();
    let rtree = resvg::usvg::Tree::from_data(svg_bytes, &opt).ok()?;
    let pixmap_size = rtree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pixmap_size.width(), pixmap_size.height())?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &rtree,
        resvg::usvg::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let png_data = pixmap.encode_png().ok()?;
    Some((png_data, (pixmap_size.width(), pixmap_size.height())))
}

type RasterizedBlockImage = (String, Option<Vec<u8>>, Option<(u32, u32)>);

pub fn ensure_blocks_images_parallel(
    cached_image_handles: &mut HashMap<String, Handle>,
    cached_image_sizes: &mut HashMap<String, (u32, u32)>,
    blocks: &[Block],
    images: &HashMap<String, Vec<u8>>,
) {
    use rayon::prelude::*;

    let mut entries = Vec::new();
    for block in blocks {
        collect_image_entries(block, &mut entries);
    }

    let mut needed: Vec<(&str, Option<u32>, Option<u32>)> = Vec::new();
    let mut seen = HashSet::new();
    for (img_path, exp_w, exp_h) in entries {
        if seen.insert(img_path) && !cached_image_handles.contains_key(img_path) {
            needed.push((img_path, exp_w, exp_h));
        }
    }

    let results: Vec<RasterizedBlockImage> = needed
        .into_par_iter()
        .map(|(img_path, explicit_w, explicit_h)| {
            let filename = std::path::Path::new(img_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(img_path);

            if let Some(bytes) = images.get(img_path).or_else(|| images.get(filename)) {
                if is_svg_data(img_path, bytes) {
                    if let Some((png_bytes, (w, h))) = rasterize_svg_to_png(bytes) {
                        let final_dims = (explicit_w.unwrap_or(w), explicit_h.unwrap_or(h));
                        (img_path.to_string(), Some(png_bytes), Some(final_dims))
                    } else {
                        (img_path.to_string(), None, None)
                    }
                } else {
                    let dims = if let (Some(w), Some(h)) = (explicit_w, explicit_h) {
                        Some((w, h))
                    } else if let Ok(reader) =
                        image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
                        && let Ok(d) = reader.into_dimensions()
                    {
                        Some(d)
                    } else {
                        None
                    };
                    (img_path.to_string(), Some(bytes.clone()), dims)
                }
            } else {
                (img_path.to_string(), None, None)
            }
        })
        .collect();

    for (path, img_bytes, dims) in results {
        let filename_owned = std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string);
        if let Some(d) = dims {
            if let Some(ref filename) = filename_owned {
                cached_image_sizes.insert(filename.clone(), d);
            }
            if img_bytes.is_some() {
                cached_image_sizes.insert(path.clone(), d);
            } else {
                cached_image_sizes.insert(path, d);
                continue;
            }
        }
        if let Some(bytes) = img_bytes {
            let handle = Handle::from_bytes(bytes);
            if let Some(filename) = filename_owned {
                cached_image_handles.insert(filename, handle.clone());
            }
            cached_image_handles.insert(path, handle);
        }
    }
}

pub fn ensure_blocks_image_sizes_fast(
    cached_image_sizes: &mut HashMap<String, (u32, u32)>,
    blocks: &[Block],
    images: &HashMap<String, Vec<u8>>,
) {
    use rayon::prelude::*;

    let mut entries = Vec::new();
    for block in blocks {
        collect_image_entries(block, &mut entries);
    }

    let mut needed: Vec<(&str, Option<u32>, Option<u32>)> = Vec::new();
    let mut seen = HashSet::new();
    for (img_path, exp_w, exp_h) in entries {
        if seen.insert(img_path) && !cached_image_sizes.contains_key(img_path) {
            needed.push((img_path, exp_w, exp_h));
        }
    }

    let results: Vec<(String, Option<(u32, u32)>)> = needed
        .into_par_iter()
        .map(|(img_path, explicit_w, explicit_h)| {
            if let (Some(w), Some(h)) = (explicit_w, explicit_h) {
                return (img_path.to_string(), Some((w, h)));
            }

            let filename = std::path::Path::new(img_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(img_path);

            if let Some(bytes) = images.get(img_path).or_else(|| images.get(filename)) {
                if is_svg_data(img_path, bytes) {
                    let dims = parse_svg_dimensions(bytes)
                        .map(|(w, h)| (explicit_w.unwrap_or(w), explicit_h.unwrap_or(h)));
                    (img_path.to_string(), dims)
                } else if let Ok(reader) =
                    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
                    && let Ok(d) = reader.into_dimensions()
                {
                    (img_path.to_string(), Some(d))
                } else {
                    (img_path.to_string(), None)
                }
            } else {
                (img_path.to_string(), None)
            }
        })
        .collect();

    for (path, dims) in results {
        if let Some(d) = dims {
            cached_image_sizes.insert(path, d);
        }
    }
}

pub fn ensure_blocks_images(
    cached_image_handles: &mut HashMap<String, Handle>,
    cached_image_sizes: &mut HashMap<String, (u32, u32)>,
    blocks: &[Block],
    images: &HashMap<String, Vec<u8>>,
) {
    ensure_blocks_images_parallel(cached_image_handles, cached_image_sizes, blocks, images);
}

pub fn ensure_chapter_images(
    cached_image_handles: &mut HashMap<String, Handle>,
    cached_image_sizes: &mut HashMap<String, (u32, u32)>,
    chapters: &[EpubChapterInfo],
    active_chapter: usize,
    images: &HashMap<String, Vec<u8>>,
) {
    let Some(chapter) = chapters.get(active_chapter) else {
        return;
    };

    cached_image_handles.clear();
    cached_image_sizes.clear();

    ensure_blocks_images(
        cached_image_handles,
        cached_image_sizes,
        &chapter.blocks,
        images,
    );
}
