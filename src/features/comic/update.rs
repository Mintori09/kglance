use iced::Task;
use iced::widget::operation::{self, AbsoluteOffset};
use std::path::PathBuf;

use super::loader::{extract_page_bytes, probe_image_dimensions};
use super::types::{
    COMIC_CONTINUOUS_SCROLL_ID, COMIC_SINGLE_SCROLL_ID, COMIC_ZOOM_STEP, ComicReadingMode,
    DEFAULT_COMIC_ZOOM, MAX_COMIC_ZOOM, MIN_COMIC_ZOOM,
};
use crate::app::KglanceApp;
use crate::app::messages::{ComicMsg, Message};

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

pub fn handle_comic_message(app: &mut KglanceApp, msg: ComicMsg) -> Task<Message> {
    match msg {
        ComicMsg::NextPage => {
            if let Some(target) = app.state.comic.next_page() {
                navigate_to_target(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::PrevPage => {
            if let Some(target) = app.state.comic.prev_page() {
                navigate_to_target(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::GotoPage(target) => {
            if app.state.comic.set_page(target) {
                navigate_to_target(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::JumpPages(delta) => {
            if let Some(target) = app.state.comic.jump_pages(delta) {
                navigate_to_target(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::ToggleFitMode => {
            app.state.comic.toggle_fit_mode();
            Task::none()
        }
        ComicMsg::ToggleReadingMode => {
            let new_mode = app.state.config.ui.comic_reading_mode.toggle();
            let task = handle_reading_mode_changed(app, new_mode);
            app.commit_config_change("comic reading mode toggled");
            task
        }
        ComicMsg::ToggleSidebar => {
            app.state.comic.show_sidebar = !app.state.comic.show_sidebar;
            sync_viewport_from_window(app);
            Task::none()
        }
        ComicMsg::ContinuousScrolled(viewport) => {
            let y = viewport.absolute_offset().y;
            let bounds = viewport.bounds();
            app.state.comic.scroll_offset = y;
            app.state.comic.viewport_width = bounds.width;
            app.state.comic.viewport_height = bounds.height;

            let estimated = app.state.comic.estimate_page_at_scroll(y, bounds.height);
            app.state.comic.current_page = estimated;
            load_continuous_window(app)
        }
        ComicMsg::PageLoaded {
            file_path,
            page_index,
            dimensions,
            result,
        } => {
            if file_path != app.state.comic.file_path {
                return Task::none();
            }
            app.state.comic.in_flight_pages.remove(&page_index);
            let mut scroll_adjust_task = Task::none();
            if let Some(dims) = dimensions {
                let old_h = app.state.comic.estimated_page_height(page_index);
                app.state.comic.page_dimensions.insert(page_index, dims);
                if app.state.config.ui.comic_reading_mode.is_continuous()
                    && page_index < app.state.comic.current_page
                {
                    let new_h = app.state.comic.estimated_page_height(page_index);
                    let delta = new_h - old_h;
                    if delta.abs() > 0.5 {
                        app.state.comic.scroll_offset =
                            (app.state.comic.scroll_offset + delta).max(0.0);
                        scroll_adjust_task = scroll_to_comic_page(app.state.comic.scroll_offset);
                    }
                }
            }
            match result {
                Ok(bytes) => {
                    let handle = iced::widget::image::Handle::from_bytes(bytes);
                    app.state.comic.cache_page(page_index, handle);
                }
                Err(err) => {
                    app.state.comic.failed_pages.insert(page_index, err.clone());
                    if app.state.comic.current_page == page_index {
                        app.state.comic.is_loading_page = false;
                        app.state.comic.page_error = Some(err);
                    }
                }
            }
            scroll_adjust_task
        }
    }
}

pub fn sync_viewport_from_window(app: &mut KglanceApp) {
    if app.state.current_window_size.width > 1.0 {
        let sidebar_w = if app.state.comic.show_sidebar {
            crate::ui::theme::tokens::sidebar::DEFAULT_WIDTH
        } else {
            0.0
        };
        app.state.comic.viewport_width = (app.state.current_window_size.width - sidebar_w).max(1.0);
    }
    if app.state.current_window_size.height > 1.0 {
        app.state.comic.viewport_height = app.state.current_window_size.height;
    }
}

fn capture_continuous_page_ratio(app: &KglanceApp) -> f32 {
    let page = app.state.comic.current_page;
    let page_top = app.state.comic.page_y_offset(page);
    let page_h = app.state.comic.estimated_page_height(page).max(1.0);
    ((app.state.comic.scroll_offset - page_top) / page_h).clamp(0.0, 1.0)
}

fn resolve_continuous_page_y(app: &KglanceApp, ratio: f32) -> f32 {
    let page = app.state.comic.current_page;
    let page_top = app.state.comic.page_y_offset(page);
    let page_h = app.state.comic.estimated_page_height(page);
    page_top + ratio * page_h
}

pub fn zoom_comic(app: &mut KglanceApp, direction: f32) -> Option<Task<Message>> {
    let ratio = capture_continuous_page_ratio(app);
    sync_viewport_from_window(app);
    let current = app.state.comic.effective_zoom_scale();
    let new_zoom = (current + direction * COMIC_ZOOM_STEP).clamp(MIN_COMIC_ZOOM, MAX_COMIC_ZOOM);
    app.state.comic.zoom_scale = new_zoom;

    app.state.toasts.retain(|t| !t.message.starts_with("Zoom:"));
    let toast = app.show_toast(format!("Zoom: {:.0}%", new_zoom * 100.0));

    let center_x =
        ((app.state.comic.continuous_page_width() - app.state.comic.viewport_width) * 0.5).max(0.0);
    if app.state.config.ui.comic_reading_mode.is_continuous() {
        let y = resolve_continuous_page_y(app, ratio);
        app.state.comic.scroll_offset = y;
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

pub fn reset_comic_zoom(app: &mut KglanceApp) -> Option<Task<Message>> {
    let ratio = capture_continuous_page_ratio(app);
    sync_viewport_from_window(app);
    app.state.comic.zoom_scale = DEFAULT_COMIC_ZOOM;

    app.state.toasts.retain(|t| !t.message.starts_with("Zoom:"));
    let toast = app.show_toast(format!("Zoom: {:.0}%", DEFAULT_COMIC_ZOOM * 100.0));

    let center_x =
        ((app.state.comic.continuous_page_width() - app.state.comic.viewport_width) * 0.5).max(0.0);
    if app.state.config.ui.comic_reading_mode.is_continuous() {
        let y = resolve_continuous_page_y(app, ratio);
        app.state.comic.scroll_offset = y;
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

pub fn handle_reading_mode_changed(app: &mut KglanceApp, mode: ComicReadingMode) -> Task<Message> {
    if app.state.config.ui.comic_reading_mode == mode {
        return Task::none();
    }
    app.state.config.ui.comic_reading_mode = mode;
    match mode {
        ComicReadingMode::Continuous => {
            sync_viewport_from_window(app);
            let y = app.state.comic.page_y_offset(app.state.comic.current_page);
            app.state.comic.scroll_offset = y;
            Task::batch([scroll_to_comic_page(y), load_continuous_window(app)])
        }
        ComicReadingMode::SinglePage => {
            let current = app.state.comic.current_page;
            app.state.comic.set_page(current);
            maybe_load_and_prefetch(app, current)
        }
    }
}

fn navigate_to_target(app: &mut KglanceApp, target: usize) -> Task<Message> {
    if app.state.config.ui.comic_reading_mode.is_continuous() {
        let y = app.state.comic.page_y_offset(target);
        app.state.comic.scroll_offset = y;
        Task::batch([scroll_to_comic_page(y), load_continuous_window(app)])
    } else {
        let reset_scroll = operation::scroll_to(
            iced::widget::Id::new(COMIC_SINGLE_SCROLL_ID),
            AbsoluteOffset { x: 0.0, y: 0.0 },
        );
        Task::batch([reset_scroll, maybe_load_and_prefetch(app, target)])
    }
}

pub fn load_continuous_window(app: &mut KglanceApp) -> Task<Message> {
    let cbz_path = app.state.comic.file_path.clone();
    let indices = app.state.comic.continuous_prefetch_window();
    let mut tasks = Vec::with_capacity(indices.len());

    for idx in indices {
        if let Some(entry) = app.state.comic.pages.get(idx) {
            app.state.comic.in_flight_pages.insert(idx);
            tasks.push(spawn_load_page_task(
                cbz_path.clone(),
                entry.entry_name.clone(),
                idx,
            ));
        }
    }

    if tasks.is_empty() {
        Task::none()
    } else {
        Task::batch(tasks)
    }
}

fn maybe_load_and_prefetch(app: &mut KglanceApp, target: usize) -> Task<Message> {
    let cbz_path = app.state.comic.file_path.clone();
    let mut tasks = Vec::new();

    // 1. If target page is not in cache, load it immediately
    if !app.state.comic.page_cache.contains_key(&target)
        && !app.state.comic.in_flight_pages.contains(&target)
        && let Some(entry) = app.state.comic.pages.get(target)
    {
        app.state.comic.in_flight_pages.insert(target);
        tasks.push(spawn_load_page_task(
            cbz_path.clone(),
            entry.entry_name.clone(),
            target,
        ));
    }

    // 2. Prefetch next page in reading direction if not cached
    let next_idx = target.saturating_add(1);
    if next_idx < app.state.comic.total_pages
        && !app.state.comic.page_cache.contains_key(&next_idx)
        && !app.state.comic.in_flight_pages.contains(&next_idx)
        && let Some(entry) = app.state.comic.pages.get(next_idx)
    {
        app.state.comic.in_flight_pages.insert(next_idx);
        tasks.push(spawn_load_page_task(
            cbz_path,
            entry.entry_name.clone(),
            next_idx,
        ));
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
