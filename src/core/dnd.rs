use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use iced::widget::image::Handle;
use iced_winit::dnd::{DragIcon, DragRequest};

use crate::core::ImageState;

const MAX_DRAG_ICON_DIM: u32 = 96;
const DRAG_ICON_ALPHA_SCALE: u32 = 230; // ~90% opacity for a native floating feel

/// Starts a native outgoing Wayland drag-and-drop session for the currently viewed image.
pub fn start_image_drag<Message: Send + 'static>(
    window_id: iced::window::Id,
    path: &Path,
    image_state: &ImageState,
) -> Task<Message> {
    let Some(request) = build_image_drag_request(path, image_state) else {
        return Task::none();
    };

    iced_winit::dnd::queue_drag(window_id, request);
    iced::window::run(window_id, |_| {}).discard()
}

/// Builds a [`DragRequest`] for an image file, offering `text/uri-list`, the native image MIME
/// type, `image/png` (lazily encoded off the event-loop thread if needed), and `text/plain`.
pub fn build_image_drag_request(path: &Path, image_state: &ImageState) -> Option<DragRequest> {
    let abs_path = resolve_absolute_path(path)?;
    let uri_list = format_uri_list(&abs_path)?;
    let native_mime = mime_type_for_path(&abs_path);

    let mut mime_types = Vec::with_capacity(4);
    mime_types.push("text/uri-list".to_string());
    if let Some(mime) = native_mime {
        mime_types.push(mime.to_string());
    }
    let can_encode_png = !matches!(native_mime, Some("image/png" | "image/svg+xml"));
    if can_encode_png {
        mime_types.push("image/png".to_string());
    }
    mime_types.push("text/plain;charset=utf-8".to_string());
    mime_types.push("text/plain".to_string());

    let icon = build_drag_icon_from_state(image_state);
    let plain_path = abs_path.to_string_lossy().into_owned();
    let provider_path = abs_path;

    let provider = Arc::new(move |mime: &str| -> Option<Vec<u8>> {
        match mime {
            "text/uri-list" => Some(uri_list.as_bytes().to_vec()),
            "text/plain" | "text/plain;charset=utf-8" => Some(plain_path.as_bytes().to_vec()),
            requested if Some(requested) == native_mime => std::fs::read(&provider_path).ok(),
            "image/png" => encode_path_as_png(&provider_path),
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

/// Returns the standard image MIME type for known extensions.
pub fn mime_type_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        "ico" => Some("image/x-icon"),
        "avif" => Some("image/avif"),
        "tif" | "tiff" => Some("image/tiff"),
        _ => None,
    }
}

fn encode_path_as_png(path: &Path) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?;
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

fn build_drag_icon_from_state(image_state: &ImageState) -> Option<DragIcon> {
    let handle = image_state
        .preview_handle
        .as_ref()
        .or(image_state.display_handle.as_ref())
        .or(image_state.handle.as_ref())?;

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
mod tests {
    use super::*;

    #[test]
    fn format_uri_list_encodes_spaces_and_crlf() {
        let uri = format_uri_list(Path::new("/tmp/my photo (1).png")).unwrap();
        assert_eq!(uri, "file:///tmp/my%20photo%20(1).png\r\n");
    }

    #[test]
    fn mime_type_for_path_detects_common_image_formats() {
        assert_eq!(mime_type_for_path(Path::new("a.PNG")), Some("image/png"));
        assert_eq!(mime_type_for_path(Path::new("a.jpg")), Some("image/jpeg"));
        assert_eq!(mime_type_for_path(Path::new("a.jpeg")), Some("image/jpeg"));
        assert_eq!(mime_type_for_path(Path::new("a.webp")), Some("image/webp"));
        assert_eq!(mime_type_for_path(Path::new("a.gif")), Some("image/gif"));
        assert_eq!(mime_type_for_path(Path::new("a.bmp")), Some("image/bmp"));
        assert_eq!(
            mime_type_for_path(Path::new("a.svg")),
            Some("image/svg+xml")
        );
        assert_eq!(mime_type_for_path(Path::new("a.txt")), None);
    }

    #[test]
    fn build_thumbnail_icon_preserves_aspect_ratio_and_bounds() {
        let src = vec![255u8; 400 * 200 * 4];
        let icon = build_thumbnail_icon(400, 200, &src).unwrap();
        assert_eq!(icon.width, 96);
        assert_eq!(icon.height, 48);
        assert_eq!(icon.hotspot_x, 48);
        assert_eq!(icon.hotspot_y, 24);
        assert_eq!(icon.rgba.len(), 96 * 48 * 4);
    }

    #[test]
    fn build_image_drag_request_offers_uri_and_mime_for_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let img_path = dir.path().join("sample.jpg");
        std::fs::write(&img_path, b"fake-jpeg-bytes").unwrap();

        let state = ImageState::default();
        let req = build_image_drag_request(&img_path, &state).unwrap();

        assert_eq!(
            req.mime_types,
            vec![
                "text/uri-list",
                "image/jpeg",
                "image/png",
                "text/plain;charset=utf-8",
                "text/plain",
            ]
        );

        let uri = (req.provider)("text/uri-list").unwrap();
        let uri_str = String::from_utf8(uri).unwrap();
        assert!(uri_str.starts_with("file://"));
        assert!(uri_str.ends_with("/sample.jpg\r\n"));

        let raw = (req.provider)("image/jpeg").unwrap();
        assert_eq!(raw, b"fake-jpeg-bytes");

        let plain = (req.provider)("text/plain;charset=utf-8").unwrap();
        assert_eq!(
            String::from_utf8(plain).unwrap(),
            img_path.to_string_lossy()
        );
    }
}
