use kglance::app::KglanceApp;
use kglance::app::messages::{Message, NavigationMsg, SettingsMsg, SystemMsg};
use kglance::core::config::UiStyle;
use kglance::core::preview::{FilePreviewer, PreviewData};
use kglance::core::read_positions::{ReadPosition, ReadPositions};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

fn test_app() -> KglanceApp {
    KglanceApp {
        registry: Arc::new(kglance::engine::registry::build_registry()),
        ..KglanceApp::default()
    }
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e2e")
        .join(name)
}

fn load_fixture_into_app(app: &mut KglanceApp, name: &str) {
    let path = fixture_path(name);
    let path_str = path.to_string_lossy().to_string();
    let content = match FilePreviewer::parse(&*app.registry, &path) {
        Ok(data) => data,
        Err(err) => PreviewData::Error(err.to_string()),
    };
    let generation_id = app.state.generation_id.load(Ordering::Relaxed);
    let _ = app.update(Message::System(SystemMsg::FileLoaded {
        path: path_str,
        content,
        generation_id,
    }));
}

#[test]
fn e2e_multi_filetype_open_and_rapid_switch_clears_stale_state() {
    let mut app = test_app();

    // 1. Markdown
    load_fixture_into_app(&mut app, "sample.md");
    assert!(app.state.file_name.ends_with("sample.md"));
    assert!(
        !app.state.file_type_text.is_empty(),
        "Markdown file_type_text should be populated"
    );
    // Simulate user scrolling and opening TOC in Markdown
    app.state.markdown.scroll_y = 320.0;

    // 2. JSON
    load_fixture_into_app(&mut app, "sample.json");
    assert!(app.state.file_name.ends_with("sample.json"));
    assert!(
        matches!(app.current_content, Some(PreviewData::Json { .. })),
        "Expected PreviewData::Json"
    );

    // 3. Spreadsheet (CSV)
    load_fixture_into_app(&mut app, "sample.csv");
    assert!(app.state.file_name.ends_with("sample.csv"));
    assert!(
        matches!(app.current_content, Some(PreviewData::Spreadsheet { .. })),
        "Expected PreviewData::Spreadsheet"
    );

    // 4. Text (Rust source)
    load_fixture_into_app(&mut app, "sample.rs");
    assert!(app.state.file_name.ends_with("sample.rs"));
    assert!(
        matches!(app.current_content, Some(PreviewData::Text { .. })),
        "Expected PreviewData::Text"
    );

    // 5. Archive (ZIP)
    load_fixture_into_app(&mut app, "sample.zip");
    assert!(app.state.file_name.ends_with("sample.zip"));
    assert_eq!(app.state.file_type_text, "Folder / Archive");
    assert!(
        matches!(app.current_content, Some(PreviewData::Folder { .. })),
        "Expected PreviewData::Folder for archive"
    );

    // 6. Switch back to another Markdown file (README.md) and verify stale scroll_y is cleared
    load_fixture_into_app(&mut app, "README.md");
    assert!(app.state.file_name.ends_with("README.md"));
    assert_eq!(
        app.state.markdown.scroll_y, 0.0,
        "Stale markdown scroll_y should be cleared when opening a new markdown file"
    );
}

#[test]
fn e2e_error_handling_missing_empty_and_corrupt_files() {
    let mut app = test_app();

    // Missing file
    let missing = fixture_path("does_not_exist_12345.txt");
    let parse_res = FilePreviewer::parse(&*app.registry, &missing);
    assert!(parse_res.is_err(), "Missing file should return Err");
    load_fixture_into_app(&mut app, "does_not_exist_12345.txt");
    assert!(
        app.state.file_type_text.starts_with("Error:"),
        "Expected Error file_type_text, got: {}",
        app.state.file_type_text
    );

    // 0-byte empty.txt
    load_fixture_into_app(&mut app, "empty.txt");
    assert!(app.state.file_name.ends_with("empty.txt"));
    assert_eq!(app.state.file_type_text, "Plain Text");

    // Corrupt PDF
    load_fixture_into_app(&mut app, "corrupt.pdf");
    assert!(app.state.file_name.ends_with("corrupt.pdf"));
    assert!(
        matches!(app.current_content, Some(PreviewData::Error(_)))
            || app.state.file_type_text.starts_with("Error:"),
        "Corrupt PDF should produce clean error state"
    );
}

#[test]
fn e2e_ui_style_switch_preserves_scroll_anchor() {
    let mut app = test_app();
    load_fixture_into_app(&mut app, "sample.md");

    app.state.markdown.scroll_y = 250.0;
    app.state.ui_style = UiStyle::Classic;

    let _ = app.update(Message::Settings(SettingsMsg::UiStyleChanged(
        UiStyle::Modern,
    )));
    assert_eq!(app.state.ui_style, UiStyle::Modern);
    assert_eq!(app.state.markdown.scroll_y, 250.0);

    let _ = app.update(Message::Settings(SettingsMsg::UiStyleChanged(
        UiStyle::Classic,
    )));
    assert_eq!(app.state.ui_style, UiStyle::Classic);
    assert_eq!(app.state.markdown.scroll_y, 250.0);
}

#[test]
fn e2e_read_positions_save_and_restore() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let rp_path = temp_dir.path().join("read_positions.json");

    let mut app = test_app();
    app.read_positions_path = Some(rp_path.clone());

    let md_path = fixture_path("sample.md").to_string_lossy().to_string();
    app.state.read_positions.insert(
        md_path.clone(),
        ReadPosition {
            scroll_y: 420.5,
            chapter: 0,
            reading_mode: None,
        },
    );
    app.state.read_positions_dirty = true;

    app.save_read_positions()
        .expect("save_read_positions should succeed");

    for _ in 0..50 {
        if rp_path.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let loaded = ReadPositions::load_from_path(&rp_path);
    let restored = loaded
        .get(&md_path)
        .expect("restored position should exist");
    assert_eq!(restored.scroll_y, 420.5);
}

#[test]
fn e2e_navigation_next_prev_and_watcher_messages() {
    let mut app = test_app();
    let md_path = fixture_path("sample.md").to_string_lossy().to_string();
    let json_path = fixture_path("sample.json").to_string_lossy().to_string();
    let csv_path = fixture_path("sample.csv").to_string_lossy().to_string();

    load_fixture_into_app(&mut app, "sample.md");
    app.state
        .set_playlist(vec![md_path.clone(), json_path, csv_path], &md_path);

    let gen_before = app.state.generation_id.load(Ordering::Relaxed);
    let _ = app.update(Message::Navigation(NavigationMsg::NextFileClicked));
    let gen_after_next = app.state.generation_id.load(Ordering::Relaxed);
    assert!(
        gen_after_next >= gen_before,
        "NextFileClicked should not regress generation_id"
    );

    let _ = app.update(Message::Navigation(NavigationMsg::PrevFileClicked));

    // Watcher messages should be handled cleanly without panic
    let _ = app.update(Message::System(SystemMsg::ActiveFileModified(md_path)));
    let missing_path = fixture_path("does_not_exist_12345.txt")
        .to_string_lossy()
        .to_string();
    let _ = app.update(Message::System(SystemMsg::ActiveFileDeleted(missing_path)));
}
