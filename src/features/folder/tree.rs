use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::core::types::human_file_kind;
use crate::core::utils::human_size;
use crate::features::archive::types::ArchiveEntry;
use crate::features::folder::types::{DirEntry, FolderRowState, FolderState};
use crate::ui::theme::icon_theme::icon_for_entry;

pub const CHEVRON_RIGHT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 18 15 12 9 6"></polyline></svg>"#;
pub const CHEVRON_DOWN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"></polyline></svg>"#;

struct ArchiveTreeNode {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    modified: String,
    children: BTreeMap<String, ArchiveTreeNode>,
}

pub fn build_archive_tree_rows(entries: Vec<ArchiveEntry>) -> Vec<FolderRowState> {
    let mut root_children: BTreeMap<String, ArchiveTreeNode> = BTreeMap::new();

    for entry in entries {
        let clean_path = entry.path.trim_matches('/').replace('\\', "/");
        if clean_path.is_empty() {
            continue;
        }

        let parts: Vec<&str> = clean_path.split('/').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            continue;
        }

        let mut current_map = &mut root_children;
        let mut accumulated_path = String::new();

        for (i, part) in parts.iter().enumerate() {
            if !accumulated_path.is_empty() {
                accumulated_path.push('/');
            }
            accumulated_path.push_str(part);

            let is_last = i == parts.len() - 1;
            let node_is_dir = if is_last { entry.is_dir } else { true };
            let (node_size, node_modified) = if is_last {
                (entry.size, entry.modified.clone())
            } else {
                (0, String::new())
            };

            let node = current_map
                .entry((*part).to_string())
                .or_insert_with(|| ArchiveTreeNode {
                    name: (*part).to_string(),
                    path: accumulated_path.clone(),
                    is_dir: node_is_dir,
                    size: node_size,
                    modified: node_modified.clone(),
                    children: BTreeMap::new(),
                });

            if is_last {
                node.is_dir = entry.is_dir;
                node.size = entry.size;
                if !entry.modified.is_empty() {
                    node.modified = entry.modified.clone();
                }
            }

            current_map = &mut node.children;
        }
    }

    let mut rows = Vec::new();
    flatten_archive_nodes(&root_children, 0, None, &mut rows);
    rows
}

fn flatten_archive_nodes(
    nodes: &BTreeMap<String, ArchiveTreeNode>,
    depth: usize,
    parent_path: Option<&str>,
    rows: &mut Vec<FolderRowState>,
) {
    let mut sorted_nodes: Vec<&ArchiveTreeNode> = nodes.values().collect();
    sorted_nodes.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    for node in sorted_nodes {
        let icon = icon_for_entry(&node.name, node.is_dir);
        let kind = human_file_kind(&node.name, node.is_dir).to_string();
        let size = if node.is_dir {
            "—".to_string()
        } else {
            human_size(node.size)
        };
        let raw_size = if node.is_dir { 0 } else { node.size };

        rows.push(FolderRowState {
            name: node.name.clone(),
            display_name: node.name.clone(),
            kind,
            size,
            raw_size,
            modified: node.modified.clone(),
            raw_modified: 0,
            path: node.path.clone(),
            is_dir: node.is_dir,
            icon,
            depth,
            parent_path: parent_path.map(str::to_string),
        });

        if node.is_dir && !node.children.is_empty() {
            flatten_archive_nodes(&node.children, depth + 1, Some(&node.path), rows);
        }
    }
}

pub fn build_folder_tree_rows(entries: Vec<DirEntry>) -> Vec<FolderRowState> {
    entries
        .into_iter()
        .map(|entry| {
            let icon = icon_for_entry(&entry.name, entry.is_dir);
            let kind = human_file_kind(&entry.name, entry.is_dir).to_string();
            let size = if entry.is_dir {
                "—".to_string()
            } else {
                human_size(entry.size)
            };
            let raw_size = if entry.is_dir { 0 } else { entry.size };
            let parent_path = Path::new(&entry.path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned());

            FolderRowState {
                name: entry.name.clone(),
                display_name: entry.name,
                kind,
                size,
                raw_size,
                modified: entry.modified,
                raw_modified: entry.raw_modified,
                path: entry.path,
                is_dir: entry.is_dir,
                icon,
                depth: 0,
                parent_path,
            }
        })
        .collect()
}

const MAX_SEARCH_SCAN_DEPTH: usize = 12;
const MAX_SEARCH_SCAN_ROWS: usize = 10_000;

pub fn read_folder_tree_recursive(root_path: &str) -> Result<Vec<FolderRowState>, std::io::Error> {
    let mut rows = Vec::new();
    collect_folder_rows_recursive(root_path, 0, &mut rows)?;
    Ok(rows)
}

fn collect_folder_rows_recursive(
    dir_path: &str,
    depth: usize,
    out: &mut Vec<FolderRowState>,
) -> Result<(), std::io::Error> {
    if depth >= MAX_SEARCH_SCAN_DEPTH || out.len() >= MAX_SEARCH_SCAN_ROWS {
        return Ok(());
    }

    let mut children = if depth == 0 {
        read_child_folder_rows_at_depth(dir_path, 0)?
    } else {
        read_child_folder_rows(dir_path, depth - 1)?
    };

    children.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    for child in children {
        if out.len() >= MAX_SEARCH_SCAN_ROWS {
            break;
        }
        let is_dir = child.is_dir;
        let child_path = child.path.clone();
        out.push(child);

        if is_dir {
            let is_symlink = std::fs::symlink_metadata(&child_path)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if !is_symlink {
                let _ = collect_folder_rows_recursive(&child_path, depth + 1, out);
            }
        }
    }

    Ok(())
}

fn read_child_folder_rows_at_depth(
    dir_path: &str,
    depth: usize,
) -> Result<Vec<FolderRowState>, std::io::Error> {
    let mut rows = read_child_folder_rows(dir_path, 0)?;
    for row in &mut rows {
        row.depth = depth;
        if depth == 0 {
            row.parent_path = None;
        }
    }
    Ok(rows)
}

pub fn read_child_folder_rows(
    parent_path: &str,
    parent_depth: usize,
) -> Result<Vec<FolderRowState>, std::io::Error> {
    use crate::core::utils::human_time;

    let dir = std::fs::read_dir(parent_path)?;
    let mut child_rows = Vec::new();

    for entry in dir {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        let metadata = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => match entry.path().symlink_metadata() {
                Ok(symlink_meta) => symlink_meta,
                Err(_) => continue,
            },
        };

        let modified_time = metadata
            .modified()
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let raw_modified = modified_time
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path().to_string_lossy().to_string();
        let is_dir = metadata.is_dir();
        let icon = icon_for_entry(&name, is_dir);
        let kind = human_file_kind(&name, is_dir).to_string();
        let size = if is_dir {
            "—".to_string()
        } else {
            human_size(metadata.len())
        };
        let raw_size = if is_dir { 0 } else { metadata.len() };

        child_rows.push(FolderRowState {
            name: name.clone(),
            display_name: name,
            kind,
            size,
            raw_size,
            modified: human_time(modified_time),
            raw_modified,
            path,
            is_dir,
            icon,
            depth: parent_depth + 1,
            parent_path: Some(parent_path.to_string()),
        });
    }

    Ok(child_rows)
}

pub fn filter_visible_folder_rows<'a>(
    rows: &'a [FolderRowState],
    expanded_paths: &HashSet<String>,
) -> Vec<&'a FolderRowState> {
    let mut visible = Vec::new();
    let mut visible_parent_paths = HashSet::new();

    for row in rows {
        let is_visible = if row.depth == 0 {
            true
        } else if let Some(ref parent) = row.parent_path {
            visible_parent_paths.contains(parent) && expanded_paths.contains(parent)
        } else {
            false
        };

        if is_visible {
            visible.push(row);
            if row.is_dir && expanded_paths.contains(&row.path) {
                visible_parent_paths.insert(row.path.clone());
            }
        }
    }

    visible
}

pub fn collect_visible_folder_rows(state: &FolderState) -> Vec<(usize, bool)> {
    let query = state.search_query.trim().to_lowercase();
    let mut visible = Vec::new();

    if query.is_empty() {
        let mut visible_parent_paths: HashSet<&str> = HashSet::new();

        for (row_index, row) in state.rows.iter().enumerate() {
            let is_visible = if row.depth == 0 {
                true
            } else if let Some(ref parent) = row.parent_path {
                visible_parent_paths.contains(parent.as_str())
                    && state.expanded_paths.contains(parent)
            } else {
                false
            };

            if !is_visible {
                continue;
            }

            let is_expanded = row.is_dir && state.expanded_paths.contains(&row.path);
            if is_expanded {
                visible_parent_paths.insert(row.path.as_str());
            }

            visible.push((row_index, is_expanded));
        }

        return visible;
    }

    let mut parent_by_path: HashMap<&str, Option<&str>> = HashMap::with_capacity(state.rows.len());
    for row in &state.rows {
        parent_by_path.insert(row.path.as_str(), row.parent_path.as_deref());
    }

    let mut matched_indices = vec![false; state.rows.len()];
    let mut force_expanded_paths: HashSet<&str> = HashSet::new();

    for (row_index, row) in state.rows.iter().enumerate() {
        if row.name.to_lowercase().contains(&query) {
            matched_indices[row_index] = true;
            let mut cur_parent = row.parent_path.as_deref();
            while let Some(parent) = cur_parent {
                if !force_expanded_paths.insert(parent) {
                    break;
                }
                cur_parent = parent_by_path.get(parent).copied().flatten();
            }
        }
    }

    for (row_index, row) in state.rows.iter().enumerate() {
        let is_force_expanded = row.is_dir && force_expanded_paths.contains(row.path.as_str());
        if matched_indices[row_index] || is_force_expanded {
            visible.push((row_index, is_force_expanded));
        }
    }

    visible
}

pub fn visible_folder_row_indices(state: &FolderState) -> Vec<usize> {
    collect_visible_folder_rows(state)
        .into_iter()
        .map(|(idx, _)| idx)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_archive_tree_hierarchical() {
        let entries = vec![
            ArchiveEntry {
                path: "src/main.rs".to_string(),
                size: 100,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
            ArchiveEntry {
                path: "src/app/view.rs".to_string(),
                size: 200,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
            ArchiveEntry {
                path: "README.md".to_string(),
                size: 50,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
        ];

        let rows = build_archive_tree_rows(entries);

        // Folders come first: "src" (depth 0), inside src: "app" (depth 1), view.rs (depth 2), main.rs (depth 1)
        let src_row = rows.iter().find(|r| r.name == "src").unwrap();
        assert_eq!(src_row.depth, 0);
        assert!(src_row.is_dir);
        assert_eq!(src_row.display_name, "src");

        let app_row = rows.iter().find(|r| r.name == "app").unwrap();
        assert_eq!(app_row.depth, 1);
        assert!(app_row.is_dir);
        assert_eq!(app_row.parent_path.as_deref(), Some("src"));

        let view_row = rows.iter().find(|r| r.name == "view.rs").unwrap();
        assert_eq!(view_row.depth, 2);
        assert!(!view_row.is_dir);
        assert_eq!(view_row.parent_path.as_deref(), Some("src/app"));

        let readme_row = rows.iter().find(|r| r.name == "README.md").unwrap();
        assert_eq!(readme_row.depth, 0);
        assert_eq!(readme_row.parent_path, None);
    }

    #[test]
    fn test_filter_visible_folder_rows() {
        let entries = vec![
            ArchiveEntry {
                path: "src/main.rs".to_string(),
                size: 100,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
            ArchiveEntry {
                path: "src/app/view.rs".to_string(),
                size: 200,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
            ArchiveEntry {
                path: "README.md".to_string(),
                size: 50,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
        ];

        let rows = build_archive_tree_rows(entries);
        let mut expanded = HashSet::new();

        // Initially nothing expanded -> only depth 0 visible
        let visible = filter_visible_folder_rows(&rows, &expanded);
        let visible_names: Vec<&str> = visible.iter().map(|r| r.display_name.as_str()).collect();
        assert_eq!(visible_names, vec!["src", "README.md"]);

        // Expand "src" -> depth 0 and depth 1 visible ("app" and "main.rs")
        expanded.insert("src".to_string());
        let visible = filter_visible_folder_rows(&rows, &expanded);
        let visible_names: Vec<&str> = visible.iter().map(|r| r.display_name.as_str()).collect();
        assert_eq!(visible_names, vec!["src", "app", "main.rs", "README.md"]);

        // Expand "src/app" -> depth 2 "view.rs" also visible
        expanded.insert("src/app".to_string());
        let visible = filter_visible_folder_rows(&rows, &expanded);
        let visible_names: Vec<&str> = visible.iter().map(|r| r.display_name.as_str()).collect();
        assert_eq!(
            visible_names,
            vec!["src", "app", "view.rs", "main.rs", "README.md"]
        );
    }

    #[test]
    fn test_read_child_folder_rows() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let sub_dir = temp_dir.path().join("sub");
        std::fs::create_dir(&sub_dir).expect("create sub dir");
        let child_file = sub_dir.join("child.txt");
        std::fs::write(&child_file, b"content").expect("write child file");

        let parent_str = sub_dir.to_string_lossy().to_string();
        let child_rows = read_child_folder_rows(&parent_str, 0).expect("read child rows");

        assert_eq!(child_rows.len(), 1);
        let child = &child_rows[0];
        assert_eq!(child.name, "child.txt");
        assert_eq!(child.depth, 1);
        assert_eq!(child.parent_path.as_deref(), Some(parent_str.as_str()));
        assert!(!child.is_dir);
    }

    #[test]
    fn test_visible_folder_row_indices_with_expansion_and_search() {
        let entries = vec![
            ArchiveEntry {
                path: "src/main.rs".to_string(),
                size: 100,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
            ArchiveEntry {
                path: "src/app/view.rs".to_string(),
                size: 200,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
            ArchiveEntry {
                path: "README.md".to_string(),
                size: 50,
                is_dir: false,
                modified: "2026-01-01".to_string(),
                archive_path: "test.zip".to_string(),
            },
        ];

        let rows = build_archive_tree_rows(entries);
        let mut state = FolderState {
            rows,
            ..Default::default()
        };

        // Initially: only depth 0 visible -> "src" (index 0) and "README.md" (index 4)
        let indices = visible_folder_row_indices(&state);
        let names: Vec<&str> = indices
            .iter()
            .map(|&i| state.rows[i].name.as_str())
            .collect();
        assert_eq!(names, vec!["src", "README.md"]);

        // Expand "src"
        state.expanded_paths.insert("src".to_string());
        let indices = visible_folder_row_indices(&state);
        let names: Vec<&str> = indices
            .iter()
            .map(|&i| state.rows[i].name.as_str())
            .collect();
        assert_eq!(names, vec!["src", "app", "main.rs", "README.md"]);

        // Search query "main" reveals parent "src" + "main.rs"
        state.search_query = "main".to_string();
        let indices = visible_folder_row_indices(&state);
        let names: Vec<&str> = indices
            .iter()
            .map(|&i| state.rows[i].name.as_str())
            .collect();
        assert_eq!(names, vec!["src", "main.rs"]);

        // Collapse all, then search for nested "view.rs" -> temporarily expands "src" and "app"
        state.expanded_paths.clear();
        state.search_query = "view".to_string();
        let rows_with_expansion = collect_visible_folder_rows(&state);
        let expanded_names: Vec<(&str, bool)> = rows_with_expansion
            .iter()
            .map(|&(i, exp)| (state.rows[i].name.as_str(), exp))
            .collect();
        assert_eq!(
            expanded_names,
            vec![("src", true), ("app", true), ("view.rs", false)]
        );

        // Clearing search restores collapsed state
        state.search_query.clear();
        let indices = visible_folder_row_indices(&state);
        let names: Vec<&str> = indices
            .iter()
            .map(|&i| state.rows[i].name.as_str())
            .collect();
        assert_eq!(names, vec!["src", "README.md"]);

        // Search query with no match
        state.search_query = "nonexistent".to_string();
        let indices = visible_folder_row_indices(&state);
        assert!(indices.is_empty());
    }

    #[test]
    fn test_read_folder_tree_recursive_loads_nested_files() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let root = temp_dir.path();
        std::fs::create_dir_all(root.join("sub/inner")).expect("create nested dirs");
        std::fs::write(root.join("sub/inner/target.txt"), "hello").expect("write file");

        let rows = read_folder_tree_recursive(&root.to_string_lossy()).expect("recursive scan");
        let names: Vec<(&str, usize)> = rows.iter().map(|r| (r.name.as_str(), r.depth)).collect();
        assert_eq!(names, vec![("sub", 0), ("inner", 1), ("target.txt", 2)]);

        let state = FolderState {
            rows,
            search_query: "target".to_string(),
            ..Default::default()
        };
        let visible = collect_visible_folder_rows(&state);
        let visible_names: Vec<(&str, bool)> = visible
            .iter()
            .map(|&(i, exp)| (state.rows[i].name.as_str(), exp))
            .collect();
        assert_eq!(
            visible_names,
            vec![("sub", true), ("inner", true), ("target.txt", false)]
        );
    }
}
