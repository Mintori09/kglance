use super::*;
use crate::app::test_util::{epub_content, test_app};

#[test]
fn test_chapter_clicked_resets_smooth_scroll_completely() {
    let mut app = test_app(Some(epub_content(&["Ch 1", "Ch 2"])));
    app.state.epub.markdown_state.smooth_scroll.target_y = 400.0;
    app.state.epub.markdown_state.smooth_scroll.is_animating = true;
    app.state.epub.markdown_state.scroll_y = 200.0;

    let _ = handle_chapter_clicked(&mut app, 1);
    assert_eq!(app.state.epub.markdown_state.scroll_y, 0.0);
    assert_eq!(app.state.epub.markdown_state.smooth_scroll.target_y, 0.0);
    assert!(!app.state.epub.markdown_state.smooth_scroll.is_animating);
}

#[test]
fn test_handle_chapter_clicked_switches_active_chapter() {
    let mut app = test_app(Some(epub_content(&[
        "Chapter 1 content",
        "Chapter 2 content",
    ])));
    assert_eq!(app.state.epub.active_chapter, 0);

    let _ = handle_chapter_clicked(&mut app, 1);
    assert_eq!(app.state.epub.active_chapter, 1);
}

#[test]
fn test_handle_chapter_toggle_collapse() {
    let mut app = test_app(Some(epub_content(&["Ch 1"])));
    assert!(!app.state.epub.collapsed_chapters.contains(&0));

    let _ = handle_chapter_toggle_collapse(&mut app, 0);
    assert!(app.state.epub.collapsed_chapters.contains(&0));

    let _ = handle_chapter_toggle_collapse(&mut app, 0);
    assert!(!app.state.epub.collapsed_chapters.contains(&0));
}

#[test]
fn test_handle_chapter_clicked_already_loaded() {
    let mut app = test_app(Some(epub_content(&["Ch 1", "Ch 2"])));
    assert_eq!(app.state.epub.chapters[1].blocks.len(), 1);

    let _ = handle_chapter_clicked(&mut app, 1);
    assert_eq!(app.state.epub.active_chapter, 1);
    assert_eq!(app.state.epub.chapters[1].blocks.len(), 1);
}

#[test]
fn test_handle_chapter_clicked_loads_empty_chapter_from_disk() {
    use std::fs::File;
    use std::io::Write;

    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join("test_kglance_update_ondemand.epub");

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);
    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/content.opf", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Test</dc:title></metadata><manifest><item id="item1" href="ch1.xhtml" media-type="application/xhtml+xml"/><item id="item2" href="ch2.xhtml" media-type="application/xhtml+xml"/><item id="img2" href="images/ch2.png" media-type="image/png"/></manifest><spine><itemref idref="item1"/><itemref idref="item2"/></spine></package>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/ch1.xhtml", options).unwrap();
    zip.write_all(b"<html><body><h1>Chapter 1</h1><p>Text 1</p></body></html>")
        .unwrap();

    zip.start_file("OEBPS/ch2.xhtml", options).unwrap();
    zip.write_all(b"<html><body><h1 id=\"sec2\">Chapter 2</h1><p><img src=\"images/ch2.png\" alt=\"Img2\"/></p></body></html>").unwrap();

    // 1x1 transparent PNG
    let sample_png = vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 10, 73, 68, 65, 84, 120, 156, 99, 0, 1, 0, 0, 5, 0, 1,
        13, 10, 45, 180, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    zip.start_file("OEBPS/images/ch2.png", options).unwrap();
    zip.write_all(&sample_png).unwrap();

    zip.finish().unwrap();

    let path_str = test_epub_path.to_string_lossy().to_string();

    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Text 1".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: Some("sec2".to_string()),
            file_href: "ch2.xhtml".to_string(),
            blocks: Vec::new(),
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.file_name = path_str.clone();
    app.state.epub.chapters = chapters;

    assert_eq!(app.state.epub.active_chapter, 0);
    assert!(app.state.epub.chapters[1].blocks.is_empty());

    // Click chapter 1 (index 1) which has empty blocks
    let _ = handle_chapter_clicked(&mut app, 1);

    assert_eq!(app.state.epub.active_chapter, 1);
    assert!(!app.state.epub.chapters[1].blocks.is_empty());

    // Verify images were loaded into PreviewData and cached handles populated in markdown_state
    if let Some(crate::core::PreviewData::Epub {
        images, chapters, ..
    }) = &app.current_content
    {
        assert!(images.contains_key("images/ch2.png") || images.contains_key("ch2.png"));
        assert!(!chapters[1].blocks.is_empty());
    } else {
        panic!("Expected PreviewData::Epub");
    }

    // Verify chapter image handles are prepared
    assert!(
        !app.state
            .epub
            .markdown_state
            .cached_image_handles
            .is_empty()
    );

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_restore_read_position_loads_lazy_chapter_and_restores_scroll() {
    use std::fs::File;
    use std::io::Write;

    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join("test_kglance_restore_read_pos.epub");

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);
    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/content.opf", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Test</dc:title></metadata><manifest><item id="item1" href="ch1.xhtml" media-type="application/xhtml+xml"/><item id="item2" href="ch2.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="item1"/><itemref idref="item2"/></spine></package>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/ch1.xhtml", options).unwrap();
    zip.write_all(b"<html><body><h1>Chapter 1</h1><p>Text 1</p></body></html>")
        .unwrap();

    zip.start_file("OEBPS/ch2.xhtml", options).unwrap();
    zip.write_all(b"<html><body><h1>Chapter 2</h1><p>Restored Text 2</p></body></html>")
        .unwrap();

    zip.finish().unwrap();

    let path_str = test_epub_path.to_string_lossy().to_string();

    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Text 1".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: Vec::new(),
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.file_name = path_str.clone();
    app.state.epub.chapters = chapters;

    // Record a saved read position for chapter 1 with scroll_y = 120.0
    app.state.read_positions.insert(
        path_str.clone(),
        crate::core::ReadPosition {
            scroll_y: 120.0,
            chapter: 1,
            reading_mode: None,
        },
    );

    assert_eq!(app.state.epub.active_chapter, 0);
    assert!(app.state.epub.chapters[1].blocks.is_empty());

    // Restore read position for the epub file
    let _ = app.restore_read_position_for(&path_str);

    // Verify chapter 1 was loaded, active_chapter switched to 1, and scroll_y was restored
    assert_eq!(app.state.epub.active_chapter, 1);
    assert!(!app.state.epub.chapters[1].blocks.is_empty());
    assert_eq!(app.state.epub.markdown_state.scroll_y, 120.0);
    assert!(!app.state.epub.markdown_state.block_y_offsets.is_empty());

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_toc_multiple_hierarchy_anchor_navigation() {
    use std::fs::File;
    use std::io::Write;

    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join("test_kglance_toc_hierarchy.epub");

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);
    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/content.opf", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Test</dc:title></metadata><manifest><item id="item1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="item1"/></spine></package>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/ch1.xhtml", options).unwrap();
    let xhtml = r#"<html><body>
            <h1>Chapter 1: Principles</h1>
            <p>Intro paragraph 1 with lots of words to give vertical height to the document.</p>
            <p>Intro paragraph 2 with lots of words to give vertical height to the document.</p>
            <p>Intro paragraph 3 with lots of words to give vertical height to the document.</p>
            <h2 id="sec1">1.1 Background</h2>
            <p>Section 1.1 content paragraph 1.</p>
            <p>Section 1.1 content paragraph 2.</p>
            <h2 id="sec2">1.2 Analysis</h2>
            <p>Section 1.2 content paragraph 1.</p>
        </body></html>"#;
    zip.write_all(xhtml.as_bytes()).unwrap();
    zip.finish().unwrap();

    let path_str = test_epub_path.to_string_lossy().to_string();

    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1: Principles".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: Vec::new(),
        },
        crate::core::types::EpubChapterInfo {
            title: "1.1 Background".to_string(),
            level: 2,
            anchor: Some("sec1".to_string()),
            file_href: "ch1.xhtml".to_string(),
            blocks: Vec::new(),
        },
        crate::core::types::EpubChapterInfo {
            title: "1.2 Analysis".to_string(),
            level: 2,
            anchor: Some("sec2".to_string()),
            file_href: "ch1.xhtml".to_string(),
            blocks: Vec::new(),
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.file_name = path_str;
    app.state.epub.chapters = chapters;
    app.state.window_height = 200.0;

    // 1. Initial load for Chapter 1 (index 0)
    let _ = handle_chapter_clicked(&mut app, 0);
    assert_eq!(app.state.epub.active_chapter, 0);
    assert_eq!(app.state.epub.markdown_state.scroll_y, 0.0);
    let total_blocks = app.state.epub.chapters[0].blocks.len();
    assert!(total_blocks >= 7);

    // 2. Click Section 1.1 (index 1) in hierarchy
    let _ = handle_chapter_clicked(&mut app, 1);
    assert_eq!(app.state.epub.active_chapter, 1);
    let sec1_scroll_y = app.state.epub.markdown_state.scroll_y;
    assert!(
        sec1_scroll_y > 0.0,
        "Clicking Section 1.1 must scroll down to anchor 'sec1', got {sec1_scroll_y}"
    );
    // All blocks of the chapter must still be preserved (not truncated!)
    assert_eq!(app.state.epub.chapters[1].blocks.len(), total_blocks);

    // 3. Click Section 1.2 (index 2) in hierarchy
    let _ = handle_chapter_clicked(&mut app, 2);
    assert_eq!(app.state.epub.active_chapter, 2);
    let sec2_scroll_y = app.state.epub.markdown_state.scroll_y;
    assert!(
        sec2_scroll_y > sec1_scroll_y,
        "Section 1.2 scroll Y ({sec2_scroll_y}) must be further down than Section 1.1 ({sec1_scroll_y})"
    );
    assert_eq!(app.state.epub.chapters[2].blocks.len(), total_blocks);

    // 4. Click back to Chapter 1 root (index 0)
    let _ = handle_chapter_clicked(&mut app, 0);
    assert_eq!(app.state.epub.active_chapter, 0);
    assert_eq!(app.state.epub.markdown_state.scroll_y, 0.0);

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_continuous_mode_navigation_and_scroll() {
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 1 text content".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 2 text content".to_string()),
            ])],
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Continuous".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Continuous",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::Continuous
    );
    assert_eq!(app.state.epub.chapter_block_offsets.len(), 2);
    assert!(!app.state.epub.continuous_blocks.is_empty());

    // Click chapter 2 (index 1)
    let _ = handle_chapter_clicked(&mut app, 1);
    assert_eq!(app.state.epub.active_chapter, 1);
    let ch2_offset = app.state.epub.chapter_block_offsets[1];
    let expected_y = app.state.epub.markdown_state.block_y_offsets[ch2_offset];
    assert_eq!(app.state.epub.markdown_state.scroll_y, expected_y);

    // Click back to chapter 1 (index 0)
    let _ = handle_chapter_clicked(&mut app, 0);
    assert_eq!(app.state.epub.active_chapter, 0);
    assert_eq!(app.state.epub.markdown_state.scroll_y, 0.0);
}

#[test]
fn test_restore_read_position_in_continuous_mode() {
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 1 text content".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 2 text content".to_string()),
            ])],
        },
    ];

    let path_str = "/fake/book.epub";
    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Continuous".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.file_name = path_str.to_string();
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Continuous",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    let ch2_offset = app.state.epub.chapter_block_offsets[1];
    let target_y = app.state.epub.markdown_state.block_y_offsets[ch2_offset];

    // Save position at chapter 2's target_y
    app.state.read_positions.insert(
        path_str.to_string(),
        crate::core::ReadPosition {
            scroll_y: target_y,
            chapter: 1,
            reading_mode: Some(crate::core::config::EpubReadingMode::Continuous),
        },
    );

    // Reset scroll_y to 0
    app.state.epub.markdown_state.scroll_y = 0.0;
    app.state.epub.active_chapter = 0;

    // Restore read position
    let _ = app.restore_read_position_for(path_str);

    assert_eq!(app.state.epub.markdown_state.scroll_y, target_y);
    assert_eq!(app.state.epub.active_chapter, 1);
}

#[test]
fn test_continuous_mode_ctrl_scroll_zoom_preserves_continuous_blocks() {
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 1 text".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 2 text".to_string()),
            ])],
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Continuous".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Continuous",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    let initial_blocks_count = app.state.epub.continuous_blocks.len();
    let total_offsets_count = app.state.epub.markdown_state.block_y_offsets.len();
    assert_eq!(initial_blocks_count, total_offsets_count);

    // Zoom in with Ctrl + Scroll
    app.ctrl_held = true;
    let _ = app.handle_scroll_delta(0.0, 1.0);

    // Verify block_y_offsets still corresponds to all continuous blocks, not just 1 chapter
    assert_eq!(
        app.state.epub.markdown_state.block_y_offsets.len(),
        initial_blocks_count
    );
    assert_eq!(app.state.epub.continuous_blocks.len(), initial_blocks_count);
}

#[test]
fn test_continuous_mode_window_resize_recomputes_continuous_layout() {
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 1 text".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 2 text".to_string()),
            ])],
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Continuous".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Continuous",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    let initial_blocks_count = app.state.epub.continuous_blocks.len();

    // Resize window
    let _ = crate::app::update::misc::update_current_window_size(&mut app, 1200.0, 800.0);

    // Verify continuous block offsets maintained
    assert_eq!(
        app.state.epub.markdown_state.block_y_offsets.len(),
        initial_blocks_count
    );
}

#[test]
fn test_single_chapter_mode_ctrl_scroll_zoom_anchoring_on_lazy_chapter() {
    let ch1_blocks = vec![
        crate::parsers::markdown::Block::Heading {
            level: 1,
            content: vec![crate::parsers::markdown::Inline::Text(
                "Chapter 1".to_string(),
            )],
            align_center: false,
        },
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Paragraph 1".to_string(),
        )]),
    ];
    let ch2_blocks = vec![
        crate::parsers::markdown::Block::Heading {
            level: 1,
            content: vec![crate::parsers::markdown::Inline::Text(
                "Chapter 2".to_string(),
            )],
            align_center: false,
        },
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Paragraph A".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Paragraph B".to_string(),
        )]),
    ];

    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: Vec::new(), // Lazy loaded
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    // Manually populate chapter 2 blocks as if loaded on demand
    app.state.epub.chapters[1].blocks = ch2_blocks;
    let _ = handle_chapter_clicked(&mut app, 1);

    assert_eq!(app.state.epub.active_chapter, 1);
    assert_eq!(app.state.epub.markdown_state.block_y_offsets.len(), 3);
    let ch2_p2_initial_y = app.state.epub.markdown_state.block_y_offsets[2];
    app.state.epub.markdown_state.scroll_y = ch2_p2_initial_y;

    // Zoom in with Ctrl + Scroll
    app.ctrl_held = true;
    let _ = app.handle_scroll_delta(0.0, 1.0);

    // Font size increased and layout recomputed for chapter 2
    assert_eq!(app.state.font_size, 15.0);
    assert_eq!(app.state.epub.markdown_state.block_y_offsets.len(), 3);
    let ch2_p2_new_y = app.state.epub.markdown_state.block_y_offsets[2];
    assert_eq!(app.state.epub.markdown_state.scroll_y, ch2_p2_new_y);
    assert!(ch2_p2_new_y > ch2_p2_initial_y);
}

#[test]
fn test_reading_mode_changed_preserves_position_single_to_continuous() {
    let ch1_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 Paragraph 1".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 Paragraph 2".to_string(),
        )]),
    ];
    let ch2_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 1".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 2".to_string(),
        )]),
    ];
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: ch2_blocks,
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    // Switch to chapter 2 and scroll down to second block
    let _ = handle_chapter_clicked(&mut app, 1);
    assert_eq!(app.state.epub.active_chapter, 1);
    let block1_y = app.state.epub.markdown_state.block_y_offsets[1];
    let initial_scroll_y = block1_y + 15.0;
    app.state.epub.markdown_state.scroll_y = initial_scroll_y;

    // Switch to Continuous mode
    let _ = handle_reading_mode_changed(&mut app, crate::core::config::EpubReadingMode::Continuous);

    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::Continuous
    );
    assert_eq!(app.state.epub.active_chapter, 1);

    // In continuous mode, scroll_y must NOT be 0.0 or initial_scroll_y,
    // but must match the offset of chapter 2 block 1 in continuous layout + 15.0!
    let ch2_start = app.state.epub.chapter_block_offsets[1];
    let header_count = 1; // HR separator
    let cont_target_block = ch2_start + header_count + 1;
    let expected_continuous_y =
        app.state.epub.markdown_state.block_y_offsets[cont_target_block] + 15.0;
    assert_eq!(
        app.state.epub.markdown_state.scroll_y,
        expected_continuous_y
    );
    assert!(app.state.epub.markdown_state.scroll_y > initial_scroll_y);
}

#[test]
fn test_reading_mode_changed_preserves_position_continuous_to_single() {
    let ch1_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 Paragraph 1".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 Paragraph 2".to_string(),
        )]),
    ];
    let ch2_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 1".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 2".to_string(),
        )]),
    ];
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: ch2_blocks,
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    // Position user in continuous mode at chapter 2's second block + 25.0
    let ch2_start = app.state.epub.chapter_block_offsets[1];
    let header_count = 1; // HR separator
    let cont_target_block = ch2_start + header_count + 1;
    let cont_scroll_y = app.state.epub.markdown_state.block_y_offsets[cont_target_block] + 25.0;
    app.state.epub.markdown_state.scroll_y = cont_scroll_y;

    // Switch to SingleChapter mode
    let _ = handle_reading_mode_changed(
        &mut app,
        crate::core::config::EpubReadingMode::SingleChapter,
    );

    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::SingleChapter
    );
    assert_eq!(app.state.epub.active_chapter, 1);

    // In single chapter mode, scroll_y must correspond to block 1 of chapter 2 + 25.0
    let expected_single_y = app.state.epub.markdown_state.block_y_offsets[1] + 25.0;
    assert_eq!(app.state.epub.markdown_state.scroll_y, expected_single_y);
}

#[test]
fn test_reading_mode_changed_round_trip_preserves_position() {
    let ch1_blocks = vec![crate::parsers::markdown::Block::Paragraph(vec![
        crate::parsers::markdown::Inline::Text("Chapter 1 Paragraph 1".to_string()),
    ])];
    let ch2_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 1".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 2".to_string(),
        )]),
    ];
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: ch2_blocks,
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    let _ = handle_chapter_clicked(&mut app, 1);
    let orig_y = app.state.epub.markdown_state.block_y_offsets[1] + 12.0;
    app.state.epub.markdown_state.scroll_y = orig_y;

    // Single -> Continuous
    let _ = handle_reading_mode_changed(&mut app, crate::core::config::EpubReadingMode::Continuous);
    assert_eq!(app.state.epub.active_chapter, 1);

    // Continuous -> Single
    let _ = handle_reading_mode_changed(
        &mut app,
        crate::core::config::EpubReadingMode::SingleChapter,
    );
    assert_eq!(app.state.epub.active_chapter, 1);
    assert_eq!(app.state.epub.markdown_state.scroll_y, orig_y);
}

#[test]
fn test_reading_mode_changed_with_existing_read_positions() {
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 1 text content".to_string()),
            ])],
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: vec![crate::parsers::markdown::Block::Paragraph(vec![
                crate::parsers::markdown::Inline::Text("Chapter 2 text content".to_string()),
            ])],
        },
    ];

    let path_str = "/fake/saved_book.epub";
    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.file_name = path_str.to_string();
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;

    // Simulate pre-existing read_positions with SingleChapter
    app.state.read_positions.insert(
        path_str.to_string(),
        crate::core::ReadPosition {
            scroll_y: 20.0,
            chapter: 1,
            reading_mode: Some(crate::core::config::EpubReadingMode::SingleChapter),
        },
    );

    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        1,
        &std::collections::HashMap::new(),
    );
    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::SingleChapter
    );

    // Now user changes reading mode to Continuous (e.g. from Settings)
    let _ = handle_reading_mode_changed(&mut app, crate::core::config::EpubReadingMode::Continuous);

    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::Continuous
    );
    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::Continuous
    );
    assert!(!app.state.epub.continuous_blocks.is_empty());
    assert_eq!(
        app.state
            .read_positions
            .get(path_str)
            .and_then(|p| p.reading_mode),
        Some(crate::core::config::EpubReadingMode::Continuous)
    );
}

#[test]
fn test_jump_to_search_match_positions_correctly() {
    let mut app = test_app(Some(epub_content(&[
        "Chapter 1 content with unique keyword.",
        "Chapter 2 content also mentioning unique keyword.",
    ])));

    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    app.state.epub.chapter_block_offsets = vec![0, 1];
    app.state.epub.markdown_state.block_y_offsets = vec![0.0, 500.0];
    app.state.epub.markdown_state.total_content_height = 1200.0;
    app.state.epub.markdown_state.viewport_height = 400.0;

    let _ = handle_search_query_changed(&mut app, "unique keyword".to_string());
    assert_eq!(app.state.epub.search.total_matches(), 2);

    // Click on second match (in Chapter 2, block 1, block_y = 500.0)
    let _ = handle_search_result_clicked(&mut app, 1);
    assert_eq!(app.state.epub.search.active_match_index, 1);
    assert_eq!(app.state.epub.markdown_state.search_match_index, 1);

    // Target Y should have viewport padding (500.0 - (400.0 * 0.25) = 400.0)
    let expected_target_y = 500.0 - 100.0;
    assert_eq!(app.state.epub.markdown_state.scroll_y, expected_target_y);
    assert_eq!(
        app.state.epub.markdown_state.smooth_scroll.target_y,
        expected_target_y
    );
    assert_eq!(app.state.epub.active_chapter, 1);
}

#[test]
fn test_search_continuous_mode_accounts_for_chapter_header_blocks() {
    let ch1_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 Paragraph 1 with search_target".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 Paragraph 2".to_string(),
        )]),
    ];
    let ch2_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 1 with search_target".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Paragraph 2".to_string(),
        )]),
    ];
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: ch2_blocks,
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    // Continuous layout:
    // Block 0: Ch1 Para 1
    // Block 1: Ch1 Para 2
    // Block 2: HorizontalRule (divider before Chapter 2)
    // Block 3: Ch2 Para 1
    // Block 4: Ch2 Para 2
    assert_eq!(app.state.epub.continuous_blocks.len(), 5);
    assert!(matches!(
        app.state.epub.continuous_blocks[2],
        crate::parsers::markdown::Block::HorizontalRule
    ));
    assert_eq!(app.state.epub.chapter_block_offsets, vec![0, 2]);

    let _ = handle_search_query_changed(&mut app, "search_target".to_string());
    assert_eq!(app.state.epub.search.total_matches(), 2);

    // Match 0 is in Ch1 Block 0 -> continuous block 0
    // Match 1 is in Ch2 Block 0 -> continuous block 3 (ch2_start 2 + header 1 + block 0)
    // Without the header_count compensation, match 1 would incorrectly map to block 2 (HorizontalRule).
    assert_eq!(
        app.state.epub.markdown_state.search_match_blocks,
        vec![0, 3]
    );

    // Click on match 1 (Chapter 2, block 0)
    let _ = handle_search_result_clicked(&mut app, 1);
    assert_eq!(app.state.epub.search.active_match_index, 1);
    assert_eq!(app.state.epub.markdown_state.search_match_index, 1);
    assert_eq!(app.state.epub.active_chapter, 1);

    let ch2_para1_y = app.state.epub.markdown_state.block_y_offsets[3];
    let vh = app.state.epub.markdown_state.viewport_height;
    let offset_padding = if vh > 0.0 {
        (vh * 0.25).max(40.0)
    } else {
        40.0
    };
    let max_y =
        crate::core::scroll::max_scroll_y(app.state.epub.markdown_state.total_content_height, vh);
    let target_y = (ch2_para1_y - offset_padding).max(0.0);
    let expected_target_y = if max_y > 0.0 {
        target_y.clamp(0.0, max_y)
    } else {
        target_y
    };
    assert_eq!(app.state.epub.markdown_state.scroll_y, expected_target_y);
}

#[test]
fn test_search_single_chapter_mode_finds_matches_and_switches() {
    let ch1_blocks = vec![crate::parsers::markdown::Block::Paragraph(vec![
        crate::parsers::markdown::Inline::Text("Chapter 1 content".to_string()),
    ])];
    let ch2_blocks = vec![crate::parsers::markdown::Block::Paragraph(vec![
        crate::parsers::markdown::Inline::Text(
            "Chapter 2 content with rare_phrase target".to_string(),
        ),
    ])];
    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: ch2_blocks,
        },
    ];
    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;
    app.state.epub.chapters = chapters;
    app.state.epub.active_chapter = 0;

    let _ = handle_search_query_changed(&mut app, "rare_phrase".to_string());
    assert_eq!(app.state.epub.search.total_matches(), 1);
    assert_eq!(app.state.epub.search.matches[0].chapter_index, 1);

    // Clicking the match switches chapter to Chapter 1 (index 1)
    let _ = handle_search_result_clicked(&mut app, 0);
    assert_eq!(app.state.epub.active_chapter, 1);
}

#[test]
fn test_epub_image_lightbox_open_close_and_navigate() {
    use crate::core::types::EpubChapterInfo;
    use crate::features::markdown::Block;

    let mut images = std::collections::HashMap::new();
    let img1_bytes = vec![137, 80, 78, 71, 13, 10, 26, 10]; // mock png 1
    let img2_bytes = vec![137, 80, 78, 71, 13, 10, 26, 11]; // mock png 2
    images.insert("images/fig1.png".to_string(), img1_bytes);
    images.insert("images/fig2.png".to_string(), img2_bytes);

    let chapters = vec![
        EpubChapterInfo {
            title: "Chapter 1".into(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".into(),
            blocks: vec![Block::Image {
                path: "images/fig1.png".into(),
                link_url: None,
                width: None,
                height: None,
                alt: "Fig 1".into(),
            }],
        },
        EpubChapterInfo {
            title: "Chapter 2".into(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".into(),
            blocks: vec![Block::Image {
                path: "images/fig2.png".into(),
                link_url: None,
                width: None,
                height: None,
                alt: "Fig 2".into(),
            }],
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Lightbox".into(),
        author: "Author".into(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images,
    }));

    app.state.epub.chapters = chapters;

    assert!(app.state.epub.lightbox.is_none());

    // 1. Open Lightbox on fig1
    let _ = handle_open_image_lightbox(&mut app, "images/fig1.png".to_string());
    assert!(app.state.epub.lightbox.is_some());
    let lb = app.state.epub.lightbox.as_ref().unwrap();
    assert_eq!(lb.active_path, "images/fig1.png");
    assert_eq!(lb.current_index, 0);
    assert!(lb.all_image_paths.contains(&"images/fig1.png".to_string()));
    assert!(lb.all_image_paths.contains(&"images/fig2.png".to_string()));

    // 2. Navigate Next -> fig2
    let _ = handle_next_lightbox_image(&mut app);
    let lb = app.state.epub.lightbox.as_ref().unwrap();
    assert_eq!(lb.current_index, 1);
    assert_eq!(lb.active_path, "images/fig2.png");

    // 3. Navigate Next wraps -> fig1
    let _ = handle_next_lightbox_image(&mut app);
    let lb = app.state.epub.lightbox.as_ref().unwrap();
    assert_eq!(lb.current_index, 0);
    assert_eq!(lb.active_path, "images/fig1.png");

    // 4. Navigate Prev wraps -> fig2
    let _ = handle_prev_lightbox_image(&mut app);
    let lb = app.state.epub.lightbox.as_ref().unwrap();
    assert_eq!(lb.current_index, 1);
    assert_eq!(lb.active_path, "images/fig2.png");

    // 5. Close Lightbox
    let _ = handle_close_image_lightbox(&mut app);
    assert!(app.state.epub.lightbox.is_none());

    // 6. Direct click on 2nd image (fig2)
    let _ = handle_open_image_lightbox(&mut app, "images/fig2.png".to_string());
    assert!(app.state.epub.lightbox.is_some());
    let lb = app.state.epub.lightbox.as_ref().unwrap();
    assert_eq!(lb.active_path, "images/fig2.png");
    assert_eq!(lb.current_index, 1);
}

#[test]
fn test_epub_image_lightbox_svg_display_dimensions() {
    let svg_content = br##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80">
        <rect width="120" height="80" fill="#336699"/>
    </svg>"##
        .to_vec();

    let mut images = std::collections::HashMap::new();
    images.insert("images/0001_book-org.svg".to_string(), svg_content);

    let chapters = vec![crate::core::types::EpubChapterInfo {
        title: "Chapter 1".into(),
        level: 1,
        anchor: None,
        file_href: "ch1.xhtml".into(),
        blocks: vec![crate::features::markdown::Block::Image {
            path: "images/0001_book-org.svg".into(),
            link_url: None,
            width: None,
            height: None,
            alt: "Book org".into(),
        }],
    }];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test SVG Lightbox".into(),
        author: "Author".into(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images,
    }));
    app.state.epub.chapters = chapters;

    let _ = handle_open_image_lightbox(&mut app, "images/0001_book-org.svg".to_string());
    assert!(app.state.epub.lightbox.is_some());
    let lb = app.state.epub.lightbox.as_ref().unwrap();
    assert_eq!(lb.active_path, "images/0001_book-org.svg");
    assert_eq!(lb.image_state.display_width, 120);
    assert_eq!(lb.image_state.display_height, 80);
    assert!(lb.image_state.display_handle.is_some());
}

#[test]
fn test_epub_sidebar_tab_changed() {
    let mut app = test_app(Some(epub_content(&["Ch 1"])));
    assert_eq!(
        app.state.epub.sidebar_tab,
        crate::features::epub::types::EpubSidebarTab::Toc
    );

    let _ = handle_sidebar_tab_changed(
        &mut app,
        crate::features::epub::types::EpubSidebarTab::Gallery,
    );
    assert_eq!(
        app.state.epub.sidebar_tab,
        crate::features::epub::types::EpubSidebarTab::Gallery
    );

    let _ = handle_sidebar_tab_changed(&mut app, crate::features::epub::types::EpubSidebarTab::Toc);
    assert_eq!(
        app.state.epub.sidebar_tab,
        crate::features::epub::types::EpubSidebarTab::Toc
    );
}

#[test]
fn test_ensure_chapter_loaded_propagates_shared_file_href() {
    use crate::core::types::EpubChapterInfo;
    use crate::features::markdown::Block;

    let mut app = test_app(None);
    app.state.file_name = "test.epub".to_string();
    app.state.epub.chapters = vec![
        EpubChapterInfo {
            title: "Sec 1".to_string(),
            level: 1,
            anchor: Some("sec1".to_string()),
            file_href: "common.xhtml".to_string(),
            blocks: vec![Block::HorizontalRule],
        },
        EpubChapterInfo {
            title: "Sec 2".to_string(),
            level: 2,
            anchor: Some("sec2".to_string()),
            file_href: "common.xhtml".to_string(),
            blocks: Vec::new(),
        },
    ];

    app.current_content = Some(crate::core::PreviewData::Epub {
        title: "Test".to_string(),
        author: "Author".to_string(),
        chapters: app.state.epub.chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    });

    // When loading chapter 1 (which initially has empty blocks),
    // it should find existing blocks for "common.xhtml" and propagate them
    ensure_chapter_loaded(&mut app, 1);

    assert_eq!(app.state.epub.active_chapter, 1);
    assert_eq!(app.state.epub.chapters[1].blocks.len(), 1);

    if let Some(crate::core::PreviewData::Epub { chapters, .. }) = &app.current_content {
        assert_eq!(chapters[1].blocks.len(), 1);
    }
}

#[test]
fn test_epub_gallery_image_paths_populated() {
    let mut images = std::collections::HashMap::new();
    images.insert("img/1.png".to_string(), vec![1, 2, 3]);
    let chapters = vec![crate::core::types::EpubChapterInfo {
        title: "Ch 1".into(),
        level: 1,
        anchor: None,
        file_href: "ch1.xhtml".into(),
        blocks: vec![crate::features::markdown::Block::Image {
            path: "img/1.png".into(),
            link_url: None,
            width: None,
            height: None,
            alt: String::new(),
        }],
    }];
    let mut state = crate::core::types::KglanceState::default();
    crate::features::epub::state::populate_state(
        &mut state, "Book", "Author", &chapters, 0, &images,
    );
    assert_eq!(state.epub.gallery_image_paths, vec!["img/1.png"]);
}

#[test]
fn test_handle_sidebar_toggled_preserves_position_single_chapter() {
    let ch1_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Short title".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "A very long paragraph in chapter 1 that wraps across multiple lines depending on content width. Repeating words words words words words words words words words words words words words words words words words words words words words words words words words words words words.".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Third paragraph in chapter 1 reading target.".to_string(),
        )]),
    ];

    let chapters = vec![crate::core::types::EpubChapterInfo {
        title: "Chapter 1".to_string(),
        level: 1,
        anchor: None,
        file_href: "ch1.xhtml".to_string(),
        blocks: ch1_blocks,
    }];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;
    app.state.config.ui.max_text_width = None;
    app.state.window_width = 1200.0;
    app.state.epub.sidebar_visible = false;
    app.state.epub.sidebar_width = 500.0;

    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    // Sidebar closed (visible=false): width = 1200 - 48 = 1152
    // Sidebar open (visible=true): width = 1200 - 500 - 48 = 652
    let initial_block2_y = app.state.epub.markdown_state.block_y_offsets[2];
    let initial_scroll_y = initial_block2_y + 10.0;
    app.state.epub.scroll_y = initial_scroll_y;
    app.state.epub.markdown_state.scroll_y = initial_scroll_y;

    // Toggle sidebar ON: content width narrows (1152 -> 652)
    let _ = handle_sidebar_toggled(&mut app);
    assert!(app.state.epub.sidebar_visible);

    // Block 2 offset shifted down because paragraph 1 wrapped more
    let new_block2_y = app.state.epub.markdown_state.block_y_offsets[2];
    assert!(new_block2_y > initial_block2_y);

    let expected_new_y = new_block2_y + 10.0;
    assert_eq!(app.state.epub.markdown_state.scroll_y, expected_new_y);
    assert_eq!(app.state.epub.scroll_y, expected_new_y);
    assert_eq!(
        app.state.epub.markdown_state.scroll_controller.target_y,
        expected_new_y
    );
    assert_eq!(
        app.state.epub.markdown_state.smooth_scroll.target_y,
        expected_new_y
    );

    // Toggle sidebar OFF: content width widens back to 1200.0
    let _ = handle_sidebar_toggled(&mut app);
    assert!(!app.state.epub.sidebar_visible);
    assert_eq!(
        app.state.epub.markdown_state.block_y_offsets[2],
        initial_block2_y
    );
    assert!((app.state.epub.markdown_state.scroll_y - initial_scroll_y).abs() < 0.001);
    assert!((app.state.epub.scroll_y - initial_scroll_y).abs() < 0.001);
}

#[test]
fn test_handle_sidebar_toggled_preserves_position_continuous() {
    let ch1_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Short title ch 1".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 1 lengthy text that wraps across several lines depending on the viewport or content width available. Repeating text text text text text text text text text text text text text text text text text text text text text text text text text text text text.".to_string(),
        )]),
    ];
    let ch2_blocks = vec![
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 Heading".to_string(),
        )]),
        crate::parsers::markdown::Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
            "Chapter 2 target paragraph being read by user.".to_string(),
        )]),
    ];

    let chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch1.xhtml".to_string(),
            blocks: ch1_blocks,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            level: 1,
            anchor: None,
            file_href: "ch2.xhtml".to_string(),
            blocks: ch2_blocks,
        },
    ];

    let mut app = test_app(Some(crate::core::PreviewData::Epub {
        title: "Test Book".to_string(),
        author: "Author".to_string(),
        chapters: chapters.clone(),
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    }));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    app.state.config.ui.max_text_width = None;
    app.state.window_width = 1000.0;
    app.state.epub.sidebar_visible = false;
    app.state.epub.sidebar_width = 250.0;

    crate::features::epub::state::populate_state(
        &mut app.state,
        "Test Book",
        "Author",
        &chapters,
        0,
        &std::collections::HashMap::new(),
    );

    // Continuous mode has injected separator between ch1 and ch2
    let ch2_start = app.state.epub.chapter_block_offsets[1];
    let header_count = 1;
    let target_continuous_block = ch2_start + header_count + 1; // Chapter 2, block 1 ("target paragraph")

    let initial_target_y = app.state.epub.markdown_state.block_y_offsets[target_continuous_block];
    let initial_scroll_y = initial_target_y + 12.0;
    app.state.epub.scroll_y = initial_scroll_y;
    app.state.epub.markdown_state.scroll_y = initial_scroll_y;

    // Toggle sidebar ON
    let _ = handle_sidebar_toggled(&mut app);
    assert!(app.state.epub.sidebar_visible);

    let new_target_y = app.state.epub.markdown_state.block_y_offsets[target_continuous_block];
    assert!(new_target_y > initial_target_y);

    let expected_new_y = new_target_y + 12.0;
    assert_eq!(app.state.epub.markdown_state.scroll_y, expected_new_y);
    assert_eq!(app.state.epub.scroll_y, expected_new_y);

    // Toggle sidebar OFF
    let _ = handle_sidebar_toggled(&mut app);
    assert!(!app.state.epub.sidebar_visible);
    assert_eq!(
        app.state.epub.markdown_state.block_y_offsets[target_continuous_block],
        initial_target_y
    );
    assert!((app.state.epub.markdown_state.scroll_y - initial_scroll_y).abs() < 0.001);
    assert!((app.state.epub.scroll_y - initial_scroll_y).abs() < 0.001);
}
