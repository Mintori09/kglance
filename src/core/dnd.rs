use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use iced::Task;
use iced::widget::image::Handle;
use iced_winit::dnd::{DragIcon, DragRequest};

use crate::core::{ImageState, KglanceState, PreviewData};

const MAX_DRAG_ICON_DIM: u32 = 96;
const MIME_DRAG_ICON_SIZE: u32 = 64;
const DRAG_ICON_ALPHA_SCALE: u32 = 230; // ~90% opacity for a native floating feel
const MAX_RAW_MIME_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MEDIA_THUMB_BYTES: usize = 2 * 1024 * 1024;

static MIME_ICON_CACHE: Mutex<Option<HashMap<String, Option<DragIcon>>>> = Mutex::new(None);

/// Starts a native outgoing Wayland drag-and-drop session for any previewed file or folder.
pub fn start_file_drag<Message: Send + 'static>(
    window_id: iced::window::Id,
    path: &Path,
    state: &KglanceState,
    content: Option<&PreviewData>,
) -> Task<Message> {
    let icon = build_drag_icon_for_preview(path, state, content);
    let Some(request) = build_file_drag_request(path, icon) else {
        return Task::none();
    };

    iced_winit::dnd::queue_drag(window_id, request);
    iced::window::run(window_id, |_| {}).discard()
}

/// Starts a native outgoing Wayland drag-and-drop session for a lightbox media item.
///
/// Uses `path` directly when it exists on disk; otherwise materializes `bytes` into
/// `std::env::temp_dir().join("kglance-dnd")` before initiating the drag.
pub fn start_lightbox_drag<Message: Send + 'static>(
    window_id: iced::window::Id,
    path: Option<&Path>,
    bytes: Option<&[u8]>,
    name_hint: &str,
    ext_hint: Option<&str>,
    icon: Option<DragIcon>,
) -> Task<Message> {
    let owned_path;
    let drag_path = if let Some(p) = path.filter(|p| p.exists()) {
        p
    } else if let Some(raw_bytes) = bytes {
        let Ok(temp_path) = materialize_temp_dnd_file(name_hint, raw_bytes, ext_hint) else {
            return Task::none();
        };
        owned_path = temp_path;
        &owned_path
    } else {
        return Task::none();
    };

    let icon = icon.or_else(|| build_mime_drag_icon(drag_path));
    let Some(request) = build_file_drag_request(drag_path, icon) else {
        return Task::none();
    };

    iced_winit::dnd::queue_drag(window_id, request);
    iced::window::run(window_id, |_| {}).discard()
}

fn temp_dnd_dir() -> PathBuf {
    std::env::temp_dir().join("kglance-dnd")
}

/// Writes in-memory media bytes to a temporary file inside `temp_dir()/kglance-dnd` for outgoing DnD.
pub fn materialize_temp_dnd_file(
    name_hint: &str,
    bytes: &[u8],
    ext_hint: Option<&str>,
) -> std::io::Result<PathBuf> {
    let dir = temp_dnd_dir();
    std::fs::create_dir_all(&dir)?;

    let sanitized: String = name_hint
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let base = sanitized.trim_matches('_');
    let stem = if base.is_empty() {
        "kglance-media"
    } else {
        base
    };
    let ext = ext_hint
        .map(|e| e.trim_start_matches('.'))
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| infer_extension_from_bytes(bytes));

    let path = dir.join(format!("{stem}.{ext}"));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Removes the temporary DnD directory and any materialized files.
pub fn cleanup_temp_dnd_dir() {
    let dir = temp_dnd_dir();
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn infer_extension_from_bytes(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        "jpg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "gif"
    } else if bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        "svg"
    } else {
        "bin"
    }
}

/// Builds a [`DragRequest`] for any file or directory.
///
/// Always offers `text/uri-list` and `text/plain` (the absolute path), and for image files within
/// `MAX_RAW_MIME_BYTES` also offers the native image MIME type and lazy `image/png` conversion.
pub fn build_file_drag_request(path: &Path, icon: Option<DragIcon>) -> Option<DragRequest> {
    let abs_path = resolve_absolute_path(path)?;
    let uri_list = format_uri_list(&abs_path)?;
    let is_dir = abs_path.is_dir();
    let native_mime = (!is_dir).then(|| mime_type_for_path(&abs_path)).flatten();
    let is_image = native_mime.is_some_and(|mime| mime.starts_with("image/"));
    let allow_raw_bytes = is_image
        && std::fs::metadata(&abs_path)
            .map(|meta| meta.len() <= MAX_RAW_MIME_BYTES)
            .unwrap_or(false);

    let can_encode_png = allow_raw_bytes
        && matches!(
            native_mime,
            Some("image/jpeg" | "image/webp" | "image/gif" | "image/bmp")
        );

    let mut mime_types = Vec::with_capacity(5);
    mime_types.push("text/uri-list".to_string());
    if allow_raw_bytes && let Some(mime) = native_mime {
        mime_types.push(mime.to_string());
    }
    if can_encode_png {
        mime_types.push("image/png".to_string());
    }
    mime_types.push("text/plain;charset=utf-8".to_string());
    mime_types.push("text/plain".to_string());

    let plain_path = abs_path.to_string_lossy().into_owned();
    let provider_path = abs_path;

    let provider = Arc::new(move |mime: &str| -> Option<Vec<u8>> {
        match mime {
            "text/uri-list" => Some(uri_list.as_bytes().to_vec()),
            "text/plain" | "text/plain;charset=utf-8" => Some(plain_path.as_bytes().to_vec()),
            requested if allow_raw_bytes && Some(requested) == native_mime => {
                std::fs::read(&provider_path).ok()
            }
            "image/png" if can_encode_png => encode_path_as_png(&provider_path),
            _ => None,
        }
    });

    Some(DragRequest {
        mime_types,
        provider,
        icon,
    })
}

fn resolve_absolute_path(path: &Path) -> Option<PathBuf> {
    if path.as_os_str().is_empty() || !path.exists() {
        return None;
    }
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        std::fs::canonicalize(path)
            .ok()
            .or_else(|| std::env::current_dir().ok().map(|cwd| cwd.join(path)))
    }
}

/// Formats a single file path as an RFC 2483 `text/uri-list` payload (`file://...\r\n`).
pub fn format_uri_list(abs_path: &Path) -> Option<String> {
    let url = url::Url::from_file_path(abs_path).ok()?;
    Some(format!("{url}\r\n"))
}

struct ImageFormatSpec {
    ext: &'static str,
    mime: &'static str,
}

const IMAGE_FORMAT_SPECS: &[ImageFormatSpec] = &[
    ImageFormatSpec {
        ext: "png",
        mime: "image/png",
    },
    ImageFormatSpec {
        ext: "jpg",
        mime: "image/jpeg",
    },
    ImageFormatSpec {
        ext: "jpeg",
        mime: "image/jpeg",
    },
    ImageFormatSpec {
        ext: "webp",
        mime: "image/webp",
    },
    ImageFormatSpec {
        ext: "gif",
        mime: "image/gif",
    },
    ImageFormatSpec {
        ext: "bmp",
        mime: "image/bmp",
    },
    ImageFormatSpec {
        ext: "svg",
        mime: "image/svg+xml",
    },
    ImageFormatSpec {
        ext: "ico",
        mime: "image/x-icon",
    },
    ImageFormatSpec {
        ext: "avif",
        mime: "image/avif",
    },
    ImageFormatSpec {
        ext: "tif",
        mime: "image/tiff",
    },
    ImageFormatSpec {
        ext: "tiff",
        mime: "image/tiff",
    },
];

/// Returns the standard image MIME type for known extensions.
pub fn mime_type_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    IMAGE_FORMAT_SPECS
        .iter()
        .find(|spec| spec.ext.eq_ignore_ascii_case(ext))
        .map(|spec| spec.mime)
}

fn encode_path_as_png(path: &Path) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?;
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

fn build_drag_icon_for_preview(
    path: &Path,
    state: &KglanceState,
    content: Option<&PreviewData>,
) -> Option<DragIcon> {
    let content_icon = match content {
        Some(PreviewData::Image { .. }) => build_drag_icon_from_image_state(&state.image),
        Some(PreviewData::Pdf { .. } | PreviewData::Typst { .. }) => {
            let page_idx = state
                .pdf
                .visible_page
                .load(std::sync::atomic::Ordering::Relaxed);
            state
                .pdf
                .pages
                .get(page_idx)
                .and_then(|entry| build_drag_icon_from_handle(&entry.handle))
        }
        Some(PreviewData::Media {
            thumbnail_or_waveform,
            ..
        }) if !thumbnail_or_waveform.is_empty()
            && thumbnail_or_waveform.len() <= MAX_MEDIA_THUMB_BYTES =>
        {
            build_drag_icon_from_encoded_bytes(thumbnail_or_waveform)
        }
        _ => None,
    };

    content_icon.or_else(|| build_mime_drag_icon(path))
}

pub fn build_drag_icon_from_image_state(image_state: &ImageState) -> Option<DragIcon> {
    let handle = image_state
        .preview_handle
        .as_ref()
        .or(image_state.display_handle.as_ref())
        .or(image_state.handle.as_ref())?;

    build_drag_icon_from_handle(handle)
}

/// Encodes an [`ImageState`]'s RGBA handle into PNG bytes for temporary DnD materialization.
pub fn encode_image_state_to_png(image_state: &ImageState) -> Option<Vec<u8>> {
    let handle = image_state
        .handle
        .as_ref()
        .or(image_state.display_handle.as_ref())
        .or(image_state.preview_handle.as_ref())?;
    let Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = handle
    else {
        return None;
    };
    let mut buf = Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut buf,
        pixels,
        *width,
        *height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .ok()?;
    Some(buf.into_inner())
}

fn build_drag_icon_from_handle(handle: &Handle) -> Option<DragIcon> {
    let Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = handle
    else {
        return None;
    };

    build_thumbnail_icon(*width, *height, pixels)
}

fn build_drag_icon_from_encoded_bytes(bytes: &[u8]) -> Option<DragIcon> {
    let decoded = image::load_from_memory(bytes).ok()?.to_rgba8();
    build_thumbnail_icon(decoded.width(), decoded.height(), decoded.as_raw())
}

fn build_mime_drag_icon(path: &Path) -> Option<DragIcon> {
    let is_dir = path.is_dir();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let icon_name = crate::ui::theme::icon_theme::icon_for_entry(name, is_dir);

    {
        let cache = MIME_ICON_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(ref map) = *cache
            && let Some(cached) = map.get(icon_name)
        {
            return cached.clone();
        }
    }

    let fallbacks: &[&str] = if is_dir {
        &[icon_name, "folder", "inode-directory"]
    } else {
        &[icon_name, "text-x-generic", "application-x-generic"]
    };

    let icon = fallbacks.iter().find_map(|candidate| {
        crate::ui::theme::icon_theme::resolve_icon_path(candidate)
            .and_then(|icon_path| rasterize_icon_file(&icon_path, MIME_DRAG_ICON_SIZE))
    });

    let mut cache = MIME_ICON_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache
        .get_or_insert_with(HashMap::new)
        .insert(icon_name.to_string(), icon.clone());

    icon
}

fn rasterize_icon_file(icon_path: &Path, target_size: u32) -> Option<DragIcon> {
    let bytes = std::fs::read(icon_path).ok()?;
    let is_svg = icon_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));

    if !is_svg {
        return build_drag_icon_from_encoded_bytes(&bytes);
    }

    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&bytes, &opt).ok()?;
    let svg_size = tree.size();
    if !svg_size.width().is_finite()
        || !svg_size.height().is_finite()
        || svg_size.width() <= 0.0
        || svg_size.height() <= 0.0
    {
        return None;
    }

    let mut pixmap = resvg::tiny_skia::Pixmap::new(target_size, target_size)?;
    let scale = (target_size as f32 / svg_size.width()).min(target_size as f32 / svg_size.height());
    let draw_w = svg_size.width() * scale;
    let draw_h = svg_size.height() * scale;
    let tx = (target_size as f32 - draw_w) * 0.5;
    let ty = (target_size as f32 - draw_h) * 0.5;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // `tiny_skia::Pixmap` stores premultiplied RGBA; convert back to straight RGBA8888.
    let mut rgba = Vec::with_capacity((target_size as usize) * (target_size as usize) * 4);
    for &[r_pre, g_pre, b_pre, a] in pixmap.data().as_chunks::<4>().0 {
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let a_u32 = u32::from(a);
            let r = ((u32::from(r_pre) * 255) / a_u32).min(255) as u8;
            let g = ((u32::from(g_pre) * 255) / a_u32).min(255) as u8;
            let b = ((u32::from(b_pre) * 255) / a_u32).min(255) as u8;
            let scaled_a = ((a_u32 * DRAG_ICON_ALPHA_SCALE) / 255) as u8;
            rgba.extend_from_slice(&[r, g, b, scaled_a]);
        }
    }

    Some(DragIcon {
        width: target_size,
        height: target_size,
        hotspot_x: (target_size / 2) as i32,
        hotspot_y: (target_size / 2) as i32,
        rgba,
    })
}

/// Downscales an RGBA8888 image into a compact drag icon (`<= 96x96`) with a crisp 1px border.
pub fn build_thumbnail_icon(src_w: u32, src_h: u32, src_rgba: &[u8]) -> Option<DragIcon> {
    let expected = (src_w as usize)
        .checked_mul(src_h as usize)?
        .checked_mul(4)?;
    if src_w == 0 || src_h == 0 || src_rgba.len() != expected {
        return None;
    }

    let (dst_w, dst_h) = fit_dimensions(src_w, src_h, MAX_DRAG_ICON_DIM);
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];

    for y in 0..dst_h {
        let sy = ((u64::from(y) * u64::from(src_h)) / u64::from(dst_h)) as u32;
        for x in 0..dst_w {
            let sx = ((u64::from(x) * u64::from(src_w)) / u64::from(dst_w)) as u32;
            let src_idx = ((sy as usize) * (src_w as usize) + (sx as usize)) * 4;
            let dst_idx = ((y as usize) * (dst_w as usize) + (x as usize)) * 4;

            let is_border = x == 0 || y == 0 || x + 1 == dst_w || y + 1 == dst_h;
            if is_border {
                // Subtle translucent border so bright/transparent thumbnails stay visible.
                out[dst_idx] = 24;
                out[dst_idx + 1] = 24;
                out[dst_idx + 2] = 28;
                out[dst_idx + 3] = 180;
            } else {
                out[dst_idx] = src_rgba[src_idx];
                out[dst_idx + 1] = src_rgba[src_idx + 1];
                out[dst_idx + 2] = src_rgba[src_idx + 2];
                out[dst_idx + 3] =
                    ((u32::from(src_rgba[src_idx + 3]) * DRAG_ICON_ALPHA_SCALE) / 255) as u8;
            }
        }
    }

    Some(DragIcon {
        width: dst_w,
        height: dst_h,
        hotspot_x: (dst_w / 2) as i32,
        hotspot_y: (dst_h / 2) as i32,
        rgba: out,
    })
}

fn fit_dimensions(src_w: u32, src_h: u32, max_dim: u32) -> (u32, u32) {
    if src_w <= max_dim && src_h <= max_dim {
        return (src_w.max(1), src_h.max(1));
    }
    if src_w >= src_h {
        let h = ((u64::from(src_h) * u64::from(max_dim)) / u64::from(src_w)).max(1) as u32;
        (max_dim, h)
    } else {
        let w = ((u64::from(src_w) * u64::from(max_dim)) / u64::from(src_h)).max(1) as u32;
        (w, max_dim)
    }
}

#[cfg(test)]
#[path = "dnd_tests.rs"]
mod tests;
