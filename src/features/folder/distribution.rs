use std::path::Path;

use iced::widget::{column, container, row, text};
use iced::{Color, Element, Length};

use crate::app::Message;
use crate::ui::theme::AppTheme;
use crate::ui::theme::tokens::{radius, spacing, typography};

const MAX_SCAN_DEPTH: usize = 8;
const MAX_SCAN_ENTRIES: usize = 20_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FolderDistribution {
    pub code_bytes: u64,
    pub docs_bytes: u64,
    pub data_bytes: u64,
    pub media_bytes: u64,
    pub other_bytes: u64,
}

impl FolderDistribution {
    pub fn total_bytes(&self) -> u64 {
        self.code_bytes
            .saturating_add(self.docs_bytes)
            .saturating_add(self.data_bytes)
            .saturating_add(self.media_bytes)
            .saturating_add(self.other_bytes)
    }

    fn add_file(&mut self, name: &str, size: u64) {
        match FileCategory::from_filename(name) {
            FileCategory::Code => self.code_bytes = self.code_bytes.saturating_add(size),
            FileCategory::Docs => self.docs_bytes = self.docs_bytes.saturating_add(size),
            FileCategory::Data => self.data_bytes = self.data_bytes.saturating_add(size),
            FileCategory::Media => self.media_bytes = self.media_bytes.saturating_add(size),
            FileCategory::Folder | FileCategory::Other => {
                self.other_bytes = self.other_bytes.saturating_add(size);
            }
        }
    }
}

pub fn scan_folder_distribution(root: &Path) -> FolderDistribution {
    let mut dist = FolderDistribution::default();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;

    while let Some((dir_path, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir_path) else {
            continue;
        };

        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_SCAN_ENTRIES {
                return dist;
            }

            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }

            if meta.is_dir() {
                if depth < MAX_SCAN_DEPTH {
                    stack.push((entry.path(), depth + 1));
                }
            } else if meta.is_file() {
                let name = entry.file_name();
                dist.add_file(&name.to_string_lossy(), meta.len());
            }
        }
    }

    dist
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileCategory {
    Code,
    Docs,
    Data,
    Media,
    Folder,
    Other,
}

impl FileCategory {
    pub fn from_filename(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower == "license" || lower.starts_with("license.") || lower == "readme" {
            return Self::Docs;
        }
        let ext = lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
        match ext {
            "rs" | "py" | "js" | "jsx" | "ts" | "tsx" | "c" | "h" | "cpp" | "hpp" | "cc" | "go"
            | "java" | "kt" | "rb" | "php" | "sh" | "bash" | "zsh" | "html" | "css" | "scss"
            | "vue" | "svelte" | "lua" | "nix" => Self::Code,
            "md" | "markdown" | "txt" | "pdf" | "doc" | "docx" | "odt" | "rtf" | "epub" | "typ"
            | "org" | "rst" => Self::Docs,
            "json" | "toml" | "yaml" | "yml" | "lock" | "csv" | "tsv" | "xml" | "ini" | "conf"
            | "cfg" | "env" | "sql" | "db" | "sqlite" | "sqlite3" | "parquet" => Self::Data,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tiff" | "avif"
            | "heic" | "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" | "mp4" | "mkv"
            | "webm" | "mov" | "avi" => Self::Media,
            _ => Self::Other,
        }
    }

    pub fn from_kind_or_name(kind: &str, is_dir: bool) -> Self {
        if is_dir {
            return Self::Folder;
        }

        let k = kind.to_ascii_lowercase();
        if k.contains("config")
            || k.contains("toml")
            || k.contains("json")
            || k.contains("yaml")
            || k.contains("lock")
            || k.contains("git")
        {
            Self::Data
        } else if k.contains("document")
            || k.contains("markdown")
            || k.contains("pdf")
            || k.contains("license")
            || k.contains("text")
        {
            Self::Docs
        } else if k.contains("script")
            || k.contains("rust")
            || k.contains("python")
            || k.contains("c ")
            || k.contains("cpp")
            || k.contains("javascript")
            || k.contains("typescript")
            || k.contains("html")
        {
            Self::Code
        } else if k.contains("image") || k.contains("audio") || k.contains("video") {
            Self::Media
        } else {
            Self::Other
        }
    }

    pub fn color(&self, theme: AppTheme) -> Color {
        let palette = theme.palette();
        match self {
            Self::Folder => palette.roles.accent,
            Self::Code => palette.roles.success,
            Self::Docs => palette.roles.warning,
            Self::Data => palette.roles.link,
            Self::Media => palette.roles.danger,
            Self::Other => Color {
                a: 0.45,
                ..palette.base.text_dim
            },
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Folder => "Folders",
            Self::Code => "Code",
            Self::Docs => "Docs",
            Self::Data => "Config/Data",
            Self::Media => "Media",
            Self::Other => "Other",
        }
    }
}

pub fn create_distribution_bar<'a>(
    dist: &FolderDistribution,
    theme: AppTheme,
) -> Option<Element<'a, Message>> {
    let non_dir_size = dist.total_bytes();
    if non_dir_size == 0 {
        return None;
    }

    let categories = [
        (FileCategory::Code, dist.code_bytes),
        (FileCategory::Docs, dist.docs_bytes),
        (FileCategory::Data, dist.data_bytes),
        (FileCategory::Media, dist.media_bytes),
        (FileCategory::Other, dist.other_bytes),
    ];

    let mut segments = row![].spacing(spacing::XXS).width(Length::Fill).height(6.0);
    let mut legend_items = row![].spacing(spacing::S);

    for (cat, bytes) in categories {
        if bytes == 0 {
            continue;
        }
        let portion = ((bytes as f64 / non_dir_size as f64) * 1000.0).max(1.0) as u16;
        let cat_color = cat.color(theme);

        let segment = container(iced::widget::Space::new())
            .width(Length::FillPortion(portion))
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(cat_color.into()),
                border: iced::Border {
                    radius: radius::XS.into(),
                    ..iced::Border::default()
                },
                ..container::Style::default()
            });

        segments = segments.push(segment);

        let pct = (bytes as f64 / non_dir_size as f64) * 100.0;
        let pct_label = if pct < 1.0 {
            "<1%".to_string()
        } else {
            format!("{pct:.0}%")
        };
        let dot = container(iced::widget::Space::new())
            .width(6.0)
            .height(6.0)
            .style(move |_| container::Style {
                background: Some(cat_color.into()),
                border: iced::Border {
                    radius: radius::FULL.into(),
                    ..iced::Border::default()
                },
                ..container::Style::default()
            });

        let label = text(format!("{} {pct_label}", cat.label()))
            .size(typography::BADGE)
            .color(theme.palette().base.text_dim);

        let item = row![dot, label]
            .spacing(spacing::XS)
            .align_y(iced::Alignment::Center);

        legend_items = legend_items.push(item);
    }

    Some(
        column![segments, legend_items]
            .spacing(spacing::XS)
            .width(Length::Fill)
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_filename_categorizes_extensions_and_special_names() {
        assert_eq!(FileCategory::from_filename("main.rs"), FileCategory::Code);
        assert_eq!(FileCategory::from_filename("APP.TSX"), FileCategory::Code);
        assert_eq!(FileCategory::from_filename("README"), FileCategory::Docs);
        assert_eq!(FileCategory::from_filename("LICENSE"), FileCategory::Docs);
        assert_eq!(
            FileCategory::from_filename("LICENSE.MIT"),
            FileCategory::Docs
        );
        assert_eq!(FileCategory::from_filename("guide.md"), FileCategory::Docs);
        assert_eq!(
            FileCategory::from_filename("Cargo.toml"),
            FileCategory::Data
        );
        assert_eq!(
            FileCategory::from_filename("photo.PNG"),
            FileCategory::Media
        );
        assert_eq!(
            FileCategory::from_filename("archive.tar.gz"),
            FileCategory::Other
        );
        // Extensionless files whose names match an extension must not be misclassified
        assert_eq!(FileCategory::from_filename("md"), FileCategory::Other);
        assert_eq!(FileCategory::from_filename("json"), FileCategory::Other);
    }

    #[test]
    fn distribution_accumulates_bytes_per_category() {
        let mut dist = FolderDistribution::default();
        assert_eq!(dist.total_bytes(), 0);

        dist.add_file("main.rs", 100);
        dist.add_file("lib.rs", 50);
        dist.add_file("README.md", 200);
        dist.add_file("Cargo.toml", 0);

        assert_eq!(dist.code_bytes, 150);
        assert_eq!(dist.docs_bytes, 200);
        assert_eq!(dist.data_bytes, 0);
        assert_eq!(dist.total_bytes(), 350);
    }

    #[test]
    fn scan_folder_distribution_recurses_and_skips_symlinks() {
        let dir = tempfile::tempdir().expect("create tempdir");
        let root = dir.path();

        std::fs::write(root.join("lib.rs"), b"fn main() {}").expect("write lib.rs");
        std::fs::write(root.join("empty.txt"), b"").expect("write empty.txt");
        let sub = root.join("nested");
        std::fs::create_dir(&sub).expect("create nested dir");
        std::fs::write(sub.join("config.json"), b"{\"a\":1}").expect("write config.json");

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("lib.rs"), root.join("link.rs"))
                .expect("create symlink");
        }

        let dist = scan_folder_distribution(root);
        assert_eq!(dist.code_bytes, 12);
        assert_eq!(dist.docs_bytes, 0);
        assert_eq!(dist.data_bytes, 7);
        assert_eq!(dist.total_bytes(), 19);
    }
}
