use std::path::Path;

pub const MAX_PRELOAD_FILE_SIZE: u64 = 30 * 1024 * 1024; // 30 MB safety threshold
pub const MIN_PRELOAD_LOOKAHEAD: usize = 4;
pub const MID_PRELOAD_LOOKAHEAD: usize = 6;
pub const MAX_PRELOAD_LOOKAHEAD: usize = 10;

pub fn calculate_preload_window(
    current_index: usize,
    playlist_len: usize,
    lookahead: usize,
) -> Vec<usize> {
    if playlist_len <= 1 || lookahead == 0 {
        return vec![];
    }
    let current_index = current_index % playlist_len;
    let mut indices = Vec::with_capacity(lookahead * 2);

    for offset in 1..=lookahead {
        // Next
        let next = (current_index + offset) % playlist_len;
        if next != current_index && !indices.contains(&next) {
            indices.push(next);
        }

        // Prev
        let prev = (current_index + playlist_len - (offset % playlist_len)) % playlist_len;
        if prev != current_index && !indices.contains(&prev) {
            indices.push(prev);
        }

        if indices.len() >= playlist_len - 1 {
            break;
        }
    }

    indices
}

const HEAVY_PRELOAD_EXCLUDED_EXTENSIONS: &[&str] = &[
    "pdf", "epub", "cbz", "cbr", "cb7", "cbt", "glb", "gltf", "obj", "stl", "fbx", "dae", "3ds",
    "ply",
];

fn is_heavy_preload_excluded(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            HEAVY_PRELOAD_EXCLUDED_EXTENSIONS
                .iter()
                .any(|excluded| ext.eq_ignore_ascii_case(excluded))
        })
}

pub fn should_preload_file(path_str: &str) -> bool {
    let path = Path::new(path_str);
    if is_heavy_preload_excluded(path) {
        return false;
    }
    if let Ok(meta) = std::fs::metadata(path) {
        meta.len() <= MAX_PRELOAD_FILE_SIZE
    } else {
        false
    }
}

#[inline]
pub fn calculate_dynamic_lookahead(current_bytes: usize, max_bytes: usize) -> usize {
    if max_bytes == 0 {
        return MIN_PRELOAD_LOOKAHEAD;
    }
    let ratio = (current_bytes as f64) / (max_bytes as f64);
    if ratio < 0.5 {
        MAX_PRELOAD_LOOKAHEAD
    } else if ratio < 0.8 {
        MID_PRELOAD_LOOKAHEAD
    } else {
        MIN_PRELOAD_LOOKAHEAD
    }
}

#[inline]
pub fn is_rapid_navigating(last_navigated_at: Option<std::time::Instant>) -> bool {
    last_navigated_at
        .map(|t| t.elapsed() < std::time::Duration::from_millis(250))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_formats_are_excluded_from_preload() {
        for ext in [
            "pdf", "PDF", "epub", "cbz", "cbr", "cb7", "cbt", "glb", "gltf", "obj", "stl", "fbx",
            "dae", "3ds", "ply",
        ] {
            let path = format!("/tmp/nonexistent_test_file.{ext}");
            assert!(
                is_heavy_preload_excluded(Path::new(&path)),
                "Expected .{ext} to be excluded from preload"
            );
            assert!(
                !should_preload_file(&path),
                "Expected should_preload_file to return false for .{ext}"
            );
        }
    }

    #[test]
    fn lightweight_formats_are_not_excluded_by_extension() {
        for ext in ["txt", "md", "rs", "png", "jpg", "json"] {
            let path = format!("/tmp/nonexistent_test_file.{ext}");
            assert!(
                !is_heavy_preload_excluded(Path::new(&path)),
                "Expected .{ext} not to be excluded by extension"
            );
        }
    }
}
