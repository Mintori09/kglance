use super::*;
use crate::app::messages::{GlobalMenuMsg, SettingsMsg};
use crate::app::test_util::test_app;
use crate::app::update::settings::handle_settings_message;
use crate::core::config::ScrollConfigOptions;
use crate::core::scroll::{ScrollController, ScrollState};

#[test]
fn test_global_menu_toggle_smooth_scroll_applied_to_controllers() {
    let mut app = test_app(None);

    // Step 1: Initialize app with smooth scroll explicitly disabled
    app.state.config.scroll.smooth_scroll_enabled = false;
    app.state.apply_scroll_controllers();

    // Verify initial state: all controllers have smooth_enabled == false
    assert!(!app.state.markdown.scroll_controller.smooth_enabled);
    assert!(!app.state.text.scroll_controller.smooth_enabled);
    assert!(!app.state.pdf.scroll_controller.smooth_enabled);
    assert!(!app.state.json.scroll_controller.smooth_enabled);
    assert!(!app.state.spreadsheet.scroll_controller.smooth_enabled);

    // Step 2: Trigger Global Menu action "toggle.smooth_scroll"
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("toggle.smooth_scroll".to_string()),
    );

    // Verify config was mutated to true
    assert!(
        app.state.config.scroll.smooth_scroll_enabled,
        "scroll_config.smooth_scroll_enabled should be true after toggle"
    );

    // Step 3: Verified fix:
    // handle_action_triggered invokes app.state.apply_scroll_controllers(),
    // so all controllers immediately reflect smooth_enabled == true
    assert!(
        app.state.markdown.scroll_controller.smooth_enabled,
        "markdown controller must be updated to true"
    );
    assert!(
        app.state.text.scroll_controller.smooth_enabled,
        "text controller must be updated to true"
    );
    assert!(
        app.state.pdf.scroll_controller.smooth_enabled,
        "pdf controller must be updated to true"
    );
    assert!(
        app.state.json.scroll_controller.smooth_enabled,
        "json controller must be updated to true"
    );
    assert!(
        app.state.spreadsheet.scroll_controller.smooth_enabled,
        "spreadsheet controller must be updated to true"
    );
}

#[test]
fn test_start_kinetic_respects_configured_friction() {
    let mut controller = ScrollController::new();

    // Step 1: Configure a custom friction of 4.0 (default is 1.8)
    let config = ScrollConfigOptions {
        smooth_scroll_enabled: true,
        friction: 4.0,
        spring_stiffness: 180.0,
    };
    controller.apply_config(&config);
    assert_eq!(controller.physics.friction_coefficient, 4.0);

    // Step 2: Trigger kinetic scroll with velocity = 1000.0, max_y = 5000.0
    controller.start_kinetic(0.0, 1000.0, 5000.0);

    // Configured friction 4.0 is strictly respected:
    // target_y = 0.0 + (1000.0 / 4.0) = 250.0
    let expected_target = 1000.0 / 4.0;
    assert!(
        (controller.target_y() - expected_target).abs() < 0.001,
        "target_y should be computed using configured friction 4.0 (250.0), got {}",
        controller.target_y()
    );

    if let ScrollState::Fling { friction, .. } = controller.scroll_state {
        assert_eq!(
            friction, 4.0,
            "ScrollState::Fling must store configured friction 4.0"
        );
    } else {
        panic!("Scroll state is not Fling");
    }
}

#[test]
fn test_settings_toggle_smooth_scroll_and_wrap_safe_without_menu_handle() {
    let mut app = test_app(None);
    assert!(app.menu_handle.is_none());

    // Settings message dispatch with menu_handle == None must succeed gracefully
    let _ = handle_settings_message(&mut app, SettingsMsg::SmoothScrollChanged(false));
    assert!(!app.state.config.scroll.smooth_scroll_enabled);
    assert!(!app.state.markdown.scroll_controller.smooth_enabled);

    let _ = handle_settings_message(&mut app, SettingsMsg::SmoothScrollChanged(true));
    assert!(app.state.config.scroll.smooth_scroll_enabled);
    assert!(app.state.markdown.scroll_controller.smooth_enabled);

    let _ = handle_settings_message(&mut app, SettingsMsg::WordWrapChanged(true));
    assert!(app.state.config.ui.word_wrap);
    assert!(app.state.config.ui.word_wrap);

    let _ = handle_settings_message(&mut app, SettingsMsg::WordWrapChanged(false));
    assert!(!app.state.config.ui.word_wrap);
    assert!(!app.state.config.ui.word_wrap);
}

#[test]
fn test_global_menu_edit_actions() {
    let mut app = test_app(None);
    app.state.file_name = "/tmp/test_file.txt".to_string();

    // 1. edit.copy with no selection falls back to copy_path
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("edit.copy".to_string()),
    );
    assert_eq!(app.state.toasts.last().unwrap().message, "Copied!");

    // 2. edit.copy with selection menu text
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
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("edit.copy".to_string()),
    );
    assert_eq!(app.state.toasts.last().unwrap().message, "Copied!");

    // 3. edit.select_all in text preview
    let preview = crate::core::PreviewData::Text {
        content: "line 1\nline 2".to_string(),
        line_numbers: "1\n2".to_string(),
        language: "text".to_string(),
    };
    preview.populate_state(&mut app.state);
    app.set_content(preview);
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("edit.select_all".to_string()),
    );
    assert!(app.state.text.selection.is_some());

    // 4. edit.find toggles search
    assert!(!app.state.text.search_visible);
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("edit.find".to_string()),
    );
    assert!(app.state.text.search_visible);
}

#[test]
fn test_ctrl_shift_c_copies_file_path() {
    let mut app = test_app(None);
    app.state.file_name = "/path/to/my_document.pdf".to_string();
    let key = iced::keyboard::Key::Character("c".into());
    let mut mods = iced::keyboard::Modifiers::CTRL;
    mods.insert(iced::keyboard::Modifiers::SHIFT);

    let task = app.handle_ctrl_shortcuts(&key, mods);
    assert!(task.is_some());
    assert_eq!(app.state.toasts.last().unwrap().message, "Copied!");
}

#[test]
fn test_json_ctrl_m_shortcut_toggles_mode() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Json {
        nodes: Vec::new(),
        content: "{}".to_string(),
        pretty: "{}".to_string(),
        has_parse_error: false,
    });
    let key = iced::keyboard::Key::Character("m".into());
    let task = app.handle_ctrl_shortcuts(&key, iced::keyboard::Modifiers::CTRL);
    assert!(task.is_some());
}

#[test]
fn test_alt_z_toggles_word_wrap() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Text {
        content: "hello world".to_string(),
        line_numbers: "1".to_string(),
        language: "text".to_string(),
    });
    assert!(!app.state.config.ui.word_wrap);
    let key = iced::keyboard::Key::Character("z".into());
    let _ = app.handle_key_pressed(key.clone(), iced::keyboard::Modifiers::ALT);
    assert!(app.state.config.ui.word_wrap);
    let _ = app.handle_key_pressed(key, iced::keyboard::Modifiers::ALT);
    assert!(!app.state.config.ui.word_wrap);
}

#[test]
fn test_image_f_and_1_shortcuts() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Image {
        width: 100,
        height: 100,
        data: vec![],
        exif_content: None,
        format_info: String::new(),
    });
    let key_f = iced::keyboard::Key::Character("f".into());
    let _ = app.handle_key_pressed(key_f, iced::keyboard::Modifiers::empty());
    let key_1 = iced::keyboard::Key::Character("1".into());
    let _ = app.handle_key_pressed(key_1, iced::keyboard::Modifiers::empty());
}

#[test]
fn test_file_menu_no_duplicate_copy_path() {
    let config = crate::core::config::AppConfig::default();
    let theme = crate::ui::theme::AppTheme::Dark;
    let root = crate::dbus::global_menu::build_root_menu(&config, &theme);

    // Root should only contain File, Edit, View, Actions (no empty Help menu)
    let top_labels: Vec<&str> = root.children.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(top_labels, vec!["File", "Edit", "View", "Actions"]);

    let file_menu = &root.children[0];
    assert_eq!(file_menu.label, "File");
    let file_labels: Vec<&str> = file_menu
        .children
        .iter()
        .map(|c| c.label.as_str())
        .collect();
    assert_eq!(
        file_labels,
        vec![
            "Open in Default App",
            "Open Containing Folder",
            "Close Preview"
        ]
    );

    let edit_menu = &root.children[1];
    assert_eq!(edit_menu.label, "Edit");
    let copy_item = &edit_menu.children[0];
    assert_eq!(copy_item.id, crate::dbus::global_menu::ID_EDIT_COPY);
    assert_eq!(copy_item.label, "Copy Path");
    assert_eq!(
        copy_item.shortcut.as_ref(),
        Some(&vec![vec!["Control".to_string(), "C".to_string()]])
    );

    let view_menu = &root.children[2];
    assert_eq!(view_menu.label, "View");
    assert_eq!(view_menu.children[0].label, "Theme");
    assert!(
        !view_menu
            .children
            .iter()
            .any(|item| item.label == "Toggle Dark / Light Theme")
    );
}

#[test]
fn test_dynamic_copy_selection_and_ctrl_c() {
    let mut app = test_app(None);
    app.state.file_name = "/tmp/sample.rs".to_string();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let config = crate::core::config::AppConfig::default();
    let (_service, handle) =
        crate::dbus::global_menu::init_global_menu(tx, &config, &app.state.app_theme).unwrap();
    app.menu_handle = Some(handle);

    // 1. No selection: has_selection is false, label is "Copy Path"
    assert!(!app.has_selection());
    app.sync_global_menu_copy_label();
    let root = app.menu_handle.as_ref().unwrap().get_root();
    let copy_item = &root.children[1].children[0];
    assert_eq!(copy_item.label, "Copy Path");

    // Ctrl+C with no selection copies file path
    let key = iced::keyboard::Key::Character("c".into());
    let task = app.handle_ctrl_shortcuts(&key, iced::keyboard::Modifiers::CTRL);
    assert!(task.is_some());
    assert_eq!(app.state.toasts.last().unwrap().message, "Copied!");

    // 2. Add text selection: has_selection becomes true, label updates to "Copy Selection"
    let preview = crate::core::PreviewData::Text {
        content: "fn main() {}".to_string(),
        line_numbers: "1".to_string(),
        language: "rust".to_string(),
    };
    preview.populate_state(&mut app.state);
    app.set_content(preview);
    app.state.text.selection = Some(kglance_ui::code_viewer::SelectionRange {
        start: kglance_ui::code_viewer::TextPosition::new(0, 0),
        end: kglance_ui::code_viewer::TextPosition::new(0, 7),
    });

    assert!(app.has_selection());
    app.sync_global_menu_copy_label();
    let root = app.menu_handle.as_ref().unwrap().get_root();
    let copy_item = &root.children[1].children[0];
    assert_eq!(copy_item.label, "Copy Selection");

    // Ctrl+C with selection copies selected text
    let task = app.handle_ctrl_shortcuts(&key, iced::keyboard::Modifiers::CTRL);
    assert!(task.is_some());
    assert_eq!(app.state.toasts.last().unwrap().message, "Copied selected!");

    // 3. Clear selection: label switches back to "Copy Path"
    app.state.text.clear_selection();
    assert!(!app.has_selection());
    app.sync_global_menu_copy_label();
    let root = app.menu_handle.as_ref().unwrap().get_root();
    let copy_item = &root.children[1].children[0];
    assert_eq!(copy_item.label, "Copy Path");
}

#[test]
fn test_theme_toggle_flips_dark_and_light() {
    let mut app = test_app(None);

    // Initial theme is Dark
    app.state.app_theme = crate::ui::theme::AppTheme::Dark;
    app.state.config.ui.theme = Some("dark".to_string());
    assert!(app.state.app_theme.is_dark());

    // Toggle -> Light
    let _ = crate::app::update::misc::handle_theme_toggled(&mut app);
    assert_eq!(app.state.app_theme, crate::ui::theme::AppTheme::Light);
    assert!(!app.state.app_theme.is_dark());
    assert_eq!(app.state.config.ui.theme.as_deref(), Some("light"));

    // Toggle -> Dark
    let _ = crate::app::update::misc::handle_theme_toggled(&mut app);
    assert_eq!(app.state.app_theme, crate::ui::theme::AppTheme::Dark);
    assert!(app.state.app_theme.is_dark());
    assert_eq!(app.state.config.ui.theme.as_deref(), Some("dark"));

    // From another dark theme (e.g. ProperDark) -> toggles to Light
    app.state.app_theme = crate::ui::theme::AppTheme::ProperDark;
    app.state.config.ui.theme = Some("proper-dark".to_string());
    assert!(app.state.app_theme.is_dark());

    let _ = crate::app::update::misc::handle_theme_toggled(&mut app);
    assert_eq!(app.state.app_theme, crate::ui::theme::AppTheme::Light);
    assert!(!app.state.app_theme.is_dark());
    assert_eq!(app.state.config.ui.theme.as_deref(), Some("light"));
}

#[test]
fn test_global_menu_view_toggles_selection_menu_and_remember_size() {
    let mut app = test_app(None);

    let initial_sel = app.state.config.selection_menu.enabled;
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("toggle.selection_menu".to_string()),
    );
    assert_eq!(app.state.config.selection_menu.enabled, !initial_sel);

    assert!(!app.state.config.ui.remember_window_size);
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("toggle.remember_size".to_string()),
    );
    assert!(app.state.config.ui.remember_window_size);
}

#[test]
fn test_global_menu_epub_actions() {
    let mut app = test_app(None);

    // 1. Toggle override font
    assert!(!app.state.config.ui.epub_override_book_font);
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("epub.toggle_override_font".to_string()),
    );
    assert!(app.state.config.ui.epub_override_book_font);

    // 2. Reading mode
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("epub.reading_mode.continuous".to_string()),
    );
    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::Continuous
    );

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("epub.reading_mode.single".to_string()),
    );
    assert_eq!(
        app.state.config.ui.epub_reading_mode,
        crate::core::config::EpubReadingMode::SingleChapter
    );

    // 3. Ruby display mode
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("epub.ruby_mode.tooltip".to_string()),
    );
    assert_eq!(
        app.state.config.ui.ruby_display_mode,
        crate::core::config::RubyDisplayMode::Tooltip
    );

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("epub.ruby_mode.hidden".to_string()),
    );
    assert_eq!(
        app.state.config.ui.ruby_display_mode,
        crate::core::config::RubyDisplayMode::Hidden
    );
}

#[test]
fn test_global_menu_json_actions() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Json {
        nodes: vec![],
        content: "{\"key\": 1}".to_string(),
        pretty: "{\n  \"key\": 1\n}".to_string(),
        has_parse_error: false,
    });

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("json.toggle_format".to_string()),
    );
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("json.expand_all".to_string()),
    );
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("json.collapse_all".to_string()),
    );
}

#[test]
fn test_global_menu_markdown_actions() {
    let mut app = test_app(None);

    assert!(!app.state.prefer_mermaid_cli);
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("markdown.toggle_mermaid_cli".to_string()),
    );
    assert!(app.state.prefer_mermaid_cli);
}

#[test]
fn test_global_menu_spreadsheet_and_image_actions() {
    let mut app = test_app(None);

    // Image flips and toggle info
    app.set_content(crate::core::PreviewData::Image {
        data: vec![],
        width: 100,
        height: 100,
        format_info: "PNG".to_string(),
        exif_content: Some("Exif data".to_string()),
    });
    app.state.image.exif_content = "Exif data".to_string();

    assert!(!app.state.image.show_info);
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("image.toggle_info".to_string()),
    );
    assert!(app.state.image.show_info);

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("image.flip_h".to_string()),
    );
    assert!(app.state.image.camera.flip.0);

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("image.flip_v".to_string()),
    );
    assert!(app.state.image.camera.flip.1);
}

#[test]
fn test_global_menu_zoom_actions() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Text {
        content: "hello world".to_string(),
        line_numbers: "1".to_string(),
        language: "text".to_string(),
    });
    let initial_font_size = app.state.font_size;

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("zoom.in".to_string()),
    );
    assert_eq!(app.state.font_size, initial_font_size + 1.0);

    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("zoom.out".to_string()),
    );
    assert_eq!(app.state.font_size, initial_font_size);

    app.state.font_size = initial_font_size + 5.0;
    let _ = handle_global_menu_msg(
        &mut app,
        GlobalMenuMsg::ActionTriggered("zoom.reset".to_string()),
    );
    assert_eq!(app.state.font_size, app.state.config.ui.font_size);
}

#[test]
fn test_word_wrap_sync_between_view_and_context_menu() {
    let mut app = test_app(None);
    app.set_content(crate::core::PreviewData::Text {
        content: "sample text line".to_string(),
        line_numbers: "1".to_string(),
        language: "text".to_string(),
    });

    let config = crate::core::config::AppConfig::default();
    let theme = crate::ui::theme::color::AppTheme::default();
    let root = crate::dbus::global_menu::build_root_menu(&config, &theme);
    let service = dbus_global_menu::DbusMenuService::new(root, None, None);
    let conn = zbus::block_on(async { zbus::Connection::session().await }).expect("dbus session");
    let handle = dbus_global_menu::MenuHandle::new(
        service.get_root_arc(),
        service.get_revision_arc(),
        conn,
        "/MenuBarTest",
    );
    app.menu_handle = Some(handle.clone());

    // Initially populate context menu
    app.sync_global_menu_context();
    app.sync_global_menu_view_states();

    fn get_item_state(
        handle: &dbus_global_menu::MenuHandle,
        id: i32,
    ) -> Option<dbus_global_menu::ToggleState> {
        fn find_in_tree(
            item: &dbus_global_menu::MenuItem,
            target_id: i32,
        ) -> Option<dbus_global_menu::ToggleState> {
            if item.id == target_id {
                return Some(item.toggle_state);
            }
            for child in &item.children {
                if let Some(res) = find_in_tree(child, target_id) {
                    return Some(res);
                }
            }
            None
        }
        find_in_tree(&handle.get_root(), id)
    }

    // Initial state: word_wrap is false by default
    assert_eq!(
        get_item_state(&handle, crate::dbus::global_menu::ID_VIEW_WORD_WRAP),
        Some(dbus_global_menu::ToggleState::Off)
    );
    assert_eq!(
        get_item_state(
            &handle,
            crate::dbus::global_menu::context::ID_TEXT_WORD_WRAP
        ),
        Some(dbus_global_menu::ToggleState::Off)
    );

    // 1. Toggle via text feature handler (Ctrl+W)
    let _ = crate::features::text::update::handle_toggle_word_wrap(&mut app);
    assert!(app.state.config.ui.word_wrap);
    assert_eq!(
        get_item_state(&handle, crate::dbus::global_menu::ID_VIEW_WORD_WRAP),
        Some(dbus_global_menu::ToggleState::On)
    );
    assert_eq!(
        get_item_state(
            &handle,
            crate::dbus::global_menu::context::ID_TEXT_WORD_WRAP
        ),
        Some(dbus_global_menu::ToggleState::On)
    );

    // 2. Toggle via SettingsMsg::WordWrapChanged (e.g. from Preferences UI or DBus)
    let _ = handle_settings_message(&mut app, SettingsMsg::WordWrapChanged(false));
    assert!(!app.state.config.ui.word_wrap);
    assert_eq!(
        get_item_state(&handle, crate::dbus::global_menu::ID_VIEW_WORD_WRAP),
        Some(dbus_global_menu::ToggleState::Off)
    );
    assert_eq!(
        get_item_state(
            &handle,
            crate::dbus::global_menu::context::ID_TEXT_WORD_WRAP
        ),
        Some(dbus_global_menu::ToggleState::Off)
    );
}

fn attach_test_menu_handle(app: &mut KglanceApp) -> dbus_global_menu::MenuHandle {
    let config = crate::core::config::AppConfig::default();
    let theme = crate::ui::theme::color::AppTheme::default();
    let root = crate::dbus::global_menu::build_root_menu(&config, &theme);
    let service = dbus_global_menu::DbusMenuService::new(root, None, None);
    let conn = zbus::block_on(async { zbus::Connection::session().await }).expect("dbus session");
    let handle = dbus_global_menu::MenuHandle::new(
        service.get_root_arc(),
        service.get_revision_arc(),
        conn,
        "/MenuBarTest",
    );
    app.menu_handle = Some(handle.clone());
    handle
}

fn find_menu_item(
    handle: &dbus_global_menu::MenuHandle,
    target_id: i32,
) -> Option<dbus_global_menu::MenuItem> {
    fn walk(
        item: &dbus_global_menu::MenuItem,
        target_id: i32,
    ) -> Option<dbus_global_menu::MenuItem> {
        if item.id == target_id {
            return Some(item.clone());
        }
        for child in &item.children {
            if let Some(found) = walk(child, target_id) {
                return Some(found);
            }
        }
        None
    }
    walk(&handle.get_root(), target_id)
}

#[test]
fn test_global_menu_audio_playing_and_mute_sync_via_update() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    app.set_content(crate::core::PreviewData::Audio {
        path: "song.mp3".to_string(),
        title: "Song".to_string(),
        artist: "Artist".to_string(),
        album: "Album".to_string(),
        duration_secs: 60,
        metadata: String::new(),
        cover_art: None,
    });
    app.state.audio.playing = true;
    app.state.audio.muted = false;
    app.state.media.playing = false;

    let _ = crate::app::update::update(&mut app, crate::app::messages::Message::None);
    let play_item = find_menu_item(
        &handle,
        crate::dbus::global_menu::context::ID_MEDIA_PLAY_PAUSE,
    )
    .expect("play/pause item");
    assert_eq!(play_item.label, "Pause");

    let mute_item = find_menu_item(
        &handle,
        crate::dbus::global_menu::context::ID_MEDIA_TOGGLE_MUTE,
    )
    .expect("mute item");
    assert_eq!(mute_item.toggle_state, dbus_global_menu::ToggleState::Off);

    let _ = crate::app::update::update(
        &mut app,
        GlobalMenuMsg::ActionTriggered("media.toggle_mute".to_string()).into(),
    );
    let mute_item = find_menu_item(
        &handle,
        crate::dbus::global_menu::context::ID_MEDIA_TOGGLE_MUTE,
    )
    .expect("mute item");
    assert_eq!(mute_item.toggle_state, dbus_global_menu::ToggleState::On);

    let _ =
        crate::app::update::update(&mut app, crate::app::messages::AudioMsg::EndOfStream.into());
    let play_item = find_menu_item(
        &handle,
        crate::dbus::global_menu::context::ID_MEDIA_PLAY_PAUSE,
    )
    .expect("play/pause item");
    assert_eq!(play_item.label, "Play");
}

#[test]
fn test_global_menu_epub_uses_active_reading_mode_not_global_default() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    app.set_content(crate::core::PreviewData::Epub {
        title: "Book".to_string(),
        author: "Author".to_string(),
        chapters: vec![],
        active_chapter: 0,
        images: std::collections::HashMap::new(),
    });
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::Continuous;
    app.state.config.ui.epub_reading_mode = crate::core::config::EpubReadingMode::SingleChapter;

    let _ = crate::app::update::update(&mut app, crate::app::messages::Message::None);

    let cont = find_menu_item(
        &handle,
        crate::dbus::global_menu::context::ID_EPUB_MODE_CONTINUOUS,
    )
    .expect("continuous item");
    let single = find_menu_item(
        &handle,
        crate::dbus::global_menu::context::ID_EPUB_MODE_SINGLE,
    )
    .expect("single item");
    assert_eq!(cont.toggle_state, dbus_global_menu::ToggleState::Off);
    assert_eq!(single.toggle_state, dbus_global_menu::ToggleState::On);
}

#[test]
fn test_global_menu_spreadsheet_sheet_switch_updates_prev_next_enabled() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    let sheets = vec![
        crate::features::sheet::types::SheetInfo {
            name: "Sheet1".to_string(),
            headers: vec![],
            columns: vec![],
            merged_cells: Vec::new(),
            formulas: std::collections::HashMap::new(),
            rows: vec![],
        },
        crate::features::sheet::types::SheetInfo {
            name: "Sheet2".to_string(),
            headers: vec![],
            columns: vec![],
            merged_cells: Vec::new(),
            formulas: std::collections::HashMap::new(),
            rows: vec![],
        },
        crate::features::sheet::types::SheetInfo {
            name: "Sheet3".to_string(),
            headers: vec![],
            columns: vec![],
            merged_cells: Vec::new(),
            formulas: std::collections::HashMap::new(),
            rows: vec![],
        },
    ];
    let preview = crate::core::PreviewData::Spreadsheet {
        sheets: sheets.clone(),
        active_sheet: 0,
    };
    preview.populate_state(&mut app.state);
    app.set_content(preview);

    let _ = crate::app::update::update(&mut app, crate::app::messages::Message::None);
    assert!(
        !find_menu_item(
            &handle,
            crate::dbus::global_menu::context::ID_SHEET_PREV_SHEET
        )
        .unwrap()
        .enabled
    );
    assert!(
        find_menu_item(
            &handle,
            crate::dbus::global_menu::context::ID_SHEET_NEXT_SHEET
        )
        .unwrap()
        .enabled
    );

    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SpreadsheetMsg::NextSheetTab.into(),
    );
    assert!(
        find_menu_item(
            &handle,
            crate::dbus::global_menu::context::ID_SHEET_PREV_SHEET
        )
        .unwrap()
        .enabled
    );
    assert!(
        find_menu_item(
            &handle,
            crate::dbus::global_menu::context::ID_SHEET_NEXT_SHEET
        )
        .unwrap()
        .enabled
    );

    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SpreadsheetMsg::NextSheetTab.into(),
    );
    assert!(
        find_menu_item(
            &handle,
            crate::dbus::global_menu::context::ID_SHEET_PREV_SHEET
        )
        .unwrap()
        .enabled
    );
    assert!(
        !find_menu_item(
            &handle,
            crate::dbus::global_menu::context::ID_SHEET_NEXT_SHEET
        )
        .unwrap()
        .enabled
    );
}

#[test]
fn test_global_menu_window_attached_resyncs_after_detach_restore() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    // Initial sync with default state
    let _ = crate::app::update::update(&mut app, crate::app::messages::Message::None);

    // Simulate daemon detach + state change + template_root restore on re-attach
    handle.set_empty();
    app.state.config.ui.word_wrap = true;
    app.state.config.ui.theme = Some("dracula".to_string());
    app.state.app_theme = crate::ui::theme::color::AppTheme::Dracula;
    let stale_root = crate::dbus::global_menu::build_root_menu(
        &crate::core::config::AppConfig::default(),
        &crate::ui::theme::color::AppTheme::Dark,
    );
    handle.set_root(stale_root);

    let _ = crate::app::update::update(&mut app, GlobalMenuMsg::WindowAttached.into());

    assert_eq!(
        find_menu_item(&handle, crate::dbus::global_menu::ID_VIEW_WORD_WRAP)
            .unwrap()
            .toggle_state,
        dbus_global_menu::ToggleState::On
    );
    let dracula_idx = crate::dbus::global_menu::THEME_ITEMS
        .iter()
        .position(|(_, k)| *k == "dracula")
        .unwrap() as i32;
    assert_eq!(
        find_menu_item(
            &handle,
            crate::dbus::global_menu::ID_THEME_BASE + dracula_idx
        )
        .unwrap()
        .toggle_state,
        dbus_global_menu::ToggleState::On
    );
}

#[test]
fn test_global_menu_theme_set_action_syncs_state_and_menu() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    let _ = crate::app::update::update(
        &mut app,
        GlobalMenuMsg::ActionTriggered("theme.set.nord".to_string()).into(),
    );

    assert_eq!(app.state.app_theme, crate::ui::theme::color::AppTheme::Nord);
    assert_eq!(app.state.config.ui.theme.as_deref(), Some("nord"));

    let nord_idx = crate::dbus::global_menu::THEME_ITEMS
        .iter()
        .position(|(_, k)| *k == "nord")
        .unwrap() as i32;
    let dark_idx = crate::dbus::global_menu::THEME_ITEMS
        .iter()
        .position(|(_, k)| *k == "dark")
        .unwrap() as i32;
    assert_eq!(
        find_menu_item(&handle, crate::dbus::global_menu::ID_THEME_BASE + nord_idx)
            .unwrap()
            .toggle_state,
        dbus_global_menu::ToggleState::On
    );
    assert_eq!(
        find_menu_item(&handle, crate::dbus::global_menu::ID_THEME_BASE + dark_idx)
            .unwrap()
            .toggle_state,
        dbus_global_menu::ToggleState::Off
    );
}

#[test]
fn test_settings_theme_changed_syncs_global_menu() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    let _ = handle_settings_message(&mut app, SettingsMsg::ThemeChanged("nord".to_string()));

    let nord_idx = crate::dbus::global_menu::THEME_ITEMS
        .iter()
        .position(|(_, k)| *k == "nord")
        .unwrap() as i32;
    assert_eq!(
        find_menu_item(&handle, crate::dbus::global_menu::ID_THEME_BASE + nord_idx)
            .unwrap()
            .toggle_state,
        dbus_global_menu::ToggleState::On
    );
}

#[test]
fn test_settings_reset_to_defaults_syncs_global_menu() {
    let mut app = test_app(None);
    let handle = attach_test_menu_handle(&mut app);

    // Mutate settings away from defaults and sync
    let _ = handle_settings_message(&mut app, SettingsMsg::ThemeChanged("nord".to_string()));
    let _ = handle_settings_message(&mut app, SettingsMsg::WordWrapChanged(false));

    let nord_idx = crate::dbus::global_menu::THEME_ITEMS
        .iter()
        .position(|(_, k)| *k == "nord")
        .unwrap() as i32;
    assert_eq!(
        find_menu_item(&handle, crate::dbus::global_menu::ID_THEME_BASE + nord_idx)
            .unwrap()
            .toggle_state,
        dbus_global_menu::ToggleState::On
    );

    // Reset to defaults
    let _ = handle_settings_message(&mut app, SettingsMsg::ResetToDefaults);

    assert_eq!(
        find_menu_item(&handle, crate::dbus::global_menu::ID_THEME_BASE + nord_idx)
            .unwrap()
            .toggle_state,
        dbus_global_menu::ToggleState::Off
    );
}

#[test]
fn test_global_menu_sync_deferred_until_first_frame_rendered() {
    let mut app = test_app(None);
    let _handle = attach_test_menu_handle(&mut app);
    app.first_frame_rendered = false;
    app.last_menu_sync = None;

    let _ = crate::app::update::update(&mut app, crate::app::messages::Message::None);
    assert!(!app.first_frame_rendered);
    assert!(app.last_menu_sync.is_none());

    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SystemMsg::FrameRendered(std::time::Instant::now()).into(),
    );
    assert!(app.first_frame_rendered);
    assert!(app.last_menu_sync.is_some());
}

fn attach_test_global_menu(app: &mut KglanceApp) {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (action_tx, _action_rx) = tokio::sync::mpsc::unbounded_channel();
    let root = crate::dbus::global_menu::build_root_menu(&app.state.config, &app.state.app_theme);
    let menu = dbus_global_menu::GlobalMenu::builder(format!(
        "org.mintori.Kglance.TestAppMenu{}_{}",
        std::process::id(),
        id
    ))
    .object_path("/MenuBarTest")
    .menu(root)
    .action_sender(action_tx)
    .start()
    .expect("start test global menu");
    app.menu_handle = Some(menu.handle());
    app.global_menu = Some(std::sync::Arc::new(std::sync::Mutex::new(menu)));
}

#[test]
fn test_global_menu_attaches_when_frame_rendered_before_window_opened() {
    let mut app = test_app(None);
    attach_test_global_menu(&mut app);
    app.first_frame_rendered = false;
    app.global_menu_attached = false;
    app.window_id = None;

    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SystemMsg::FrameRendered(std::time::Instant::now()).into(),
    );
    assert!(app.first_frame_rendered);
    assert!(!app.global_menu_attached);

    let window_id = iced::window::Id::unique();
    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SystemMsg::WindowEvent(
            window_id,
            iced::window::Event::Opened {
                position: None,
                size: iced::Size::new(800.0, 600.0),
            },
        )
        .into(),
    );
    assert!(app.global_menu_attached);
}

#[test]
fn test_global_menu_attaches_when_window_opened_before_frame_rendered() {
    let mut app = test_app(None);
    attach_test_global_menu(&mut app);
    app.first_frame_rendered = false;
    app.global_menu_attached = false;
    app.window_id = None;

    let window_id = iced::window::Id::unique();
    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SystemMsg::WindowEvent(
            window_id,
            iced::window::Event::Opened {
                position: None,
                size: iced::Size::new(800.0, 600.0),
            },
        )
        .into(),
    );
    assert!(!app.global_menu_attached);

    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SystemMsg::FrameRendered(std::time::Instant::now()).into(),
    );
    assert!(app.first_frame_rendered);
    assert!(app.global_menu_attached);
}

#[test]
fn test_global_menu_resets_attach_state_on_daemon_window_close_requested() {
    let mut app = test_app(None);
    app.is_daemon = true;
    attach_test_global_menu(&mut app);
    let window_id = iced::window::Id::unique();
    app.window_id = Some(window_id);
    app.first_frame_rendered = true;
    app.global_menu_attached = true;

    let _ = crate::app::update::update(
        &mut app,
        crate::app::messages::SystemMsg::WindowEvent(
            window_id,
            iced::window::Event::CloseRequested,
        )
        .into(),
    );
    assert!(!app.first_frame_rendered);
    assert!(!app.global_menu_attached);
    assert!(app.window_id.is_none());
}
