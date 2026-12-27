mod keyboard;
pub use kglance_messages as messages;
pub use kglance_messages::*;
mod media;

pub mod update;

mod window;

use crate::core::{FilePreviewer, KglanceState, PreviewData};
use crate::dbus::DaemonCommand;
use crate::features::common::parser::traits::ParserRegistry;
use crate::features::markdown::Block;
use crate::log_debug;
use iced::Subscription;
use iced::window as iced_window;
use iced::{Element, Task, Theme};
use iced_futures::subscription;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use tokio::sync::mpsc;

pub struct KglanceApp {
    pub state: KglanceState,
    pub registry: Arc<ParserRegistry>,
    pub daemon_rx: Arc<Mutex<Option<mpsc::Receiver<DaemonCommand>>>>,
    pub is_daemon: bool,
    pub is_gui_open: Arc<std::sync::atomic::AtomicBool>,
    pub window_id: Option<iced::window::Id>,
    pub settings_window_id: Option<iced::window::Id>,
    pub is_window_opening: bool,
    pub last_titlebar_click: Option<(crate::app::messages::WindowTarget, std::time::Instant)>,
    pub current_content: Option<Arc<PreviewData>>,
    pub video: Option<iced_video_player::Video>,
    pub audio: Option<crate::features::audio::AudioPlayer>,
    pub ctrl_held: bool,
    pub shift_held: bool,
    pub pending_g: bool,
    pub pending_home: bool,
    pub file_watcher: Option<crate::core::file_watcher::FileWatcher>,
    pub config_path: Option<std::path::PathBuf>,
    pub config_load_failed: bool,
    pub read_positions_path: Option<std::path::PathBuf>,
    pub window_state_path: Option<std::path::PathBuf>,
    pub bench_start_time: Option<std::time::Instant>,
    pub is_bench_mode: bool,
    pub perf_tx: Option<tokio::sync::mpsc::Sender<crate::dbus::PreviewDisplayedEvent>>,
    pub global_menu: Option<std::sync::Arc<std::sync::Mutex<dbus_global_menu::GlobalMenu>>>,
    pub menu_handle: Option<dbus_global_menu::MenuHandle>,
    pub menu_action_rx:
        std::sync::Arc<tokio::sync::Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<String>>>>,
    pub last_menu_sync: Option<crate::dbus::global_menu::GlobalMenuSyncSnapshot>,
    pub first_frame_rendered: bool,
    pub global_menu_attached: bool,
    pub pending_programmatic_resize: Option<iced::Size>,
}

impl Default for KglanceApp {
    fn default() -> Self {
        Self {
            state: KglanceState::default(),
            registry: Arc::new(ParserRegistry::default()),
            daemon_rx: Arc::new(Mutex::new(None)),
            is_daemon: false,
            is_gui_open: Arc::new(AtomicBool::new(false)),
            window_id: None,
            settings_window_id: None,
            is_window_opening: false,
            last_titlebar_click: None,
            current_content: None,
            video: None,
            audio: None,
            ctrl_held: false,
            shift_held: false,
            pending_g: false,
            pending_home: false,
            file_watcher: None,
            config_path: None,
            config_load_failed: false,
            read_positions_path: None,
            window_state_path: None,
            bench_start_time: None,
            is_bench_mode: false,
            perf_tx: None,
            global_menu: None,
            menu_handle: None,
            menu_action_rx: Arc::new(tokio::sync::Mutex::new(None)),
            last_menu_sync: None,
            first_frame_rendered: false,
            global_menu_attached: false,
            pending_programmatic_resize: None,
        }
    }
}

pub(crate) fn has_extension(path: impl AsRef<std::path::Path>, extensions: &[&str]) -> bool {
    path.as_ref().extension().is_some_and(|ext| {
        extensions
            .iter()
            .any(|candidate| ext.eq_ignore_ascii_case(candidate))
    })
}

impl KglanceApp {
    #[inline]
    pub fn is_window_active(&self) -> bool {
        !self.is_daemon || self.window_id.is_some()
    }

    #[inline]
    pub(crate) fn content(&self) -> Option<&PreviewData> {
        self.current_content.as_deref()
    }

    #[cfg(test)]
    #[inline]
    pub(crate) fn set_content(&mut self, content: PreviewData) {
        self.current_content = Some(Arc::new(content));
    }

    #[inline]
    pub fn active_code_viewer(&self) -> Option<&crate::core::TextState> {
        match self.content() {
            Some(PreviewData::Text { .. }) => Some(&self.state.text),
            Some(PreviewData::Json { .. }) if !self.state.config.ui.json_tree_view => {
                Some(&self.state.json.raw_text)
            }
            Some(PreviewData::Typst { .. }) if self.state.typst.show_source => {
                Some(&self.state.typst.source_text)
            }
            _ => None,
        }
    }

    pub fn has_selection(&self) -> bool {
        if let crate::core::SelectionMenuState::Result {
            content,
            selected_text,
            ..
        } = &self.state.selection_menu
        {
            let copy_target = selected_text
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(content.as_str());
            if !copy_target.is_empty() {
                return true;
            }
        }

        if let crate::core::SelectionMenuState::Toolbar { selected_text, .. }
        | crate::core::SelectionMenuState::Running { selected_text, .. } =
            &self.state.selection_menu
            && !selected_text.is_empty()
        {
            return true;
        }

        if let Some(viewer) = self.active_code_viewer() {
            return viewer.selection.as_ref().is_some_and(|s| !s.is_empty());
        }

        match self.content() {
            Some(crate::core::PreviewData::Spreadsheet { .. }) => {
                self.state.spreadsheet.selection.is_some()
            }
            Some(crate::core::PreviewData::Json { .. }) if self.state.config.ui.json_tree_view => {
                self.state.json.active_node.is_some()
            }
            Some(crate::core::PreviewData::Pdf { .. }) => self
                .state
                .pdf
                .selected_text
                .as_ref()
                .is_some_and(|s| !s.is_empty()),
            Some(crate::core::PreviewData::Typst { .. }) if !self.state.typst.show_source => self
                .state
                .pdf
                .selected_text
                .as_ref()
                .is_some_and(|s| !s.is_empty()),
            Some(
                crate::core::PreviewData::Markdown { .. }
                | crate::core::PreviewData::Epub { .. }
                | crate::core::PreviewData::Notebook { .. },
            ) => {
                let md = crate::features::markdown::update::active_markdown_state(self);
                md.selected_text.as_ref().is_some_and(|s| !s.is_empty())
                    || md.selection_range.is_some()
            }
            _ => false,
        }
    }

    pub fn invalidate_global_menu_sync_cache(&mut self) {
        self.last_menu_sync = None;
    }

    /// Synchronizes all Global Menu sections (View toggles, Context menu, Edit Copy label)
    /// from the single canonical runtime state, skipping work when nothing changed.
    pub fn sync_global_menu(&mut self) {
        let Some(ref handle) = self.menu_handle else {
            return;
        };

        let snapshot = crate::dbus::global_menu::GlobalMenuSyncSnapshot::from_parts(
            &self.state,
            self.content(),
            self.has_selection(),
        );

        let prev = self.last_menu_sync;
        if prev == Some(snapshot) {
            return;
        }

        if prev.is_none_or(|p| p.view != snapshot.view) {
            crate::dbus::global_menu::sync_menu_states(handle, &snapshot.view);
        }
        if prev.is_none_or(|p| {
            p.content_kind != snapshot.content_kind || p.context != snapshot.context
        }) {
            crate::dbus::global_menu::update_context_menu(
                handle,
                self.content(),
                &snapshot.context,
            );
        }
        if prev.is_none_or(|p| p.has_selection != snapshot.has_selection) {
            crate::dbus::global_menu::sync_copy_menu_label(handle, snapshot.has_selection);
        }

        self.last_menu_sync = Some(snapshot);
    }

    pub fn sync_global_menu_copy_label(&self) {
        if let Some(ref handle) = self.menu_handle {
            crate::dbus::global_menu::sync_copy_menu_label(handle, self.has_selection());
        }
    }

    pub fn sync_global_menu_context(&self) {
        if let Some(ref handle) = self.menu_handle {
            let options = crate::dbus::global_menu::ContextMenuOptions::from_state(&self.state);
            crate::dbus::global_menu::update_context_menu(handle, self.content(), &options);
        }
    }

    pub fn sync_global_menu_view_states(&self) {
        if let Some(ref handle) = self.menu_handle {
            let options = crate::dbus::global_menu::ViewMenuOptions::from_state(&self.state);
            crate::dbus::global_menu::sync_menu_states(handle, &options);
        }
    }

    /// Attaches the active window to the desktop global menu once both the window
    /// handle is open and the first frame has rendered.
    pub(crate) fn maybe_attach_global_menu(&mut self) -> Task<Message> {
        if self.global_menu_attached || !self.first_frame_rendered {
            return Task::none();
        }
        let Some(window_id) = self.window_id else {
            return Task::none();
        };
        let Some(ref menu_arc) = self.global_menu else {
            return Task::none();
        };

        self.global_menu_attached = true;
        let menu_arc_clone = menu_arc.clone();
        iced::window::run(window_id, move |window| {
            if let Ok(mut menu) = menu_arc_clone.lock() {
                match menu.attach_window(window) {
                    Ok(()) => crate::log_info!("Attached window to global menu"),
                    Err(e) => crate::log_error!("Failed to attach window to global menu: {e}"),
                }
            }
            crate::app::messages::GlobalMenuMsg::WindowAttached.into()
        })
    }

    pub fn current_config(&self) -> crate::core::config::AppConfig {
        self.state.config.clone()
    }

    pub fn save_current_config(&self) -> Result<(), String> {
        if self.config_load_failed {
            crate::log_error!(
                "Skipping config save because initial config load failed; preserving existing file"
            );
            return Ok(());
        }
        let config = self.current_config();
        self.save_config(&config)
    }

    pub fn save_current_config_logged(&self, context: &str) {
        if let Err(e) = self.save_current_config() {
            crate::log_error!("Failed to save config on {context}: {e}");
        }
    }

    /// Synchronize derived runtime state and controllers from `self.state.config`.
    pub fn sync_config_effects(&mut self) {
        self.state.apply_scroll_controllers();
        self.state.cache.set_max_bytes(
            self.state
                .config
                .cache
                .max_memory_mb
                .saturating_mul(1024 * 1024),
        );
        self.state.prefer_mermaid_cli = self.state.config.ui.mermaid_renderer
            == crate::core::config::MermaidRenderer::MermaidCli;
    }

    /// Synchronize derived runtime state, persist config, and update global menu states.
    pub fn commit_config_change(&mut self, reason: &str) {
        self.sync_config_effects();
        self.save_current_config_logged(reason);
        self.sync_global_menu_context();
        self.sync_global_menu_view_states();
    }

    pub fn load_config(&self) -> crate::core::config::AppConfig {
        match &self.config_path {
            Some(path) => crate::core::config::ConfigManager::load_from_path(path),
            None => crate::core::config::AppConfig::default(),
        }
    }

    pub fn save_config(&self, config: &crate::core::config::AppConfig) -> Result<(), String> {
        match &self.config_path {
            Some(path) => {
                let path = path.clone();
                let config = config.clone();
                let _ = std::thread::Builder::new()
                    .name("kglance-save-config".into())
                    .spawn(move || {
                        let _ = crate::core::config::ConfigManager::save_to_path(&path, &config);
                    });
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Writes the remembered window size now if it changed. Runs on the
    /// calling thread so the write finishes before a standalone exit.
    pub fn flush_window_size(&mut self) {
        if !self.state.window_size_dirty {
            return;
        }
        self.state.window_size_dirty = false;
        if let (Some(path), Some(size)) =
            (&self.window_state_path, self.state.remembered_window_size)
            && let Err(e) = crate::core::window_state::save(path, size)
        {
            crate::log_error!("Failed to save window size: {e}");
        }
    }

    pub fn save_read_positions(&self) -> Result<(), String> {
        match &self.read_positions_path {
            Some(path) => {
                let path = path.clone();
                let positions = self.state.read_positions.clone();
                let _ = std::thread::Builder::new()
                    .name("kglance-save-positions".into())
                    .spawn(move || {
                        let _ = positions.save_to_path(&path);
                    });
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub fn new(
        registry: Arc<ParserRegistry>,
        daemon_rx: Option<mpsc::Receiver<DaemonCommand>>,
        initial_paths: &[String],
        is_daemon: bool,
        is_gui_open: Arc<std::sync::atomic::AtomicBool>,
        preloaded_config: Option<crate::core::config::AppConfig>,
    ) -> (Self, Task<Message>) {
        let file_watcher = crate::core::file_watcher::FileWatcher::new().ok();

        let config_path = crate::core::config::ConfigManager::get_config_path();
        let (config, config_load_failed) = match preloaded_config {
            Some(cfg) => (cfg, false),
            None => crate::core::config::ConfigManager::load_from_path_checked(&config_path),
        };
        let theme_setting = crate::core::config::ConfigManager::get_theme_setting(&config);
        let theme_light = crate::core::config::ConfigManager::resolve_theme(&config.ui.theme_light);
        let theme_dark = crate::core::config::ConfigManager::resolve_theme(&config.ui.theme_dark);
        let system_dark = if crate::core::config::is_auto_theme(&theme_setting) {
            crate::core::system_theme::detect_dark().unwrap_or(true)
        } else {
            true
        };
        let app_theme = crate::core::config::ConfigManager::resolve_active_theme(
            &theme_setting,
            theme_light,
            theme_dark,
            system_dark,
        );
        let read_positions_path = crate::core::read_positions::ReadPositions::file_path();
        let read_positions = crate::core::ReadPositions::load_from_path(&read_positions_path);
        let window_state_path = crate::core::window_state::file_path();
        let remembered_window_size = window_state_path
            .as_deref()
            .and_then(crate::core::window_state::load);

        let font_size = config.ui.font_size;
        let window_default_size = iced::Size::new(
            config.ui.default_width as f32,
            config.ui.default_height as f32,
        );
        let window_min_size =
            iced::Size::new(config.ui.min_width as f32, config.ui.min_height as f32);
        let prefer_mermaid_cli =
            config.ui.mermaid_renderer == crate::core::config::MermaidRenderer::MermaidCli;
        let max_memory_mb = config.cache.max_memory_mb;
        let _ = config.ui.json_tree_view;
        let scroll_config = config.scroll.clone();

        let mut state = KglanceState {
            config,
            app_theme,
            theme_light,
            theme_dark,
            system_dark,
            font_size,
            window_default_size,
            window_min_size,
            prefer_mermaid_cli,
            remembered_window_size,

            ..Default::default()
        };

        state
            .cache
            .set_max_bytes(max_memory_mb.saturating_mul(1024 * 1024));

        state.read_positions = read_positions;
        state.apply_scroll_config(&scroll_config);

        let initial_tree_root = if !initial_paths.is_empty() {
            state.playlist = initial_paths.to_vec();
            state.current_index = 0;
            state.file_name = initial_paths[0].clone();
            state.is_loading = true;
            state.content_ready = false;
            state
                .file_tree
                .update_external_path(std::path::Path::new(&initial_paths[0]))
                .root_to_scan
        } else {
            None
        };

        let (action_tx, action_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let (global_menu, menu_handle) = match crate::dbus::global_menu::init_global_menu(
            action_tx,
            &state.config,
            &app_theme,
        ) {
            Ok((menu, handle)) => (
                Some(std::sync::Arc::new(std::sync::Mutex::new(menu))),
                Some(handle),
            ),
            Err(e) => {
                crate::log_error!("Failed to initialize Global Menu: {e}");
                (None, None)
            }
        };

        let app = Self {
            state,
            registry,
            daemon_rx: Arc::new(Mutex::new(daemon_rx)),
            is_daemon,
            is_gui_open,
            window_id: None,
            settings_window_id: None,
            is_window_opening: false,
            last_titlebar_click: None,
            current_content: None,
            video: None,
            audio: None,
            ctrl_held: false,
            shift_held: false,
            pending_g: false,
            pending_home: false,
            file_watcher,
            config_path: Some(config_path),
            config_load_failed,
            read_positions_path: Some(read_positions_path),
            window_state_path,
            bench_start_time: None,
            is_bench_mode: false,
            perf_tx: None,
            global_menu,
            menu_handle,
            menu_action_rx: Arc::new(tokio::sync::Mutex::new(Some(action_rx))),
            last_menu_sync: None,
            first_frame_rendered: false,
            global_menu_attached: false,
            pending_programmatic_resize: None,
        };

        let mut tasks = Vec::new();
        if !initial_paths.is_empty() {
            let path_str = initial_paths[0].clone();
            tasks.push(crate::app::update::navigation::load_file_task(
                &app,
                path_str,
                |_| crate::app::messages::ActionMsg::CloseRequested.into(),
            ));
        }
        if let Some(root) = initial_tree_root {
            tasks.push(crate::app::update::file_tree::load_root_task(root));
        }
        let task = Task::batch(tasks);

        (app, task)
    }

    pub(crate) fn record_read_position(&mut self) {
        let path = self.state.file_name.clone();
        if path.is_empty() {
            return;
        }
        let pos = match self.content() {
            Some(crate::core::PreviewData::Text { .. }) => crate::core::ReadPosition {
                scroll_y: self.state.text.scroll_y,
                chapter: 0,
                reading_mode: None,
            },
            Some(crate::core::PreviewData::Markdown { .. }) => crate::core::ReadPosition {
                scroll_y: self.state.markdown.scroll_y,
                chapter: 0,
                reading_mode: None,
            },
            Some(crate::core::PreviewData::Epub { .. }) => crate::core::ReadPosition {
                scroll_y: self.state.epub.markdown_state.scroll_y,
                chapter: self.state.epub.active_chapter,
                reading_mode: Some(self.state.config.ui.epub_reading_mode),
            },
            Some(crate::core::PreviewData::Pdf { .. }) => crate::core::ReadPosition {
                scroll_y: self.state.pdf.scroll_y,
                chapter: self
                    .state
                    .pdf
                    .visible_page
                    .load(std::sync::atomic::Ordering::Relaxed),
                reading_mode: None,
            },
            _ => return,
        };
        self.state.read_positions.insert(path, pos);
        self.state.read_positions_dirty = true;
    }

    pub(crate) fn restore_read_position_for(&mut self, path: &str) -> Task<Message> {
        let pos = self.state.read_positions.get(path);
        let scroll_y = pos.map(|p| p.scroll_y).unwrap_or(0.0);
        let chapter = pos.map(|p| p.chapter).unwrap_or(0);

        let applies_content_scroll = match self.content() {
            Some(crate::core::PreviewData::Text { .. }) => {
                self.state.text.scroll_y = scroll_y;
                true
            }
            Some(crate::core::PreviewData::Markdown { .. }) => {
                self.state.markdown.scroll_y = scroll_y;
                true
            }
            Some(crate::core::PreviewData::Epub { .. }) => {
                if self.state.config.ui.epub_reading_mode
                    == crate::core::config::EpubReadingMode::Continuous
                {
                    self.state.epub.markdown_state.scroll_y = scroll_y;
                    let chapter_offsets = &self.state.epub.chapter_block_offsets;
                    let target_y = scroll_y + 50.0;
                    let visible_block_idx = match self
                        .state
                        .epub
                        .markdown_state
                        .block_y_offsets
                        .binary_search_by(|probe| {
                            probe
                                .partial_cmp(&target_y)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        }) {
                        Ok(idx) => idx,
                        Err(idx) => idx.saturating_sub(1),
                    };
                    let ch_idx = chapter_offsets
                        .iter()
                        .rposition(|&offset| offset <= visible_block_idx)
                        .unwrap_or(0);
                    if ch_idx < self.state.epub.chapters.len() {
                        self.state.epub.active_chapter = ch_idx;
                    }
                } else {
                    let max = self.state.epub.chapters.len().max(1);
                    let target_ch = chapter.min(max - 1);
                    crate::features::epub::update::ensure_chapter_loaded(self, target_ch);
                    self.state.epub.markdown_state.scroll_y = scroll_y;
                }
                true
            }
            Some(crate::core::PreviewData::Pdf { .. }) => {
                self.state.pdf.scroll_y = scroll_y;
                self.state.pdf.scroll_controller.stop(scroll_y);
                self.state.pdf.smooth_scroll.stop(scroll_y);
                let count = self.state.pdf.page_count;
                if count > 0 && !self.state.pdf.page_y_offsets.is_empty() {
                    let vh = if self.state.pdf.viewport_height > 0.0 {
                        self.state.pdf.viewport_height
                    } else {
                        800.0
                    };
                    let page_index = crate::features::pdf::viewport::find_visible_page(
                        &self.state.pdf.page_y_offsets,
                        scroll_y,
                        vh,
                        0.3,
                    );
                    self.state
                        .pdf
                        .visible_page
                        .store(page_index, std::sync::atomic::Ordering::Relaxed);
                    self.state.pdf.current_page = page_index;
                    crate::features::pdf::update::promote_window_pages(
                        &mut self.state.pdf,
                        page_index,
                    );
                }
                true
            }
            _ => false,
        };

        if applies_content_scroll {
            iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset {
                    x: 0.0,
                    y: scroll_y,
                },
            )
        } else {
            Task::none()
        }
    }

    pub fn trigger_preload(&mut self) -> Task<Message> {
        if self.state.cache.max_bytes() == 0 {
            return Task::none();
        }

        let should_delay = self.state.is_rapid_navigating || !self.first_frame_rendered;

        let lookahead = crate::core::preloader::calculate_dynamic_lookahead(
            self.state.cache.current_bytes(),
            self.state.cache.max_bytes(),
        );

        let indices = crate::core::preloader::calculate_preload_window(
            self.state.current_index,
            self.state.playlist.len(),
            lookahead,
        );

        let registry = crate::engine::build_registry();
        let mut paths_to_preload = Vec::new();
        for idx in indices {
            if idx < self.state.playlist.len() {
                let path = self.state.playlist[idx].clone();
                if self.state.cache.peek(&path).is_none()
                    && !self.state.pending_preloads.contains(&path)
                    && crate::core::preloader::should_preload_file(&path, |p| {
                        registry.is_preloadable(p)
                    })
                {
                    self.state.pending_preloads.insert(path.clone());
                    paths_to_preload.push(path);
                }
            }
        }

        if paths_to_preload.is_empty() {
            return Task::none();
        }

        crate::log_debug!(
            "trigger_preload: queueing {} files for sequential background preload: {:?}",
            paths_to_preload.len(),
            paths_to_preload
        );

        let reg = self.registry.clone();
        let current_gen = self.state.generation_id.load(Ordering::Relaxed);
        let generation_id = self.state.generation_id.clone();

        let stream = iced::stream::channel(
            10,
            move |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::SinkExt;

                if should_delay {
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                    if generation_id.load(Ordering::Relaxed) != current_gen {
                        return;
                    }
                }

                for target_path in paths_to_preload {
                    if generation_id.load(Ordering::Relaxed) != current_gen {
                        break;
                    }

                    let _permit = crate::features::image::decode_semaphore()
                        .acquire()
                        .await
                        .ok();

                    if generation_id.load(Ordering::Relaxed) != current_gen {
                        break;
                    }

                    let reg_clone = reg.clone();
                    let path_clone = target_path.clone();
                    let gen_clone = generation_id.clone();

                    let content = tokio::task::spawn_blocking(move || {
                        if gen_clone.load(Ordering::Relaxed) != current_gen {
                            return None;
                        }
                        let parsed =
                            FilePreviewer::parse(&*reg_clone, Path::new(&path_clone)).ok()?;

                        if gen_clone.load(Ordering::Relaxed) != current_gen {
                            return None;
                        }

                        if let PreviewData::Image {
                            ref data,
                            width,
                            height,
                            ..
                        } = parsed
                        {
                            if gen_clone.load(Ordering::Relaxed) != current_gen {
                                return None;
                            }

                            let (handle, dec_w, dec_h) =
                                crate::features::image::decode_to_rgba_handle_downsampled(
                                    data,
                                    crate::features::image::MAX_PREVIEW_WIDTH,
                                    crate::features::image::MAX_PREVIEW_HEIGHT,
                                )
                                .unwrap_or_else(|| {
                                    (
                                        iced::widget::image::Handle::from_bytes(data.clone()),
                                        width,
                                        height,
                                    )
                                });
                            if gen_clone.load(Ordering::Relaxed) != current_gen {
                                return None;
                            }
                            let preview = std::sync::Arc::new(parsed);
                            return Some((
                                preview.clone(),
                                Some(crate::core::CachedContent::DecodedImage {
                                    preview: Some(preview),
                                    handle,
                                    width: dec_w,
                                    height: dec_h,
                                }),
                            ));
                        }

                        Some((std::sync::Arc::new(parsed), None))
                    })
                    .await
                    .ok()
                    .flatten();

                    drop(_permit);

                    if generation_id.load(Ordering::Relaxed) != current_gen {
                        break;
                    }

                    if let Some((preview_arc, decoded_cache)) = content {
                        let msg = crate::app::messages::NavigationMsg::PreloadCompleted {
                            path: target_path,
                            content: kglance_core::OpaquePayload::from_arc(preview_arc),
                            decoded_cache: decoded_cache.map(kglance_core::OpaquePayload::new),
                        }
                        .into();

                        if output.send(msg).await.is_err() {
                            break;
                        }
                    }
                }
            },
        );

        Task::run(stream, |msg| msg)
    }

    pub fn invalidate_render_generations(&self) {
        self.state.generation_id.fetch_add(1, Ordering::Relaxed);
        self.state
            .dir_sync_generation_id
            .fetch_add(1, Ordering::Relaxed);
        self.state.pdf.generation_id.fetch_add(1, Ordering::Relaxed);
        self.state
            .markdown
            .generation_id
            .fetch_add(1, Ordering::Relaxed);
        self.state
            .markdown
            .svg_generation_id
            .fetch_add(1, Ordering::Relaxed);
        self.state
            .epub
            .markdown_state
            .generation_id
            .fetch_add(1, Ordering::Relaxed);
        self.state
            .epub
            .markdown_state
            .svg_generation_id
            .fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn save_current_read_position(&mut self) {
        self.record_read_position();

        if self.state.read_positions_dirty {
            let _ = self.save_read_positions();
            self.state.read_positions_dirty = false;
        }
    }

    fn prepare_file_tasks(&mut self, path: &str, content: &Arc<PreviewData>) -> Vec<Task<Message>> {
        let mut tasks = self.prepare_markdown_tasks(content, path);
        tasks.extend(self.prepare_epub_tasks(content));

        if let Some(task) = self.prepare_pdf_task(content, path) {
            tasks.push(task);
        }

        if let Some(task) = self.prepare_typst_task(content, path) {
            tasks.push(task);
        }

        tasks.extend(self.prepare_media_tasks(path));

        if let Some(task) = self.prepare_sibling_scan_task(path) {
            tasks.push(task);
        }

        if matches!(content.as_ref(), PreviewData::Comic { .. }) {
            tasks.push(iced::widget::operation::scroll_to(
                iced::widget::Id::new(crate::features::comic::types::COMIC_CONTINUOUS_SCROLL_ID),
                iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
            ));
            tasks.push(iced::widget::operation::scroll_to(
                iced::widget::Id::new(crate::features::comic::types::COMIC_SINGLE_SCROLL_ID),
                iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
            ));
            if self.state.config.ui.comic_reading_mode.is_continuous() {
                tasks.push(crate::features::comic::update::load_continuous_window(self));
            }
        }

        if let PreviewData::Font { data, .. } = content.as_ref() {
            tasks.push(iced::font::load(data.clone()).map(|_| Message::None));
        }

        if let PreviewData::Image {
            data,
            width,
            height,
            ..
        } = content.as_ref()
        {
            if self.state.image.display_handle.is_none() {
                // Either downsampled preview is active (needs upgrade) or uncached (needs decode)
                let is_rapid_navigating = self.state.is_rapid_navigating;

                let delay_ms = if self.state.image.preview_handle.is_some() {
                    // Downsampled preview is already displayed on screen (<3ms).
                    // Debounce upgrade to full resolution (200ms) so rapid navigation skips it.
                    200
                } else if is_rapid_navigating {
                    // Uncached image during rapid navigation: debounce to avoid decoding skipped files
                    150
                } else {
                    0
                };

                let load_id_val = self.state.image.load_id.load(Ordering::Relaxed);
                let load_id_arc = self.state.image.load_id.clone();
                tasks.push(crate::features::image::spawn_decode_task_delayed(
                    data.clone(),
                    load_id_val,
                    load_id_arc,
                    delay_ms,
                ));
            } else if !self.state.cache.contains(path)
                && let Some(ref handle) = self.state.image.display_handle
            {
                self.state.cache.put(
                    path.to_string(),
                    crate::core::CachedContent::DecodedImage {
                        preview: Some(Arc::clone(content)),
                        handle: handle.clone(),
                        width: *width,
                        height: *height,
                    },
                );
            }
        }

        if let PreviewData::Json {
            nodes,
            pretty,
            has_parse_error,
            ..
        } = content.as_ref()
        {
            let cache_hit = self.state.cache.contains(path);
            if !cache_hit {
                log_debug!("JSON parse cache MISS for {}, storing in cache", path);
                self.state.cache.put(
                    path.to_string(),
                    crate::core::CachedContent::ParsedJson {
                        preview: Some(Arc::clone(content)),
                        nodes: nodes.clone(),
                        pretty: pretty.clone(),
                        has_error: *has_parse_error,
                    },
                );
            }
        }

        match content.as_ref() {
            PreviewData::Image { .. } | PreviewData::Json { .. } => {}
            _ => {
                if !self.state.cache.contains(path) {
                    self.state.cache.put(
                        path.to_string(),
                        crate::core::CachedContent::Preview(Arc::clone(content)),
                    );
                }
            }
        }

        tasks
    }

    pub fn handle_file_loaded(&mut self, path: String, content: Arc<PreviewData>) -> Task<Message> {
        let was_unsupported = matches!(
            self.current_content.as_deref(),
            Some(PreviewData::Unsupported(_))
        );
        let is_unsupported = matches!(content.as_ref(), PreviewData::Unsupported(_));
        let resize_target = if self.window_id.is_some()
            && (content.supports_custom_initial_size() || was_unsupported)
        {
            let target_size = content.initial_window_size(&self.state);
            (target_size.width > 0.0 && target_size.height > 0.0).then_some(target_size)
        } else {
            None
        };

        if was_unsupported
            && !is_unsupported
            && let Some(target_size) = resize_target
        {
            self.state.window_width = target_size.width;
            self.state.window_height = target_size.height;
            self.state.current_window_size = target_size;
            self.state.markdown.viewport_height = target_size.height;
            self.state.epub.markdown_state.viewport_height = target_size.height;
            self.recalc_grid_cols();
        }

        self.state.pending_preloads.clear();
        self.invalidate_render_generations();
        self.save_current_read_position();
        self.update_loaded_file_state(&path, &content);

        let mut tasks = self.prepare_file_tasks(&path, &content);
        if let Some(id) = self.window_id
            && let Some(target_size) = resize_target
        {
            self.pending_programmatic_resize = Some(target_size);
            if is_unsupported != was_unsupported {
                if is_unsupported {
                    tasks.push(iced::window::set_min_size(
                        id,
                        Some(PreviewData::UNSUPPORTED_WINDOW_SIZE),
                    ));
                    tasks.push(iced::window::resize(id, target_size));
                } else {
                    tasks.push(iced::window::resize(id, target_size));
                    tasks.push(iced::window::set_min_size(
                        id,
                        Some(self.state.window_min_size),
                    ));
                }
            } else {
                tasks.push(iced::window::resize(id, target_size));
            }
        }
        tasks.push(self.restore_read_position_for(&path));
        tasks.push(self.trigger_preload());

        Task::batch(tasks)
    }

    fn update_loaded_file_state(&mut self, path: &str, content: &Arc<PreviewData>) {
        self.state.file_name = path.to_string();
        let path_obj = std::path::Path::new(path);
        if path_obj.is_dir() {
            self.state.active_dir = Some(path_obj.to_path_buf());
        } else if let Some(parent) = path_obj.parent() {
            self.state.active_dir = Some(parent.to_path_buf());
        }
        self.state.content_ready = true;
        self.state.is_loading = false;

        if let Some(ref watcher) = self.file_watcher {
            let _ = watcher
                .cmd_tx
                .send(crate::core::file_watcher::WatchCommand::Watch(
                    std::path::PathBuf::from(path),
                ));
        }

        content.populate_state(&mut self.state);
        self.current_content = Some(Arc::clone(content));
    }

    pub(crate) fn spawn_mermaid_render_tasks(&self, blocks: &[Block]) -> Vec<Task<Message>> {
        let mut tasks = Vec::new();
        let current_gen = self.state.markdown.generation_id.load(Ordering::Relaxed);
        let mermaid_renderer = self.state.config.ui.mermaid_renderer;
        let mermaid_theme =
            crate::parsers::markdown::MermaidTheme::from_is_dark(self.state.app_theme.is_dark());

        for (i, block) in blocks.iter().enumerate() {
            if let Block::Mermaid {
                lines,
                rendered: None,
            } = block
            {
                log_debug!("Spawning async render for Mermaid block[{}]", i);
                let code = lines.join("\n");
                let gen_arc = Arc::clone(&self.state.markdown.generation_id);
                tasks.push(Task::perform(
                    async move {
                        if gen_arc.load(Ordering::Relaxed) != current_gen {
                            return crate::app::messages::MarkdownMsg::MermaidBlockRendered {
                                generation_id: current_gen,
                                index: i,
                                png_bytes: None,
                            }
                            .into();
                        }

                        let png = tokio::task::spawn_blocking(move || {
                            if gen_arc.load(Ordering::Relaxed) != current_gen {
                                return None;
                            }
                            crate::parsers::markdown::render_mermaid_to_png(
                                &code,
                                None,
                                mermaid_renderer,
                                mermaid_theme,
                            )
                        })
                        .await
                        .ok()
                        .flatten();
                        crate::app::messages::MarkdownMsg::MermaidBlockRendered {
                            generation_id: current_gen,
                            index: i,
                            png_bytes: png,
                        }
                        .into()
                    },
                    |msg| msg,
                ));
            }
        }
        tasks
    }

    pub(crate) fn spawn_svg_render_tasks(
        &self,
        blocks: &[Block],
        gen_arc: Arc<std::sync::atomic::AtomicUsize>,
    ) -> Vec<Task<Message>> {
        crate::features::markdown::view::components::image::spawn_svg_render_tasks(
            blocks,
            gen_arc,
            self.state.app_theme,
        )
    }

    fn prepare_markdown_tasks(&self, content: &PreviewData, file_path: &str) -> Vec<Task<Message>> {
        let mut tasks = Vec::new();
        let current_gen = self.state.markdown.generation_id.load(Ordering::Relaxed);
        if let PreviewData::Markdown { blocks, .. } = content {
            tasks.extend(self.spawn_mermaid_render_tasks(blocks));
            tasks.extend(self.spawn_svg_render_tasks(
                blocks,
                Arc::clone(&self.state.markdown.svg_generation_id),
            ));

            let image_paths = crate::features::markdown::parser::collect_all_image_paths(blocks);
            let gen_arc = self.state.markdown.generation_id.clone();
            let base_file = Some(file_path.to_string());
            for path_str in image_paths {
                tasks.push(crate::features::markdown::spawn_image_load_task(
                    path_str,
                    base_file.clone(),
                    gen_arc.clone(),
                    current_gen,
                ));
            }

            let math_formulas =
                crate::features::markdown::parser::collect_all_math_formulas(blocks);
            if !math_formulas.is_empty() {
                let text_color = self.state.app_theme.palette().base.text;
                let r = (text_color.r * 255.0).round() as u8;
                let g = (text_color.g * 255.0).round() as u8;
                let b = (text_color.b * 255.0).round() as u8;
                tasks.push(crate::features::markdown::spawn_math_prewarm_task(
                    math_formulas,
                    self.state.font_size,
                    (r, g, b),
                    gen_arc,
                    current_gen,
                ));
            }
        }
        tasks
    }

    fn prepare_epub_tasks(&self, content: &PreviewData) -> Vec<Task<Message>> {
        let mut tasks = Vec::new();
        let current_gen = self
            .state
            .epub
            .markdown_state
            .generation_id
            .load(Ordering::Relaxed);
        if let PreviewData::Epub {
            chapters,
            active_chapter,
            ..
        } = content
        {
            let blocks: Vec<&Block> = if self.state.config.ui.epub_reading_mode
                == crate::core::config::EpubReadingMode::Continuous
            {
                self.state.epub.continuous_blocks.iter().collect()
            } else if let Some(ch) = chapters.get(*active_chapter) {
                ch.blocks.iter().collect()
            } else {
                Vec::new()
            };

            let active_blocks = self
                .state
                .epub
                .active_blocks(self.state.config.ui.epub_reading_mode);
            tasks.extend(self.spawn_svg_render_tasks(
                active_blocks,
                Arc::clone(&self.state.epub.markdown_state.svg_generation_id),
            ));

            let mut all_image_paths = Vec::new();
            for block in &blocks {
                crate::features::markdown::parser::collect_image_paths(block, &mut all_image_paths);
            }
            all_image_paths.sort();
            all_image_paths.dedup();

            let gen_arc = self.state.epub.markdown_state.generation_id.clone();
            for path_str in all_image_paths {
                if crate::core::net::is_remote_url(&path_str) {
                    tasks.push(crate::features::markdown::spawn_image_load_task(
                        path_str,
                        None,
                        gen_arc.clone(),
                        current_gen,
                    ));
                }
            }

            let mut all_math_formulas = Vec::new();
            for block in &blocks {
                crate::features::markdown::parser::collect_math_formulas(
                    block,
                    &mut all_math_formulas,
                );
            }
            all_math_formulas.sort();
            all_math_formulas.dedup();

            if !all_math_formulas.is_empty() {
                let text_color = self.state.app_theme.palette().base.text;
                let r = (text_color.r * 255.0).round() as u8;
                let g = (text_color.g * 255.0).round() as u8;
                let b = (text_color.b * 255.0).round() as u8;
                tasks.push(crate::features::markdown::spawn_math_prewarm_task(
                    all_math_formulas,
                    self.state.font_size,
                    (r, g, b),
                    gen_arc,
                    current_gen,
                ));
            }
        }
        tasks
    }

    fn prepare_pdf_task(&mut self, content: &PreviewData, path: &str) -> Option<Task<Message>> {
        if !matches!(content, PreviewData::Pdf { .. }) {
            return None;
        }

        let session_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as usize)
            .unwrap_or(0);
        let disk_cache = crate::features::pdf::PdfDiskCache::new(session_id)
            .ok()
            .map(std::sync::Arc::new);
        self.state.pdf.disk_cache = disk_cache.clone();

        if let PreviewData::Pdf {
            data,
            width,
            height,
            ..
        } = content
            && !data.is_empty()
            && !self.state.pdf.pages.is_empty()
        {
            if let Some(ref dc) = disk_cache {
                let _ = dc.save_page_with_meta(0, data, *width, *height);
            }
            let handle = iced::widget::image::Handle::from_bytes(data.clone());
            self.state.pdf.pages.insert(
                0,
                crate::core::PageCacheEntry {
                    width: *width,
                    height: *height,
                    handle,
                },
                0,
            );
        }

        if self.state.pdf.page_count > 0 {
            let page_count = self.state.pdf.page_count;
            let pdf_path = path.to_string();
            let visible_page = self.state.pdf.visible_page.clone();
            let generation_id = self.state.pdf.generation_id.clone();

            let visible_thumb_page = self.state.pdf.visible_thumb_page.clone();
            let thumb_generation_id = self.state.pdf.thumb_generation_id.clone();
            let thumb_task = if self.state.pdf.sidebar_visible
                && self.state.pdf.sidebar_mode == crate::core::types::PdfSidebarMode::Thumbnails
            {
                Some(crate::features::pdf::handler::lazy_load_thumbnails(
                    pdf_path.clone(),
                    page_count,
                    visible_thumb_page,
                    thumb_generation_id,
                ))
            } else {
                None
            };

            if page_count > 1 {
                self.state.pdf.active_page_tasks =
                    self.state.pdf.active_page_tasks.saturating_add(1);
                let page_task = crate::features::pdf::handler::lazy_load_pages(
                    pdf_path,
                    page_count,
                    visible_page,
                    generation_id,
                    disk_cache,
                );
                if let Some(tt) = thumb_task {
                    Some(Task::batch([page_task, tt]))
                } else {
                    Some(page_task)
                }
            } else {
                thumb_task
            }
        } else {
            None
        }
    }

    fn prepare_typst_task(&mut self, content: &PreviewData, path: &str) -> Option<Task<Message>> {
        if !matches!(content, PreviewData::Typst { .. }) {
            return None;
        }

        let session_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as usize)
            .unwrap_or(0);
        let disk_cache = crate::features::pdf::PdfDiskCache::new(session_id)
            .ok()
            .map(std::sync::Arc::new);
        self.state.pdf.disk_cache = disk_cache.clone();

        if let PreviewData::Typst {
            data,
            width,
            height,
            page_count,
            ..
        } = content
            && !data.is_empty()
            && !self.state.pdf.pages.is_empty()
            && *page_count > 0
        {
            if let Some(ref dc) = disk_cache {
                let _ = dc.save_page_with_meta(0, data, *width, *height);
            }
            let handle = iced::widget::image::Handle::from_bytes(data.clone());
            self.state.pdf.pages.insert(
                0,
                crate::core::PageCacheEntry {
                    width: *width,
                    height: *height,
                    handle,
                },
                0,
            );
        }

        if self.state.pdf.page_count > 0 && self.state.typst.error.is_none() {
            let page_count = self.state.pdf.page_count;
            let typst_path = path.to_string();
            let visible_page = self.state.pdf.visible_page.clone();
            let generation_id = self.state.pdf.generation_id.clone();

            let thumb_task = if self.state.pdf.sidebar_visible
                && self.state.pdf.sidebar_mode == crate::core::types::PdfSidebarMode::Thumbnails
            {
                Some(crate::features::typst::handler::lazy_load_typst_thumbnails(
                    typst_path.clone(),
                    page_count,
                    self.state.pdf.visible_thumb_page.clone(),
                    self.state.pdf.thumb_generation_id.clone(),
                ))
            } else {
                None
            };

            if page_count > 1 {
                self.state.pdf.active_page_tasks =
                    self.state.pdf.active_page_tasks.saturating_add(1);
                let page_task = crate::features::typst::handler::lazy_load_typst_pages(
                    typst_path,
                    page_count,
                    visible_page,
                    generation_id,
                    disk_cache,
                );
                if let Some(tt) = thumb_task {
                    Some(Task::batch([page_task, tt]))
                } else {
                    Some(page_task)
                }
            } else {
                thumb_task
            }
        } else {
            None
        }
    }

    fn prepare_media_tasks(&mut self, path: &str) -> Vec<Task<Message>> {
        let mut tasks = Vec::new();
        let is_video = has_extension(path, crate::features::video::parser::EXTENSIONS);

        let is_audio = has_extension(path, crate::features::audio::parser::EXTENSIONS);

        self.state.media.has_video = is_video;
        self.state.media.error = None;
        self.state.media.current_subtitle_text = None;
        self.state.media.subtitle_tracks.clear();
        self.state.media.active_subtitle_track = None;
        self.state.media.subtitles_enabled = false;
        self.state.audio.error = None;

        self.clear_media();

        if is_video {
            match crate::features::video::handler::load_video(path) {
                Ok(mut video) => {
                    let vol = if self.state.media.muted {
                        0.0
                    } else {
                        self.state.media.volume as f64
                    };
                    video.set_volume(vol);
                    self.state.media.playing = true;
                    self.video = Some(video);
                }
                Err(e) => {
                    crate::log_error!("Failed to load video: {e}");
                    self.state.media.error = Some(e);
                    self.video = None;
                }
            }
        }

        if is_audio {
            match crate::features::audio::AudioPlayer::new(path, self.state.audio.duration_secs) {
                Ok(player) => {
                    let vol = if self.state.audio.muted {
                        0.0
                    } else {
                        self.state.audio.volume as f64
                    };
                    player.set_volume(vol);
                    self.state.audio.playing = true;
                    self.audio = Some(player);
                }
                Err(e) => {
                    crate::log_error!("Failed to load audio: {e}");
                    self.state.audio.error = Some(e);
                    self.audio = None;
                }
            }
        }

        if is_video {
            let thumb_path = path.to_string();
            tasks.push(Task::perform(
                async move {
                    let data = tokio::task::spawn_blocking(move || {
                        crate::parsers::video::extract_video_thumbnail(std::path::Path::new(
                            &thumb_path,
                        ))
                    })
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                    crate::app::messages::MediaMsg::VideoThumbnailLoaded { data }.into()
                },
                |msg| msg,
            ));

            let sub_path = path.to_string();
            tasks.push(Task::perform(
                async move {
                    let tracks = tokio::task::spawn_blocking(move || {
                        crate::features::video::subtitles::discover_and_load_subtitles(
                            std::path::Path::new(&sub_path),
                        )
                    })
                    .await
                    .unwrap_or_default();
                    crate::app::messages::MediaMsg::SubtitlesLoaded { tracks }.into()
                },
                |msg| msg,
            ));
        }

        tasks
    }

    fn prepare_window_tasks(&mut self) -> Vec<Task<Message>> {
        if self.is_daemon {
            if let Some(id) = self.window_id {
                let _ = crate::core::kwin::is_on_current_desktop_sync();
                vec![
                    iced::window::set_mode(id, iced::window::Mode::Windowed),
                    iced::window::gain_focus(id),
                ]
            } else if !self.is_window_opening {
                self.is_window_opening = true;
                vec![self.create_new_window()]
            } else {
                vec![]
            }
        } else if let Some(id) = self.window_id {
            vec![iced::window::gain_focus(id)]
        } else {
            vec![]
        }
    }

    fn prepare_sibling_scan_task(&mut self, path: &str) -> Option<Task<Message>> {
        if self.state.playlist.len() <= 1 {
            let scan_path = path.to_string();
            let defer = !self.first_frame_rendered;
            let current_gen = self.state.generation_id.load(Ordering::Relaxed);
            let generation_id = self.state.generation_id.clone();
            Some(Task::perform(
                async move {
                    if defer {
                        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                        if generation_id.load(Ordering::Relaxed) != current_gen {
                            return crate::app::messages::NavigationMsg::SiblingFilesLoaded(
                                Vec::new(),
                            )
                            .into();
                        }
                    }
                    let files = tokio::task::spawn_blocking(move || {
                        let registry = crate::engine::build_registry();
                        crate::core::navigation::scan_sibling_files(&scan_path, |p| {
                            registry.parsers.iter().any(|parser| parser.is_supported(p))
                        })
                    })
                    .await
                    .unwrap_or_default();
                    crate::app::messages::NavigationMsg::SiblingFilesLoaded(files).into()
                },
                |msg| msg,
            ))
        } else {
            None
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        update::update(self, message)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let preview_body = if self.state.is_loading {
            crate::ui::views::view_loading(
                &self.state.file_name,
                self.state.spinner_angle,
                self.state.app_theme,
            )
        } else if let Some(content) = self.content() {
            match content {
                PreviewData::Text { .. } => crate::ui::views::view_text(
                    &self.state.text,
                    self.state.app_theme,
                    self.state.font_size,
                    self.state.config.ui.font_family.as_deref(),
                    self.state.config.ui.font_family_mono.as_deref(),
                    self.state.config.ui.word_wrap,
                ),
                PreviewData::Markdown { blocks, .. } => {
                    let base = crate::ui::views::view_markdown(
                        blocks,
                        &self.state.markdown,
                        self.state.font_size,
                        self.state.app_theme,
                        self.state.config.ui.font_family.as_deref(),
                        self.state.config.ui.font_family_mono.as_deref(),
                        self.state.markdown_max_text_width(),
                        self.state.config.ui.ruby_display_mode,
                        self.state.config.ui.markdown_line_break_mode,
                        self.state.window_width,
                    );
                    if let Some(lb) = &self.state.markdown.video_lightbox {
                        iced::widget::stack![
                            base,
                            crate::features::lightbox::view_video_lightbox(
                                lb,
                                self.video.as_ref(),
                                self.state.app_theme.palette(),
                            )
                        ]
                        .into()
                    } else {
                        base
                    }
                }
                PreviewData::Image { .. } => crate::ui::views::view_image(
                    &self.state.image,
                    self.state.config.ui.font_family.as_deref(),
                ),
                PreviewData::Font {
                    name,
                    family,
                    post_script_name,
                    weight,
                    is_italic,
                    metadata,
                    ..
                } => crate::ui::views::view_font(
                    name,
                    family,
                    post_script_name.as_deref(),
                    *weight,
                    *is_italic,
                    metadata,
                    self.state.app_theme,
                ),
                PreviewData::Pdf { .. } => crate::ui::views::view_pdf(
                    &self.state.pdf,
                    self.state.font_size,
                    self.state.app_theme,
                ),
                PreviewData::Typst { .. } => crate::ui::views::view_typst(
                    &self.state.typst,
                    &self.state.pdf,
                    self.state.app_theme,
                    self.state.font_size,
                    self.state.config.ui.font_family_mono.as_deref(),
                    self.state.config.ui.word_wrap,
                ),
                PreviewData::Folder { .. } => crate::ui::views::view_folder(
                    &self.state.folder,
                    self.state.app_theme,
                    self.state.config.ui.font_family.as_deref(),
                ),
                PreviewData::Spreadsheet { .. } => crate::ui::views::view_spreadsheet(
                    &self.state.spreadsheet,
                    self.state.font_size,
                    self.state.app_theme,
                    self.state.config.ui.font_family.as_deref(),
                ),
                PreviewData::Json { .. } => crate::ui::views::view_json(
                    &self.state.json,
                    self.state.font_size,
                    self.state.app_theme,
                    self.state.config.ui.font_family.as_deref(),
                    self.state.config.ui.font_family_mono.as_deref(),
                    self.state.config.ui.word_wrap,
                    self.state.config.ui.json_tree_view,
                ),
                PreviewData::Epub { .. } => {
                    let base = crate::ui::views::view_epub(
                        &self.state.epub,
                        self.state.font_size,
                        self.state.app_theme,
                        self.state.config.ui.epub_font_family.as_deref().or(self
                            .state
                            .config
                            .ui
                            .font_family
                            .as_deref()),
                        self.state.config.ui.font_family_mono.as_deref(),
                        self.state.config.ui.max_text_width,
                        self.state.config.ui.ruby_display_mode,
                        self.state.config.ui.epub_override_book_font,
                        self.state.config.ui.epub_reading_mode,
                        self.state.window_width,
                    );
                    if let Some(lb) = &self.state.epub.markdown_state.video_lightbox {
                        iced::widget::stack![
                            base,
                            crate::features::lightbox::view_video_lightbox(
                                lb,
                                self.video.as_ref(),
                                self.state.app_theme.palette(),
                            )
                        ]
                        .into()
                    } else {
                        base
                    }
                }
                PreviewData::Audio { .. } => crate::ui::views::view_audio(&self.state.audio),
                PreviewData::Media {
                    thumbnail_or_waveform,
                    width,
                    height,
                    ..
                } => crate::ui::views::view_media(
                    &self.state.media,
                    thumbnail_or_waveform,
                    self.video.as_ref(),
                    *width,
                    *height,
                ),
                PreviewData::Model3d(mesh) => crate::ui::views::view_model3d(&self.state, mesh),
                PreviewData::Notebook(data) => crate::ui::views::view_notebook(
                    data,
                    &self.state.markdown,
                    self.state.font_size,
                    self.state.app_theme,
                    self.state.config.ui.font_family.as_deref(),
                    self.state.config.ui.font_family_mono.as_deref(),
                    self.state.config.ui.max_text_width,
                    self.state.window_width,
                ),
                PreviewData::Comic { .. } => crate::features::comic::view_comic(
                    &self.state.comic,
                    self.state.config.ui.comic_reading_mode,
                    self.state.app_theme,
                    self.state.config.ui.font_family.as_deref(),
                ),
                PreviewData::Unsupported(info) => crate::ui::views::view_unsupported(
                    info,
                    self.state.app_theme,
                    self.state.config.ui.font_family.as_deref(),
                    self.state.config.ui.font_family_mono.as_deref(),
                ),
                PreviewData::Error(err) => iced::widget::text(err)
                    .size(crate::ui::theme::tokens::typography::DISPLAY)
                    .into(),
            }
        } else if !self.state.file_name.is_empty() {
            crate::ui::views::view_loading(
                &self.state.file_name,
                self.state.spinner_angle,
                self.state.app_theme,
            )
        } else {
            iced::widget::text("No file loaded.")
                .size(crate::ui::theme::tokens::typography::DISPLAY)
                .into()
        };

        let hide_footer = matches!(self.content(), Some(PreviewData::Unsupported(_)));
        let window =
            crate::ui::window::view_window_with_options(&self.state, preview_body, hide_footer);
        let is_mod = self.ctrl_held;
        let has_lightbox = self.state.lightbox.is_some()
            || self.state.epub.lightbox.is_some()
            || self.state.markdown.video_lightbox.is_some()
            || self.state.epub.markdown_state.video_lightbox.is_some();
        let can_drag_out = !self.state.show_trash_confirm_dialog
            && (has_lightbox
                || (!self.state.file_name.is_empty()
                    && matches!(self.state.view_mode, crate::core::ViewMode::Detail)));
        let drag_filtered = kglance_ui::drag_out::DragOutFilter::new(window)
            .ctrl_held(is_mod)
            .enabled(can_drag_out)
            .on_drag_out(|| crate::app::messages::ActionMsg::StartDragOut.into());
        kglance_ui::scroll_pane::ScrollFilter::new(drag_filtered, is_mod).into()
    }

    /// Variant for [`iced::daemon`] which requires a `window::Id` parameter.
    pub fn view_daemon(&self, window_id: iced::window::Id) -> Element<'_, Message> {
        if self.settings_window_id == Some(window_id) {
            crate::ui::window::view_settings_window(&self.state)
        } else {
            self.view()
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let dbus_sub = subscription::from_recipe(crate::dbus::recipe::DaemonRecipe::new(
            self.daemon_rx.clone(),
        ));

        let event_sub = iced::window::events()
            .map(|(id, event)| crate::app::messages::SystemMsg::WindowEvent(id, event).into());

        let resize_sub = iced_window::resize_events().map(|(id, size)| {
            crate::app::messages::SystemMsg::WindowResized(id, size.width, size.height).into()
        });

        let global_event_sub = iced::event::listen_with(|event, status, window_id| match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if matches!(status, iced::event::Status::Captured) {
                    None
                } else {
                    Some(
                        crate::app::messages::SystemMsg::KeyPressed(window_id, key, modifiers)
                            .into(),
                    )
                }
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyReleased {
                key, modifiers, ..
            }) => {
                if matches!(status, iced::event::Status::Captured) {
                    None
                } else {
                    Some(
                        crate::app::messages::SystemMsg::KeyReleased(window_id, key, modifiers)
                            .into(),
                    )
                }
            }
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(modifiers)) => {
                Some(Message::ModifiersUpdated(window_id, modifiers))
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                Some(Message::MouseMoved(window_id, position.x, position.y))
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                if matches!(status, iced::event::Status::Captured) {
                    None
                } else {
                    Some(Message::MousePressed(window_id, 0.0, 0.0))
                }
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))
            | iced::Event::Mouse(iced::mouse::Event::CursorLeft)
            | iced::Event::Window(iced::window::Event::Unfocused) => {
                Some(Message::MouseReleased(window_id))
            }
            iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) => {
                let (dx, dy) = match delta {
                    iced::mouse::ScrollDelta::Lines { x, y } => (x * 80.0, y * 80.0),
                    iced::mouse::ScrollDelta::Pixels { x, y } => (
                        x * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER,
                        y * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER,
                    ),
                };
                Some(Message::ScrollDelta {
                    window_id,
                    x: dx,
                    y: dy,
                })
            }
            _ => None,
        });

        let file_watcher_sub = if let Some(ref watcher) = self.file_watcher {
            subscription::from_recipe(crate::core::file_watcher::FileWatcherRecipe::new(
                watcher.events.clone(),
            ))
            .map(|event| match event {
                crate::core::file_watcher::WatchedEvent::ActiveFileModified(path) => {
                    crate::app::messages::SystemMsg::ActiveFileModified(
                        path.to_string_lossy().to_string(),
                    )
                    .into()
                }
                crate::core::file_watcher::WatchedEvent::ActiveFileDeleted(path) => {
                    crate::app::messages::SystemMsg::ActiveFileDeleted(
                        path.to_string_lossy().to_string(),
                    )
                    .into()
                }
                crate::core::file_watcher::WatchedEvent::DirectoryChanged(dir) => {
                    crate::app::messages::SystemMsg::DirectoryChanged(dir).into()
                }
            })
        } else {
            Subscription::none()
        };

        let auto_scroll_sub = if crate::features::markdown::update::active_markdown_state(self)
            .auto_scroll_delta
            .is_some()
        {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::MarkdownMsg::AutoScrollTick.into())
        } else {
            Subscription::none()
        };

        let text_auto_scroll_sub = if self.state.text.auto_scroll_delta.is_some() {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::TextMsg::AutoScrollTick.into())
        } else {
            Subscription::none()
        };

        let spreadsheet_auto_scroll_sub = if self.state.spreadsheet.auto_scroll_delta_y.is_some()
            || self.state.spreadsheet.auto_scroll_delta_x.is_some()
        {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::SpreadsheetMsg::AutoScrollTick.into())
        } else {
            Subscription::none()
        };

        let pdf_auto_scroll_sub = if self.state.pdf.auto_scroll_delta.is_some() {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::PdfMsg::AutoScrollTick.into())
        } else {
            Subscription::none()
        };

        let result_auto_scroll_sub = if matches!(
            self.state.selection_menu,
            crate::core::SelectionMenuState::Result {
                auto_scroll_delta: Some(_),
                ..
            }
        ) {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::SelectionMenuMsg::ResultAutoScrollTick.into())
        } else {
            Subscription::none()
        };

        let smooth_scroll_sub = if self.is_active_smooth_scrolling() {
            iced::window::frames().map(crate::app::messages::Message::SmoothScrollTick)
        } else {
            Subscription::none()
        };

        let read_positions_sub = if self.state.read_positions_dirty {
            iced::time::every(std::time::Duration::from_secs(1))
                .map(|_| crate::app::messages::SystemMsg::ReadPositionsTick.into())
        } else {
            Subscription::none()
        };

        let audio_tick_sub = if self.state.audio.playing {
            iced::time::every(std::time::Duration::from_millis(100))
                .map(|_| crate::app::messages::AudioMsg::Tick.into())
        } else {
            Subscription::none()
        };

        let is_epub = matches!(self.content(), Some(PreviewData::Epub { .. }));
        let has_markdown_anim = if is_epub {
            !self.state.epub.markdown_state.animated_gifs.is_empty()
        } else {
            !self.state.markdown.animated_gifs.is_empty()
        };

        let gui_open = !self.is_daemon || self.is_gui_open.load(Ordering::Relaxed);

        let spinner_sub = if self.state.is_loading && gui_open {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::SystemMsg::SpinnerTick.into())
        } else if !self.state.toasts.is_empty() && gui_open {
            iced::time::every(std::time::Duration::from_millis(50))
                .map(|_| crate::app::messages::SystemMsg::SpinnerTick.into())
        } else {
            Subscription::none()
        };

        let markdown_anim_sub = if has_markdown_anim && gui_open {
            iced::time::every(std::time::Duration::from_millis(30))
                .map(|_| crate::app::messages::MarkdownMsg::AnimationTick.into())
        } else {
            Subscription::none()
        };

        let image_anim_sub = if self.state.image.animated_gif.is_some() && gui_open {
            iced::time::every(std::time::Duration::from_millis(30))
                .map(|_| crate::app::messages::ImageMsg::AnimationTick.into())
        } else {
            Subscription::none()
        };

        let is_model3d = matches!(self.content(), Some(PreviewData::Model3d { .. }));
        let model3d_anim_sub = if is_model3d && self.state.model3d.auto_rotate && gui_open {
            iced::time::every(std::time::Duration::from_millis(16))
                .map(|_| crate::app::messages::Model3dMsg::Tick.into())
        } else {
            Subscription::none()
        };

        let frame_sub =
            if self.bench_start_time.is_some() || (!self.first_frame_rendered && gui_open) {
                iced::window::frames()
                    .map(|now| crate::app::messages::SystemMsg::FrameRendered(now).into())
            } else {
                Subscription::none()
            };

        let menu_sub = subscription::from_recipe(
            crate::dbus::recipe_global_menu::GlobalMenuRecipe::new(self.menu_action_rx.clone()),
        );

        let system_theme_sub = if self.state.is_auto_theme() {
            Subscription::run(crate::core::system_theme::color_scheme_changes)
                .map(|dark| crate::app::messages::SystemMsg::SystemColorScheme(dark).into())
        } else {
            Subscription::none()
        };

        Subscription::batch(vec![
            system_theme_sub,
            dbus_sub,
            event_sub,
            resize_sub,
            global_event_sub,
            file_watcher_sub,
            auto_scroll_sub,
            text_auto_scroll_sub,
            spreadsheet_auto_scroll_sub,
            pdf_auto_scroll_sub,
            result_auto_scroll_sub,
            smooth_scroll_sub,
            read_positions_sub,
            audio_tick_sub,
            spinner_sub,
            markdown_anim_sub,
            image_anim_sub,
            model3d_anim_sub,
            frame_sub,
            menu_sub,
        ])
    }

    pub(crate) fn is_active_smooth_scrolling(&self) -> bool {
        match self.content() {
            Some(
                crate::core::PreviewData::Markdown { .. }
                | crate::core::PreviewData::Epub { .. }
                | crate::core::PreviewData::Notebook { .. },
            ) => {
                let md = crate::features::markdown::update::active_markdown_state(self);
                md.smooth_scroll.is_animating
                    || md.scroll_controller.is_animating()
                    || md.scroll_controller.state() == crate::core::scroll::GestureState::Dragging
            }
            Some(crate::core::PreviewData::Pdf { .. }) => {
                let pdf = crate::features::pdf::update::active_pdf_state(self);
                pdf.smooth_scroll.is_animating
                    || pdf.scroll_controller.is_animating()
                    || pdf.scroll_controller.state() == crate::core::scroll::GestureState::Dragging
            }
            Some(crate::core::PreviewData::Typst { .. }) => {
                if self.state.typst.show_source || self.state.typst.error.is_some() {
                    let text = &self.state.typst.source_text;
                    text.smooth_scroll.is_animating
                        || text.scroll_controller.is_animating()
                        || text.scroll_controller.state()
                            == crate::core::scroll::GestureState::Dragging
                } else {
                    let pdf = crate::features::pdf::update::active_pdf_state(self);
                    pdf.smooth_scroll.is_animating
                        || pdf.scroll_controller.is_animating()
                        || pdf.scroll_controller.state()
                            == crate::core::scroll::GestureState::Dragging
                }
            }
            Some(crate::core::PreviewData::Text { .. }) => {
                let text = &self.state.text;
                text.smooth_scroll.is_animating
                    || text.scroll_controller.is_animating()
                    || text.scroll_controller.state() == crate::core::scroll::GestureState::Dragging
            }
            Some(crate::core::PreviewData::Json { .. }) => {
                if !self.state.config.ui.json_tree_view {
                    let text = &self.state.json.raw_text;
                    text.smooth_scroll.is_animating
                        || text.scroll_controller.is_animating()
                        || text.scroll_controller.state()
                            == crate::core::scroll::GestureState::Dragging
                } else {
                    let json = &self.state.json;
                    json.smooth_scroll.is_animating
                        || json.scroll_controller.is_animating()
                        || json.scroll_controller.state()
                            == crate::core::scroll::GestureState::Dragging
                }
            }
            Some(crate::core::PreviewData::Spreadsheet { .. }) => {
                let sheet = &self.state.spreadsheet;
                sheet.smooth_scroll.is_animating()
                    || sheet.scroll_controller.is_animating()
                    || sheet.scroll_controller.state()
                        == crate::core::scroll::GestureState::Dragging
                    || sheet.smooth_scroll_x.is_animating()
                    || sheet.scroll_controller_x.is_animating()
                    || sheet.scroll_controller_x.state()
                        == crate::core::scroll::GestureState::Dragging
            }
            _ => false,
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::from(self.state.app_theme)
    }

    /// Variant for [`iced::daemon`] which requires a `window::Id` parameter.
    pub fn theme_daemon(&self, _window_id: iced::window::Id) -> Theme {
        self.theme()
    }
}

mod host_impls;

#[cfg(test)]
pub(crate) mod test_util {
    use super::*;

    pub fn test_app(content: Option<PreviewData>) -> KglanceApp {
        let mut state = KglanceState::default();
        if let Some(ref c) = content {
            c.populate_state(&mut state);
        }
        let registry = std::sync::Arc::new(ParserRegistry::new());
        KglanceApp {
            state,
            registry,
            daemon_rx: std::sync::Arc::new(std::sync::Mutex::new(None)),
            is_daemon: false,
            is_gui_open: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            window_id: None,
            settings_window_id: None,
            is_window_opening: false,
            last_titlebar_click: None,
            current_content: content.map(Arc::new),
            video: None,
            audio: None,
            ctrl_held: false,
            shift_held: false,
            pending_g: false,
            pending_home: false,
            file_watcher: None,
            config_path: None,
            config_load_failed: false,
            read_positions_path: None,
            window_state_path: None,
            bench_start_time: None,
            is_bench_mode: false,
            perf_tx: None,
            global_menu: None,
            menu_handle: None,
            menu_action_rx: Arc::new(tokio::sync::Mutex::new(None)),
            last_menu_sync: None,
            first_frame_rendered: true,
            global_menu_attached: false,
            pending_programmatic_resize: None,
        }
    }

    #[allow(dead_code)]
    pub fn markdown_content(md: &str) -> PreviewData {
        PreviewData::Markdown {
            blocks: crate::parsers::markdown::parse_to_blocks(md),
            raw_text: md.to_string(),
        }
    }

    pub fn epub_content(chapter_texts: &[&str]) -> PreviewData {
        let chapters = chapter_texts
            .iter()
            .map(|t| crate::core::types::EpubChapterInfo {
                title: t.to_string(),
                level: 1,
                anchor: None,
                file_href: "chapter.xhtml".to_string(),
                blocks: crate::parsers::markdown::parse_to_blocks(t),
            })
            .collect();
        PreviewData::Epub {
            title: "Test EPUB".to_string(),
            author: String::new(),
            chapters,
            active_chapter: 0,
            images: std::collections::HashMap::new(),
        }
    }

    pub fn text_content(content: &str, lang: &str) -> PreviewData {
        let lines: Vec<String> = (1..=content.lines().count())
            .map(|n| n.to_string())
            .collect();
        PreviewData::Text {
            content: content.to_string(),
            line_numbers: lines.join("\n"),
            language: lang.to_string(),
        }
    }

    #[test]
    fn state_has_read_positions_fields() {
        let st = KglanceState::default();
        assert!(!st.read_positions_dirty);
        assert_eq!(st.read_positions.get("/x").map(|p| p.scroll_y), None);
    }

    #[test]
    fn restore_restores_markdown_scroll() {
        let mut app = test_app(Some(markdown_content("# hi")));
        app.state.file_name = "/tmp/x.md".into();
        app.state.read_positions.insert(
            "/tmp/x.md".into(),
            crate::core::ReadPosition {
                scroll_y: 42.5,
                chapter: 0,
                reading_mode: None,
            },
        );
        let _task = app.restore_read_position_for("/tmp/x.md");
        assert_eq!(app.state.markdown.scroll_y, 42.5);
    }
}
