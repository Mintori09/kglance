use std::collections::hash_map::DefaultHasher;
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use serde::Deserialize;
use zip::ZipArchive;

use crate::features::common::parser::traits::ParseError;
use crate::features::common::parser::types::ParsedContent;

use super::handle;

const MAX_ENTRY_COUNT: usize = 10_000;
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const READY_MARKER: &str = ".kglance-mdz-ready";
const MARKDOWN_EXTS: &[&str] = &["md", "markdown", "mdown", "mdwn", "mkd", "mkdn"];
static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Default, Deserialize)]
struct Manifest {
    #[serde(alias = "entryPoint")]
    entry_point: Option<String>,
}

pub fn parse_mdz(path: &Path) -> Result<ParsedContent, ParseError> {
    let extract_dir = cache_dir_for(path)?;
    let marker = extract_dir.join(READY_MARKER);

    if !marker.is_file() {
        extract_archive(path, &extract_dir)?;
    }

    let entry_path = resolve_entry_markdown(&extract_dir)?;
    let raw = fs::read_to_string(&entry_path)
        .map_err(|e| ParseError::ParseFailed(format!("Failed to read MDZ entry file: {e}")))?;

    let parent = entry_path.parent().unwrap_or(&extract_dir);
    let (blocks, images) = handle::parse_markdown(&raw, parent);

    Ok(ParsedContent::Markdown {
        content: raw,
        images,
        blocks,
    })
}

fn cache_dir_for(path: &Path) -> Result<PathBuf, ParseError> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let metadata = fs::metadata(path)
        .map_err(|e| ParseError::ParseFailed(format!("Failed to stat MDZ file: {e}")))?;

    let mut hasher = DefaultHasher::new();
    canonical.hash(&mut hasher);
    metadata.len().hash(&mut hasher);
    if let Ok(modified) = metadata.modified()
        && let Ok(duration) = modified.duration_since(UNIX_EPOCH)
    {
        duration.as_secs().hash(&mut hasher);
        duration.subsec_nanos().hash(&mut hasher);
    }

    let key = format!("{:016x}", hasher.finish());
    Ok(cache_root().join(key))
}

fn cache_root() -> PathBuf {
    dirs::cache_dir()
        .map(|dir| dir.join("kglance").join("mdz"))
        .unwrap_or_else(|| std::env::temp_dir().join(format!("kglance-mdz-{}", std::process::id())))
}

fn extract_archive(path: &Path, extract_dir: &Path) -> Result<(), ParseError> {
    let file = File::open(path)
        .map_err(|e| ParseError::ParseFailed(format!("Failed to open MDZ archive: {e}")))?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .map_err(|e| ParseError::ParseFailed(format!("Invalid MDZ archive: {e}")))?;

    if archive.len() > MAX_ENTRY_COUNT {
        return Err(ParseError::ParseFailed(
            "MDZ archive contains too many entries".to_string(),
        ));
    }

    let parent_dir = extract_dir
        .parent()
        .ok_or_else(|| ParseError::ParseFailed("Invalid MDZ cache path".to_string()))?;
    fs::create_dir_all(parent_dir)
        .map_err(|e| ParseError::ParseFailed(format!("Failed to create MDZ cache dir: {e}")))?;

    let seq = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    let staging_name = format!(
        ".staging-{}-{}-{}",
        extract_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("mdz"),
        std::process::id(),
        seq
    );
    let staging_dir = parent_dir.join(staging_name);
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)
        .map_err(|e| ParseError::ParseFailed(format!("Failed to create MDZ staging dir: {e}")))?;

    let mut total_written: u64 = 0;

    let result = (|| -> Result<(), ParseError> {
        for idx in 0..archive.len() {
            let entry = archive
                .by_index(idx)
                .map_err(|e| ParseError::ParseFailed(format!("Failed to read MDZ entry: {e}")))?;

            let Some(enclosed) = entry.enclosed_name() else {
                continue;
            };
            if enclosed.starts_with(READY_MARKER) {
                continue;
            }

            let out_path = staging_dir.join(enclosed);
            if entry.is_dir() {
                fs::create_dir_all(&out_path).map_err(|e| {
                    ParseError::ParseFailed(format!("Failed to create MDZ directory: {e}"))
                })?;
                continue;
            }

            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    ParseError::ParseFailed(format!("Failed to create MDZ parent dir: {e}"))
                })?;
            }

            let remaining = MAX_TOTAL_BYTES.saturating_sub(total_written);
            let entry_limit = MAX_ENTRY_BYTES.min(remaining);
            let mut limited = entry.take(entry_limit.saturating_add(1));
            let mut out_file = File::create(&out_path).map_err(|e| {
                ParseError::ParseFailed(format!("Failed to write MDZ entry file: {e}"))
            })?;

            let written = std::io::copy(&mut limited, &mut out_file).map_err(|e| {
                ParseError::ParseFailed(format!("Failed to extract MDZ entry: {e}"))
            })?;

            if written > entry_limit {
                return Err(ParseError::ParseFailed(
                    "MDZ archive exceeds maximum extracted size".to_string(),
                ));
            }

            total_written = total_written.saturating_add(written);
        }

        fs::write(staging_dir.join(READY_MARKER), b"ok")
            .map_err(|e| ParseError::ParseFailed(format!("Failed to finalize MDZ cache: {e}")))?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&staging_dir);
        return result;
    }

    if let Err(first_err) = fs::rename(&staging_dir, extract_dir) {
        if extract_dir.join(READY_MARKER).is_file() {
            let _ = fs::remove_dir_all(&staging_dir);
            return Ok(());
        }
        let _ = fs::remove_dir_all(extract_dir);
        if let Err(second_err) = fs::rename(&staging_dir, extract_dir) {
            let _ = fs::remove_dir_all(&staging_dir);
            if extract_dir.join(READY_MARKER).is_file() {
                return Ok(());
            }
            return Err(ParseError::ParseFailed(format!(
                "Failed to publish MDZ cache ({first_err}; retry: {second_err})"
            )));
        }
    }

    Ok(())
}

fn resolve_entry_markdown(extract_dir: &Path) -> Result<PathBuf, ParseError> {
    let mut files = Vec::new();
    collect_files(extract_dir, extract_dir, &mut files);

    if let Some(entry_point) = read_manifest_entry_point(&files) {
        let normalized = normalize_rel_path(&entry_point);
        if let Some(found) = files
            .iter()
            .find(|(rel, path)| rel.eq_ignore_ascii_case(&normalized) && is_markdown_path(path))
        {
            return Ok(found.1.clone());
        }
    }

    if let Some(found) = files
        .iter()
        .find(|(rel, _)| rel.eq_ignore_ascii_case("index.md"))
    {
        return Ok(found.1.clone());
    }

    if let Some(found) = files
        .iter()
        .find(|(rel, _)| rel.eq_ignore_ascii_case("readme.md"))
    {
        return Ok(found.1.clone());
    }

    let mut md_files: Vec<&(String, PathBuf)> = files
        .iter()
        .filter(|(_, path)| is_markdown_path(path))
        .collect();
    md_files.sort_by_key(|(rel, _)| (rel.matches('/').count(), rel.as_str()));

    md_files
        .first()
        .map(|(_, path)| path.clone())
        .ok_or_else(|| {
            ParseError::ParseFailed("No Markdown entry file found in MDZ archive".to_string())
        })
}

fn read_manifest_entry_point(files: &[(String, PathBuf)]) -> Option<String> {
    let (_, manifest_path) = files
        .iter()
        .find(|(rel, _)| rel.eq_ignore_ascii_case("manifest.json"))?;
    let text = fs::read_to_string(manifest_path).ok()?;
    let manifest: Manifest = serde_json::from_str(&text).ok()?;
    manifest
        .entry_point
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn normalize_rel_path(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut s = replaced.as_str();
    while let Some(stripped) = s.strip_prefix("./").or_else(|| s.strip_prefix('/')) {
        s = stripped;
    }
    s.to_string()
}

fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| MARKDOWN_EXTS.iter().any(|m| ext.eq_ignore_ascii_case(m)))
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if rel_str != READY_MARKER {
                out.push((rel_str, path));
            }
        }
    }
}

#[cfg(test)]
#[path = "mdz_tests.rs"]
mod tests;
