use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::types::FileTreeNode;

pub(super) fn collect_expanded_dirs(nodes: &[FileTreeNode], out: &mut Vec<(PathBuf, usize)>) {
    for node in nodes {
        if node.is_dir && node.is_expanded {
            out.push((node.path.clone(), node.depth + 1));
            if let Some(ref children) = node.children {
                collect_expanded_dirs(children, out);
            }
        }
    }
}

pub(super) fn find_expanded_dir_depth(nodes: &[FileTreeNode], target: &Path) -> Option<usize> {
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

pub(super) fn merge_node_lists(
    existing: Vec<FileTreeNode>,
    incoming: Vec<FileTreeNode>,
) -> Vec<FileTreeNode> {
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

pub(super) fn merge_folder_children(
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

pub(super) fn expand_ancestors_of_path(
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

pub(super) fn toggle_folder_in_nodes(nodes: &mut [FileTreeNode], target: &Path) -> Option<usize> {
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

pub(super) fn set_folder_children_in_nodes(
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

pub(super) fn collapse_all_nodes(nodes: &mut [FileTreeNode]) {
    for node in nodes.iter_mut() {
        if node.is_dir {
            node.is_expanded = false;
            if let Some(ref mut children) = node.children {
                collapse_all_nodes(children);
            }
        }
    }
}
