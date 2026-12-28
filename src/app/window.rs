use std::time::Duration;

use iced::window::{self, Event as WindowEvent, Mode, Settings as WindowSettings};
use iced::{Size, Task};

use super::KglanceApp;
use super::Message;
use crate::core::types::{GRID_GAP, GRID_ITEM_WIDTH};
use crate::core::{KglanceState, PreviewData, ToastInfo};

const TOAST_DURATION_SECS: u64 = 2;
const MIN_GRID_COLUMNS: usize = 1;
const SETTINGS_WINDOW_SIZE: Size = Size::new(740.0, 580.0);
const SETTINGS_WINDOW_MIN_SIZE: Size = Size::new(620.0, 460.0);

impl KglanceApp {
    pub fn title(&self) -> String {
        if self.state.file_name.is_empty() {
            "Kglance Preview".to_string()
        } else {
            let name = std::path::Path::new(&self.state.file_name)
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or(std::borrow::Cow::Borrowed(&self.state.file_name));
            format!("Kglance - {name}")
        }
    }

    pub fn title_daemon(&self, window_id: iced::window::Id) -> String {
        if self.settings_window_id == Some(window_id) {
            "Kglance Settings".to_string()
        } else {
            self.title()
        }
    }

    fn update_grid_cols(&mut self, window_width: f32, window_height: f32) {
        self.state.window_width = window_width;
        self.state.window_height = window_height;
        self.state.grid_cols = Self::calculate_grid_cols(window_width, self.state.grid_scale);
    }

    pub(crate) fn recalc_grid_cols(&mut self) {
        if self.state.window_width > 0.0 {
            self.update_grid_cols(self.state.window_width, self.state.window_height);
        }
    }

    fn calculate_grid_cols(available_width: f32, scale: f32) -> usize {
        let scaled_item_width = GRID_ITEM_WIDTH * scale;
        let scaled_gap = GRID_GAP * scale;

        let available_content_width = available_width - scaled_gap;
        let item_slot_width = scaled_item_width + scaled_gap;

        let calculated_cols = (available_content_width / item_slot_width).floor();
        calculated_cols.max(MIN_GRID_COLUMNS as f32) as usize
    }

    pub(crate) fn close_current(&mut self) -> Task<Message> {
        self.save_current_read_position();

        self.flush_window_size();

        if let Some(ref watcher) = self.file_watcher {
            let _ = watcher
                .cmd_tx
                .send(crate::core::file_watcher::WatchCommand::Unwatch);
        }

        if let Some(ref menu_arc) = self.global_menu
            && let Ok(mut menu) = menu_arc.lock()
        {
            menu.detach_window();
        }

        self.clear_media();
        self.current_content = None;
        self.state.reset_content_state();
        self.invalidate_global_menu_sync_cache();
        self.invalidate_render_generations();
        self.first_frame_rendered = false;
        self.global_menu_attached = false;
        self.is_window_opening = false;
        self.is_gui_open
            .store(false, std::sync::atomic::Ordering::Release);
        crate::core::dnd::cleanup_temp_dnd_dir();
        crate::core::utils::trim_process_memory();

        let close_settings = self.close_settings_window();
        if self.is_daemon {
            let close_preview = self.window_id.take().map_or_else(Task::none, window::close);
            Task::batch([close_preview, close_settings])
        } else {
            let _ = std::io::Write::flush(&mut std::io::stdout());
            let close_preview = self.window_id.take().map_or_else(Task::none, window::close);
            Task::batch([close_preview, close_settings, iced::exit()])
        }
    }

    pub fn handle_close(&mut self) -> Task<Message> {
        self.close_current()
    }

    pub fn handle_open_clicked(&mut self) -> Task<Message> {
        let _ = std::process::Command::new("xdg-open")
            .arg(&self.state.file_name)
            .spawn();

        self.close_current()
    }

    pub fn handle_show_in_folder(&mut self) -> Task<Message> {
        let path = self.state.file_name.clone();
        if !path.is_empty() {
            let _ = std::process::Command::new("dolphin")
                .arg("--select")
                .arg(&path)
                .spawn();
        }

        self.close_current()
    }

    pub fn handle_copy_path(&mut self) -> Task<Message> {
        let copy_task =
            crate::core::clipboard::copy_to_clipboard(self.state.file_name.clone(), None);
        let toast_task = self.show_toast("Copied!");

        Task::batch(vec![copy_task, toast_task])
    }

    pub fn show_toast(&mut self, message: impl Into<String>) -> Task<Message> {
        self.show_toast_with_action(message, None, TOAST_DURATION_SECS)
    }

    pub fn show_toast_with_action(
        &mut self,
        message: impl Into<String>,
        action: Option<crate::core::types::ToastAction>,
        duration_secs: u64,
    ) -> Task<Message> {
        let toast_id = self.state.next_toast_id;
        self.state.next_toast_id += 1;

        let duration = Duration::from_secs(duration_secs);
        let msg_str = message.into();
        crate::log_info!("show_toast_with_action adding toast id={toast_id}: {msg_str}");
        self.state.toasts.push(ToastInfo {
            id: toast_id,
            message: msg_str,
            action,
            created_at: std::time::Instant::now(),
            duration,
        });

        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_secs(duration_secs)).await;
            },
            move |_| crate::app::messages::SystemMsg::ToastDismissed(toast_id).into(),
        )
    }

    pub fn handle_daemon_open_window(&mut self, path: String) -> Task<Message> {
        self.state.file_name = path;
        self.state.content_ready = false;

        if let Some(window_id) = self.window_id {
            let _ = crate::core::kwin::is_on_current_desktop_sync();
            Task::batch(vec![
                window::set_mode(window_id, Mode::Windowed),
                window::gain_focus(window_id),
            ])
        } else if !self.is_window_opening {
            self.is_window_opening = true;
            self.create_new_window()
        } else {
            Task::none()
        }
    }

    pub(crate) fn create_new_window(&self) -> Task<Message> {
        let initial_size = self
            .current_content
            .as_ref()
            .filter(|c| c.supports_custom_initial_size())
            .map(|c| c.initial_window_size(&self.state))
            .filter(|size| size.width > 0.0 && size.height > 0.0)
            .unwrap_or_else(|| self.state.open_window_size());

        let min_size = self
            .current_content
            .as_deref()
            .map_or(self.state.window_min_size, |content| {
                content.window_min_size(&self.state)
            });
        let settings = WindowSettings {
            size: initial_size,
            min_size: Some(min_size),
            icon: crate::load_app_icon(),
            exit_on_close_request: false,
            decorations: !self.state.config.ui.custom_title_bar,
            platform_specific: crate::platform_window_settings(),
            ..Default::default()
        };

        let (_, open_task) = window::open(settings);

        open_task.map(|_| Message::None)
    }

    pub(crate) fn open_settings_window(&mut self) -> Task<Message> {
        if let Some(id) = self.settings_window_id {
            return window::gain_focus(id);
        }

        let settings = WindowSettings {
            size: SETTINGS_WINDOW_SIZE,
            min_size: Some(SETTINGS_WINDOW_MIN_SIZE),
            icon: crate::load_app_icon(),
            decorations: !self.state.config.ui.custom_title_bar,
            exit_on_close_request: false,
            platform_specific: crate::platform_window_settings(),
            ..Default::default()
        };

        let (id, open_task) = window::open(settings);
        self.settings_window_id = Some(id);
        open_task.map(|_| Message::None)
    }

    pub(crate) fn close_settings_window(&mut self) -> Task<Message> {
        self.settings_window_id
            .take()
            .map_or_else(Task::none, window::close)
    }

    pub fn handle_window_event(
        &mut self,
        window_id: window::Id,
        event: WindowEvent,
    ) -> Task<Message> {
        if self.settings_window_id == Some(window_id) {
            return match event {
                WindowEvent::Opened { .. } => Task::none(),
                WindowEvent::CloseRequested => self.close_settings_window(),
                WindowEvent::Closed => {
                    self.settings_window_id = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }

        match event {
            WindowEvent::Opened { size, .. } => self.handle_window_opened(window_id, size),
            WindowEvent::CloseRequested => self.handle_window_close_requested(window_id),
            WindowEvent::Resized(_) => Task::none(),
            WindowEvent::Focused => {
                // Event delivery to update() automatically marks the window for redraw on AboutToWait.
                Task::none()
            }
            WindowEvent::Unfocused => {
                self.ctrl_held = false;
                self.shift_held = false;
                let _ = crate::app::update::selection_menu::handle_selection_menu_msg(
                    self,
                    crate::app::messages::SelectionMenuMsg::ResultDragEnd,
                );
                self.state.text.is_dragging_selection = false;
                self.state.text.auto_scroll_delta = None;
                self.state.spreadsheet.is_dragging = false;
                self.state.spreadsheet.auto_scroll_delta_y = None;
                self.state.spreadsheet.auto_scroll_delta_x = None;
                self.state.pdf.is_selecting = false;
                self.state.pdf.auto_scroll_delta = None;
                let s = crate::features::markdown::update::active_markdown_state_mut(self);
                s.is_mouse_held = false;
                s.is_dragging_selection = false;
                s.auto_scroll_delta = None;
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn handle_window_opened(&mut self, window_id: window::Id, size: Size) -> Task<Message> {
        if self.window_id == Some(window_id)
            && self.is_gui_open.load(std::sync::atomic::Ordering::Acquire)
        {
            return Task::none();
        }

        self.window_id = Some(window_id);
        self.is_window_opening = false;
        self.is_gui_open
            .store(true, std::sync::atomic::Ordering::Release);

        let width = if size.width > 0.0 {
            size.width
        } else if self.state.window_width > 0.0 {
            self.state.window_width
        } else {
            self.state.open_window_size().width
        };

        let height = if size.height > 0.0 {
            size.height
        } else if self.state.window_height > 0.0 {
            self.state.window_height
        } else {
            self.state.open_window_size().height
        };

        self.update_grid_cols(width, height);

        let mut tasks = Vec::new();

        tasks.push(self.maybe_attach_global_menu());

        let min_size = self
            .current_content
            .as_deref()
            .map_or(self.state.window_min_size, |content| {
                content.window_min_size(&self.state)
            });
        let mut window_task = iced::window::set_min_size(window_id, Some(min_size));

        if let Some(content) = self
            .current_content
            .as_ref()
            .filter(|c| c.supports_custom_initial_size())
        {
            let target_size = content.initial_window_size(&self.state);
            if target_size.width > 0.0
                && target_size.height > 0.0
                && ((size.width - target_size.width).abs() > 1.0
                    || (size.height - target_size.height).abs() > 1.0)
            {
                self.pending_programmatic_resize = Some(target_size);
                window_task = window_task.chain(iced::window::resize(window_id, target_size));
            }
        }
        tasks.push(window_task);

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    pub(crate) fn clear_media(&mut self) {
        if let Some(video) = self.video.take() {
            let _ = std::thread::Builder::new()
                .name("kglance-video-teardown".into())
                .spawn(move || {
                    drop(video);
                });
        }
        self.audio = None;
        let epub_media_dir =
            std::env::temp_dir().join(format!("kglance-epub-media-{}", std::process::id()));
        crate::features::epub::media_ops::cleanup_epub_media_dir(&epub_media_dir);
    }

    fn handle_window_close_requested(&mut self, window_id: window::Id) -> Task<Message> {
        if let Some(ref watcher) = self.file_watcher {
            let _ = watcher
                .cmd_tx
                .send(crate::core::file_watcher::WatchCommand::Unwatch);
        }

        if let Some(ref menu_arc) = self.global_menu
            && let Ok(mut menu) = menu_arc.lock()
        {
            menu.detach_window();
        }

        self.clear_media();
        if self.is_daemon {
            self.save_current_read_position();
            self.flush_window_size();
            self.current_content = None;
            self.state.reset_content_state();
            self.invalidate_global_menu_sync_cache();
            self.invalidate_render_generations();
            self.window_id = None;
            self.first_frame_rendered = false;
            self.global_menu_attached = false;
            self.is_window_opening = false;
            self.is_gui_open
                .store(false, std::sync::atomic::Ordering::Release);
            crate::core::dnd::cleanup_temp_dnd_dir();
            crate::core::utils::trim_process_memory();
            let close_settings = self.close_settings_window();
            Task::batch([window::close(window_id), close_settings])
        } else {
            self.close_current()
        }
    }
}

impl PreviewData {
    pub(crate) fn supports_custom_initial_size(&self) -> bool {
        matches!(self, PreviewData::Font { .. } | PreviewData::Unsupported(_))
    }

    pub(crate) fn window_min_size(&self, state: &KglanceState) -> Size {
        match self {
            PreviewData::Unsupported(_) => Self::UNSUPPORTED_WINDOW_SIZE,
            PreviewData::Image { .. }
            | PreviewData::Text { .. }
            | PreviewData::Markdown { .. }
            | PreviewData::Pdf { .. }
            | PreviewData::Typst { .. }
            | PreviewData::Audio { .. }
            | PreviewData::Media { .. }
            | PreviewData::Folder { .. }
            | PreviewData::Spreadsheet { .. }
            | PreviewData::Json { .. }
            | PreviewData::Epub { .. }
            | PreviewData::Font { .. }
            | PreviewData::Model3d(_)
            | PreviewData::Notebook(_)
            | PreviewData::Comic { .. }
            | PreviewData::Error(_) => state.window_min_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::test_util::test_app;
    use iced::futures::StreamExt;
    use iced_winit::runtime::{Action as RuntimeAction, window::Action as WindowAction};

    #[test]
    fn test_gui_open_state_synced_on_window_lifecycle() {
        let mut app = test_app(None);
        app.is_daemon = true;
        assert!(!app.is_gui_open.load(std::sync::atomic::Ordering::Acquire));

        let window_id = iced::window::Id::unique();

        // Window opened
        let _task = app.handle_window_opened(window_id, iced::Size::new(800.0, 600.0));
        assert!(app.is_gui_open.load(std::sync::atomic::Ordering::Acquire));

        app.state.cache.put(
            "dummy_path.txt".to_string(),
            crate::core::CachedContent::from_preview(std::sync::Arc::new(
                crate::core::PreviewData::Text {
                    content: "hello".to_string(),
                    line_numbers: "1".to_string(),
                    language: "text".to_string(),
                },
            )),
        );
        assert!(!app.state.cache.is_empty());

        // Window close requested
        let _task = app.handle_window_close_requested(window_id);
        assert!(!app.is_gui_open.load(std::sync::atomic::Ordering::Acquire));
        assert!(app.state.cache.is_empty());

        // Background preload completion while closed should not repopulate cache
        let _ = crate::app::update::file::handle_preload_completed(
            &mut app,
            "stale_preload.txt".to_string(),
            std::sync::Arc::new(crate::core::PreviewData::Text {
                content: "stale".to_string(),
                line_numbers: "1".to_string(),
                language: "text".to_string(),
            }),
            None,
        );
        assert!(app.state.cache.is_empty());
    }

    #[test]
    fn test_prevent_duplicate_window_creation_when_opening() {
        let mut app = test_app(None);
        app.is_daemon = true;
        assert!(!app.is_window_opening);

        // First call should set is_window_opening = true
        let _tasks = app.prepare_window_tasks();
        assert!(app.is_window_opening);

        // Subsequent call while still opening should NOT create another window task
        let tasks2 = app.prepare_window_tasks();
        assert!(tasks2.is_empty());

        // Once window is opened, is_window_opening should reset to false
        let window_id = iced::window::Id::unique();
        let _task = app.handle_window_opened(window_id, iced::Size::new(800.0, 600.0));
        assert!(!app.is_window_opening);
        assert_eq!(app.window_id, Some(window_id));

        // Duplicate call with the same window_id while GUI is open should be ignored (idempotent)
        let duplicate_task = app.handle_window_opened(window_id, iced::Size::new(800.0, 600.0));
        assert_eq!(app.window_id, Some(window_id));
        assert!(app.is_gui_open.load(std::sync::atomic::Ordering::Acquire));
        let _ = duplicate_task;
    }

    #[test]
    fn test_handle_file_loaded_resizes_window_for_custom_sized_content() {
        let mut app = test_app(None);
        let window_id = iced::window::Id::unique();
        app.window_id = Some(window_id);
        app.state.window_default_size = iced::Size::new(1024.0, 768.0);

        let audio_content = crate::core::PreviewData::Audio {
            path: "/tmp/sample.mp3".to_string(),
            title: "Sample Title".to_string(),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            duration_secs: 120,
            metadata: "Bitrate: 320kbps".to_string(),
            cover_art: None,
        };

        assert!(!audio_content.supports_custom_initial_size());

        let media_content = crate::core::PreviewData::Media {
            url: "/tmp/sample.mp4".to_string(),
            metadata: "Video Duration: 10.0s".to_string(),
            thumbnail_or_waveform: Vec::new(),
            width: 1920,
            height: 1080,
        };
        assert!(!media_content.supports_custom_initial_size());
        assert_eq!(
            media_content.initial_window_size(&app.state),
            app.state.window_default_size
        );

        let image_content = crate::core::PreviewData::Image {
            data: Vec::new(),
            width: 500,
            height: 400,
            format_info: "PNG".to_string(),
            exif_content: None,
        };
        assert!(!image_content.supports_custom_initial_size());
        assert_eq!(
            image_content.initial_window_size(&app.state),
            app.state.window_default_size
        );

        let _task = app.handle_file_loaded(
            "/tmp/sample.mp3".to_string(),
            std::sync::Arc::new(audio_content),
        );
        assert_eq!(app.state.file_name, "/tmp/sample.mp3");
        assert!(app.current_content.is_some());
    }

    #[test]
    fn test_daemon_window_close_requested_records_read_position() {
        let mut app = test_app(Some(crate::app::test_util::markdown_content("# Hello")));
        app.is_daemon = true;
        let window_id = iced::window::Id::unique();
        app.window_id = Some(window_id);
        app.state.file_name = "/tmp/readme.md".to_string();
        app.state.markdown.scroll_y = 240.0;

        let _task = app.handle_window_close_requested(window_id);

        assert_eq!(
            app.state
                .read_positions
                .get("/tmp/readme.md")
                .map(|p| p.scroll_y),
            Some(240.0)
        );
    }

    #[test]
    fn test_settings_window_lifecycle_isolated_from_preview() {
        let mut app = test_app(Some(crate::app::test_util::markdown_content("# Hello")));
        app.is_daemon = true;
        let preview_id = iced::window::Id::unique();
        let _ = app.handle_window_opened(preview_id, iced::Size::new(900.0, 700.0));
        let original_cols = app.state.grid_cols;
        assert!(app.is_gui_open.load(std::sync::atomic::Ordering::Acquire));

        let _ = app.open_settings_window();
        let settings_id = app.settings_window_id.expect("settings window should open");
        assert_ne!(settings_id, preview_id);
        assert_eq!(app.window_id, Some(preview_id));
        assert_eq!(app.title_daemon(settings_id), "Kglance Settings");

        // Opening settings window event must not overwrite preview state
        let _ = app.handle_window_event(
            settings_id,
            iced::window::Event::Opened {
                position: None,
                size: iced::Size::new(740.0, 580.0),
            },
        );
        assert_eq!(app.window_id, Some(preview_id));
        assert_eq!(app.state.grid_cols, original_cols);

        // Unfocused event on settings window must not reset preview ctrl_held
        app.ctrl_held = true;
        let _ = app.handle_window_event(settings_id, iced::window::Event::Unfocused);
        assert!(app.ctrl_held);

        // Non-close key / resize / scroll / mouse release on settings window are ignored
        let _ = app.update(
            crate::app::messages::SystemMsg::WindowResized(settings_id, 500.0, 400.0).into(),
        );
        assert_eq!(app.state.window_width, 900.0);

        let _ = app.update(
            crate::app::messages::SystemMsg::KeyPressed(
                settings_id,
                iced::keyboard::Key::Character("j".into()),
                iced::keyboard::Modifiers::empty(),
            )
            .into(),
        );
        assert!(app.settings_window_id.is_some());

        let _ = app.update(crate::app::Message::MouseReleased(settings_id));

        // Escape on settings window closes settings without closing preview
        let _ = app.update(
            crate::app::messages::SystemMsg::KeyPressed(
                settings_id,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                iced::keyboard::Modifiers::empty(),
            )
            .into(),
        );
        assert!(app.settings_window_id.is_none());
        assert_eq!(app.window_id, Some(preview_id));
        assert!(app.is_gui_open.load(std::sync::atomic::Ordering::Acquire));

        // Ctrl+, on settings window also closes settings (using modifiers directly)
        let _ = app.open_settings_window();
        let settings_id = app
            .settings_window_id
            .expect("settings window should reopen");
        app.ctrl_held = false;
        let _ = app.update(
            crate::app::messages::SystemMsg::KeyPressed(
                settings_id,
                iced::keyboard::Key::Character(",".into()),
                iced::keyboard::Modifiers::CTRL,
            )
            .into(),
        );
        assert!(app.settings_window_id.is_none());

        // External Closed event clears stale settings_window_id
        let _ = app.open_settings_window();
        let settings_id = app
            .settings_window_id
            .expect("settings window should reopen");
        let _ = app.handle_window_event(settings_id, iced::window::Event::Closed);
        assert!(app.settings_window_id.is_none());

        // Closing preview window also closes open settings window
        let _ = app.open_settings_window();
        assert!(app.settings_window_id.is_some());
        let _ = app.handle_window_close_requested(preview_id);
        assert!(app.window_id.is_none());
        assert!(app.settings_window_id.is_none());
    }

    #[test]
    fn test_settings_window_close_action_keeps_preview_open() {
        let mut app = test_app(Some(crate::app::test_util::markdown_content("# Hello")));
        app.is_daemon = true;
        let preview_id = iced::window::Id::unique();
        let _ = app.handle_window_opened(preview_id, iced::Size::new(900.0, 700.0));
        let _ = app.open_settings_window();
        assert!(app.settings_window_id.is_some());

        let _ = app.update(
            crate::app::messages::ActionMsg::WindowClose(
                crate::app::messages::WindowTarget::Settings,
            )
            .into(),
        );
        assert!(app.settings_window_id.is_none());
        assert_eq!(app.window_id, Some(preview_id));
    }

    #[tokio::test]
    async fn test_unsupported_loaded_before_window_opened_lowers_min_size_before_resize() {
        let mut app = test_app(None);
        app.is_daemon = true;
        let unsupported = std::sync::Arc::new(crate::core::PreviewData::Unsupported(
            crate::features::common::parser::types::UnsupportedFileInfo {
                file_name: "sample.AppImage".to_string(),
                file_size: 80 * 1024 * 1024,
                file_type: "AppImage / Binary".to_string(),
                modified: None,
                location: "/tmp".to_string(),
                is_binary: true,
            },
        ));

        // Slow path: FileLoaded arrives while the window is not open yet.
        let _ = app.handle_file_loaded("/tmp/sample.AppImage".to_string(), unsupported);
        assert!(app.window_id.is_none());
        assert_eq!(app.pending_programmatic_resize, None);

        let window_id = iced::window::Id::unique();
        let task = app.handle_window_opened(window_id, iced::Size::new(1024.0, 768.0));
        assert_eq!(app.window_id, Some(window_id));
        assert_eq!(
            app.pending_programmatic_resize,
            Some(crate::core::PreviewData::UNSUPPORTED_WINDOW_SIZE)
        );

        let mut stream = iced_winit::runtime::task::into_stream(task).expect("task stream");
        let mut window_actions = Vec::new();
        while let Some(action) = stream.next().await {
            if let RuntimeAction::Window(window_action) = action {
                window_actions.push(window_action);
            }
        }

        assert_eq!(window_actions.len(), 2);
        match &window_actions[0] {
            WindowAction::SetMinSize(id, min_size) => {
                assert_eq!(*id, window_id);
                assert_eq!(
                    *min_size,
                    Some(crate::core::PreviewData::UNSUPPORTED_WINDOW_SIZE)
                );
            }
            _ => panic!("expected SetMinSize before Resize"),
        }
        match &window_actions[1] {
            WindowAction::Resize(id, size) => {
                assert_eq!(*id, window_id);
                assert_eq!(*size, crate::core::PreviewData::UNSUPPORTED_WINDOW_SIZE);
            }
            _ => panic!("expected Resize after SetMinSize"),
        }
    }
}
