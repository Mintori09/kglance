use iced::Task;
use std::path::PathBuf;

use super::loader::extract_page_bytes;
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
                extract_page_bytes(&path, &entry_name).map_err(|e| e.to_string())
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));

            (cbz_path, page_index, res)
        },
        move |(file_path, page_index, result)| {
            ComicMsg::PageLoaded {
                file_path,
                page_index,
                result,
            }
            .into()
        },
    )
}

pub fn handle_comic_message(app: &mut KglanceApp, msg: ComicMsg) -> Task<Message> {
    match msg {
        ComicMsg::NextPage => {
            if let Some(target) = app.state.comic.next_page() {
                maybe_load_and_prefetch(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::PrevPage => {
            if let Some(target) = app.state.comic.prev_page() {
                maybe_load_and_prefetch(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::GotoPage(target) => {
            if app.state.comic.set_page(target) {
                maybe_load_and_prefetch(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::JumpPages(delta) => {
            if let Some(target) = app.state.comic.jump_pages(delta) {
                maybe_load_and_prefetch(app, target)
            } else {
                Task::none()
            }
        }
        ComicMsg::ToggleDirection => {
            app.state.comic.toggle_reading_direction();
            Task::none()
        }
        ComicMsg::ToggleFitMode => {
            app.state.comic.toggle_fit_mode();
            Task::none()
        }
        ComicMsg::PageLoaded {
            file_path,
            page_index,
            result,
        } => {
            if file_path != app.state.comic.file_path {
                return Task::none();
            }
            match result {
                Ok(bytes) => {
                    let handle = iced::widget::image::Handle::from_bytes(bytes);
                    app.state.comic.cache_page(page_index, handle);
                }
                Err(err) => {
                    if app.state.comic.current_page == page_index {
                        app.state.comic.is_loading_page = false;
                        app.state.comic.page_error = Some(err);
                    }
                }
            }
            Task::none()
        }
    }
}

fn maybe_load_and_prefetch(app: &mut KglanceApp, target: usize) -> Task<Message> {
    let cbz_path = app.state.comic.file_path.clone();
    let mut tasks = Vec::new();

    // 1. If target page is not in cache, load it immediately
    if !app.state.comic.page_cache.contains_key(&target)
        && let Some(entry) = app.state.comic.pages.get(target)
    {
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
        && let Some(entry) = app.state.comic.pages.get(next_idx)
    {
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
