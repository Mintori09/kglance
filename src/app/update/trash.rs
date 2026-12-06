use iced::Task;
use std::path::PathBuf;

use crate::app::KglanceApp;
use crate::app::messages::{Message, TrashMsg};
use crate::core::types::ToastAction;

pub fn handle_trash_msg(app: &mut KglanceApp, msg: TrashMsg) -> Task<Message> {
    match msg {
        TrashMsg::RequestTrashCurrent => handle_request_trash(app),
        TrashMsg::ConfirmTrashCurrent => {
            app.state.show_trash_confirm_dialog = false;
            execute_trash_current_file(app)
        }
        TrashMsg::CancelTrashDialog => {
            app.state.show_trash_confirm_dialog = false;
            Task::none()
        }
        TrashMsg::TrashCompleted {
            file_to_trash,
            result,
        } => handle_trash_completed(app, file_to_trash, result),
        TrashMsg::UndoTrash => handle_undo_trash(app),
        TrashMsg::RestoreCompleted {
            restored_item,
            result,
        } => handle_restore_completed(app, restored_item, result),
        TrashMsg::ToastActionClicked(action) => match action {
            ToastAction::UndoTrash => handle_undo_trash(app),
        },
    }
}

pub fn handle_request_trash(app: &mut KglanceApp) -> Task<Message> {
    if !app.state.config.trash.enabled {
        return Task::none();
    }

    if app.state.file_name.is_empty() {
        return Task::none();
    }

    if app.state.config.trash.confirm_on_delete {
        app.state.show_trash_confirm_dialog = true;
        Task::none()
    } else {
        execute_trash_current_file(app)
    }
}

pub fn execute_trash_current_file(app: &mut KglanceApp) -> Task<Message> {
    let file_to_trash = app.state.file_name.clone();
    crate::log_info!("execute_trash_current_file called for: {file_to_trash}");
    if file_to_trash.is_empty() {
        return Task::none();
    }

    // Teardown active media immediately so file handles are released before deletion
    app.clear_media();

    let path = PathBuf::from(&file_to_trash);
    let abs_path = path.canonicalize().unwrap_or_else(|_| path.clone());
    let original_index = app.state.current_index;
    crate::log_info!("Target canonical path: {}", abs_path.display());

    // Track as recently trashed to prevent watcher race conditions clobbering UI / toasts
    app.state.recently_trashed.insert(file_to_trash.clone());
    app.state
        .recently_trashed
        .insert(abs_path.to_string_lossy().into_owned());

    // Advance UI / playlist immediately for fast UX and evict cache
    let nav_task = advance_or_close_after_delete(app, &file_to_trash);

    let file_to_trash_clone = file_to_trash.clone();
    let trash_task = Task::perform(
        async move {
            crate::log_info!("trash_task async block started for: {}", abs_path.display());
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let res = crate::core::trash::move_to_trash(&abs_path, original_index);
                let _ = tx.send(res);
            });
            rx.await.unwrap_or_else(|e| {
                crate::log_error!("trash worker thread join failed: {e}");
                Err(format!("Task execution failed: {e}"))
            })
        },
        move |result| {
            crate::log_info!("trash_task completion callback invoked with: {result:?}");
            TrashMsg::TrashCompleted {
                file_to_trash: file_to_trash_clone,
                result,
            }
            .into()
        },
    );

    Task::batch(vec![nav_task, trash_task])
}

fn handle_trash_completed(
    app: &mut KglanceApp,
    file_to_trash: String,
    result: Result<crate::core::trash::TrashedItem, String>,
) -> Task<Message> {
    crate::log_info!("handle_trash_completed for {file_to_trash}: {result:?}");
    match result {
        Ok(item) => {
            app.state.trash_history.push(item);

            let path = PathBuf::from(&file_to_trash);
            let file_name_display = path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| file_to_trash.clone());

            let undo_timeout = app.state.config.trash.undo_timeout_seconds;
            crate::log_info!("Showing toast: Moved \"{file_name_display}\" to Trash");
            app.show_toast_with_action(
                format!("Moved \"{file_name_display}\" to Trash"),
                Some(ToastAction::UndoTrash),
                undo_timeout,
            )
        }
        Err(err) => {
            crate::log_error!("handle_trash_completed showing err toast: {err}");
            app.show_toast(format!("Failed to move to Trash: {err}"))
        }
    }
}

fn sync_grid_view_if_active(app: &mut KglanceApp, tasks: &mut Vec<Task<Message>>) {
    if let crate::core::ViewMode::Grid(old_thumbnails) = &app.state.view_mode {
        let (updated_thumbnails, thumb_tasks) =
            crate::app::update::grid::sync_grid_thumbnails(old_thumbnails, &app.state.playlist);
        app.state.view_mode = crate::core::ViewMode::Grid(updated_thumbnails);
        tasks.extend(thumb_tasks);
    }
}

fn advance_or_close_after_delete(app: &mut KglanceApp, deleted_path: &str) -> Task<Message> {
    // Remove from playlist and update index
    if let Some(pos) = app.state.playlist.iter().position(|p| p == deleted_path) {
        app.state.playlist.remove(pos);
        if pos < app.state.current_index {
            app.state.current_index = app.state.current_index.saturating_sub(1);
        }
    }

    // Evict from memory cache
    app.state.cache.remove(deleted_path);

    let mut tasks = Vec::new();
    sync_grid_view_if_active(app, &mut tasks);

    if app.state.playlist.is_empty() {
        app.state.current_index = 0;
        app.state.file_name.clear();
        app.current_content = None;
        app.state.content_ready = false;
        app.state.is_loading = false;
        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    } else {
        // Move to the next available file (clamp to new bounds: if deleting the last item, stay at new last item)
        let new_len = app.state.playlist.len();
        if app.state.current_index >= new_len {
            app.state.current_index = new_len - 1;
        }

        let next_path = app.state.playlist[app.state.current_index].clone();
        app.state.file_name = next_path.clone();
        tasks.push(load_file_after_delete(app, next_path));
        Task::batch(tasks)
    }
}

fn load_file_after_delete(app: &mut KglanceApp, path: String) -> Task<Message> {
    // Release previous preview data and handles from RAM
    app.clear_media();
    app.current_content = None;
    app.state.reset_content_state_for_loading(path.clone());
    crate::core::utils::trim_process_memory();

    if let Some(cached) = app.state.cache.get(&path)
        && let Some(cached_data) = cached.as_preview().cloned()
    {
        let gen_id = app
            .state
            .generation_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        return Task::done(
            crate::app::messages::SystemMsg::FileLoaded {
                path,
                content: kglance_core::OpaquePayload::from_arc(cached_data),
                generation_id: gen_id,
            }
            .into(),
        );
    }

    crate::app::update::navigation::load_file_task(app, path, |err_path| {
        crate::app::messages::SystemMsg::FilePreviewError(err_path).into()
    })
}

pub fn handle_undo_trash(app: &mut KglanceApp) -> Task<Message> {
    let Some(last_trashed) = app.state.trash_history.pop() else {
        return app.show_toast("No item to undo");
    };

    // Dismiss active Undo toast immediately for instant feedback and to prevent duplicate triggers
    app.state
        .toasts
        .retain(|t| t.action != Some(ToastAction::UndoTrash));

    let item_for_task = last_trashed.clone();
    let item_for_callback = last_trashed;

    Task::perform(
        async move {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let res = crate::core::trash::restore_trashed_item(&item_for_task);
                let _ = tx.send(res);
            });
            rx.await.unwrap_or_else(|e| {
                crate::log_error!("restore worker thread join failed: {e}");
                Err(format!("Task execution failed: {e}"))
            })
        },
        move |result| {
            TrashMsg::RestoreCompleted {
                restored_item: item_for_callback,
                result,
            }
            .into()
        },
    )
}

fn handle_restore_completed(
    app: &mut KglanceApp,
    restored_item: crate::core::trash::TrashedItem,
    result: Result<(), String>,
) -> Task<Message> {
    match result {
        Ok(()) => {
            let restore_path = restored_item.original_path;
            let path_str = restore_path.to_string_lossy().into_owned();
            let file_name_display = restore_path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| path_str.clone());

            // Re-insert into playlist with safe bounds if directory matches or playlist was empty
            let in_same_dir = app.state.active_dir.is_none()
                || restore_path.parent().map(|p| p.to_path_buf()) == app.state.active_dir;
            if in_same_dir && !app.state.playlist.contains(&path_str) {
                let safe_idx = restored_item.original_index.min(app.state.playlist.len());
                app.state.playlist.insert(safe_idx, path_str.clone());
                app.state.current_index = safe_idx;
            }
            app.state.file_name = path_str.clone();

            let mut tasks = vec![
                app.show_toast(format!("Restored \"{file_name_display}\"")),
                load_file_after_delete(app, path_str),
            ];
            sync_grid_view_if_active(app, &mut tasks);

            Task::batch(tasks)
        }
        Err(err) => app.show_toast(format!("Failed to restore: {err}")),
    }
}

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
