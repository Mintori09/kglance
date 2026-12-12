use std::path::{Path, PathBuf};

use super::tree_ops::{
    collapse_all_nodes, collect_expanded_dirs, expand_ancestors_of_path, find_expanded_dir_depth,
    merge_folder_children, merge_node_lists, set_folder_children_in_nodes, toggle_folder_in_nodes,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeNode {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_expanded: bool,
    pub depth: usize,
    pub children: Option<Vec<FileTreeNode>>,
}

#[derive(Debug, Clone)]
pub struct FileTreeState {
    pub visible: bool,
    pub root_dir: Option<PathBuf>,
    pub root_name: String,
    pub nodes: Vec<FileTreeNode>,
    pub selected_path: Option<PathBuf>,
    pub sidebar_width: f32,
    pub sidebar_resizing: bool,
    pub sidebar_drag_start_x: Option<f32>,
    pub sidebar_drag_start_width: f32,
    pub scroll_y: f32,
    pub viewport_height: f32,
    pub filter_query: String,
    pub all_loaded: bool,
    pub search_scan_in_progress: bool,
}

impl Default for FileTreeState {
    fn default() -> Self {
        Self {
            visible: false,
            root_dir: None,
            root_name: String::new(),
            nodes: Vec::new(),
            selected_path: None,
            sidebar_width: 288.0,
            sidebar_resizing: false,
            sidebar_drag_start_x: None,
            sidebar_drag_start_width: 288.0,
            scroll_y: 0.0,
            viewport_height: 0.0,
            filter_query: String::new(),
            all_loaded: false,
            search_scan_in_progress: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct ExternalPathSync {
    pub root_to_scan: Option<PathBuf>,
    pub folders_to_scan: Vec<(PathBuf, usize)>,
}

impl FileTreeState {
    /// Resets session-specific tree state when closing the preview window,
    /// preserving the user's resized `sidebar_width` within the daemon session.
    pub fn reset_session(&mut self) {
        let sidebar_width = self.sidebar_width;
        *self = Self {
            sidebar_width,
            sidebar_drag_start_width: sidebar_width,
            ..Self::default()
        };
    }

    pub fn set_root_async(&mut self, root: PathBuf) -> PathBuf {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        self.root_name = if name.is_empty() {
            "root".to_string()
        } else {
            name
        };
        self.nodes.clear();
        self.root_dir = Some(root.clone());
        self.scroll_y = 0.0;
        self.filter_query.clear();
        self.all_loaded = false;
        self.search_scan_in_progress = false;
        root
    }

    pub fn set_root(&mut self, root: PathBuf) {
        let root = self.set_root_async(root);
        self.nodes = super::scanner::scan_directory(&root, 0);
    }

    pub fn update_external_path(&mut self, target_path: &Path) -> ExternalPathSync {
        let new_root = if target_path.is_dir() {
            target_path.to_path_buf()
        } else {
            target_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        };

        let is_within_current_root = self
            .root_dir
            .as_ref()
            .is_some_and(|root| target_path.starts_with(root));

        if !is_within_current_root {
            let root = self.set_root_async(new_root);
            self.selected_path = Some(target_path.to_path_buf());
            return ExternalPathSync {
                root_to_scan: Some(root),
                folders_to_scan: Vec::new(),
            };
        }

        let folders_to_scan = self.select_and_reveal_path(target_path);
        ExternalPathSync {
            root_to_scan: None,
            folders_to_scan,
        }
    }

    pub fn select_and_reveal_path(&mut self, target_path: &Path) -> Vec<(PathBuf, usize)> {
        self.selected_path = Some(target_path.to_path_buf());
        let mut pending = Vec::new();
        expand_ancestors_of_path(&mut self.nodes, target_path, &mut pending);
        pending
    }

    /// Toggles a folder's expanded state.
    /// Returns `Some(child_depth)` when the folder was expanded and its children
    /// have not been loaded yet, so the caller can scan asynchronously.
    pub fn toggle_folder(&mut self, path: &Path) -> Option<usize> {
        toggle_folder_in_nodes(&mut self.nodes, path)
    }

    pub fn set_folder_children(&mut self, path: &Path, children: Vec<FileTreeNode>) {
        set_folder_children_in_nodes(&mut self.nodes, path, children);
    }

    pub fn collapse_all(&mut self) {
        collapse_all_nodes(&mut self.nodes);
        self.scroll_y = 0.0;
    }

    pub fn watched_dirs_with_depths(&self) -> Vec<(PathBuf, usize)> {
        if !self.visible {
            return Vec::new();
        }
        let mut dirs = Vec::new();
        if let Some(ref root) = self.root_dir {
            dirs.push((root.clone(), 0));
        }
        collect_expanded_dirs(&self.nodes, &mut dirs);
        dirs
    }

    pub fn watched_dirs(&self) -> Vec<PathBuf> {
        self.watched_dirs_with_depths()
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    }

    pub fn dir_depth(&self, dir: &Path) -> Option<usize> {
        if self.root_dir.as_deref() == Some(dir) {
            return Some(0);
        }
        find_expanded_dir_depth(&self.nodes, dir)
    }

    pub fn merge_directory_entries(&mut self, dir: &Path, new_entries: Vec<FileTreeNode>) {
        if self.root_dir.as_deref() == Some(dir) {
            let existing = std::mem::take(&mut self.nodes);
            self.nodes = merge_node_lists(existing, new_entries);
            return;
        }
        merge_folder_children(&mut self.nodes, dir, new_entries);
    }
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
