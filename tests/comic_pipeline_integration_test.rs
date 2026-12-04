use kglance::core::preview::{FilePreviewer, PreviewData};
use kglance::core::types::KglanceState;
use kglance::engine::build_registry;
use kglance::features::comic::loader::extract_page_bytes;
use kglance::features::comic::types::{ComicFitMode, ComicReadingMode};
use kglance::features::common::parser::traits::ParseError;
use kglance::features::common::parser::types::ParsedContent;
use std::fs::File;
use std::io::Write;
use tempfile::tempdir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn create_mock_cbz(
    dir_path: &std::path::Path,
    filename: &str,
    include_xml: bool,
    include_images: bool,
) -> std::path::PathBuf {
    let cbz_path = dir_path.join(filename);
    let file = File::create(&cbz_path).expect("Failed to create mock cbz file");
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default();

    if include_xml {
        zip.start_file("ComicInfo.xml", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
<ComicInfo>
  <Title>Wano Arc</Title>
  <Series>One Piece</Series>
  <Number>1000</Number>
  <Summary>Luffy battles Kaido at the rooftop of Onigashima.</Summary>
  <Manga>YesAndRightToLeft</Manga>
</ComicInfo>"#,
        )
        .unwrap();
    }

    if include_images {
        // Deliberately unsorted and with mixed formats and junk files
        let files: &[(&str, &[u8])] = &[
            ("page10.jpg", b"PAGE_10_DATA"),
            ("page2.jpg", b"PAGE_02_DATA"),
            ("notes.txt", b"translator notes not an image"),
            ("page1.jpg", b"PAGE_01_DATA"),
            (".DS_Store", b"junk macos file"),
            ("__MACOSX/._page1.jpg", b"junk macos shadow file"),
            ("Thumbs.db", b"junk windows thumbnail file"),
            ("00_cover.png", b"COVER_DATA"),
        ];

        for (name, content) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(content).unwrap();
        }
    }

    zip.finish().expect("finish zip");
    cbz_path
}

#[test]
fn test_comic_cbz_parsing_and_natural_page_sorting() {
    let dir = tempdir().expect("create tempdir");
    let cbz_path = create_mock_cbz(dir.path(), "one_piece_ch1000.cbz", true, true);

    let registry = build_registry();
    let parsed = registry.parse(&cbz_path).expect("parse cbz successfully");

    match parsed {
        ParsedContent::Comic {
            metadata,
            pages,
            first_page_data,
            first_page_name,
        } => {
            // Check metadata
            assert_eq!(metadata.title.as_deref(), Some("Wano Arc"));
            assert_eq!(metadata.series.as_deref(), Some("One Piece"));
            assert_eq!(metadata.number.as_deref(), Some("1000"));
            assert!(metadata.manga);
            assert_eq!(metadata.page_count, 4);

            // Verify natural sort order (00_cover -> page1 -> page2 -> page10)
            let page_names: Vec<&str> = pages.iter().map(|p| p.entry_name.as_str()).collect();
            assert_eq!(
                page_names,
                vec!["00_cover.png", "page1.jpg", "page2.jpg", "page10.jpg"]
            );

            // Verify first page extraction
            assert_eq!(first_page_name, "00_cover.png");
            assert_eq!(first_page_data, b"COVER_DATA");
        }
        other => panic!("Expected ParsedContent::Comic, got {other:?}"),
    }
}

#[test]
fn test_comic_state_and_navigation() {
    let dir = tempdir().expect("create tempdir");
    let cbz_path = create_mock_cbz(dir.path(), "naruto.cbz", true, true);

    let registry = build_registry();
    let preview_data = FilePreviewer::parse(&registry, &cbz_path).expect("parse to preview");

    assert!(matches!(preview_data, PreviewData::Comic { .. }));

    let mut state = KglanceState {
        file_name: cbz_path.to_string_lossy().to_string(),
        ..Default::default()
    };

    preview_data.populate_state(&mut state);

    assert_eq!(state.file_type_text, "Comic Book (4 pages)");
    assert_eq!(state.comic.total_pages, 4);
    assert_eq!(state.comic.current_page, 0);
    assert!(state.comic.current_image.is_some());

    // Navigation tests
    assert_eq!(state.comic.next_page(), Some(1));
    assert_eq!(state.comic.current_page, 1);

    assert_eq!(state.comic.next_page(), Some(2));
    assert_eq!(state.comic.prev_page(), Some(1));

    // Jump pages
    assert_eq!(state.comic.jump_pages(2), Some(3));
    assert_eq!(state.comic.current_page, 3);
    assert_eq!(state.comic.next_page(), None); // already at last page

    // Toggle fit mode
    state.comic.toggle_fit_mode();
    assert_eq!(state.comic.fit_mode, ComicFitMode::FitWidth);

    // Continuous mode toggle and scroll offset estimation
    assert_eq!(
        state.config.ui.comic_reading_mode,
        ComicReadingMode::Continuous
    );
    state.config.ui.comic_reading_mode = state.config.ui.comic_reading_mode.toggle();
    assert_eq!(
        state.config.ui.comic_reading_mode,
        ComicReadingMode::SinglePage
    );
    state.config.ui.comic_reading_mode = state.config.ui.comic_reading_mode.toggle();
    assert_eq!(
        state.config.ui.comic_reading_mode,
        ComicReadingMode::Continuous
    );
    let page2_y = state.comic.page_y_offset(2);
    assert!(page2_y > 0.0);
    assert_eq!(state.comic.estimate_page_at_scroll(page2_y, 600.0), 2);
}

#[test]
fn test_comic_page_loader_and_caching() {
    let dir = tempdir().expect("create tempdir");
    let cbz_path = create_mock_cbz(dir.path(), "bleach.cbz", false, true);

    // Extract arbitrary page bytes on-demand
    let page2_bytes = extract_page_bytes(&cbz_path, "page2.jpg").expect("extract page 2 directly");
    assert_eq!(page2_bytes, b"PAGE_02_DATA");

    let page10_bytes =
        extract_page_bytes(&cbz_path, "page10.jpg").expect("extract page 10 directly");
    assert_eq!(page10_bytes, b"PAGE_10_DATA");

    // Test non-existent entry error handling
    let missing = extract_page_bytes(&cbz_path, "non_existent.jpg");
    assert!(missing.is_err());
}

#[test]
fn test_comic_empty_archive_error_handling() {
    let dir = tempdir().expect("create tempdir");
    let empty_cbz = create_mock_cbz(dir.path(), "empty.cbz", false, false);

    let registry = build_registry();
    let res = registry.parse(&empty_cbz);
    assert!(matches!(res, Err(ParseError::ParseFailed(_))));
}
