use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

use crate::features::common::parser::traits::ParseError;

pub const MAX_PAGE_EXTRACT_BYTES: u64 = 50 * 1024 * 1024; // 50 MB per single comic page

/// Reads image dimensions `(width, height)` from header bytes without decoding pixels.
pub fn probe_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

/// Reads up to `max_bytes` from an open zip entry, returning `ParseError::TooLarge` if exceeded.
pub(crate) fn read_zip_entry_limited<R: Read>(
    entry: &mut zip::read::ZipFile<'_, R>,
    max_bytes: u64,
) -> Result<Vec<u8>, ParseError> {
    if entry.size() > max_bytes {
        return Err(ParseError::TooLarge);
    }

    let mut buffer = Vec::with_capacity(entry.size() as usize);
    let mut limited = entry.take(max_bytes + 1);
    limited
        .read_to_end(&mut buffer)
        .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

    if buffer.len() as u64 > max_bytes {
        return Err(ParseError::TooLarge);
    }

    Ok(buffer)
}

/// Extracts raw bytes of a single page from a CBZ zip archive.
pub fn extract_page_bytes(cbz_path: &Path, entry_name: &str) -> Result<Vec<u8>, ParseError> {
    let file = File::open(cbz_path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| ParseError::ParseFailed(e.to_string()))?;

    let mut entry = archive
        .by_name(entry_name)
        .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

    read_zip_entry_limited(&mut entry, MAX_PAGE_EXTRACT_BYTES)
}
