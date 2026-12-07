use crate::core::limit::preview_size_limit;
use crate::core::types::human_file_kind;
use crate::core::utils::human_size;
use crate::features::common::parser::traits::ParseError;
use crate::features::common::parser::traits::{ParserRegistry, PreviewParser};
use crate::features::common::parser::types::ParsedContent;
use crate::features::image::types::ImageFormat;
use crate::{log_debug, log_error, log_info};
use std::path::Path;

impl ParserRegistry {
    pub fn new() -> Self {
        Self {
            parsers: Vec::new(),
        }
    }

    pub fn register(&mut self, parser: Box<dyn PreviewParser>) {
        self.parsers.push(parser);
    }

    pub fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let path_str = path.to_string_lossy();
        log_info!("ParserRegistry: Parsing path: {}", path_str);
        if !path.exists() {
            log_error!("ParserRegistry: File not found: {}", path_str);
            return Err(ParseError::FileNotFound);
        }
        if path.is_dir() {
            log_info!("ParserRegistry: Path is a directory: {}", path_str);
            for parser in &self.parsers {
                if parser.is_supported(path) {
                    log_info!("ParserRegistry: Delegating to folder/directory parser");
                    return parser.parse(path);
                }
            }
            log_error!(
                "ParserRegistry: No directory parser found for: {}",
                path_str
            );
            return Err(ParseError::UnsupportedFormat);
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();

        let metadata = path.metadata().map_err(|e| {
            log_error!(
                "ParserRegistry: Failed to read metadata for {}: {}",
                path_str,
                e
            );
            ParseError::PermissionDenied
        })?;
        let limit = preview_size_limit(&ext);
        if metadata.len() > limit {
            log_error!(
                "ParserRegistry: File too large. Size: {}, Limit: {} for extension: {}",
                human_size(metadata.len()),
                human_size(limit),
                ext
            );
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown file");
            let _ = std::process::Command::new("notify-send")
                .args([
                    "-u",
                    "normal",
                    "-i",
                    "dialog-warning",
                    "Kglance Preview",
                    &format!(
                        "File \"{}\" is too large to preview.\nSize: {} (Limit: {})",
                        file_name,
                        human_size(metadata.len()),
                        human_size(limit)
                    ),
                ])
                .status();
            return Err(ParseError::TooLarge);
        }

        log_debug!("ParserRegistry: Matching by extension: .{}", ext);
        for parser in &self.parsers {
            if parser.supported_extensions().contains(&ext.as_str()) {
                log_info!(
                    "ParserRegistry: Found matching parser by extension for: .{}",
                    ext
                );
                let start = std::time::Instant::now();
                let res = parser.parse(path);
                log_info!("ParserRegistry: Parsing completed in {:?}", start.elapsed());
                return res;
            }
        }

        log_debug!("ParserRegistry: Attempting fallback matching by content check");
        for parser in &self.parsers {
            if parser.is_supported(path) {
                log_info!("ParserRegistry: Found fallback parser by is_supported check");
                let start = std::time::Instant::now();
                let res = parser.parse(path);
                log_info!("ParserRegistry: Parsing completed in {:?}", start.elapsed());
                return res;
            }
        }

        log_debug!("ParserRegistry: Falling back to plain text read");
        if let Ok(content) = std::fs::read_to_string(path) {
            let line_count = content.lines().count();
            log_info!(
                "ParserRegistry: Read file as plain text ({} lines)",
                line_count
            );
            return Ok(ParsedContent::Text {
                content,
                language: "Plain Text".into(),
                line_count,
            });
        }

        log_info!(
            "ParserRegistry: Generating UnsupportedFileInfo for {}",
            path_str
        );
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();
        let file_size = metadata.len();
        let modified = metadata.modified().ok();
        let location = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".to_string());
        let kind = human_file_kind(&file_name, false);
        let file_type = if kind != "File" {
            format!("{kind} / Binary")
        } else if !ext.is_empty() {
            format!("{} / Octet-stream", ext.to_uppercase())
        } else {
            "Binary File / Octet-stream".to_string()
        };

        Ok(ParsedContent::Unsupported(
            crate::features::common::parser::types::UnsupportedFileInfo {
                file_name,
                file_size,
                file_type,
                modified,
                location,
                is_binary: true,
            },
        ))
    }
}

impl Default for ParserRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::core::preview::FilePreviewer for ParserRegistry {
    fn parse(&self, path: &Path) -> Result<crate::core::preview::PreviewData, ParseError> {
        let content = self.parse(path)?;
        let preview = match content {
            ParsedContent::Text {
                content,
                language,
                line_count,
                ..
            } => {
                let line_numbers = (1..=line_count)
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                crate::core::preview::PreviewData::Text {
                    content,
                    line_numbers,
                    language,
                }
            }
            ParsedContent::Json {
                content,
                pretty,
                nodes,
                has_parse_error,
            } => crate::core::preview::PreviewData::Json {
                nodes,
                content,
                pretty,
                has_parse_error,
            },
            ParsedContent::Epub {
                title,
                author,
                chapters,
                images,
            } => {
                let epub_chapters: Vec<crate::core::types::EpubChapterInfo> = chapters
                    .into_iter()
                    .map(
                        |(t, lvl, anc, href, b)| crate::core::types::EpubChapterInfo {
                            title: t,
                            level: lvl,
                            anchor: anc,
                            file_href: href,
                            blocks: b,
                        },
                    )
                    .collect();

                let active_chapter = if epub_chapters
                    .first()
                    .map(|ch| {
                        !crate::features::epub::parser::blocks_contain_meaningful_text(&ch.blocks)
                    })
                    .unwrap_or(false)
                {
                    epub_chapters
                        .iter()
                        .position(|ch| {
                            crate::features::epub::parser::blocks_contain_meaningful_text(
                                &ch.blocks,
                            )
                        })
                        .unwrap_or(0)
                } else {
                    0
                };

                crate::core::preview::PreviewData::Epub {
                    title,
                    author,
                    chapters: epub_chapters,
                    active_chapter,
                    images,
                }
            }
            ParsedContent::Font {
                name,
                family,
                post_script_name,
                weight,
                is_italic,
                metadata,
                sample,
                sample_width,
                sample_height,
                data,
            } => crate::core::preview::PreviewData::Font {
                name,
                family,
                post_script_name,
                weight,
                is_italic,
                metadata,
                sample,
                sample_width,
                sample_height,
                data,
            },
            ParsedContent::Image {
                data,
                width,
                height,
                format,
                exif,
            } => {
                let format_str = match format {
                    ImageFormat::Png => "PNG",
                    ImageFormat::Jpeg => "JPEG",
                    ImageFormat::WebP => "WebP",
                    ImageFormat::Gif => "GIF",
                    ImageFormat::Bmp => "BMP",
                };
                let format_info = format!("Image ({format_str} - {width}x{height})");
                let mut lines = Vec::new();
                lines.push(format!("Format: {format_str}"));
                lines.push(format!("Dimensions: {width} × {height}"));

                if let Some(exif_data) = exif {
                    if let Some(ref title) = exif_data.title {
                        lines.push(format!("Title: {title}"));
                    }
                    if let Some(ref author) = exif_data.author {
                        lines.push(format!("Author: {author}"));
                    }
                    if let Some(ref software) = exif_data.software {
                        lines.push(format!("Software: {software}"));
                    }
                    if let Some(ref date) = exif_data.creation_date {
                        lines.push(format!("Created: {date}"));
                    }
                    if let Some(ref make) = exif_data.camera_make {
                        lines.push(format!("Camera Make: {make}"));
                    }
                    if let Some(ref model) = exif_data.camera_model {
                        lines.push(format!("Camera Model: {model}"));
                    }
                    if let Some(ref date) = exif_data.date_taken {
                        lines.push(format!("Date Taken: {date}"));
                    }
                    if let Some(ref lat) = exif_data.gps_lat {
                        lines.push(format!("GPS Lat: {lat}"));
                    }
                    if let Some(ref lon) = exif_data.gps_lon {
                        lines.push(format!("GPS Lon: {lon}"));
                    }
                    if let Some(ref exp) = exif_data.exposure {
                        lines.push(format!("Exposure: {exp}"));
                    }
                    if let Some(ref fnumb) = exif_data.f_number {
                        lines.push(format!("F-Number: {fnumb}"));
                    }
                    if let Some(ref iso) = exif_data.iso {
                        lines.push(format!("ISO: {iso}"));
                    }
                    if let Some(ref fl) = exif_data.focal_length {
                        lines.push(format!("Focal Length: {fl}"));
                    }
                }

                // Always include format and dimensions; additional EXIF fields
                // are appended only when present.  Only expose exif_content
                // (and thus the info button) when there is more than just the
                // basic format/dimension line, so images without EXIF metadata
                // do not show an empty info card.
                let exif_content = if lines.len() > 2 {
                    Some(lines.join("\n"))
                } else {
                    None
                };
                crate::core::preview::PreviewData::Image {
                    data,
                    width,
                    height,
                    format_info,
                    exif_content,
                }
            }
            ParsedContent::Pdf {
                page_count,
                first_page,
                outline,
                page_dimensions,
                first_page_text,
            } => crate::core::preview::PreviewData::Pdf {
                page_count: page_count as usize,
                current_page: 0,
                data: first_page.data,
                width: first_page.width,
                height: first_page.height,
                outline,
                page_dimensions,
                first_page_text,
            },
            ParsedContent::Typst {
                source,
                page_count,
                first_page,
                error,
                outline,
                page_dimensions,
                first_page_text,
            } => crate::core::preview::PreviewData::Typst {
                page_count: page_count as usize,
                current_page: 0,
                data: first_page.data,
                width: first_page.width,
                height: first_page.height,
                source,
                error,
                outline,
                page_dimensions,
                first_page_text,
            },
            ParsedContent::Spreadsheet { sheets } => {
                crate::core::preview::PreviewData::Spreadsheet {
                    sheets: sheets
                        .into_iter()
                        .map(|s| {
                            let columns = crate::features::sheet::infer_column_types_and_widths(
                                &s.headers, &s.rows,
                            );
                            crate::core::types::SheetInfo {
                                name: s.name,
                                headers: s.headers,
                                rows: s.rows,
                                columns,
                            }
                        })
                        .collect(),
                    active_sheet: 0,
                }
            }
            ParsedContent::Archive { entries, .. } => {
                let total_size = entries.iter().map(|e| e.size).sum();
                let rows = crate::features::folder::tree::build_archive_tree_rows(entries);
                crate::core::preview::PreviewData::Folder {
                    rows,
                    total_size,
                    distribution: Default::default(),
                }
            }
            ParsedContent::Folder {
                entries,
                distribution,
            } => {
                let total_size = entries.iter().map(|e| e.size).sum();
                let rows = crate::features::folder::tree::build_folder_tree_rows(entries);
                crate::core::preview::PreviewData::Folder {
                    rows,
                    total_size,
                    distribution,
                }
            }
            ParsedContent::Markdown {
                blocks, content, ..
            } => crate::core::preview::PreviewData::Markdown {
                blocks,
                raw_text: content,
            },
            ParsedContent::Video {
                path,
                duration,
                thumbnail,
                width,
                height,
            } => crate::core::preview::PreviewData::Media {
                url: path,
                metadata: format!("Video Duration: {:.2}s", duration),
                thumbnail_or_waveform: thumbnail,
                width,
                height,
            },
            ParsedContent::Audio {
                path,
                title,
                artist,
                album,
                duration_secs,
                metadata,
                cover_art,
                ..
            } => crate::core::preview::PreviewData::Audio {
                path,
                title,
                artist,
                album,
                duration_secs,
                metadata,
                cover_art,
            },
            ParsedContent::Model3d(mesh) => crate::core::preview::PreviewData::Model3d(mesh),
            ParsedContent::Notebook(data) => crate::core::preview::PreviewData::Notebook(data),
            ParsedContent::Comic {
                metadata,
                pages,
                first_page_data,
                first_page_name,
            } => crate::core::preview::PreviewData::Comic {
                metadata,
                pages,
                first_page_data,
                first_page_name,
            },
            ParsedContent::Unsupported(info) => {
                crate::core::preview::PreviewData::Unsupported(info)
            }
        };
        Ok(preview)
    }
}

impl kglance_core::DaemonPreviewer for ParserRegistry {
    fn parse_opaque(&self, path: &Path) -> Result<kglance_core::OpaquePayload, String> {
        <Self as crate::core::preview::FilePreviewer>::parse(self, path)
            .map(kglance_core::OpaquePayload::new)
            .map_err(|e| match e {
                ParseError::FileNotFound => "File not found".to_string(),
                ParseError::PermissionDenied => "Permission denied".to_string(),
                ParseError::UnsupportedFormat => "Unsupported file format".to_string(),
                ParseError::TooLarge => "File too large".to_string(),
                ParseError::ParseFailed(msg) => msg,
            })
    }

    fn is_slow_to_parse(&self, path: &Path) -> bool {
        crate::core::is_slow_to_parse(path)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::FilePreviewer;
    use crate::core::utils::format_timestamp;

    use super::*;

    struct MockParser;

    impl PreviewParser for MockParser {
        fn supported_extensions(&self) -> &[&str] {
            &["mock"]
        }
        fn is_supported(&self, _path: &Path) -> bool {
            true
        }
        fn parse(&self, _path: &Path) -> Result<ParsedContent, ParseError> {
            Ok(ParsedContent::Text {
                content: "mock".into(),
                language: "plaintext".into(),
                line_count: 1,
            })
        }
    }

    #[test]
    fn registry_matches_by_extension() {
        let mut registry = ParserRegistry::new();
        registry.register(Box::new(MockParser));

        let dir = std::env::temp_dir().join("kglance-test-mock");
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join("test.mock");
        assert!(std::fs::write(&file_path, b"content").is_ok());

        let result = registry.parse(&file_path);
        assert!(result.is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn registry_returns_error_for_missing_file() {
        let registry = ParserRegistry::new();
        let result = registry.parse(Path::new("/nonexistent/file.xyz"));
        assert!(matches!(result, Err(ParseError::FileNotFound)));
    }

    #[test]
    fn test_preview_parser_default_is_supported() {
        struct TestParser;
        impl PreviewParser for TestParser {
            fn supported_extensions(&self) -> &[&str] {
                &["txt", "doc"]
            }
            fn parse(&self, _path: &Path) -> Result<ParsedContent, ParseError> {
                Err(ParseError::UnsupportedFormat)
            }
        }

        let parser = TestParser;
        assert!(parser.is_supported(Path::new("file.txt")));
        assert!(parser.is_supported(Path::new("FILE.TXT")));
        assert!(parser.is_supported(Path::new("document.doc")));
        assert!(!parser.is_supported(Path::new("file.pdf")));
        assert!(!parser.is_supported(Path::new("no_extension")));
    }

    #[test]
    fn test_format_timestamp_valid() {
        let formatted = format_timestamp(1700000000);
        assert!(!formatted.is_empty());
        assert!(formatted.contains("-"));
        assert!(formatted.contains(":"));
    }

    #[test]
    fn test_font_conversion_to_preview_data() {
        let content = ParsedContent::Font {
            name: "TestFont".to_string(),
            family: "TestFont".to_string(),
            post_script_name: Some("TestFont-Regular".to_string()),
            weight: 400,
            is_italic: false,
            metadata: "Name: TestFont\nGlyphs: 2".to_string(),
            sample: vec![0u8; 100 * 50 * 4],
            sample_width: 100,
            sample_height: 50,
            data: vec![1, 2, 3, 4],
        };

        let preview = match content {
            ParsedContent::Font {
                name,
                family,
                post_script_name,
                weight,
                is_italic,
                metadata,
                sample,
                sample_width,
                sample_height,
                data,
            } => crate::core::preview::PreviewData::Font {
                name,
                family,
                post_script_name,
                weight,
                is_italic,
                metadata,
                sample,
                sample_width,
                sample_height,
                data,
            },
            _ => unreachable!(),
        };

        match preview {
            crate::core::preview::PreviewData::Font {
                name,
                family,
                post_script_name,
                weight,
                is_italic,
                metadata,
                sample,
                sample_width,
                sample_height,
                data,
            } => {
                assert_eq!(name, "TestFont");
                assert_eq!(family, "TestFont");
                assert_eq!(post_script_name, Some("TestFont-Regular".to_string()));
                assert_eq!(weight, 400);
                assert!(!is_italic);
                assert!(metadata.contains("TestFont"));
                assert!(!sample.is_empty());
                assert_eq!(sample_width, 100);
                assert_eq!(sample_height, 50);
                assert_eq!(sample.len(), (100 * 50 * 4) as usize);
                assert_eq!(data, vec![1, 2, 3, 4]);
            }
            other => panic!("expected PreviewData::Font, got {other:?}"),
        }
    }

    #[test]
    fn test_sqlite_parsed_to_spreadsheet_preview_data() {
        let registry = crate::engine::build_registry();
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let db_path = temp_dir.path().join("products.sqlite");

        {
            let conn = rusqlite::Connection::open(&db_path).expect("create test db");
            conn.execute(
                "CREATE TABLE items (id INTEGER, name TEXT, price REAL);",
                [],
            )
            .expect("create items");
            conn.execute("INSERT INTO items VALUES (1, 'Laptop', 1299.99);", [])
                .expect("insert item");
        }

        let preview = FilePreviewer::parse(&registry, &db_path).expect("parse via registry");
        match preview {
            crate::core::preview::PreviewData::Spreadsheet {
                sheets,
                active_sheet,
            } => {
                assert_eq!(active_sheet, 0);
                assert_eq!(sheets.len(), 1);
                assert_eq!(sheets[0].name, "items");
                assert_eq!(sheets[0].headers, vec!["id", "name", "price"]);
                assert_eq!(sheets[0].rows.len(), 1);
                assert_eq!(sheets[0].rows[0], vec!["1", "Laptop", "1299.99"]);
                assert_eq!(sheets[0].columns.len(), 3);
                assert_eq!(sheets[0].columns[0].name, "id");
                assert_eq!(sheets[0].columns[1].name, "name");
                assert_eq!(sheets[0].columns[2].name, "price");
            }
            other => panic!("expected PreviewData::Spreadsheet, got {other:?}"),
        }
    }
}
