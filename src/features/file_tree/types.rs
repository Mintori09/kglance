use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

fn collect_expanded_dirs(nodes: &[FileTreeNode], out: &mut Vec<(PathBuf, usize)>) {
    for node in nodes {
        if node.is_dir && node.is_expanded {
            out.push((node.path.clone(), node.depth + 1));
            if let Some(ref children) = node.children {
                collect_expanded_dirs(children, out);
            }
        }
    }
}

fn find_expanded_dir_depth(nodes: &[FileTreeNode], target: &Path) -> Option<usize> {
    for node in nodes {
        if node.is_dir && node.is_expanded {
            if node.path == target {
                return Some(node.depth + 1);
            }
            if let Some(ref children) = node.children
                && let Some(depth) = find_expanded_dir_depth(children, target)
            {
                return Some(depth);
            }
        }
    }
    None
}

fn merge_node_lists(existing: Vec<FileTreeNode>, incoming: Vec<FileTreeNode>) -> Vec<FileTreeNode> {
    let mut existing_dirs: HashMap<PathBuf, (bool, Option<Vec<FileTreeNode>>)> = existing
        .into_iter()
        .filter(|n| n.is_dir)
        .map(|n| (n.path, (n.is_expanded, n.children)))
        .collect();

    incoming
        .into_iter()
        .map(|mut node| {
            if node.is_dir
                && let Some((was_expanded, prev_children)) = existing_dirs.remove(&node.path)
            {
                node.is_expanded = was_expanded;
                node.children = match (prev_children, node.children.take()) {
                    (Some(prev), Some(incoming)) => Some(merge_node_lists(prev, incoming)),
                    (Some(prev), None) => Some(prev),
                    (None, incoming) => incoming,
                };
            }
            node
        })
        .collect()
}

fn merge_folder_children(
    nodes: &mut [FileTreeNode],
    target: &Path,
    new_entries: Vec<FileTreeNode>,
) -> bool {
    for node in nodes.iter_mut() {
        if node.is_dir && node.path == target {
            let existing = node.children.take().unwrap_or_default();
            node.children = Some(merge_node_lists(existing, new_entries));
            return true;
        }
        if let Some(ref mut children) = node.children
            && merge_folder_children(children, target, new_entries.clone())
        {
            return true;
        }
    }
    false
}

fn expand_ancestors_of_path(
    nodes: &mut [FileTreeNode],
    target_path: &Path,
    pending_scans: &mut Vec<(PathBuf, usize)>,
) {
    for node in nodes.iter_mut() {
        if node.is_dir && target_path.starts_with(&node.path) {
            node.is_expanded = true;
            if node.children.is_none() {
                pending_scans.push((node.path.clone(), node.depth + 1));
            } else if let Some(ref mut children) = node.children {
                expand_ancestors_of_path(children, target_path, pending_scans);
            }
        }
    }
}

fn toggle_folder_in_nodes(nodes: &mut [FileTreeNode], target: &Path) -> Option<usize> {
    for node in nodes.iter_mut() {
        if node.is_dir && node.path == target {
            node.is_expanded = !node.is_expanded;
            if node.is_expanded && node.children.is_none() {
                return Some(node.depth + 1);
            }
            return None;
        }
        if let Some(ref mut children) = node.children
            && let Some(depth) = toggle_folder_in_nodes(children, target)
        {
            return Some(depth);
        }
    }
    None
}

fn set_folder_children_in_nodes(
    nodes: &mut [FileTreeNode],
    target: &Path,
    new_children: Vec<FileTreeNode>,
) -> bool {
    for node in nodes.iter_mut() {
        if node.is_dir && node.path == target {
            node.children = Some(new_children);
            return true;
        }
        if let Some(ref mut children) = node.children
            && set_folder_children_in_nodes(children, target, new_children.clone())
        {
            return true;
        }
    }
    false
}

fn collapse_all_nodes(nodes: &mut [FileTreeNode]) {
    for node in nodes.iter_mut() {
        if node.is_dir {
            node.is_expanded = false;
            if let Some(ref mut children) = node.children {
                collapse_all_nodes(children);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_tree_state_default() {
        let state = FileTreeState::default();
        assert!(!state.visible);
        assert!(state.nodes.is_empty());
        assert_eq!(state.sidebar_width, 288.0);
    }

    #[test]
    fn test_collapse_all_nodes() {
        let mut nodes = vec![FileTreeNode {
            path: PathBuf::from("/test"),
            name: "test".to_string(),
            is_dir: true,
            is_expanded: true,
            depth: 0,
            children: Some(vec![FileTreeNode {
                path: PathBuf::from("/test/sub"),
                name: "sub".to_string(),
                is_dir: true,
                is_expanded: true,
                depth: 1,
                children: None,
            }]),
        }];

        collapse_all_nodes(&mut nodes);
        assert!(!nodes[0].is_expanded);
        let children = nodes[0]
            .children
            .as_ref()
            .expect("children should be Some after collapse");
        assert!(!children[0].is_expanded);
    }

    #[test]
    fn test_update_external_path_persists_when_within_root() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let dir_path = temp_dir.path();
        let sub_dir = dir_path.join("src");
        let _ = std::fs::create_dir(&sub_dir);
        let file_a = sub_dir.join("main.rs");
        let _ = std::fs::write(&file_a, "fn main() {}");

        let mut state = FileTreeState::default();
        let sync = state.update_external_path(dir_path);
        assert_eq!(state.root_dir.as_deref(), Some(dir_path));
        assert_eq!(sync.root_to_scan.as_deref(), Some(dir_path));
        // Simulate async RootLoaded delivery
        state.nodes = super::super::scanner::scan_directory(dir_path, 0);

        // Subfile within root retains the original root!
        let sync = state.update_external_path(&file_a);
        assert_eq!(state.root_dir.as_deref(), Some(dir_path));
        assert_eq!(state.selected_path.as_deref(), Some(file_a.as_path()));
        assert!(sync.root_to_scan.is_none());
        assert_eq!(sync.folders_to_scan, vec![(sub_dir.clone(), 1)]);
        // src folder was automatically expanded
        assert!(
            state
                .nodes
                .iter()
                .any(|n| n.path == sub_dir && n.is_expanded)
        );

        // Completely different directory outside root updates root!
        let other_dir = tempfile::tempdir().expect("create other temp dir");
        let other_file = other_dir.path().join("other.txt");
        let _ = std::fs::write(&other_file, "hello");
        let sync = state.update_external_path(&other_file);
        assert_eq!(state.root_dir.as_deref(), Some(other_dir.path()));
        assert_eq!(state.selected_path.as_deref(), Some(other_file.as_path()));
        assert_eq!(sync.root_to_scan.as_deref(), Some(other_dir.path()));
    }

    #[test]
    fn test_merge_directory_entries_preserves_expanded_subtrees() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let root = temp_dir.path();
        let sub_dir = root.join("src");
        let _ = std::fs::create_dir(&sub_dir);
        let _ = std::fs::write(sub_dir.join("lib.rs"), "");
        let _ = std::fs::write(root.join("old.txt"), "");

        let mut state = FileTreeState {
            visible: true,
            ..Default::default()
        };
        state.set_root(root.to_path_buf());
        let _ = state.toggle_folder(&sub_dir);
        let sub_children = super::super::scanner::scan_directory(&sub_dir, 1);
        state.set_folder_children(&sub_dir, sub_children);

        assert_eq!(state.dir_depth(root), Some(0));
        assert_eq!(state.dir_depth(&sub_dir), Some(1));
        assert_eq!(state.watched_dirs().len(), 2);

        // Simulate filesystem change: remove old.txt, add new.txt in root
        let _ = std::fs::remove_file(root.join("old.txt"));
        let _ = std::fs::write(root.join("new.txt"), "");
        let rescanned = super::super::scanner::scan_directory(root, 0);
        state.merge_directory_entries(root, rescanned);

        // Root has src + new.txt (old.txt gone), and src remains expanded with its children
        assert_eq!(state.nodes.len(), 2);
        let src_node = state.nodes.iter().find(|n| n.path == sub_dir).unwrap();
        assert!(src_node.is_expanded);
        assert_eq!(src_node.children.as_ref().unwrap().len(), 1);
        assert!(state.nodes.iter().any(|n| n.name == "new.txt"));
        assert!(!state.nodes.iter().any(|n| n.name == "old.txt"));
    }

    #[test]
    fn test_reset_session_clears_tree_state_but_preserves_width() {
        let mut state = FileTreeState {
            visible: true,
            root_dir: Some(PathBuf::from("/tmp/project")),
            root_name: "project".to_string(),
            nodes: vec![FileTreeNode {
                path: PathBuf::from("/tmp/project/main.rs"),
                name: "main.rs".to_string(),
                is_dir: false,
                is_expanded: false,
                depth: 0,
                children: None,
            }],
            selected_path: Some(PathBuf::from("/tmp/project/main.rs")),
            sidebar_width: 360.0,
            sidebar_resizing: true,
            sidebar_drag_start_x: Some(120.0),
            sidebar_drag_start_width: 288.0,
            scroll_y: 42.0,
            viewport_height: 600.0,
            filter_query: "main".to_string(),
            all_loaded: true,
            search_scan_in_progress: true,
        };

        state.reset_session();

        assert!(!state.visible);
        assert!(state.root_dir.is_none());
        assert!(state.root_name.is_empty());
        assert!(state.nodes.is_empty());
        assert!(state.selected_path.is_none());
        assert_eq!(state.sidebar_width, 360.0);
        assert_eq!(state.sidebar_drag_start_width, 360.0);
        assert!(!state.sidebar_resizing);
        assert!(state.sidebar_drag_start_x.is_none());
        assert_eq!(state.scroll_y, 0.0);
        assert_eq!(state.viewport_height, 0.0);
        assert!(state.filter_query.is_empty());
        assert!(!state.all_loaded);
        assert!(!state.search_scan_in_progress);
    }

    #[test]
    fn test_set_root_async_clears_filter_query() {
        let mut state = FileTreeState {
            filter_query: "old_query".to_string(),
            scroll_y: 80.0,
            all_loaded: true,
            search_scan_in_progress: true,
            ..Default::default()
        };

        state.set_root_async(PathBuf::from("/tmp/new_root"));

        assert_eq!(state.root_dir, Some(PathBuf::from("/tmp/new_root")));
        assert_eq!(state.root_name, "new_root");
        assert!(state.filter_query.is_empty());
        assert_eq!(state.scroll_y, 0.0);
        assert!(!state.all_loaded);
        assert!(!state.search_scan_in_progress);
    }
}
