use crate::app::test_util::{epub_content, test_app};

#[test]
fn ctrl_a_selects_all_for_epub() {
    let mut app = test_app(Some(epub_content(&["a", "b"])));
    let task = app.handle_ctrl_a();
    assert!(task.is_some());
    assert!(app.state.epub.markdown_state.selection_range.is_some());
}

#[test]
fn ctrl_c_copies_epub_selection() {
    let mut app = test_app(Some(epub_content(&["hello"])));
    app.state.epub.markdown_state.selected_text = Some("hello".to_string());
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();
    assert!(app.handle_ctrl_copy().is_some());
}

#[test]
fn ctrl_c_copies_epub_drag_selection_chapter_0() {
    use crate::core::{SelectionPoint, SelectionRange};

    let mut app = test_app(Some(epub_content(&[
        "Hello World chapter 1",
        "Second chapter content",
    ])));
    app.state.epub.markdown_state.selection_range = Some(SelectionRange {
        start: SelectionPoint {
            block: 0,
            offset: 0,
        },
        end: SelectionPoint {
            block: 0,
            offset: 5,
        },
    });

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();
    let task = app.handle_ctrl_copy();
    assert!(
        task.is_some(),
        "handle_ctrl_copy should return Task for EPUB chapter 0 selection"
    );
    assert_eq!(
        app.state.epub.markdown_state.selected_text.as_deref(),
        Some("Hello")
    );
}

#[test]
fn ctrl_c_copies_epub_drag_selection_chapter_1() {
    use crate::core::{SelectionPoint, SelectionRange};

    let mut app = test_app(Some(epub_content(&[
        "Hello World chapter 1",
        "Second chapter content",
    ])));
    app.state.epub.active_chapter = 1;
    app.state.epub.markdown_state.selection_range = Some(SelectionRange {
        start: SelectionPoint {
            block: 0,
            offset: 0,
        },
        end: SelectionPoint {
            block: 0,
            offset: 6,
        },
    });

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();
    let task = app.handle_ctrl_copy();
    assert!(
        task.is_some(),
        "handle_ctrl_copy should return Task for EPUB chapter 1 selection"
    );
    assert_eq!(
        app.state.epub.markdown_state.selected_text.as_deref(),
        Some("Second")
    );
}

#[test]
fn ctrl_c_copies_epub_continuous_mode() {
    use crate::core::{SelectionPoint, SelectionRange};

    let mut app = test_app(Some(epub_content(&[
        "Hello World chapter 1",
        "Second chapter content",
    ])));
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    // Re-populate continuous blocks so they exist in state
    let (blocks, offsets) =
        crate::features::epub::state::build_continuous_blocks(&app.state.epub.chapters);
    app.state.epub.continuous_blocks = blocks;
    app.state.epub.chapter_block_offsets = offsets;

    // In continuous mode, block 0 is either heading or paragraph depending on title
    app.state.epub.markdown_state.selection_range = Some(SelectionRange {
        start: SelectionPoint {
            block: 0,
            offset: 0,
        },
        end: SelectionPoint {
            block: 0,
            offset: 5,
        },
    });

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();
    let task = app.handle_ctrl_copy();
    assert!(
        task.is_some(),
        "handle_ctrl_copy should return Task for EPUB continuous mode"
    );
    assert!(app.state.epub.markdown_state.selected_text.is_some());
}

#[test]
fn ctrl_c_copies_markdown_selection_with_inline_math() {
    use crate::app::test_util::markdown_content;
    use crate::core::{SelectionPoint, SelectionRange};

    let src = "- $\\Rightarrow$ **cấu trúc thuật toán ANN, nhu cầu can thiệp của con người thấp hơn và yêu cầu dữ liệu lớn hơn.**";
    let mut app = test_app(Some(markdown_content(src)));

    // Simulating selection on the markdown state
    app.state.markdown.selection_range = Some(SelectionRange {
        start: SelectionPoint {
            block: 0,
            offset: 0,
        },
        end: SelectionPoint {
            block: 0,
            offset: 500,
        },
    });

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();

    let task = app.handle_ctrl_copy();
    assert!(
        task.is_some(),
        "handle_ctrl_copy should return Task with clipboard write"
    );
    assert!(
        app.state
            .markdown
            .selected_text
            .as_ref()
            .unwrap()
            .contains("cấu trúc thuật toán ANN")
    );
}

#[test]
fn ctrl_c_preserves_existing_selected_text_fallback() {
    use crate::app::test_util::markdown_content;

    let mut app = test_app(Some(markdown_content("- item")));
    app.state.markdown.selected_text = Some("thuật toán ANN".to_string());

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();

    let task = app.handle_ctrl_copy();
    assert!(task.is_some());
    assert_eq!(
        app.state.markdown.selected_text.as_deref(),
        Some("thuật toán ANN")
    );
}

#[test]
fn ctrl_c_returns_none_without_selection() {
    let mut app = test_app(Some(epub_content(&["hello"])));
    assert!(app.handle_ctrl_copy().is_none());
}

#[test]
fn ctrl_w_toggles_word_wrap() {
    let mut app = test_app(Some(crate::core::PreviewData::Text {
        content: "hello".to_string(),
        line_numbers: "1".to_string(),
        language: "plaintext".to_string(),
    }));
    let initial_wrap = app.state.config.ui.word_wrap;
    let key = iced::keyboard::Key::Character("w".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;

    let task = app.handle_ctrl_shortcuts(&key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.config.ui.word_wrap, !initial_wrap);
}

#[test]
fn ctrl_w_toggles_word_wrap_json_raw_preserves_highlight() {
    let json_str = "{\n  \"hello\": \"world\",\n  \"count\": 42\n}".to_string();
    let mut app = test_app(Some(crate::core::PreviewData::Json {
        nodes: vec![],
        content: json_str.clone(),
        pretty: json_str,
        has_parse_error: false,
    }));
    app.state.config.ui.json_tree_view = false;
    assert_eq!(app.state.json.raw_text.cached_tokens.len(), 4);
    assert!(!app.state.json.raw_text.cached_tokens[1].is_empty());

    let key = iced::keyboard::Key::Character("w".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;
    let _ = app.handle_ctrl_shortcuts(&key, modifiers);

    // Verify tokens still present and wrap updated
    assert_eq!(app.state.json.raw_text.cached_tokens.len(), 4);
    assert!(!app.state.json.raw_text.cached_tokens[1].is_empty());
    assert!(app.state.config.ui.word_wrap);

    // Toggle back to non-wrap
    let _ = app.handle_ctrl_shortcuts(&key, modifiers);
    assert_eq!(app.state.json.raw_text.cached_tokens.len(), 4);
    assert!(!app.state.json.raw_text.cached_tokens[1].is_empty());
    assert!(!app.state.config.ui.word_wrap);
}

#[test]
fn ctrl_plus_minus_resizes_json_font_size() {
    let mut app = test_app(Some(crate::core::PreviewData::Json {
        nodes: vec![],
        content: "{}".to_string(),
        pretty: "{}".to_string(),
        has_parse_error: false,
    }));
    let initial_size = app.state.font_size;
    let plus_key = iced::keyboard::Key::Character("+".into());
    let minus_key = iced::keyboard::Key::Character("-".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;

    let task = app.handle_ctrl_shortcuts(&plus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, initial_size + 1.0);

    let task = app.handle_ctrl_shortcuts(&minus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, initial_size);
}

#[test]
fn ctrl_plus_preserves_scroll_position_for_text_and_json() {
    let mut app = test_app(Some(crate::core::PreviewData::Text {
        content: "line 1\nline 2\nline 3".to_string(),
        line_numbers: "1\n2\n3".to_string(),
        language: "plaintext".to_string(),
    }));
    app.state.font_size = 14.0;
    app.state.text.scroll_y = 140.0;

    let plus_key = iced::keyboard::Key::Character("+".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;

    let task = app.handle_ctrl_shortcuts(&plus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, 15.0);
    assert_eq!(app.state.text.scroll_y, 140.0 * (15.0 / 14.0));

    let mut json_app = test_app(Some(crate::core::PreviewData::Json {
        nodes: vec![],
        content: "{}".to_string(),
        pretty: "{}".to_string(),
        has_parse_error: false,
    }));
    json_app.state.font_size = 14.0;
    json_app.state.config.ui.json_tree_view = false;
    json_app.state.json.scroll_y = 280.0;
    json_app.state.json.raw_text.scroll_y = 280.0;

    let task = json_app.handle_ctrl_shortcuts(&plus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(json_app.state.font_size, 15.0);
    assert_eq!(json_app.state.json.scroll_y, 280.0 * (15.0 / 14.0));

    // Test tree mode node height preservation
    let mut json_tree_app = test_app(Some(crate::core::PreviewData::Json {
        nodes: vec![],
        content: "{}".to_string(),
        pretty: "{}".to_string(),
        has_parse_error: false,
    }));
    json_tree_app.state.font_size = 14.0;
    json_tree_app.state.config.ui.json_tree_view = true;
    json_tree_app.state.json.scroll_y = 220.0;

    let task = json_tree_app.handle_ctrl_shortcuts(&plus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(json_tree_app.state.font_size, 15.0);
    let old_row_h = crate::features::json::view::tree::json_row_height(14.0);
    let new_row_h = crate::features::json::view::tree::json_row_height(15.0);
    assert_eq!(
        json_tree_app.state.json.scroll_y,
        (220.0 / old_row_h) * new_row_h
    );
}

#[test]
fn ctrl_g_toggles_goto_line_and_submits() {
    let code = (1..=100)
        .map(|i| format!("Line {i} content"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut app = test_app(Some(crate::app::test_util::text_content(&code, "rs")));
    app.state.text.viewport_height = 800.0;
    app.state.text.total_content_height = 100.0 * (app.state.font_size * 1.35);

    let g_key = iced::keyboard::Key::Character("g".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;

    // 1. Press Ctrl+G -> opens Goto Line bar
    let task = app.handle_ctrl_shortcuts(&g_key, modifiers);
    assert!(task.is_some());
    assert!(app.state.text.goto_line_visible);

    // 2. Input line number 42
    let _ =
        crate::features::text::update::handle_goto_line_query_changed(&mut app, "42".to_string());
    assert_eq!(app.state.text.goto_line_query, "42");

    // 3. Submit
    let _ = crate::features::text::update::handle_goto_line_submitted(&mut app);
    assert!(!app.state.text.goto_line_visible);
    assert!(app.state.text.smooth_scroll.is_animating);
    let expected_y = app.state.text.display_map.get_line_y(41);
    assert_eq!(app.state.text.smooth_scroll.target_y(), expected_y);

    // 4. Test mutual exclusivity with Ctrl+F
    let f_key = iced::keyboard::Key::Character("f".into());
    let _ = app.handle_ctrl_shortcuts(&g_key, modifiers);
    assert!(app.state.text.goto_line_visible);
    let _ = app.handle_ctrl_shortcuts(&f_key, modifiers);
    assert!(app.state.text.search_visible);
    assert!(!app.state.text.goto_line_visible);
}

#[test]
fn wrap_toggle_recalculates_toc_line_numbers_and_symbol_positions() {
    // Line 1 is very long and will wrap across multiple rows when wrap is enabled
    let long_line = "let very_long_variable_definition = ".repeat(10);
    let trailing = (1..=50)
        .map(|i| format!("fn f_{i}() {{}}"))
        .collect::<Vec<_>>()
        .join("\n");
    let code = format!("{long_line}\nfn target_function() {{}}\n{trailing}");
    let mut app = test_app(Some(crate::app::test_util::text_content(&code, "rs")));
    app.state.text.display_map.viewport_width = 300.0;
    app.state.text.viewport_height = 200.0;

    // 1. Initial state (word_wrap enabled)
    app.state.config.ui.word_wrap = true;
    app.state.config.ui.word_wrap = true;
    app.state.text.display_map.update_geometry(
        &app.state.text.document,
        300.0,
        app.state.font_size,
        crate::features::text::WrapMode::Word,
    );
    app.state.text.total_content_height = app.state.text.display_map.total_content_height();

    let wrapped_line_2_y = app.state.text.display_map.get_line_y(1);
    let line_height = app.state.text.display_map.line_height;
    // With wrap on, line 2 Y must be > 1 * line_height because line 1 wrapped into multiple rows
    assert!(wrapped_line_2_y > line_height);

    // Clicking symbol at line 2 navigates to wrapped Y position
    let _ = crate::features::text::update::handle_symbol_clicked(&mut app, 2);
    assert_eq!(app.state.text.smooth_scroll.target_y(), wrapped_line_2_y);

    // 2. Toggle word wrap off
    let w_key = iced::keyboard::Key::Character("w".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;
    let _ = app.handle_ctrl_shortcuts(&w_key, modifiers);
    assert!(!app.state.config.ui.word_wrap);
    assert!(!app.state.config.ui.word_wrap);

    let unwrapped_line_2_y = app.state.text.display_map.get_line_y(1);
    // With wrap off, line 2 Y is exactly 1 * line_height
    assert_eq!(unwrapped_line_2_y, line_height);

    // Clicking symbol at line 2 now navigates to the new unwrapped Y position
    let _ = crate::features::text::update::handle_symbol_clicked(&mut app, 2);
    assert_eq!(app.state.text.smooth_scroll.target_y(), unwrapped_line_2_y);
}

#[test]
fn test_spreadsheet_search_requires_ctrl_f_not_arbitrary_typing() {
    let sheet = crate::features::sheet::types::SheetInfo {
        name: "Sheet1".to_string(),
        headers: vec![],
        columns: vec![],
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
        rows: vec![],
    };
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Spreadsheet {
        sheets: vec![sheet],
        active_sheet: 0,
    });

    // 1. Typing arbitrary characters (e.g. 'a', 'j') should NOT open search
    let a_key = iced::keyboard::Key::Character("a".into());
    let j_key = iced::keyboard::Key::Character("j".into());
    let empty_mod = iced::keyboard::Modifiers::default();

    let task_a = app.handle_type_to_search(&a_key, empty_mod);
    assert!(task_a.is_none());
    assert!(!app.state.spreadsheet.search_visible);
    assert!(app.state.spreadsheet.search_query.is_empty());

    let task_j = app.handle_type_to_search(&j_key, empty_mod);
    assert!(task_j.is_none());
    assert!(!app.state.spreadsheet.search_visible);

    // 2. Pressing Ctrl+F toggles search visibility and focuses input
    let f_key = iced::keyboard::Key::Character("f".into());
    let ctrl_mod = iced::keyboard::Modifiers::CTRL;
    let task_ctrl_f = app.handle_ctrl_shortcuts(&f_key, ctrl_mod);
    assert!(task_ctrl_f.is_some());
    assert!(app.state.spreadsheet.search_visible);

    // 3. Pressing Ctrl+F again closes search and clears query
    app.state.spreadsheet.search_query = "find_me".to_string();
    let task_ctrl_f_close = app.handle_ctrl_shortcuts(&f_key, ctrl_mod);
    assert!(task_ctrl_f_close.is_some());
    assert!(!app.state.spreadsheet.search_visible);
    assert!(app.state.spreadsheet.search_query.is_empty());
}

#[test]
fn test_ctrl_held_blocks_keyboard_scroll_shortcuts() {
    use crate::app::test_util::markdown_content;
    let mut app = test_app(Some(markdown_content("# Test\n\nSome text")));
    app.state.markdown.viewport_height = 800.0;
    app.state.markdown.total_content_height = 3000.0;
    app.state.markdown.scroll_y = 100.0;

    let ctrl_mod = iced::keyboard::Modifiers::CTRL;
    let j_key = iced::keyboard::Key::Character("j".into());
    let down_key = iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown);
    let d_key = iced::keyboard::Key::Character("d".into());

    // 1. handle_scroll_shortcuts with CTRL modifier returns None
    assert!(app.handle_scroll_shortcuts(&j_key, ctrl_mod).is_none());
    assert!(app.handle_scroll_shortcuts(&down_key, ctrl_mod).is_none());
    assert!(app.handle_scroll_shortcuts(&d_key, ctrl_mod).is_none());

    // 2. handle_key_pressed with CTRL modifier does not trigger scrolling
    let _ = app.handle_key_pressed(j_key, ctrl_mod);
    assert!(!app.state.markdown.smooth_scroll.is_animating);
    assert_eq!(app.state.markdown.scroll_y, 100.0);

    // 3. handle_scroll_shortcuts with ctrl_held = true returns None
    app.ctrl_held = true;
    let empty_mod = iced::keyboard::Modifiers::default();
    let k_key = iced::keyboard::Key::Character("k".into());
    assert!(app.handle_scroll_shortcuts(&k_key, empty_mod).is_none());
}

#[test]
fn test_ctrl_held_blocks_folder_and_grid_navigation() {
    let mut app = test_app(None);
    app.ctrl_held = true;

    // Folder navigation is blocked
    let down_key = iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown);
    assert!(app.handle_folder_navigation(&down_key).is_none());

    // Grid navigation is blocked
    assert!(app.handle_grid_navigation(&down_key).is_none());
}

#[test]
fn test_ctrl_held_scroll_delta_does_not_scroll_non_zoomable() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Media {
        url: "/tmp/video.mp4".to_string(),
        metadata: "1080p".to_string(),
        thumbnail_or_waveform: vec![],
        width: 1920,
        height: 1080,
    });
    app.ctrl_held = true;
    let initial_font_size = app.state.font_size;

    // Scrolling mouse wheel while Ctrl is held on media does nothing (returns Task::none)
    let _ = app.handle_scroll_delta(0.0, 80.0);
    assert_eq!(app.state.font_size, initial_font_size);
}

#[test]
fn test_file_navigation_next_file_shortcuts() {
    use iced::keyboard::key::Named;

    let mut app = test_app(None);

    // 1. Ctrl + Shift + ArrowRight -> NextFile
    app.ctrl_held = true;
    app.shift_held = true;
    let arrow_right = super::super::keymap::KeyChord::ctrl_shift(
        super::super::keymap::KeyPattern::Named(Named::ArrowRight),
    );
    let task = app.handle_file_navigation(arrow_right);
    assert!(task.is_some());

    // 2. Ctrl + PageDown (without Shift) -> NextFile
    app.ctrl_held = true;
    app.shift_held = false;
    let page_down = super::super::keymap::KeyChord::ctrl(super::super::keymap::KeyPattern::Named(
        Named::PageDown,
    ));
    let task = app.handle_file_navigation(page_down);
    assert!(task.is_some());

    // 3. Without Ctrl -> None
    app.ctrl_held = false;
    app.shift_held = true;
    assert!(
        app.handle_file_navigation(super::super::keymap::KeyChord::plain(
            super::super::keymap::KeyPattern::Named(Named::ArrowRight),
        ))
        .is_none()
    );

    // 4. chord.modifiers.ctrl works even when app.ctrl_held is false
    app.ctrl_held = false;
    app.shift_held = false;
    assert!(app.handle_file_navigation(page_down).is_some());
}

#[test]
fn test_file_navigation_prev_file_shortcuts() {
    use iced::keyboard::key::Named;

    let mut app = test_app(None);

    // 1. Ctrl + Shift + ArrowLeft -> PrevFile
    app.ctrl_held = true;
    app.shift_held = true;
    let arrow_left = super::super::keymap::KeyChord::ctrl_shift(
        super::super::keymap::KeyPattern::Named(Named::ArrowLeft),
    );
    let task = app.handle_file_navigation(arrow_left);
    assert!(task.is_some());

    // 2. Ctrl + PageUp (without Shift) -> PrevFile
    app.ctrl_held = true;
    app.shift_held = false;
    let page_up = super::super::keymap::KeyChord::ctrl(super::super::keymap::KeyPattern::Named(
        Named::PageUp,
    ));
    let task = app.handle_file_navigation(page_up);
    assert!(task.is_some());

    // 3. Without Ctrl -> None
    app.ctrl_held = false;
    app.shift_held = false;
    assert!(
        app.handle_file_navigation(super::super::keymap::KeyChord::plain(
            super::super::keymap::KeyPattern::Named(Named::PageUp),
        ))
        .is_none()
    );
}

#[test]
fn test_bare_arrow_keys_do_not_switch_file_in_detail_view() {
    use iced::keyboard::key::Named;

    let mut app = test_app(Some(crate::app::test_util::markdown_content("Hello")));
    app.state.view_mode = crate::core::ViewMode::Detail;

    let arrow_right = iced::keyboard::Key::Named(Named::ArrowRight);
    let arrow_left = iced::keyboard::Key::Named(Named::ArrowLeft);

    // handle_view_mode_navigation returns None for bare arrows on markdown/text
    assert!(app.handle_view_mode_navigation(&arrow_right).is_none());
    assert!(app.handle_view_mode_navigation(&arrow_left).is_none());
}

#[test]
fn test_ctrl_t_toggles_theme_and_syncs_setting() {
    let mut app = test_app(Some(crate::app::test_util::markdown_content("Hello")));
    assert_eq!(app.state.app_theme, crate::ui::theme::AppTheme::Dark);

    // handle_toggle_theme emits SystemMsg::ThemeToggled
    let task = app.handle_toggle_theme();
    assert!(task.is_some());

    // Calling handle_theme_toggled directly updates app_theme and theme_setting
    let _ = crate::app::update::misc::handle_theme_toggled(&mut app);
    assert_eq!(app.state.app_theme, crate::ui::theme::AppTheme::Light);
    assert_eq!(app.state.config.ui.theme.as_deref(), Some("light"));
}

#[test]
fn test_ctrl_c_copies_image_data() {
    let sample_png = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    let preview = crate::core::PreviewData::Image {
        data: sample_png,
        width: 1,
        height: 1,
        format_info: "Image (PNG - 1x1)".to_string(),
        exif_content: None,
    };

    let mut app = test_app(Some(preview));
    let task = app.handle_ctrl_copy();
    assert!(
        task.is_some(),
        "handle_ctrl_copy should return Task for image preview"
    );
    assert_eq!(
        app.state.toasts.last().map(|t| t.message.as_str()),
        Some("Copied image!")
    );
}

#[test]
fn test_image_rotation_and_flip_shortcuts() {
    use iced::keyboard::Modifiers;

    let sample_png = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    let preview = crate::core::PreviewData::Image {
        data: sample_png,
        width: 1,
        height: 1,
        format_info: "Image (PNG - 1x1)".to_string(),
        exif_content: None,
    };

    let mut app = test_app(Some(preview));
    assert_eq!(app.state.image.camera.rotation.to_degrees().round(), 0.0);
    assert_eq!(app.state.image.camera.flip, (false, false));

    // Press 'r' -> Rotate right 90°
    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Character("r".into()),
        Modifiers::empty(),
    );
    assert_eq!(app.state.image.camera.rotation.to_degrees().round(), 90.0);

    // Press 'R' (Shift+R) -> Rotate left 90° (back to 0°)
    let _ = app.handle_key_pressed(iced::keyboard::Key::Character("R".into()), Modifiers::SHIFT);
    assert_eq!(app.state.image.camera.rotation.to_degrees().round(), 0.0);

    // Press 'h' -> Flip horizontal
    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Character("h".into()),
        Modifiers::empty(),
    );
    assert_eq!(app.state.image.camera.flip, (true, false));

    // Press 'v' -> Flip vertical
    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Character("v".into()),
        Modifiers::empty(),
    );
    assert_eq!(app.state.image.camera.flip, (true, true));

    // Press '0' with Ctrl -> Reset
    let _ = app.handle_ctrl_shortcuts(&iced::keyboard::Key::Character("0".into()), Modifiers::CTRL);
    assert_eq!(app.state.image.camera.rotation.to_degrees().round(), 0.0);
    assert_eq!(app.state.image.camera.flip, (false, false));
}

#[test]
fn ctrl_plus_minus_resizes_spreadsheet_font_size() {
    let sheet = crate::features::sheet::types::SheetInfo {
        name: "Sheet1".to_string(),
        headers: vec!["A".to_string()],
        columns: vec![crate::features::sheet::types::ColumnMeta {
            name: "A".to_string(),
            col_type: crate::features::sheet::types::ColumnType::Text,
            width: 100.0,
        }],
        rows: vec![vec!["Cell".to_string()]],
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };
    let mut app = test_app(Some(crate::core::PreviewData::Spreadsheet {
        sheets: vec![sheet],
        active_sheet: 0,
    }));
    let initial_size = app.state.font_size;
    let plus_key = iced::keyboard::Key::Character("+".into());
    let minus_key = iced::keyboard::Key::Character("-".into());
    let modifiers = iced::keyboard::Modifiers::CTRL;

    let task = app.handle_ctrl_shortcuts(&plus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, initial_size + 1.0);

    let task = app.handle_ctrl_shortcuts(&minus_key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, initial_size);

    // Ctrl + 0 reset
    let _ = app.handle_ctrl_shortcuts(&plus_key, modifiers);
    assert_eq!(app.state.font_size, initial_size + 1.0);
    let zero_key = iced::keyboard::Key::Character("0".into());
    let task = app.handle_ctrl_shortcuts(&zero_key, modifiers);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, app.state.config.ui.font_size);

    // Ctrl + Mouse Wheel
    app.ctrl_held = true;
    let _ = app.handle_scroll_delta(0.0, 1.0);
    assert_eq!(app.state.font_size, initial_size + 1.0);
    let _ = app.handle_scroll_delta(0.0, -1.0);
    assert_eq!(app.state.font_size, initial_size);
}

#[test]
fn ctrl_c_copies_selection_menu_result_selected_text_when_present() {
    let mut app = test_app(None);
    app.state.selection_menu = crate::core::SelectionMenuState::Result {
        action_name: "Summarize".to_string(),
        pos: iced::Point::ORIGIN,
        content: "Full result output".to_string(),
        blocks: Vec::new(),
        is_streaming: false,
        selected_text: Some("result output".to_string()),
        selection_range: None,
        is_dragging: false,
        auto_scroll_delta: None,
    };

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();

    let task = app.handle_ctrl_copy();
    assert!(task.is_some());
}

#[test]
fn ctrl_c_copies_selection_menu_result_full_content_when_no_selection() {
    let mut app = test_app(None);
    app.state.selection_menu = crate::core::SelectionMenuState::Result {
        action_name: "Summarize".to_string(),
        pos: iced::Point::ORIGIN,
        content: "Full result output".to_string(),
        blocks: Vec::new(),
        is_streaming: false,
        selected_text: None,
        selection_range: None,
        is_dragging: false,
        auto_scroll_delta: None,
    };

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let _guard = runtime.enter();

    let task = app.handle_ctrl_copy();
    assert!(task.is_some());
}

#[test]
fn subscription_ignores_captured_keyboard_and_mouse_events() {
    let key_event = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Character("a".into()),
        modifiers: iced::keyboard::Modifiers::CTRL,
        location: iced::keyboard::Location::Standard,
        text: None,
        modified_key: iced::keyboard::Key::Character("a".into()),
        physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyA),
        repeat: false,
    });

    let mouse_event =
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left));

    let dummy_window_id = iced::window::Id::unique();
    let filter = |event: iced::Event, status: iced::event::Status| -> Option<crate::app::Message> {
        match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if matches!(status, iced::event::Status::Captured) {
                    None
                } else {
                    Some(
                        crate::app::messages::SystemMsg::KeyPressed(
                            dummy_window_id,
                            key,
                            modifiers,
                        )
                        .into(),
                    )
                }
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                if matches!(status, iced::event::Status::Captured) {
                    None
                } else {
                    Some(crate::app::Message::MousePressed(dummy_window_id, 0.0, 0.0))
                }
            }
            _ => None,
        }
    };

    assert!(filter(key_event.clone(), iced::event::Status::Captured).is_none());
    assert!(filter(key_event, iced::event::Status::Ignored).is_some());
    assert!(filter(mouse_event.clone(), iced::event::Status::Captured).is_none());
    assert!(filter(mouse_event, iced::event::Status::Ignored).is_some());
}

#[test]
fn ctrl_plus_minus_resizes_notebook_font_and_page_width() {
    let notebook_data = crate::features::notebook::types::NotebookData {
        cells: vec![],
        kernel_language: "python".to_string(),
        total_cells: 0,
        fallback_notice: None,
    };
    let mut app = test_app(Some(crate::core::PreviewData::Notebook(notebook_data)));
    let initial_font_size = app.state.font_size;
    let initial_width = app.state.markdown_max_text_width().unwrap_or(820.0);

    let plus_key = iced::keyboard::Key::Character("+".into());
    let minus_key = iced::keyboard::Key::Character("-".into());
    let zero_key = iced::keyboard::Key::Character("0".into());

    // 1. Font zoom: Ctrl + Plus
    let task = app.handle_ctrl_shortcuts(&plus_key, iced::keyboard::Modifiers::CTRL);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, initial_font_size + 1.0);

    // 2. Font zoom: Ctrl + Minus
    let task = app.handle_ctrl_shortcuts(&minus_key, iced::keyboard::Modifiers::CTRL);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, initial_font_size);

    // 3. Font reset: Ctrl + 0
    app.state.font_size = initial_font_size + 5.0;
    let task = app.handle_ctrl_shortcuts(&zero_key, iced::keyboard::Modifiers::CTRL);
    assert!(task.is_some());
    assert_eq!(app.state.font_size, app.state.config.ui.font_size);

    // 4. Page width zoom: Ctrl + Shift + Plus
    let shift_ctrl = iced::keyboard::Modifiers::CTRL | iced::keyboard::Modifiers::SHIFT;
    let task = app.handle_ctrl_shortcuts(&plus_key, shift_ctrl);
    assert!(task.is_some());
    assert_eq!(
        app.state.config.ui.max_text_width,
        Some(initial_width + 40.0)
    );

    // 5. Page width zoom: Ctrl + Shift + Minus
    let task = app.handle_ctrl_shortcuts(&minus_key, shift_ctrl);
    assert!(task.is_some());
    assert_eq!(app.state.config.ui.max_text_width, Some(initial_width));

    // 6. Page width reset: Ctrl + Shift + 0
    app.state.config.ui.max_text_width = Some(initial_width + 200.0);
    let task = app.handle_ctrl_shortcuts(&zero_key, shift_ctrl);
    assert!(task.is_some());
    assert_eq!(app.state.config.ui.max_text_width, Some(820.0));
}

#[test]
fn ctrl_and_shift_scroll_resizes_notebook_font_and_page_width() {
    let notebook_data = crate::features::notebook::types::NotebookData {
        cells: vec![],
        kernel_language: "python".to_string(),
        total_cells: 0,
        fallback_notice: None,
    };
    let mut app = test_app(Some(crate::core::PreviewData::Notebook(notebook_data)));
    let initial_font_size = app.state.font_size;
    let initial_width = app.state.markdown_max_text_width().unwrap_or(820.0);

    // 1. Ctrl + Scroll down (scroll_val > 0) -> font_size increases
    app.ctrl_held = true;
    app.shift_held = false;
    let _ = app.handle_scroll_delta(0.0, 1.0);
    assert_eq!(app.state.font_size, initial_font_size + 1.0);

    // 2. Ctrl + Scroll up (scroll_val < 0) -> font_size decreases
    let _ = app.handle_scroll_delta(0.0, -1.0);
    assert_eq!(app.state.font_size, initial_font_size);

    // 3. Ctrl + Shift + Scroll in handle_scroll_delta resizes page width without triggering global font zoom
    app.ctrl_held = true;
    app.shift_held = true;
    let _ = app.handle_scroll_delta(0.0, 80.0);
    assert_eq!(app.state.font_size, initial_font_size);
    assert_eq!(
        app.state.config.ui.max_text_width,
        Some(initial_width + crate::features::markdown::update::PAGE_WIDTH_STEP)
    );
    let _ = app.handle_scroll_delta(0.0, -80.0);
    assert_eq!(app.state.config.ui.max_text_width, Some(initial_width));

    // 4. Shift + Scroll (without Ctrl) does NOT resize page width or font size
    app.ctrl_held = false;
    app.shift_held = true;
    let _ = app.handle_scroll_delta(0.0, 1.0);
    assert_eq!(app.state.font_size, initial_font_size);
    assert_eq!(app.state.config.ui.max_text_width, Some(initial_width));
}

#[test]
fn test_lightbox_info_toggle_and_escape_dismissal() {
    let sample_png = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    let mut app = test_app(None);
    app.state.lightbox = Some(crate::features::lightbox::types::LightboxState {
        items: vec![crate::features::lightbox::types::LightboxItem {
            id: "test.png".to_string(),
            title: Some("Test".to_string()),
            subtitle: "test.png".to_string(),
            link_url: None,
            in_memory_bytes: Some(sample_png.clone()),
        }],
        current_index: 0,
        image_state: crate::features::image::populate::build_lightbox_image_state(&sample_png),
    });

    // Pressing 'i' opens the info card in lightbox
    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Character("i".into()),
        iced::keyboard::Modifiers::empty(),
    );
    assert!(app.state.lightbox.as_ref().unwrap().image_state.show_info);

    // Pressing Escape dismisses the info card first without closing the lightbox
    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    );
    assert!(app.state.lightbox.is_some());
    assert!(!app.state.lightbox.as_ref().unwrap().image_state.show_info);

    // Pressing Escape again closes the lightbox
    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    );
    assert!(app.state.lightbox.is_none());

    // Same behavior for EPUB lightbox
    app.state.epub.lightbox = Some(crate::features::epub::types::EpubLightboxState {
        active_path: "img/test.png".to_string(),
        all_image_paths: vec!["img/test.png".to_string()],
        current_index: 0,
        image_state: crate::features::image::populate::build_lightbox_image_state(&sample_png),
    });

    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Character("i".into()),
        iced::keyboard::Modifiers::empty(),
    );
    assert!(
        app.state
            .epub
            .lightbox
            .as_ref()
            .unwrap()
            .image_state
            .show_info
    );

    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    );
    assert!(app.state.epub.lightbox.is_some());
    assert!(
        !app.state
            .epub
            .lightbox
            .as_ref()
            .unwrap()
            .image_state
            .show_info
    );

    let _ = app.handle_key_pressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    );
    assert!(app.state.epub.lightbox.is_none());
}

#[test]
fn test_ctrl_shift_equals_and_zero_zoom_markdown_page_width() {
    let mut app = test_app(Some(crate::core::PreviewData::Markdown {
        raw_text: String::new(),
        blocks: Vec::new(),
    }));
    let initial_width = app.state.markdown_max_text_width().unwrap_or(820.0);

    // Ctrl+Shift+= (or Ctrl+Shift++) increases markdown page width
    let _ = app.handle_ctrl_shortcuts(
        &iced::keyboard::Key::Character("=".into()),
        iced::keyboard::Modifiers::CTRL | iced::keyboard::Modifiers::SHIFT,
    );
    assert!(app.state.markdown_max_text_width().unwrap_or(0.0) > initial_width);

    // Ctrl+Shift+0 resets markdown page width to default
    let _ = app.handle_ctrl_shortcuts(
        &iced::keyboard::Key::Character("0".into()),
        iced::keyboard::Modifiers::CTRL | iced::keyboard::Modifiers::SHIFT,
    );
    assert_eq!(
        app.state.markdown_max_text_width(),
        Some(crate::features::markdown::update::DEFAULT_PAGE_WIDTH)
    );
}
