use iced::Task;
use iced::widget::operation::{self, AbsoluteOffset};
use std::path::PathBuf;

use super::loader::{extract_page_bytes, probe_image_dimensions};
use super::types::{
    COMIC_CONTINUOUS_SCROLL_ID, COMIC_SINGLE_SCROLL_ID, COMIC_ZOOM_STEP, ComicReadingMode,
    DEFAULT_COMIC_ZOOM, MAX_COMIC_ZOOM, MIN_COMIC_ZOOM,
};
use crate::app::messages::{ComicMsg, Message};
use crate::core::KglanceState;

pub trait ComicHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn commit_config_change(&mut self, context: &str);
    fn show_toast(&mut self, message: String) -> Task<Message>;
}

pub fn spawn_load_page_task(
    cbz_path: String,
    entry_name: String,
    page_index: usize,
) -> Task<Message> {
    Task::perform(
        async move {
            let path = PathBuf::from(&cbz_path);
            let res = tokio::task::spawn_blocking(move || {
                extract_page_bytes(&path, &entry_name)
                    .map(|bytes| {
                        let dims = probe_image_dimensions(&bytes);
                        (bytes, dims)
                    })
                    .map_err(|e| e.to_string())
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));

            match res {
                Ok((bytes, dimensions)) => (cbz_path, page_index, dimensions, Ok(bytes)),
                Err(err) => (cbz_path, page_index, None, Err(err)),
            }
        },
        move |(file_path, page_index, dimensions, result)| {
            ComicMsg::PageLoaded {
                file_path,
                page_index,
                dimensions,
                result,
            }
            .into()
        },
    )
}

fn scroll_to_comic_page(y_offset: f32) -> Task<Message> {
    operation::scroll_to(
        iced::widget::Id::new(COMIC_CONTINUOUS_SCROLL_ID),
        AbsoluteOffset {
            x: 0.0,
            y: y_offset.max(0.0),
        },
    )
}

fn scroll_to_comic_offset(scroll_id: &'static str, x_offset: f32, y_offset: f32) -> Task<Message> {
    operation::scroll_to(
        iced::widget::Id::new(scroll_id),
        AbsoluteOffset {
            x: x_offset.max(0.0),
            y: y_offset.max(0.0),
        },
    )
}

pub fn handle_comic_message(host: &mut impl ComicHost, msg: ComicMsg) -> Task<Message> {
    match msg {
        ComicMsg::NextPage => {
            if let Some(target) = host.state_mut().comic.next_page() {
                navigate_to_target(host, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::PrevPage => {
            if let Some(target) = host.state_mut().comic.prev_page() {
                navigate_to_target(host, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::GotoPage(target) => {
            if host.state_mut().comic.set_page(target) {
                navigate_to_target(host, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::JumpPages(delta) => {
            if let Some(target) = host.state_mut().comic.jump_pages(delta) {
                navigate_to_target(host, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::ToggleFitMode => {
            host.state_mut().comic.toggle_fit_mode();
            Task::none()
        }
        ComicMsg::ToggleReadingMode => {
            let new_mode = host.state_mut().config.ui.comic_reading_mode.toggle();
            let task = handle_reading_mode_changed(host, new_mode);
            host.commit_config_change("comic reading mode toggled");
            task
        }
        ComicMsg::ToggleSidebar => {
            host.state_mut().comic.show_sidebar = !host.state_mut().comic.show_sidebar;
            sync_viewport_from_window(host);
            Task::none()
        }
        ComicMsg::ContinuousScrolled(viewport) => {
            let y = viewport.absolute_offset().y;
            let bounds = viewport.bounds();
            host.state_mut().comic.scroll_offset = y;
            host.state_mut().comic.viewport_width = bounds.width;
            host.state_mut().comic.viewport_height = bounds.height;

            let estimated = host
                .state_mut()
                .comic
                .estimate_page_at_scroll(y, bounds.height);
            host.state_mut().comic.current_page = estimated;
            load_continuous_window(host)
        }
        ComicMsg::PageLoaded {
            file_path,
            page_index,
            dimensions,
            result,
        } => {
            if file_path != host.state_mut().comic.file_path {
                return Task::none();
            }
            host.state_mut().comic.in_flight_pages.remove(&page_index);
            let mut scroll_adjust_task = Task::none();
            if let Some(dims) = dimensions {
                let old_h = host.state_mut().comic.estimated_page_height(page_index);
                host.state_mut()
                    .comic
                    .page_dimensions
                    .insert(page_index, dims);
                if host
                    .state_mut()
                    .config
                    .ui
                    .comic_reading_mode
                    .is_continuous()
                    && page_index < host.state().comic.current_page
                {
                    let new_h = host.state_mut().comic.estimated_page_height(page_index);
                    let delta = new_h - old_h;
                    if delta.abs() > 0.5 {
                        host.state_mut().comic.scroll_offset =
                            (host.state_mut().comic.scroll_offset + delta).max(0.0);
                        scroll_adjust_task =
                            scroll_to_comic_page(host.state_mut().comic.scroll_offset);
                    }
                }
            }
            match result {
                Ok(bytes) => {
                    let handle = iced::widget::image::Handle::from_bytes(bytes);
                    host.state_mut().comic.cache_page(page_index, handle);
                }
                Err(err) => {
                    host.state_mut()
                        .comic
                        .failed_pages
                        .insert(page_index, err.clone());
                    if host.state().comic.current_page == page_index {
                        host.state_mut().comic.is_loading_page = false;
                        host.state_mut().comic.page_error = Some(err);
                    }
                }
            }
            scroll_adjust_task
        }
    }
}

pub fn sync_viewport_from_window(host: &mut impl ComicHost) {
    if host.state_mut().current_window_size.width > 1.0 {
        let sidebar_w = if host.state_mut().comic.show_sidebar {
            crate::ui::theme::tokens::sidebar::DEFAULT_WIDTH
        } else {
            0.0
        };
        host.state_mut().comic.viewport_width =
            (host.state_mut().current_window_size.width - sidebar_w).max(1.0);
    }
    if host.state_mut().current_window_size.height > 1.0 {
        host.state_mut().comic.viewport_height = host.state_mut().current_window_size.height;
    }
}

fn capture_continuous_page_ratio(host: &impl ComicHost) -> f32 {
    let page = host.state().comic.current_page;
    let page_top = host.state().comic.page_y_offset(page);
    let page_h = host.state().comic.estimated_page_height(page).max(1.0);
    ((host.state().comic.scroll_offset - page_top) / page_h).clamp(0.0, 1.0)
}

fn resolve_continuous_page_y(host: &impl ComicHost, ratio: f32) -> f32 {
    let page = host.state().comic.current_page;
    let page_top = host.state().comic.page_y_offset(page);
    let page_h = host.state().comic.estimated_page_height(page);
    page_top + ratio * page_h
}

pub fn zoom_comic(host: &mut impl ComicHost, direction: f32) -> Option<Task<Message>> {
    let ratio = capture_continuous_page_ratio(host);
    sync_viewport_from_window(host);
    let current = host.state_mut().comic.effective_zoom_scale();
    let new_zoom = (current + direction * COMIC_ZOOM_STEP).clamp(MIN_COMIC_ZOOM, MAX_COMIC_ZOOM);
    host.state_mut().comic.zoom_scale = new_zoom;

    host.state_mut()
        .toasts
        .retain(|t| !t.message.starts_with("Zoom:"));
    let toast = host.show_toast(format!("Zoom: {:.0}%", new_zoom * 100.0));

    let center_x = ((host.state_mut().comic.continuous_page_width()
        - host.state_mut().comic.viewport_width)
        * 0.5)
        .max(0.0);
    if host
        .state_mut()
        .config
        .ui
        .comic_reading_mode
        .is_continuous()
    {
        let y = resolve_continuous_page_y(host, ratio);
        host.state_mut().comic.scroll_offset = y;
        Some(Task::batch([
            toast,
            scroll_to_comic_offset(COMIC_CONTINUOUS_SCROLL_ID, center_x, y),
        ]))
    } else {
        Some(Task::batch([
            toast,
            scroll_to_comic_offset(COMIC_SINGLE_SCROLL_ID, center_x, 0.0),
        ]))
    }
}

pub fn reset_comic_zoom(host: &mut impl ComicHost) -> Option<Task<Message>> {
    let ratio = capture_continuous_page_ratio(host);
    sync_viewport_from_window(host);
    host.state_mut().comic.zoom_scale = DEFAULT_COMIC_ZOOM;

    host.state_mut()
        .toasts
        .retain(|t| !t.message.starts_with("Zoom:"));
    let toast = host.show_toast(format!("Zoom: {:.0}%", DEFAULT_COMIC_ZOOM * 100.0));

    let center_x = ((host.state_mut().comic.continuous_page_width()
        - host.state_mut().comic.viewport_width)
        * 0.5)
        .max(0.0);
    if host
        .state_mut()
        .config
        .ui
        .comic_reading_mode
        .is_continuous()
    {
        let y = resolve_continuous_page_y(host, ratio);
        host.state_mut().comic.scroll_offset = y;
        Some(Task::batch([
            toast,
            scroll_to_comic_offset(COMIC_CONTINUOUS_SCROLL_ID, center_x, y),
        ]))
    } else {
        Some(Task::batch([
            toast,
            scroll_to_comic_offset(COMIC_SINGLE_SCROLL_ID, center_x, 0.0),
        ]))
    }
}

pub fn handle_reading_mode_changed(
    host: &mut impl ComicHost,
    mode: ComicReadingMode,
) -> Task<Message> {
    if host.state_mut().config.ui.comic_reading_mode == mode {
        return Task::none();
    }
    host.state_mut().config.ui.comic_reading_mode = mode;
    match mode {
        ComicReadingMode::Continuous => {
            sync_viewport_from_window(host);
            let state = host.state_mut();
            let y = state.comic.page_y_offset(state.comic.current_page);
            host.state_mut().comic.scroll_offset = y;
            Task::batch([scroll_to_comic_page(y), load_continuous_window(host)])
        }
        ComicReadingMode::SinglePage => {
            let current = host.state().comic.current_page;
            host.state_mut().comic.set_page(current);
            maybe_load_and_prefetch(host, current)
        }
    }
}

fn navigate_to_target(host: &mut impl ComicHost, target: usize) -> Task<Message> {
    if host
        .state_mut()
        .config
        .ui
        .comic_reading_mode
        .is_continuous()
    {
        let y = host.state_mut().comic.page_y_offset(target);
        host.state_mut().comic.scroll_offset = y;
        Task::batch([scroll_to_comic_page(y), load_continuous_window(host)])
    } else {
        let reset_scroll = operation::scroll_to(
            iced::widget::Id::new(COMIC_SINGLE_SCROLL_ID),
            AbsoluteOffset { x: 0.0, y: 0.0 },
        );
        Task::batch([reset_scroll, maybe_load_and_prefetch(host, target)])
    }
}

pub fn load_continuous_window(host: &mut impl ComicHost) -> Task<Message> {
    let cbz_path = host.state_mut().comic.file_path.clone();
    let indices = host.state_mut().comic.continuous_prefetch_window();
    let mut tasks = Vec::with_capacity(indices.len());

    for idx in indices {
        let state = host.state_mut();
        if let Some(entry_name) = state.comic.pages.get(idx).map(|e| e.entry_name.clone()) {
            state.comic.in_flight_pages.insert(idx);
            tasks.push(spawn_load_page_task(cbz_path.clone(), entry_name, idx));
        }
    }

    if tasks.is_empty() {
        Task::none()
    } else {
        Task::batch(tasks)
    }
}

fn maybe_load_and_prefetch(host: &mut impl ComicHost, target: usize) -> Task<Message> {
    let cbz_path = host.state_mut().comic.file_path.clone();
    let mut tasks = Vec::new();

    // 1. If target page is not in cache, load it immediately
    let state = host.state_mut();
    if !state.comic.page_cache.contains_key(&target)
        && !state.comic.in_flight_pages.contains(&target)
        && let Some(entry_name) = state.comic.pages.get(target).map(|e| e.entry_name.clone())
    {
        state.comic.in_flight_pages.insert(target);
        tasks.push(spawn_load_page_task(cbz_path.clone(), entry_name, target));
    }

    // 2. Prefetch next page in reading direction if not cached
    let next_idx = target.saturating_add(1);
    if next_idx < state.comic.total_pages
        && !state.comic.page_cache.contains_key(&next_idx)
        && !state.comic.in_flight_pages.contains(&next_idx)
        && let Some(entry_name) = state
            .comic
            .pages
            .get(next_idx)
            .map(|e| e.entry_name.clone())
    {
        state.comic.in_flight_pages.insert(next_idx);
        tasks.push(spawn_load_page_task(cbz_path, entry_name, next_idx));
    }

    if tasks.is_empty() {
        Task::none()
    } else {
        Task::batch(tasks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::KglanceApp;
    use crate::features::comic::types::{ComicMetadata, ComicPageInfo, ComicState};

    fn make_app_with_comic(file_path: &str, num_pages: usize) -> KglanceApp {
        let mut app = crate::app::test_util::test_app(None);
        let pages = (0..num_pages)
            .map(|i| ComicPageInfo {
                entry_name: format!("p{i}.jpg"),
                page_index: i,
            })
            .collect();
        app.state.comic =
            ComicState::new(file_path.to_string(), pages, ComicMetadata::default(), None);
        app
    }

    #[test]
    fn test_stale_page_loaded_does_not_clear_active_in_flight() {
        let mut app = make_app_with_comic("b.cbz", 3);
        app.state.comic.in_flight_pages.insert(1);

        let _ = handle_comic_message(
            &mut app,
            ComicMsg::PageLoaded {
                file_path: "a.cbz".to_string(),
                page_index: 1,
                dimensions: None,
                result: Ok(vec![1, 2, 3]),
            },
        );

        assert!(app.state.comic.in_flight_pages.contains(&1));
        assert!(!app.state.comic.page_cache.contains_key(&1));
    }

    #[test]
    fn test_failed_page_loaded_records_failed_pages_and_stops_prefetch() {
        let mut app = make_app_with_comic("a.cbz", 4);
        app.state.config.ui.comic_reading_mode = ComicReadingMode::Continuous;
        app.state.comic.current_page = 1;
        app.state.comic.in_flight_pages.insert(2);

        let _ = handle_comic_message(
            &mut app,
            ComicMsg::PageLoaded {
                file_path: "a.cbz".to_string(),
                page_index: 2,
                dimensions: None,
                result: Err("corrupt entry".to_string()),
            },
        );

        assert!(!app.state.comic.in_flight_pages.contains(&2));
        assert_eq!(
            app.state.comic.failed_pages.get(&2).map(String::as_str),
            Some("corrupt entry")
        );
        assert!(!app.state.comic.continuous_prefetch_window().contains(&2));
    }

    #[test]
    fn test_zoom_comic_and_reset() {
        let mut app = make_app_with_comic("a.cbz", 2);
        let _ = zoom_comic(&mut app, 1.0);
        assert!((app.state.comic.zoom_scale - (1.0 + COMIC_ZOOM_STEP)).abs() < 0.001);
        let _ = reset_comic_zoom(&mut app);
        assert!((app.state.comic.zoom_scale - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_ctrl_scroll_zooms_comic() {
        let mut app = make_app_with_comic("a.cbz", 2);
        app.current_content = Some(crate::core::PreviewData::Comic {
            metadata: ComicMetadata::default(),
            pages: app.state.comic.pages.clone(),
            first_page_data: Vec::new(),
            first_page_name: "p0.jpg".to_string(),
        });
        app.ctrl_held = true;
        let _ = app.handle_scroll_delta(0.0, 1.0);
        assert!((app.state.comic.zoom_scale - (1.0 + COMIC_ZOOM_STEP)).abs() < 0.001);
        let _ = app.handle_scroll_delta(0.0, -1.0);
        assert!((app.state.comic.zoom_scale - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_toggle_reading_mode_syncs_state_and_scroll_offset() {
        let mut app = make_app_with_comic("a.cbz", 4);
        app.state.comic.current_page = 2;
        assert_eq!(
            app.state.config.ui.comic_reading_mode,
            ComicReadingMode::Continuous
        );
        assert_eq!(
            app.state.config.ui.comic_reading_mode,
            ComicReadingMode::Continuous
        );

        let _ = handle_comic_message(&mut app, ComicMsg::ToggleReadingMode);
        assert_eq!(
            app.state.config.ui.comic_reading_mode,
            ComicReadingMode::SinglePage
        );
        assert_eq!(
            app.state.config.ui.comic_reading_mode,
            ComicReadingMode::SinglePage
        );

        let _ = handle_comic_message(&mut app, ComicMsg::ToggleReadingMode);
        assert_eq!(
            app.state.config.ui.comic_reading_mode,
            ComicReadingMode::Continuous
        );
        assert_eq!(
            app.state.config.ui.comic_reading_mode,
            ComicReadingMode::Continuous
        );
        let expected_y = app.state.comic.page_y_offset(2);
        assert!((app.state.comic.scroll_offset - expected_y).abs() < 0.01);
    }
}
