//! Remembered preview window size, stored apart from `config.json`.
//!
//! The size changes on every resize, so it lives in
//! `$XDG_STATE_HOME/kglance/window.json`. That keeps the user's config file
//! untouched unless they change a setting.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct WindowSizeFile {
    width: f32,
    height: f32,
}

pub fn file_path() -> Option<PathBuf> {
    Some(dirs::state_dir()?.join("kglance").join("window.json"))
}

/// Returns the saved size, or `None` if the file is missing or invalid.
pub fn load(path: &Path) -> Option<iced::Size> {
    let json = std::fs::read_to_string(path).ok()?;
    let file: WindowSizeFile = serde_json::from_str(&json).ok()?;
    let is_valid = file.width > 0.0 && file.height > 0.0;
    is_valid.then(|| iced::Size::new(file.width, file.height))
}

pub fn save(path: &Path, size: iced::Size) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = WindowSizeFile {
        width: size.width.round(),
        height: size.height.round(),
    };
    let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nested").join("window.json");

        save(&path, iced::Size::new(909.4, 1048.0)).expect("save");

        assert_eq!(load(&path), Some(iced::Size::new(909.0, 1048.0)));
    }

    #[test]
    fn missing_or_invalid_file_is_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("window.json");
        assert_eq!(load(&path), None);

        std::fs::write(&path, r#"{"width": 0, "height": 500}"#).expect("write");
        assert_eq!(load(&path), None);

        std::fs::write(&path, "not json").expect("write");
        assert_eq!(load(&path), None);
    }
}
