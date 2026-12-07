use super::*;

#[test]
fn test_metadata_text_full() {
    let state = KglanceState {
        file_name: "../../testing-file/markdown.md".to_string(),
        file_type_text: "Markdown Document".to_string(),
        file_size_text: "12.4 KB".to_string(),
        file_modified_text: "2026-07-22".to_string(),
        ..Default::default()
    };

    let left = left_metadata_text(&state);
    assert_eq!(left, "testing-file · Markdown Document · 2026-07-22");
    assert_eq!(state.file_size_text, "12.4 KB");
}

#[test]
fn test_metadata_text_partial() {
    let state = KglanceState {
        file_name: "test_doc.md".to_string(),
        file_type_text: "Text Document".to_string(),
        ..Default::default()
    };

    let left = left_metadata_text(&state);
    assert_eq!(left, "Text Document");
}

#[test]
fn test_epub_progress_indicator() {
    let mut state = KglanceState {
        file_name: "test.epub".to_string(),
        file_type_text: "EPUB E-Book".to_string(),
        ..Default::default()
    };
    state.epub.chapters = vec![
        crate::core::types::EpubChapterInfo {
            title: "Chapter 1".to_string(),
            file_href: "ch1.xhtml".to_string(),
            anchor: None,
            blocks: Vec::new(),
            level: 0,
        },
        crate::core::types::EpubChapterInfo {
            title: "Chapter 2".to_string(),
            file_href: "ch2.xhtml".to_string(),
            anchor: None,
            blocks: Vec::new(),
            level: 0,
        },
    ];
    state.epub.active_chapter = 0;
    state.epub.markdown_state.total_content_height = 1000.0;
    state.epub.markdown_state.viewport_height = 500.0;
    state.epub.markdown_state.scroll_y = 250.0;

    let font = iced::Font::DEFAULT;
    let indicator = epub_progress_indicator(&state, font);
    assert!(indicator.is_some());
}

#[test]
fn test_ipynb_toc_toggle_button() {
    let mut state = KglanceState {
        file_name: "test.ipynb".to_string(),
        ..Default::default()
    };
    let font = iced::Font::DEFAULT;

    // Empty TOC: no button
    assert!(toc_toggle_button(&state, font).is_none());

    // Has TOC: button present
    state.markdown.toc.push(crate::core::types::TocEntry {
        level: 1,
        text: "Heading".to_string(),
        block_index: 0,
        y_offset: 24.0,
    });
    assert!(toc_toggle_button(&state, font).is_some());
}

#[test]
fn test_cbz_page_indicator_in_footer() {
    let mut state = KglanceState {
        file_name: "chapter_01.cbz".to_string(),
        file_type_text: "Comic Book (12 pages)".to_string(),
        ..Default::default()
    };
    let font = iced::Font::DEFAULT;

    // 0 pages -> None
    assert!(page_indicator(&state, font).is_none());

    // Non-empty comic -> Some([ 3 / 12 ])
    state.comic.total_pages = 12;
    state.comic.current_page = 2;
    assert!(page_indicator(&state, font).is_some());
}

#[test]
fn test_drag_file_handle_visibility_by_state() {
    let font = iced::Font::DEFAULT;
    let mut state = KglanceState::default();
    assert!(drag_file_handle(&state, font).is_none());

    state.file_name = "/tmp/example.pdf".to_string();
    assert!(drag_file_handle(&state, font).is_some());

    state.view_mode = crate::core::ViewMode::Grid(Vec::new());
    assert!(drag_file_handle(&state, font).is_none());

    state.view_mode = crate::core::ViewMode::Settings;
    assert!(drag_file_handle(&state, font).is_none());
}
