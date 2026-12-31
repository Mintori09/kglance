use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

/// Lazily extracts a single media entry from an EPUB zip archive to a session temp directory.
pub fn extract_epub_media_to_temp(
    epub_path: &Path,
    archive_entry: &str,
    session_dir: &Path,
) -> Result<PathBuf, String> {
    let entry = archive_entry
        .strip_prefix("epub-media://")
        .unwrap_or(archive_entry)
        .trim_start_matches('/');
    if entry.is_empty() || entry.split('/').any(|seg| seg == "..") {
        return Err(format!("Invalid EPUB media entry path: {archive_entry}"));
    }

    let ext = Path::new(entry)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .unwrap_or("bin");
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in entry.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let out_path = session_dir.join(format!("media_{hash:016x}.{ext}"));
    if out_path.is_file() {
        return Ok(out_path);
    }

    fs::create_dir_all(session_dir)
        .map_err(|e| format!("Failed to create EPUB media temp dir: {e}"))?;

    let file = File::open(epub_path).map_err(|e| format!("Failed to open EPUB: {e}"))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| format!("Failed to read EPUB archive: {e}"))?;

    let mut zip_file = archive
        .by_name(entry)
        .map_err(|e| format!("Media entry '{entry}' not found in EPUB: {e}"))?;
    let mut buf = Vec::new();
    zip_file
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read EPUB media entry '{entry}': {e}"))?;

    fs::write(&out_path, &buf).map_err(|e| format!("Failed to write EPUB media temp file: {e}"))?;

    Ok(out_path)
}

/// Removes the temporary directory used for lazily extracted EPUB media.
pub fn cleanup_epub_media_dir(session_dir: &Path) {
    if session_dir.exists()
        && let Err(e) = fs::remove_dir_all(session_dir)
    {
        eprintln!(
            "[kglance-epub] Failed to remove EPUB media dir '{}': {e}",
            session_dir.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{cleanup_epub_media_dir, extract_epub_media_to_temp};
    use std::io::Write;

    #[test]
    fn extract_epub_media_extracts_and_cleans_up() {
        let dir = tempfile::tempdir().expect("tempdir");
        let epub_path = dir.path().join("book.epub");
        let session_dir = dir.path().join("session");

        {
            let file = std::fs::File::create(&epub_path).expect("create epub");
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("OEBPS/audio/test.mp3", options)
                .expect("start_file");
            zip.write_all(b"ID3-fake-mp3-bytes").expect("write_all");
            zip.finish().expect("finish");
        }

        let extracted = extract_epub_media_to_temp(
            &epub_path,
            "epub-media://OEBPS/audio/test.mp3",
            &session_dir,
        )
        .expect("extract");
        assert!(extracted.is_file());
        assert_eq!(extracted.extension().and_then(|e| e.to_str()), Some("mp3"));
        assert_eq!(
            std::fs::read(&extracted).expect("read"),
            b"ID3-fake-mp3-bytes"
        );

        // Path traversal and missing entry must fail cleanly
        assert!(extract_epub_media_to_temp(&epub_path, "../secret.mp3", &session_dir).is_err());
        assert!(
            extract_epub_media_to_temp(&epub_path, "OEBPS/audio/missing.mp3", &session_dir)
                .is_err()
        );

        cleanup_epub_media_dir(&session_dir);
        assert!(!session_dir.exists());
    }
}
