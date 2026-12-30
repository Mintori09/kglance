use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use kglance_feature_common::parser::html::extract_tag_content;

use super::archive::{read_archive_entry_string, read_container_opf_path};
use super::chapters::{
    build_lazy_chapters_from_ncx, build_lazy_chapters_from_spine, create_fallback_chapter,
};
use super::image::extract_selective_images;
use super::ncx::{extract_epub3_navpoints, extract_ncx_navpoints};
use super::opf::{
    extract_cover_image_href, extract_nav_href, extract_ncx_href, extract_spine_items,
    resolve_relative_path,
};
use super::types::{EpubParseError, ParsedEpub};

const DEFAULT_TITLE: &str = "Unknown Title";
const DEFAULT_AUTHOR: &str = "Unknown Author";

pub struct EpubParser;

pub const EXTENSIONS: &[&str] = &["epub"];

impl EpubParser {
    pub fn parse_epub(&self, path: &Path) -> Result<ParsedEpub, EpubParseError> {
        let file = File::open(path).map_err(|e| {
            EpubParseError::ParseFailed(format!("Failed to open {}: {e}", path.display()))
        })?;
        let reader = BufReader::new(file);
        let mut archive = zip::ZipArchive::new(reader).map_err(|e| {
            EpubParseError::ParseFailed(format!("Failed to read archive {}: {e}", path.display()))
        })?;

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
                match read_archive_entry_string(&mut archive, &resolved) {
                    Ok(xml) => Some(xml),
                    Err(e) => {
                        eprintln!("[kglance-epub] Failed to read NCX '{resolved}': {e}");
                        None
                    }
                }
            })
            .map(|xml| extract_ncx_navpoints(&xml))
            .unwrap_or_default();

        if nav_entries.is_empty()
            && let Some(ref href) = nav_href
        {
            let resolved = resolve_relative_path(&opf_path, href);
            match read_archive_entry_string(&mut archive, &resolved) {
                Ok(xml) => {
                    nav_entries = extract_epub3_navpoints(&xml);
                    for entry in &mut nav_entries {
                        if entry.2.is_empty() {
                            entry.2 = href.clone();
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[kglance-epub] Failed to read EPUB3 nav '{resolved}': {e}");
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

        Ok(ParsedEpub {
            title,
            author,
            chapters,
            images,
        })
    }
}
