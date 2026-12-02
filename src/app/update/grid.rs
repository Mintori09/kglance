use crate::app::KglanceApp;
use crate::app::messages::Message;
use iced::Task;
use std::path::Path;

const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
const VIDEO_EXTENSIONS: [&str; 5] = ["mp4", "mkv", "avi", "mov", "webm"];

pub fn handle_grid_thumbnail_loaded(
    app: &mut KglanceApp,
    path: &str,
    thumbnail_handle: Option<iced::widget::image::Handle>,
) -> Task<Message> {
    if let crate::core::ViewMode::Grid(thumbnails) = &mut app.state.view_mode
        && let Some(thumbnail) = thumbnails.iter_mut().find(|t| t.path == path)
    {
        thumbnail.thumbnail_handle = thumbnail_handle;
        thumbnail.is_loading = false;
    }

    Task::none()
}

pub fn handle_toggle_view_mode(app: &mut KglanceApp) -> Task<Message> {
    match &app.state.view_mode {
        crate::core::ViewMode::Detail => enter_grid_view(app),
        crate::core::ViewMode::Grid(_) | crate::core::ViewMode::Settings => {
            app.state.view_mode = crate::core::ViewMode::Detail;
            Task::none()
        }
    }
}

fn enter_grid_view(app: &mut KglanceApp) -> Task<Message> {
    let thumbnails = app
        .state
        .playlist
        .iter()
        .map(|path| create_grid_thumbnail(path))
        .collect();

    app.state.grid_scroll_y = 0.0;
    app.state.view_mode = crate::core::ViewMode::Grid(thumbnails);

    load_visible_grid_thumbnails(app)
}

pub fn handle_grid_scrolled(
    app: &mut KglanceApp,
    viewport: iced::widget::scrollable::Viewport,
) -> Task<Message> {
    app.state.grid_scroll_y = viewport.absolute_offset().y;
    let bounds = viewport.bounds();
    app.state.grid_viewport_width = bounds.width;
    app.state.grid_viewport_height = bounds.height;

    load_visible_grid_thumbnails(app)
}

pub(crate) fn load_visible_grid_thumbnails(app: &mut KglanceApp) -> Task<Message> {
    let crate::core::ViewMode::Grid(thumbnails) = &mut app.state.view_mode else {
        return Task::none();
    };

    let dimensions = crate::features::grid::constants::ScaledDimensions::new(app.state.grid_scale);
    let viewport_width = if app.state.grid_viewport_width > 0.0 {
        app.state.grid_viewport_width
    } else if app.state.window_width > 0.0 {
        app.state.window_width
    } else {
        800.0
    };
    let viewport_height = if app.state.grid_viewport_height > 0.0 {
        app.state.grid_viewport_height
    } else if app.state.window_height > 0.0 {
        app.state.window_height
    } else {
        600.0
    };

    let columns_count = crate::features::grid::calculate::calculate_column_count(
        viewport_width,
        dimensions.item_width,
        dimensions.gap,
    );
    let matching_indices: Vec<usize> = crate::features::grid::thumbnails::filter_thumbnails(
        thumbnails,
        &app.state.grid_search_query,
    )
    .into_iter()
    .map(|(idx, _)| idx)
    .collect();

    let total_rows = matching_indices.len().div_ceil(columns_count);
    let (start_row, end_row) = crate::features::grid::calculate::calculate_visible_row_range(
        total_rows,
        dimensions.row_step(),
        app.state.grid_scroll_y,
        viewport_height,
        2,
    );

    let start_item = start_row * columns_count;
    let end_item = (end_row * columns_count).min(matching_indices.len());
    let mut tasks = Vec::new();

    for &orig_idx in &matching_indices[start_item..end_item] {
        let thumb = &mut thumbnails[orig_idx];
        if thumb.thumbnail_handle.is_none() && !thumb.is_loading {
            thumb.is_loading = true;
            tasks.push(create_thumbnail_task(thumb.path.clone()));
        }
    }

    Task::batch(tasks)
}

pub(crate) fn create_grid_thumbnail(path: &str) -> crate::core::GridThumbnail {
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());

    crate::core::GridThumbnail {
        path: path.to_string(),
        name,
        thumbnail_handle: None,
        is_loading: false,
    }
}

pub(crate) fn create_thumbnail_task(path: String) -> Task<Message> {
    Task::perform(
        async move {
            let thumbnail_handle = tokio::task::spawn_blocking({
                let path = path.clone();
                move || load_thumbnail_handle(&path)
            })
            .await
            .ok()
            .flatten();

            crate::app::messages::NavigationMsg::GridThumbnailLoaded {
                path,
                handle: thumbnail_handle,
            }
            .into()
        },
        |message| message,
    )
}

pub(crate) fn sync_grid_thumbnails(
    old_thumbnails: &[crate::core::GridThumbnail],
    new_playlist: &[String],
) -> (Vec<crate::core::GridThumbnail>, Vec<Task<Message>>) {
    let mut old_map = std::collections::HashMap::with_capacity(old_thumbnails.len());
    for thumb in old_thumbnails {
        old_map.insert(thumb.path.as_str(), thumb);
    }

    let mut new_thumbnails = Vec::with_capacity(new_playlist.len());
    let mut tasks = Vec::new();

    for path in new_playlist {
        if let Some(existing) = old_map.get(path.as_str()) {
            new_thumbnails.push((*existing).clone());
        } else {
            new_thumbnails.push(create_grid_thumbnail(path));
            tasks.push(create_thumbnail_task(path.clone()));
        }
    }

    (new_thumbnails, tasks)
}

fn load_thumbnail_handle(path: &str) -> Option<iced::widget::image::Handle> {
    if let Some(thumbnail_path) = crate::features::grid::get_freedesktop_thumbnail_path(path) {
        return Some(iced::widget::image::Handle::from_path(thumbnail_path));
    }

    let lowercased_path = path.to_lowercase();

    if has_extension(&lowercased_path, &IMAGE_EXTENSIONS) {
        return Some(iced::widget::image::Handle::from_path(path));
    }

    if lowercased_path.ends_with(".typ") {
        return load_typst_thumbnail(path);
    }

    if has_extension(&lowercased_path, &VIDEO_EXTENSIONS) {
        return load_video_thumbnail(path);
    }

    None
}

fn has_extension(path: &str, extensions: &[&str]) -> bool {
    extensions
        .iter()
        .any(|extension| path.ends_with(&format!(".{extension}")))
}

fn load_typst_thumbnail(path: &str) -> Option<iced::widget::image::Handle> {
    let (_, _, first_page, _, _, _) =
        crate::parsers::typst::compile_typst_to_pdf(Path::new(path)).ok()?;

    if first_page.data.is_empty() {
        return None;
    }

    Some(iced::widget::image::Handle::from_bytes(first_page.data))
}

fn load_video_thumbnail(path: &str) -> Option<iced::widget::image::Handle> {
    let bytes = crate::parsers::video::extract_video_thumbnail(Path::new(path))?;

    Some(iced::widget::image::Handle::from_bytes(bytes))
}

pub fn handle_grid_search_query_changed(app: &mut KglanceApp, query: String) -> Task<Message> {
    app.state.grid_search_query = query;
    app.state.grid_scroll_y = 0.0;
    load_visible_grid_thumbnails(app)
}

pub fn handle_grid_search_closed(app: &mut KglanceApp) -> Task<Message> {
    app.state.grid_search_visible = false;
    app.state.grid_search_query.clear();
    app.state.grid_scroll_y = 0.0;
    load_visible_grid_thumbnails(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_grid_thumbnails_preserves_existing_and_adds_new() {
        let old_thumbnails = vec![
            crate::core::GridThumbnail {
                path: "/tmp/a.png".to_string(),
                name: "a.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
            crate::core::GridThumbnail {
                path: "/tmp/b.png".to_string(),
                name: "b.png".to_string(),
                thumbnail_handle: None,
                is_loading: true,
            },
        ];
        let new_playlist = vec!["/tmp/b.png".to_string(), "/tmp/c.png".to_string()];

        let (synced, tasks) = sync_grid_thumbnails(&old_thumbnails, &new_playlist);
        assert_eq!(synced.len(), 2);
        assert_eq!(synced[0].path, "/tmp/b.png");
        assert_eq!(synced[1].path, "/tmp/c.png");
        // /tmp/b.png was already present (even if is_loading), so only /tmp/c.png creates a thumbnail task
        assert_eq!(tasks.len(), 1);
    }

    #[test]
    fn test_grid_search_query_changed_triggers_thumbnail_loading() {
        let mut app = crate::app::test_util::test_app(None);
        app.state.window_width = 800.0;
        app.state.window_height = 600.0;
        app.state.view_mode = crate::core::ViewMode::Grid(vec![
            crate::core::GridThumbnail {
                path: "/tmp/alpha.png".to_string(),
                name: "alpha.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
            crate::core::GridThumbnail {
                path: "/tmp/beta.png".to_string(),
                name: "beta.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
        ]);

        let _ = handle_grid_search_query_changed(&mut app, "beta".to_string());

        match &app.state.view_mode {
            crate::core::ViewMode::Grid(thumbs) => {
                assert!(!thumbs[0].is_loading);
                assert!(thumbs[1].is_loading);
            }
            other => panic!("Expected Grid view mode, got {other:?}"),
        }
    }
}
