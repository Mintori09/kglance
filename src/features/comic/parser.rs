use std::fs::File;
use std::path::Path;
use zip::ZipArchive;

use super::loader::{MAX_PAGE_EXTRACT_BYTES, read_zip_entry_limited};
use super::metadata::parse_comic_info_xml;
use super::sort::natural_cmp;
use super::types::{ComicMetadata, ComicPageInfo};
use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;

const MAX_COMIC_INFO_BYTES: u64 = 1024 * 1024; // 1 MiB cap for ComicInfo.xml

pub struct ComicParser;

fn is_comic_image(entry_name: &str) -> bool {
    let path = Path::new(entry_name);

    // Ignore directory entries, macOS metadata, and hidden files
    for component in path.components() {
        let comp_str = component.as_os_str().to_string_lossy();
        if comp_str.starts_with('.') || comp_str.eq_ignore_ascii_case("__MACOSX") {
            return false;
        }
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if file_name.starts_with('.') || file_name == "thumbs.db" || file_name == "desktop.ini" {
        return false;
    }

    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    matches!(
        ext.as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif"
    )
}

pub const EXTENSIONS: &[&str] = &["cbz"];

impl PreviewParser for ComicParser {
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
        let mut archive =
            ZipArchive::new(file).map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        let mut image_names = Vec::new();
        let mut metadata = ComicMetadata::default();

        for i in 0..archive.len() {
            let mut entry = match archive.by_index(i) {
                Ok(e) => e,
                Err(_) => continue,
            };

            let name = match entry.name() {
                Ok(n) => n.to_string(),
                Err(_) => continue,
            };

            if entry.is_dir() {
                continue;
            }

            // Check for ComicInfo.xml (exact filename match, bounded read)
            let is_comic_info = Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("comicinfo.xml"));
            if is_comic_info {
                if let Ok(xml_bytes) = read_zip_entry_limited(&mut entry, MAX_COMIC_INFO_BYTES)
                    && let Ok(xml_buf) = String::from_utf8(xml_bytes)
                {
                    metadata = parse_comic_info_xml(&xml_buf);
                }
                continue;
            }

            if is_comic_image(&name) {
                image_names.push(name);
            }
        }

        if image_names.is_empty() {
            return Err(ParseError::ParseFailed(
                "No readable comic pages found in archive".into(),
            ));
        }

        // Naturally sort comic pages so 01 -> 2 -> 10 order is respected
        image_names.sort_by(|a, b| natural_cmp(a, b));

        let pages: Vec<ComicPageInfo> = image_names
            .into_iter()
            .enumerate()
            .map(|(idx, name)| ComicPageInfo {
                entry_name: name,
                page_index: idx,
            })
            .collect();

        if metadata.page_count == 0 {
            metadata.page_count = pages.len();
        }

        // Extract first page (cover) bytes from the already-open archive for immediate preview
        let first_page_name = pages[0].entry_name.clone();
        let mut first_entry = archive
            .by_name(&first_page_name)
            .map_err(|e| ParseError::ParseFailed(e.to_string()))?;
        let first_page_data = read_zip_entry_limited(&mut first_entry, MAX_PAGE_EXTRACT_BYTES)?;

        Ok(ParsedContent::Comic {
            metadata,
            pages,
            first_page_data,
            first_page_name,
        })
    }
}
