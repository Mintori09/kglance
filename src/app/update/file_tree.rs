use iced::Task;
use std::path::{Path, PathBuf};

use crate::app::KglanceApp;
use crate::app::messages::{FileTreeMsg, Message};

pub fn sync_file_tree_watcher(app: &KglanceApp) {
    if let Some(ref watcher) = app.file_watcher {
        let dirs = app.state.file_tree.watched_dirs();
        let _ = watcher
            .cmd_tx
            .send(crate::core::file_watcher::WatchCommand::SyncTreeDirs(dirs));
    }
}

pub fn close_file_tree(app: &mut KglanceApp) {
    app.state.file_tree.visible = false;
    sync_file_tree_watcher(app);
}

pub fn refresh_file_tree_dir_task(dir: PathBuf, depth: usize) -> Task<Message> {
    let scan_path = dir.clone();
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                crate::features::file_tree::scanner::scan_directory(&scan_path, depth)
            })
            .await
            .unwrap_or_default()
        },
        move |entries| {
            FileTreeMsg::DirectoryRefreshed {
                path: dir,
                entries: kglance_core::OpaquePayload::new(entries),
            }
            .into()
        },
    )
}

pub fn refresh_all_watched_tree_dirs(app: &KglanceApp) -> Task<Message> {
    let tasks: Vec<Task<Message>> = app
        .state
        .file_tree
        .watched_dirs_with_depths()
        .into_iter()
        .map(|(dir, depth)| refresh_file_tree_dir_task(dir, depth))
        .collect();
    if tasks.is_empty() {
        Task::none()
    } else {
        Task::batch(tasks)
    }
}

pub fn load_folder_task(path: PathBuf, depth: usize) -> Task<Message> {
    let scan_path = path.clone();
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                crate::features::file_tree::scanner::scan_directory(&scan_path, depth)
            })
            .await
            .unwrap_or_default()
        },
        move |children| {
            FileTreeMsg::FolderLoaded {
                path,
                children: kglance_core::OpaquePayload::new(children),
            }
            .into()
        },
    )
}

pub fn load_root_task(root: PathBuf) -> Task<Message> {
    let scan_path = root.clone();
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                crate::features::file_tree::scanner::scan_directory(&scan_path, 0)
            })
            .await
            .unwrap_or_default()
        },
        move |nodes| {
            FileTreeMsg::RootLoaded {
                root,
                nodes: kglance_core::OpaquePayload::new(nodes),
            }
            .into()
        },
    )
}

pub fn sync_external_path_task(app: &mut KglanceApp, target_path: &Path) -> Task<Message> {
    let sync = app.state.file_tree.update_external_path(target_path);
    if let Some(root) = sync.root_to_scan {
        return load_root_task(root);
    }
    if sync.folders_to_scan.is_empty() {
        return Task::none();
    }
    Task::batch(
        sync.folders_to_scan
            .into_iter()
            .map(|(path, depth)| load_folder_task(path, depth)),
    )
}

pub fn handle_file_tree_msg(app: &mut KglanceApp, msg: FileTreeMsg) -> Task<Message> {
    match msg {
        FileTreeMsg::Toggle => handle_toggle_file_tree(app),
        FileTreeMsg::ToggleFolder(path) => {
            let needs_load = app.state.file_tree.toggle_folder(&path);
            sync_file_tree_watcher(app);
            if let Some(depth) = needs_load {
                return load_folder_task(path, depth);
            }
            Task::none()
        }
        FileTreeMsg::RootLoaded { root, nodes } => {
            if app.state.file_tree.root_dir.as_ref() == Some(&root)
                && let Ok(arc) =
                    nodes.downcast_arc::<Vec<crate::features::file_tree::FileTreeNode>>()
            {
                app.state.file_tree.nodes = (*arc).clone();
                let folders_to_scan =
                    if let Some(selected) = app.state.file_tree.selected_path.clone() {
                        app.state.file_tree.select_and_reveal_path(&selected)
                    } else {
                        Vec::new()
                    };
                sync_file_tree_watcher(app);
                if !folders_to_scan.is_empty() {
                    return Task::batch(
                        folders_to_scan
                            .into_iter()
                            .map(|(p, depth)| load_folder_task(p, depth)),
                    );
                }
            }
            Task::none()
        }
        FileTreeMsg::FolderLoaded { path, children } => {
            if let Ok(arc) =
                children.downcast_arc::<Vec<crate::features::file_tree::FileTreeNode>>()
            {
                app.state
                    .file_tree
                    .set_folder_children(&path, (*arc).clone());
                let folders_to_scan =
                    if let Some(selected) = app.state.file_tree.selected_path.clone() {
                        app.state.file_tree.select_and_reveal_path(&selected)
                    } else {
                        Vec::new()
                    };
                sync_file_tree_watcher(app);
                if !folders_to_scan.is_empty() {
                    return Task::batch(
                        folders_to_scan
                            .into_iter()
                            .map(|(p, depth)| load_folder_task(p, depth)),
                    );
                }
            }
            Task::none()
        }
        FileTreeMsg::DirectoryRefreshed { path, entries } => {
            if let Ok(arc) = entries.downcast_arc::<Vec<crate::features::file_tree::FileTreeNode>>()
            {
                app.state
                    .file_tree
                    .merge_directory_entries(&path, (*arc).clone());
                sync_file_tree_watcher(app);
            }
            Task::none()
        }
        FileTreeMsg::CollapseAll => {
            app.state.file_tree.collapse_all();
            sync_file_tree_watcher(app);
            Task::none()
        }
        FileTreeMsg::Refresh => {
            app.state.file_tree.all_loaded = false;
            app.state.file_tree.search_scan_in_progress = false;
            refresh_all_watched_tree_dirs(app)
        }
        FileTreeMsg::FilterChanged(query) => {
            let needs_scan = !query.trim().is_empty()
                && !app.state.file_tree.all_loaded
                && !app.state.file_tree.search_scan_in_progress;
            app.state.file_tree.filter_query = query;
            app.state.file_tree.scroll_y = 0.0;
            if needs_scan && let Some(root_dir) = app.state.file_tree.root_dir.clone() {
                app.state.file_tree.search_scan_in_progress = true;
                return Task::perform(
                    async move {
                        let scan_root = root_dir.clone();
                        let nodes = tokio::task::spawn_blocking(move || {
                            let mut remaining =
                                crate::features::file_tree::scanner::MAX_RECURSIVE_SCAN_NODES;
                            crate::features::file_tree::scanner::scan_directory_recursive(
                                &scan_root,
                                0,
                                crate::features::file_tree::scanner::MAX_RECURSIVE_SCAN_DEPTH,
                                &mut remaining,
                            )
                        })
                        .await
                        .unwrap_or_default();
                        (root_dir, nodes)
                    },
                    |(root_dir, nodes)| {
                        FileTreeMsg::SearchTreeLoaded {
                            root_dir,
                            nodes: kglance_core::OpaquePayload::new(nodes),
                        }
                        .into()
                    },
                );
            }
            Task::none()
        }
        FileTreeMsg::SearchTreeLoaded { root_dir, nodes } => {
            if app.state.file_tree.root_dir.as_ref() == Some(&root_dir)
                && let Ok(arc) =
                    nodes.downcast_arc::<Vec<crate::features::file_tree::FileTreeNode>>()
            {
                app.state
                    .file_tree
                    .merge_directory_entries(&root_dir, (*arc).clone());
                app.state.file_tree.all_loaded = true;
                app.state.file_tree.search_scan_in_progress = false;
            }
            Task::none()
        }
        FileTreeMsg::SelectFile(path) => handle_select_file(app, path),
        FileTreeMsg::Scrolled(viewport) => {
            app.state.file_tree.scroll_y = viewport.absolute_offset().y;
            app.state.file_tree.viewport_height = viewport.bounds().height;
            Task::none()
        }
    }
}

fn handle_toggle_file_tree(app: &mut KglanceApp) -> Task<Message> {
    let prev_scroll_y = app.active_scroll_y();
    let mut tasks = Vec::new();

    if app.state.file_tree.visible {
        close_file_tree(app);
    } else {
        app.state.file_tree.visible = true;
        // Close document outlines if open to avoid clutter
        app.state.markdown.toc_visible = false;
        app.state.text.outline_visible = false;
        app.state.pdf.sidebar_visible = false;
        app.state.epub.sidebar_visible = false;

        if !app.state.file_name.is_empty() {
            let p = PathBuf::from(&app.state.file_name);
            if app.state.file_tree.root_dir.is_none() {
                tasks.push(sync_external_path_task(app, &p));
            } else {
                let folders_to_scan = app.state.file_tree.select_and_reveal_path(&p);
                for (folder, depth) in folders_to_scan {
                    tasks.push(load_folder_task(folder, depth));
                }
            }
        }
        sync_file_tree_watcher(app);
        tasks.push(refresh_all_watched_tree_dirs(app));
    }

    if let Some(y) = prev_scroll_y {
        tasks.push(iced::widget::operation::scroll_to(
            "content_scroll",
            iced::widget::operation::AbsoluteOffset { x: 0.0, y },
        ));
    }

    if tasks.is_empty() {
        Task::none()
    } else {
        Task::batch(tasks)
    }
}

fn handle_select_file(app: &mut KglanceApp, path: PathBuf) -> Task<Message> {
    let path_str = path.to_string_lossy().into_owned();
    if path_str == app.state.file_name {
        return Task::none();
    }

    app.state.file_tree.selected_path = Some(path);
    if let Some(pos) = app.state.playlist.iter().position(|p| p == &path_str) {
        app.state.current_index = pos;
    }

    if let Some(cached) = app.state.cache.get(&path_str)
        && let Some(cached_data) = cached.as_preview().cloned()
    {
        let gen_id = app
            .state
            .generation_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        return app.update(
            crate::app::messages::SystemMsg::FileLoaded {
                path: path_str,
                content: kglance_core::OpaquePayload::from_arc(cached_data),
                generation_id: gen_id,
            }
            .into(),
        );
    }

    app.current_content = None;
    app.state.reset_content_state_for_loading(path_str.clone());

    crate::app::update::navigation::load_file_task(app, path_str, |p| {
        crate::app::messages::SystemMsg::FilePreviewError(p).into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_util::test_app;

    #[test]
    fn test_handle_toggle_file_tree() {
        let mut app = test_app(None);
        app.state.file_name = "src/main.rs".to_string();
        app.state.markdown.toc_visible = true;

        assert!(!app.state.file_tree.visible);

        // Toggle on
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::Toggle);
        assert!(app.state.file_tree.visible);
        // Should close TOC
        assert!(!app.state.markdown.toc_visible);
        let initial_root = app.state.file_tree.root_dir.clone();
        assert!(initial_root.is_some());

        // Toggle off and on again preserves the same root!
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::Toggle);
        assert!(!app.state.file_tree.visible);
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::Toggle);
        assert!(app.state.file_tree.visible);
        assert_eq!(app.state.file_tree.root_dir, initial_root);
    }

    #[test]
    fn test_toggle_outline_closes_file_tree_and_vice_versa() {
        let mut app = test_app(None);
        app.state.file_name = "src/main.rs".to_string();

        // 1. Open file tree
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::Toggle);
        assert!(app.state.file_tree.visible);
        assert!(!app.state.text.outline_visible);

        // 2. Click outline button in footer -> closes file tree and opens outline
        let _ = crate::features::text::update::handle_toggle_outline(&mut app);
        assert!(app.state.text.outline_visible);
        assert!(!app.state.file_tree.visible);

        // 3. Open file tree again -> closes outline and opens file tree
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::Toggle);
        assert!(app.state.file_tree.visible);
        assert!(!app.state.text.outline_visible);
    }

    #[test]
    fn test_handle_toggle_folder_and_collapse_all() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let dir_path = temp_dir.path();
        let sub_dir = dir_path.join("sub_folder");
        let _ = std::fs::create_dir(&sub_dir);
        let _ = std::fs::write(sub_dir.join("inner.txt"), "hello");

        let mut app = test_app(None);
        app.state.file_tree.set_root(dir_path.to_path_buf());

        assert_eq!(app.state.file_tree.nodes.len(), 1);
        assert!(!app.state.file_tree.nodes[0].is_expanded);
        assert!(app.state.file_tree.nodes[0].children.is_none());

        // Toggle folder open -> schedules async load, then FolderLoaded populates children
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::ToggleFolder(sub_dir.clone()));
        assert!(app.state.file_tree.nodes[0].is_expanded);
        assert!(app.state.file_tree.nodes[0].children.is_none());

        let loaded = crate::features::file_tree::scanner::scan_directory(&sub_dir, 1);
        let _ = handle_file_tree_msg(
            &mut app,
            FileTreeMsg::FolderLoaded {
                path: sub_dir,
                children: kglance_core::OpaquePayload::new(loaded),
            },
        );
        assert_eq!(
            app.state.file_tree.nodes[0]
                .children
                .as_ref()
                .unwrap()
                .len(),
            1
        );

        // Collapse all
        let _ = handle_file_tree_msg(&mut app, FileTreeMsg::CollapseAll);
        assert!(!app.state.file_tree.nodes[0].is_expanded);
    }

    #[test]
    fn test_handle_select_same_file_is_noop() {
        let mut app = test_app(None);
        app.state.file_name = "src/main.rs".to_string();

        let _ = handle_file_tree_msg(
            &mut app,
            FileTreeMsg::SelectFile(PathBuf::from("src/main.rs")),
        );
        // file_name unchanged, still ready
        assert_eq!(app.state.file_name, "src/main.rs");
    }
}
