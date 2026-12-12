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
