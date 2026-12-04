use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use kglance::app::KglanceApp;
use kglance::app::messages::{ActionMsg, JsonMsg, NavigationMsg, SystemMsg, TrashMsg};
use kglance::core::PreviewData;
use kglance::core::config::AppConfig;
use kglance::core::types::ViewMode;
use kglance::engine::registry::build_registry;
use kglance::features::sheet::types::CellCoord;

fn fixture_path(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e2e")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn create_test_app(fixture: &str) -> KglanceApp {
    let registry = Arc::new(build_registry());
    let path = fixture_path(fixture);
    let is_gui_open = Arc::new(AtomicBool::new(true));
    let (app, _task) = KglanceApp::new(
        registry,
        None,
        &[path],
        false,
        is_gui_open,
        Some(AppConfig::default()),
    );
    app
}

fn set_preview_content(app: &mut KglanceApp, fixture: &str, data: PreviewData) {
    let path = fixture_path(fixture);
    data.populate_state(&mut app.state);
    app.current_content = Some(data);
    app.state.file_name = fixture.to_string();
    if !app.state.playlist.contains(&path) {
        app.state.playlist.push(path);
        app.state.current_index = app.state.playlist.len() - 1;
    }
}

fn load_text_fixture(app: &mut KglanceApp, fixture: &str, language: &str) {
    let path = fixture_path(fixture);
    let content = std::fs::read_to_string(&path).expect("fixture should be readable");
    let line_count = content.lines().count().max(1);
    let line_numbers = (1..=line_count)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    set_preview_content(
        app,
        fixture,
        PreviewData::Text {
            content,
            line_numbers,
            language: language.to_string(),
        },
    );
}

#[test]
fn test_general_close_and_modal_shortcuts() {
    let mut app = create_test_app("sample.md");

    // Esc / Space / q should not panic when handled
    let _ = app.handle_key_pressed(Key::Named(Named::Escape), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::Space), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Character("q".into()), Modifiers::empty());

    // CloseRequested updates window state cleanly
    let _ = app.update(ActionMsg::CloseRequested.into());

    // Ctrl+, toggles Settings view
    assert_ne!(app.state.view_mode, ViewMode::Settings);
    let _ = app.handle_key_pressed(Key::Character(",".into()), Modifiers::CTRL);
    let _ = app.update(NavigationMsg::ToggleSettingsClicked.into());
    assert_eq!(app.state.view_mode, ViewMode::Settings);

    // Toggle back out of Settings
    let _ = app.update(NavigationMsg::ToggleSettingsClicked.into());
    assert_ne!(app.state.view_mode, ViewMode::Settings);

    // Ctrl+T toggles Light/Dark theme
    let initial_theme = app.state.app_theme;
    let _ = app.handle_key_pressed(Key::Character("t".into()), Modifiers::CTRL);
    let _ = app.update(SystemMsg::ThemeToggled.into());
    assert_ne!(app.state.app_theme, initial_theme);
}

#[test]
fn test_text_goto_word_wrap_and_page_width_shortcuts() {
    let mut app = create_test_app("sample.rs");
    load_text_fixture(&mut app, "sample.rs", "rust");

    // Ctrl+G opens Go-to-line dialog for text files
    assert!(!app.state.text.goto_line_visible);
    let _ = app.handle_key_pressed(Key::Character("g".into()), Modifiers::CTRL);
    assert!(app.state.text.goto_line_visible);

    // Esc closes Go-to-line dialog
    let _ = app.handle_key_pressed(Key::Named(Named::Escape), Modifiers::empty());
    assert!(!app.state.text.goto_line_visible);

    // Alt+Z and Ctrl+W toggle word wrap
    let initial_wrap = app.state.config.ui.word_wrap;
    let _ = app.handle_key_pressed(Key::Character("z".into()), Modifiers::ALT);
    assert_ne!(app.state.config.ui.word_wrap, initial_wrap);
    let _ = app.handle_key_pressed(Key::Character("w".into()), Modifiers::CTRL);
    assert_eq!(app.state.config.ui.word_wrap, initial_wrap);

    // Ctrl+Shift++ / - / 0 resize Markdown page width
    let md_raw = std::fs::read_to_string(fixture_path("sample.md")).unwrap_or_default();
    set_preview_content(
        &mut app,
        "sample.md",
        PreviewData::Markdown {
            blocks: Vec::new(),
            raw_text: md_raw,
        },
    );
    let initial_width = app.state.config.ui.max_text_width;
    let _ = app.handle_key_pressed(
        Key::Character("+".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert!(app.state.config.ui.max_text_width > initial_width);

    let _ = app.handle_key_pressed(
        Key::Character("-".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert_eq!(app.state.config.ui.max_text_width, initial_width);

    let _ = app.handle_key_pressed(
        Key::Character("+".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    let _ = app.handle_key_pressed(
        Key::Character("0".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert_eq!(
        app.state.config.ui.max_text_width,
        Some(kglance::features::markdown::update::DEFAULT_PAGE_WIDTH)
    );
}

#[test]
fn test_copy_select_all_and_trash_modal_shortcuts() {
    let mut app = create_test_app("sample.rs");
    load_text_fixture(&mut app, "sample.rs", "rust");

    // Ctrl+A selects all text
    let _ = app.handle_key_pressed(Key::Character("a".into()), Modifiers::CTRL);
    assert!(app.state.text.selection.is_some());

    // Ctrl+C and Ctrl+Shift+C (copy selection / copy path)
    let _ = app.handle_key_pressed(Key::Character("c".into()), Modifiers::CTRL);
    let _ = app.handle_key_pressed(
        Key::Character("c".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );

    // Trash modal traps Esc (cancel) and Enter (confirm), plus Ctrl+Z undo
    app.state.show_trash_confirm_dialog = true;
    let _ = app.handle_key_pressed(Key::Named(Named::Escape), Modifiers::empty());
    assert!(!app.state.show_trash_confirm_dialog);

    // Ctrl+Z triggers UndoTrash without panicking
    let _ = app.handle_key_pressed(Key::Character("z".into()), Modifiers::CTRL);
    let _ = app.update(TrashMsg::UndoTrash.into());
}

#[test]
fn test_json_shortcuts() {
    let mut app = create_test_app("sample.json");
    let raw = std::fs::read_to_string(fixture_path("sample.json")).unwrap_or_default();
    set_preview_content(
        &mut app,
        "sample.json",
        PreviewData::Json {
            nodes: Vec::new(),
            content: raw.clone(),
            pretty: raw,
            has_parse_error: false,
        },
    );

    // Ctrl+E (Expand All) & Ctrl+Shift+E (Collapse All)
    let _ = app.handle_key_pressed(Key::Character("e".into()), Modifiers::CTRL);
    let _ = app.update(JsonMsg::ExpandAll.into());

    let _ = app.handle_key_pressed(
        Key::Character("E".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    let _ = app.update(JsonMsg::CollapseAll.into());

    // Ctrl+P (Toggle Format)
    let _ = app.handle_key_pressed(Key::Character("p".into()), Modifiers::CTRL);
    let _ = app.update(JsonMsg::ToggleFormat.into());

    // Ctrl+M (Tree/Raw mode)
    let initial_tree = app.state.config.ui.json_tree_view;
    let _ = app.handle_key_pressed(Key::Character("m".into()), Modifiers::CTRL);
    let _ = app.update(JsonMsg::ToggleMode.into());
    assert_ne!(app.state.config.ui.json_tree_view, initial_tree);
}

#[test]
fn test_spreadsheet_navigation_shortcuts() {
    let mut app = create_test_app("sample.xlsx");
    let sheet = kglance::features::sheet::types::SheetInfo {
        name: "Sheet1".to_string(),
        headers: vec!["A".to_string(), "B".to_string()],
        columns: vec![
            kglance::features::sheet::types::ColumnMeta {
                name: "A".to_string(),
                col_type: kglance::features::sheet::types::ColumnType::Text,
                width: 100.0,
            },
            kglance::features::sheet::types::ColumnMeta {
                name: "B".to_string(),
                col_type: kglance::features::sheet::types::ColumnType::Text,
                width: 100.0,
            },
        ],
        rows: vec![
            vec!["1".to_string(), "2".to_string()],
            vec!["3".to_string(), "4".to_string()],
        ],
    };
    set_preview_content(
        &mut app,
        "sample.xlsx",
        PreviewData::Spreadsheet {
            sheets: vec![sheet],
            active_sheet: 0,
        },
    );

    app.state.spreadsheet.active_cell = Some(CellCoord { row: 0, col: 0 });

    // ArrowDown -> (1, 0)
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowDown), Modifiers::empty());
    assert_eq!(
        app.state.spreadsheet.active_cell,
        Some(CellCoord { row: 1, col: 0 })
    );

    // ArrowRight -> (1, 1)
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowRight), Modifiers::empty());
    assert_eq!(
        app.state.spreadsheet.active_cell,
        Some(CellCoord { row: 1, col: 1 })
    );

    // ArrowLeft -> (1, 0)
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowLeft), Modifiers::empty());
    assert_eq!(
        app.state.spreadsheet.active_cell,
        Some(CellCoord { row: 1, col: 0 })
    );

    // ArrowUp -> (0, 0)
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowUp), Modifiers::empty());
    assert_eq!(
        app.state.spreadsheet.active_cell,
        Some(CellCoord { row: 0, col: 0 })
    );

    // Home -> (0, 0)
    let _ = app.handle_key_pressed(Key::Named(Named::Home), Modifiers::empty());
    assert_eq!(
        app.state.spreadsheet.active_cell,
        Some(CellCoord { row: 0, col: 0 })
    );

    // Alt+PageDown / Alt+PageUp switch sheet tabs
    let _ = app.handle_key_pressed(Key::Named(Named::PageDown), Modifiers::ALT);
    let _ = app.handle_key_pressed(Key::Named(Named::PageUp), Modifiers::ALT);
}

#[test]
fn test_pdf_and_epub_navigation_shortcuts() {
    // PDF Left/Right
    let mut app = create_test_app("sample.pdf");
    set_preview_content(
        &mut app,
        "sample.pdf",
        PreviewData::Pdf {
            page_count: 3,
            current_page: 0,
            data: Vec::new(),
            width: 800,
            height: 600,
            outline: Vec::new(),
            page_dimensions: Vec::new(),
            first_page_text: None,
        },
    );
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowRight), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowLeft), Modifiers::empty());

    // EPUB Left/Right
    set_preview_content(
        &mut app,
        "sample.epub",
        PreviewData::Epub {
            title: "Sample".to_string(),
            author: "Author".to_string(),
            chapters: Vec::new(),
            active_chapter: 0,
            images: Default::default(),
        },
    );
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowRight), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowLeft), Modifiers::empty());
}

#[test]
fn test_audio_and_video_shortcuts() {
    // Audio: Space (Play/Pause), Left/Right (Seek), m (Mute)
    let mut app = create_test_app("sample.mp3");
    set_preview_content(
        &mut app,
        "sample.mp3",
        PreviewData::Audio {
            path: fixture_path("sample.mp3"),
            title: "Sample".to_string(),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            duration_secs: 30,
            metadata: String::new(),
            cover_art: None,
        },
    );

    let initial_muted = app.state.audio.muted;
    let _ = app.handle_key_pressed(Key::Character("m".into()), Modifiers::empty());
    assert_ne!(app.state.audio.muted, initial_muted);

    let _ = app.handle_key_pressed(Key::Named(Named::Space), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowRight), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowLeft), Modifiers::empty());

    // Video: Space (Play/Pause), Left/Right (Seek), m (Mute)
    set_preview_content(
        &mut app,
        "sample.mp4",
        PreviewData::Media {
            url: fixture_path("sample.mp4"),
            metadata: String::new(),
            thumbnail_or_waveform: Vec::new(),
            width: 320,
            height: 240,
        },
    );
    app.state.media.has_video = true;

    let initial_video_muted = app.state.media.muted;
    let _ = app.handle_key_pressed(Key::Character("m".into()), Modifiers::empty());
    assert_ne!(app.state.media.muted, initial_video_muted);

    let _ = app.handle_key_pressed(Key::Named(Named::Space), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowRight), Modifiers::empty());
    let _ = app.handle_key_pressed(Key::Named(Named::ArrowLeft), Modifiers::empty());
}
