use std::io::{Read, Seek};

use super::opf::extract_opf_path;
use super::types::EpubParseError;

pub(crate) fn read_container_opf_path<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<String, EpubParseError> {
    let xml = read_archive_entry_string(archive, "META-INF/container.xml").map_err(|e| {
        EpubParseError::ParseFailed(format!("Failed to read META-INF/container.xml: {e}"))
    })?;

    extract_opf_path(&xml).ok_or_else(|| {
        EpubParseError::ParseFailed("Could not locate OPF file in container.xml".into())
    })
}

pub(crate) fn read_archive_entry_string<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    entry_name: &str,
) -> Result<String, EpubParseError> {
    let mut entry = archive.by_name(entry_name).map_err(|e| match e {
        zip::result::ZipError::FileNotFound => {
            EpubParseError::ParseFailed(format!("Missing file in archive: {entry_name}"))
        }
        other => EpubParseError::ParseFailed(format!(
            "Failed to read archive entry '{entry_name}': {other}"
        )),
    })?;

    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| EpubParseError::ParseFailed(e.to_string()))?;

    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
    }

    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}
