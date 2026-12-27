use crate::app::KglanceApp;
use crate::app::messages::Message;
use crate::core::FilePreviewer;
use iced::Task;
use std::path::Path;

pub(crate) fn load_file_task(
    app: &KglanceApp,
    path: String,
    on_error: fn(String) -> Message,
) -> Task<Message> {
    let reg = app.registry.clone();
    let path_for_err = path.clone();
    let path_for_parse = path.clone();
    let gen_id = app
        .state
        .generation_id
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    let generation_id = app.state.generation_id.clone();
    let gen_check = app.state.generation_id.clone();
    Task::perform(
        async move {
            let content = tokio::task::spawn_blocking(move || {
                if generation_id.load(std::sync::atomic::Ordering::Relaxed) != gen_id {
                    return None;
                }
                FilePreviewer::parse(&*reg, Path::new(&path_for_parse)).ok()
            })
            .await
            .ok()
            .flatten()?;
            Some(
                crate::app::messages::SystemMsg::FileLoaded {
                    path,
                    content: kglance_core::OpaquePayload::new(content),
                    generation_id: gen_id,
                }
                .into(),
            )
        },
        move |msg| {
            if let Some(m) = msg {
                m
            } else if gen_check.load(std::sync::atomic::Ordering::Relaxed) == gen_id {
                on_error(path_for_err.clone())
            } else {
                crate::app::Message::None
            }
        },
    )
}

pub fn handle_sibling_files_loaded(app: &mut KglanceApp, files: Vec<String>) -> Task<Message> {
    if !files.is_empty() && app.state.playlist.len() <= 1 {
        let current = app.state.file_name.clone();
        app.state.playlist = files;
        if let Some(pos) = app.state.playlist.iter().position(|p| p == &current) {
            app.state.current_index = pos;
        } else {
            app.state.current_index = 0;
        }
        if let crate::core::ViewMode::Grid(old_thumbnails) = &app.state.view_mode {
            let (updated_thumbnails, thumb_tasks) =
                crate::app::update::grid::sync_grid_thumbnails(old_thumbnails, &app.state.playlist);
            app.state.view_mode = crate::core::ViewMode::Grid(updated_thumbnails);
            let mut tasks = thumb_tasks;
            tasks.push(schedule_delayed_preload());
            return Task::batch(tasks);
        }
        return schedule_delayed_preload();
    }
    Task::none()
}

fn schedule_delayed_preload() -> Task<Message> {
    Task::perform(
        async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        },
        |_| crate::app::messages::NavigationMsg::TriggerDelayedPreload.into(),
    )
}

fn transition_to_file(app: &mut KglanceApp, path: String) -> Task<Message> {
    if let Some(cached) = app.state.cache.get(&path)
        && let Some(cached_data) = cached.as_preview().cloned()
    {
        crate::log_debug!("Navigation Cache HIT for {}", path);
        let gen_id = app
            .state
            .generation_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        return app.update(
            crate::app::messages::SystemMsg::FileLoaded {
                path,
                content: kglance_core::OpaquePayload::from_arc(cached_data),
                generation_id: gen_id,
            }
            .into(),
        );
    }

    crate::log_debug!("Navigation Cache MISS for {}", path);
    app.current_content = None;
    app.state.reset_content_state_for_loading(path.clone());

    load_file_task(app, path, |path| {
        crate::app::messages::SystemMsg::FilePreviewError(path).into()
    })
}

pub fn handle_next_file(app: &mut KglanceApp) -> Task<Message> {
    if app.state.playlist.is_empty() {
        return Task::none();
    }

    let is_rapid = crate::core::preloader::is_rapid_navigating(app.state.last_navigated_at);
    app.state.is_rapid_navigating = is_rapid;
    app.state.last_navigated_at = Some(std::time::Instant::now());

    let next_idx = (app.state.current_index + 1) % app.state.playlist.len();
    app.state.current_index = next_idx;
    let next_path = app.state.playlist[next_idx].clone();

    transition_to_file(app, next_path)
}

pub fn handle_prev_file(app: &mut KglanceApp) -> Task<Message> {
    if app.state.playlist.is_empty() {
        return Task::none();
    }

    let is_rapid = crate::core::preloader::is_rapid_navigating(app.state.last_navigated_at);
    app.state.is_rapid_navigating = is_rapid;
    app.state.last_navigated_at = Some(std::time::Instant::now());

    let prev_idx = if app.state.current_index == 0 {
        app.state.playlist.len() - 1
    } else {
        app.state.current_index - 1
    };
    app.state.current_index = prev_idx;
    let prev_path = app.state.playlist[prev_idx].clone();

    transition_to_file(app, prev_path)
}

pub fn handle_file_clicked_in_grid(app: &mut KglanceApp, idx: usize) -> Task<Message> {
    let target_path = match &app.state.view_mode {
        crate::core::ViewMode::Grid(thumbnails) => thumbnails.get(idx).map(|t| t.path.clone()),
        _ => None,
    };
    if let Some(target_path) = target_path {
        app.state.current_index = idx;
        app.state.view_mode = crate::core::ViewMode::Detail;

        return transition_to_file(app, target_path);
    }
    Task::none()
}

pub fn handle_file_clicked(app: &mut KglanceApp, idx: usize) -> Task<Message> {
    if idx < app.state.folder.rows.len() {
        app.state.folder.selected_index = Some(idx);
        let row = &app.state.folder.rows[idx];
        if row.is_dir {
            let path = row.path.clone();
            let depth = row.depth;
            if app.state.folder.expanded_paths.contains(&path) {
                app.state.folder.expanded_paths.remove(&path);
            } else {
                app.state.folder.expanded_paths.insert(path.clone());

                // Check if child rows already exist in app.state.folder.rows
                let has_children = app
                    .state
                    .folder
                    .rows
                    .iter()
                    .any(|r| r.parent_path.as_deref() == Some(&path));

                if !has_children
                    && let Ok(mut children) =
                        crate::features::folder::tree::read_child_folder_rows(&path, depth)
                    && !children.is_empty()
                {
                    if app.state.folder.sort_state.active {
                        crate::core::sort_folder_rows(&mut children, &app.state.folder.sort_state);
                    }
                    // Insert children immediately following parent row
                    let insert_pos = idx + 1;
                    app.state
                        .folder
                        .rows
                        .splice(insert_pos..insert_pos, children);
                }
            }
        }
    }
    Task::none()
}

pub fn handle_sort_by_field(app: &mut KglanceApp, field: crate::core::SortField) -> Task<Message> {
    let sort = &mut app.state.folder.sort_state;
    if sort.active && sort.field == field {
        match sort.ascending {
            true => sort.ascending = false,
            false => {
                sort.active = false;
                sort.ascending = true;
                crate::core::sort_folder_rows(
                    &mut app.state.folder.rows,
                    &crate::core::SortState {
                        field: crate::core::SortField::Name,
                        ascending: true,
                        active: true,
                    },
                );
            }
        }
    } else {
        sort.field = field;
        sort.ascending = true;
        sort.active = true;
    }
    if sort.active {
        crate::core::sort_folder_rows(&mut app.state.folder.rows, sort);
    }
    Task::none()
}

pub fn handle_toggle_settings(app: &mut KglanceApp) -> Task<Message> {
    if app.settings_window_id.is_some() {
        app.close_settings_window()
    } else {
        let open_task = app.open_settings_window();
        let fonts = crate::ui::views::setting_page::get_system_fonts();
        let font_task = if fonts.is_empty() {
            Task::perform(
                async {
                    let _ = tokio::task::spawn_blocking(
                        crate::ui::views::setting_page::load_system_fonts,
                    )
                    .await;
                },
                |()| Message::Settings(crate::app::messages::SettingsMsg::SystemFontsLoaded),
            )
        } else {
            if app.state.font_combos.is_empty() {
                app.state.font_combos.populate(fonts);
            }
            Task::none()
        };
        Task::batch([open_task, font_task])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::preview::PreviewData;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn dummy_preview_data() -> PreviewData {
        PreviewData::Text {
            content: String::from("mock data"),
            line_numbers: "1".into(),
            language: "txt".into(),
        }
    }

    fn create_test_app(
        playlist: Vec<String>,
        current_index: usize,
        cached_files: Vec<(String, PreviewData)>,
    ) -> KglanceApp {
        let mut app = KglanceApp::default();

        app.state.playlist = playlist;
        app.state.current_index = current_index;
        app.state.generation_id = Arc::new(AtomicUsize::new(0));

        for (path, data) in cached_files {
            app.state.cache.put(
                path,
                crate::core::CachedContent::from_preview(Arc::new(data)),
            );
        }

        app
    }

    #[test]
    fn test_handle_next_file_empty_playlist() {
        let mut app = create_test_app(vec![], 0, vec![]);

        let _task = handle_next_file(&mut app);

        assert_eq!(app.state.current_index, 0);
        assert_eq!(app.state.generation_id.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn test_handle_next_file_wraparound_index() {
        let file1 = "file1.png".to_string();
        let file2 = "file2.png".to_string();
        let playlist = vec![file1, file2];

        let mut app = create_test_app(playlist, 1, vec![]);

        let _task = handle_next_file(&mut app);

        assert_eq!(app.state.current_index, 0);
        assert_eq!(app.state.generation_id.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_handle_next_file_cache_hit() {
        let file1 = "file1.png".to_string();
        let file2 = "file2.png".to_string();

        let playlist = vec![file1.clone(), file2.clone()];
        let cache = vec![(file2.clone(), dummy_preview_data())];

        let mut app = create_test_app(playlist, 0, cache);

        let _task = handle_next_file(&mut app);

        assert_eq!(app.state.current_index, 1);
        assert_eq!(app.state.generation_id.load(Ordering::Relaxed), 2);
        assert!(app.state.cache.contains(&file2));
    }

    #[test]
    fn test_handle_next_file_cache_miss() {
        let file1 = "file1.png".to_string();
        let file2 = "file2.png".to_string();

        let playlist = vec![file1.clone(), file2.clone()];

        let mut app = create_test_app(playlist, 0, vec![]);

        let _task = handle_next_file(&mut app);

        assert_eq!(app.state.current_index, 1);
        assert_eq!(app.state.file_name, file2);
        assert!(app.state.is_loading);
        assert_eq!(app.state.generation_id.load(Ordering::Relaxed), 1);
        assert!(!app.state.cache.contains(&file2));
    }

    #[test]
    fn test_navigation_triggers_background_preload() {
        let temp_dir = tempfile::tempdir().expect("tempdir failed");
        let file1 = temp_dir.path().join("file1.txt");
        let file2 = temp_dir.path().join("file2.txt");
        let file3 = temp_dir.path().join("file3.txt");
        std::fs::write(&file1, "content1").unwrap();
        std::fs::write(&file2, "content2").unwrap();
        std::fs::write(&file3, "content3").unwrap();

        let s1 = file1.to_string_lossy().to_string();
        let s2 = file2.to_string_lossy().to_string();
        let s3 = file3.to_string_lossy().to_string();

        let playlist = vec![s1.clone(), s2.clone(), s3.clone()];
        let cache = vec![(s2.clone(), dummy_preview_data())];

        let mut app = create_test_app(playlist, 0, cache);
        let _task = handle_next_file(&mut app);

        assert_eq!(app.state.current_index, 1);
        assert!(
            app.state.pending_preloads.contains(&s1) || app.state.pending_preloads.contains(&s3),
            "Background preloading must queue adjacent files during navigation"
        );
    }

    #[test]
    fn test_rapid_navigation_flag_set() {
        let file1 = "file1.txt".to_string();
        let file2 = "file2.txt".to_string();
        let file3 = "file3.txt".to_string();
        let playlist = vec![file1.clone(), file2.clone(), file3.clone()];
        let cache = vec![
            (file1.clone(), dummy_preview_data()),
            (file2.clone(), dummy_preview_data()),
            (file3.clone(), dummy_preview_data()),
        ];

        let mut app = create_test_app(playlist, 0, cache);

        // First navigation: not rapid
        let _ = handle_next_file(&mut app);
        assert!(!app.state.is_rapid_navigating);

        // Immediate second navigation: ensure last_navigated_at is fresh so thread
        // scheduling delays under heavy parallel test runner load (-j 3) do not exceed 250ms
        app.state.last_navigated_at = Some(std::time::Instant::now());
        let _ = handle_next_file(&mut app);
        assert!(app.state.is_rapid_navigating);
    }

    #[test]
    fn test_handle_file_clicked_expand_subfolder() {
        let temp_dir = tempfile::tempdir().expect("tempdir failed");
        let sub_dir = temp_dir.path().join("sub");
        std::fs::create_dir(&sub_dir).expect("create sub dir");
        let child_file = sub_dir.join("child.txt");
        std::fs::write(&child_file, b"content").expect("write child");

        let mut app = create_test_app(vec![], 0, vec![]);
        let sub_str = sub_dir.to_string_lossy().to_string();

        app.state.folder.rows = vec![crate::core::FolderRowState {
            name: "sub".to_string(),
            display_name: "sub".to_string(),
            kind: "Folder".to_string(),
            size: "—".to_string(),
            raw_size: 0,
            modified: "today".to_string(),
            raw_modified: 0,
            path: sub_str.clone(),
            is_dir: true,
            icon: "folder",
            depth: 0,
            parent_path: None,
        }];

        // Click to expand
        let _ = handle_file_clicked(&mut app, 0);

        assert!(app.state.folder.expanded_paths.contains(&sub_str));
        assert_eq!(app.state.folder.rows.len(), 2);
        assert_eq!(app.state.folder.rows[1].name, "child.txt");
        assert_eq!(app.state.folder.rows[1].depth, 1);
        assert_eq!(
            app.state.folder.rows[1].parent_path.as_deref(),
            Some(sub_str.as_str())
        );

        // Click again to collapse
        let _ = handle_file_clicked(&mut app, 0);
        assert!(!app.state.folder.expanded_paths.contains(&sub_str));
        // Rows still remain in state, just no longer in expanded_paths
        assert_eq!(app.state.folder.rows.len(), 2);
    }

    #[test]
    fn test_handle_toggle_settings_toggles_settings_window() {
        let mut app = create_test_app(vec![], 0, vec![]);
        assert!(matches!(app.state.view_mode, crate::core::ViewMode::Detail));
        assert!(app.settings_window_id.is_none());

        let _ = handle_toggle_settings(&mut app);
        assert!(app.settings_window_id.is_some());
        assert!(matches!(app.state.view_mode, crate::core::ViewMode::Detail));

        let _ = handle_toggle_settings(&mut app);
        assert!(app.settings_window_id.is_none());
        assert!(matches!(app.state.view_mode, crate::core::ViewMode::Detail));
    }
}
