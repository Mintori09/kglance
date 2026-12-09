pub mod audio;
pub mod video;

use std::path::Path;

/// Converts a local file path or `http(s)://` URL into a [`url::Url`].
pub fn source_to_url(source: &str) -> Result<url::Url, String> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err("Empty media source".to_string());
    }

    let is_http = trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
        || trimmed
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"));

    if is_http {
        return url::Url::parse(trimmed).map_err(|e| format!("Invalid media URL '{trimmed}': {e}"));
    }

    if trimmed.contains("://") {
        return Err(format!("Unsupported media URL scheme: {trimmed}"));
    }

    if let Ok(parsed) = url::Url::parse(trimmed) {
        return Err(format!(
            "Unsupported media URL scheme '{}': {trimmed}",
            parsed.scheme()
        ));
    }

    let abs_path =
        std::fs::canonicalize(trimmed).unwrap_or_else(|_| Path::new(trimmed).to_path_buf());
    url::Url::from_file_path(&abs_path).map_err(|()| format!("Invalid file path: {trimmed}"))
}

#[cfg(test)]
mod tests {
    use super::source_to_url;

    #[test]
    fn source_to_url_accepts_absolute_path() {
        let url = source_to_url("/tmp/sample.mp3").expect("absolute path should produce URL");
        assert_eq!(url.scheme(), "file");
        assert!(url.path().ends_with("sample.mp3"));
    }

    #[test]
    fn source_to_url_rejects_relative_nonexistent_path() {
        let err = source_to_url("relative/does_not_exist.mp3").unwrap_err();
        assert!(err.contains("Invalid file path"));
    }

    #[test]
    fn source_to_url_accepts_http_and_https() {
        let http_url =
            source_to_url("http://example.com/audio.mp3").expect("http URL should parse");
        assert_eq!(http_url.scheme(), "http");

        let https_url = source_to_url("HTTPS://cdn.example.com/live/stream.m3u8")
            .expect("https URL should parse");
        assert_eq!(https_url.scheme(), "https");
    }

    #[test]
    fn source_to_url_rejects_unsupported_schemes_and_empty() {
        for invalid in [
            "",
            "   ",
            "javascript:alert(1)",
            "ftp://example.com/file.mp3",
        ] {
            assert!(
                source_to_url(invalid).is_err(),
                "expected Err for {invalid:?}"
            );
        }
    }
}
