use crate::core::types::{ImageState, KglanceState};
use crate::features::image::ImageLoadState;
use std::sync::atomic::Ordering;

pub fn populate_state(
    state: &mut KglanceState,
    data: &[u8],
    width: u32,
    height: u32,
    format_info: &str,
    exif_content: Option<&str>,
) {
    let new_load_id = state
        .image
        .load_id
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1);

    debug_assert_eq!(
        state.image.load_id.load(Ordering::Relaxed),
        new_load_id,
        "load_id should equal new_load_id after fetch_add"
    );

    let shared_load_id = state.image.load_id.clone();

    let exif_str = exif_content.unwrap_or_default();
    let exif_parsed_lines = parse_exif_lines(exif_str);

    let cached = state
        .cache
        .get(&state.file_name)
        .and_then(|c| c.as_decoded_image())
        .map(|(h, w, ht)| (h.clone(), w, ht));

    let (display_handle, preview_handle, load_state, animated_gif, animation_start_time) =
        if let Some((h, cw, ch)) = cached {
            if cw < width || ch < height {
                // Cached entry is a downsampled preview
                (None, Some(h), ImageLoadState::Ready, None, None)
            } else {
                // Cached entry is full resolution
                (Some(h), None, ImageLoadState::Ready, None, None)
            }
        } else if crate::features::image::is_gif(data)
            && let Some(anim) = crate::features::image::decode_animated_gif(data)
            && anim.frames.len() > 1
        {
            let first_handle = anim.frames[0].handle.clone();
            (
                Some(first_handle),
                None,
                ImageLoadState::Ready,
                Some(std::sync::Arc::new(anim)),
                Some(std::time::Instant::now()),
            )
        } else if data.len() <= 64 * 1024 {
            // Small image (<= 64KB, e.g. tests, icons): decode synchronously in <1ms
            if let Some((h, _, _)) = crate::features::image::decode_to_rgba_handle(data) {
                (Some(h), None, ImageLoadState::Ready, None, None)
            } else {
                (
                    Some(iced::widget::image::Handle::from_bytes(data.to_vec())),
                    None,
                    ImageLoadState::Ready,
                    None,
                    None,
                )
            }
        } else {
            // Large image: leave handle as None and let spawn_decode_task decode in background
            (None, None, ImageLoadState::Loading, None, None)
        };

    state.image = ImageState {
        handle: display_handle.clone().or_else(|| preview_handle.clone()),
        preview_handle,
        image_bytes: Vec::new(),
        exif_content: exif_str.to_string(),
        exif_parsed_lines,
        format_info: format_info.to_string(),
        load_state,
        load_id: shared_load_id,
        display_handle,
        display_width: width,
        display_height: height,
        camera: crate::features::image::Camera::new(),
        show_info: false,
        animated_gif,
        animation_start_time,
        prev_frame_handle: None,
    };

    state.file_type_text = format_info.to_string();
}

pub(crate) fn parse_exif_lines(exif_str: &str) -> Vec<(String, String)> {
    exif_str
        .lines()
        .map(|line| {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().trim_end_matches(':');
                (key.to_string(), v.trim().to_string())
            } else {
                (line.trim().to_string(), String::new())
            }
        })
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

pub fn build_lightbox_image_state(bytes: &[u8]) -> ImageState {
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    let (display_handle, width, height) =
        if let Some((h, w, h_dim)) = crate::features::image::decode_to_rgba_handle(bytes) {
            (Some(h), w, h_dim)
        } else {
            (
                Some(iced::widget::image::Handle::from_bytes(bytes.to_vec())),
                0,
                0,
            )
        };

    let format_label = crate::features::image::parser::guess_format_label(bytes);
    let exif = crate::features::image::parser::extract_exif_from_bytes(bytes);
    let exif_content = crate::features::image::parser::format_image_info(
        format_label,
        width,
        height,
        bytes.len(),
        exif.as_deref(),
    );
    let exif_parsed_lines = parse_exif_lines(&exif_content);
    let format_info = match format_label {
        Some(fmt) if width > 0 && height > 0 => format!("Image ({fmt} - {width}x{height})"),
        _ if width > 0 && height > 0 => format!("Image ({width}x{height})"),
        _ => String::new(),
    };

    ImageState {
        handle: display_handle.clone(),
        preview_handle: None,
        image_bytes: bytes.to_vec(),
        exif_content,
        exif_parsed_lines,
        format_info,
        load_state: ImageLoadState::Ready,
        load_id: Arc::new(AtomicU64::new(0)),
        display_handle,
        display_width: width,
        display_height: height,
        camera: crate::features::image::Camera::new(),
        show_info: false,
        animated_gif: None,
        animation_start_time: None,
        prev_frame_handle: None,
    }
}
