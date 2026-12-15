use std::path::Path;

pub fn scan_directory_files(dir_path: &Path, is_supported: impl Fn(&Path) -> bool) -> Vec<String> {
    let mut files = Vec::new();

    if let Ok(entries) = std::fs::read_dir(dir_path) {
        for entry in entries.flatten() {
            let p = entry.path();

            if p.is_file() && is_supported(&p) {
                files.push(p.to_string_lossy().into_owned());
            }
        }
    }

    files.sort_by_cached_key(|path| path.to_ascii_lowercase());
    files
}

pub fn scan_sibling_files(file_path: &str, is_supported: impl Fn(&Path) -> bool) -> Vec<String> {
    let path = Path::new(file_path);
    let parent = match path.parent() {
        Some(p) => p,
        None => return vec![file_path.to_string()],
    };

    let files = scan_directory_files(parent, is_supported);
    if files.is_empty() {
        if path.exists() {
            vec![file_path.to_string()]
        } else {
            Vec::new()
        }
    } else {
        files
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_directory_files_filters_unsupported() {
        let temp_dir =
            std::env::temp_dir().join(format!("kglance_nav_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let valid_file = temp_dir.join("valid.png");
        let invalid_file = temp_dir.join("invalid.exe");
        let _ = std::fs::write(&valid_file, b"png");
        let _ = std::fs::write(&invalid_file, b"exe");

        let scanned = scan_directory_files(&temp_dir, |p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        });
        assert_eq!(scanned.len(), 1);
        assert!(scanned[0].ends_with("valid.png"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_scan_sibling_files_fallback_when_empty() {
        let temp_dir =
            std::env::temp_dir().join(format!("kglance_nav_empty_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let nonexistent = temp_dir.join("missing.png");

        let res = scan_sibling_files(&nonexistent.to_string_lossy(), |_| true);
        assert!(res.is_empty());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
