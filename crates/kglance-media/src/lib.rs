pub mod audio;
pub mod video;

use std::path::Path;

pub(crate) fn path_to_file_url(path: &str) -> Result<url::Url, String> {
    let abs_path = std::fs::canonicalize(path).unwrap_or_else(|_| Path::new(path).to_path_buf());
    url::Url::from_file_path(&abs_path).map_err(|()| format!("Invalid file path: {path}"))
}

#[cfg(test)]
mod tests {
    use super::path_to_file_url;

    #[test]
    fn path_to_file_url_accepts_absolute_path() {
        let url = path_to_file_url("/tmp/sample.mp3").expect("absolute path should produce URL");
        assert_eq!(url.scheme(), "file");
        assert!(url.path().ends_with("sample.mp3"));
    }

    #[test]
    fn path_to_file_url_rejects_relative_nonexistent_path() {
        let err = path_to_file_url("relative/does_not_exist.mp3").unwrap_err();
        assert!(err.contains("Invalid file path"));
    }
}
