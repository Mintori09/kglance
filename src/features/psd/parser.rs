use std::path::Path;

use crate::core::MmapFile;
use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;
use crate::features::image::types::ImageFormat;

pub struct PsdParser;

impl PreviewParser for PsdParser {
    fn supported_extensions(&self) -> &[&str] {
        &["psd"]
    }

    fn capabilities(&self) -> kglance_core::ParserCapabilities {
        kglance_core::ParserCapabilities {
            is_slow: true,
            max_file_size: 500 * kglance_core::storage::limit::MB,
            allow_preload: false,
        }
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        // 1. Check persistent disk cache first (near-instant subsequent opens)
        if let Some(cached_path) = crate::core::disk_cache::get_cached_path("psd", path, "png")
            && let Ok(cached_png) = std::fs::read(&cached_path)
            && !cached_png.is_empty()
        {
            let (w, h) = image::ImageReader::new(std::io::Cursor::new(&cached_png))
                .with_guessed_format()
                .ok()
                .and_then(|r| r.into_dimensions().ok())
                .unwrap_or((0, 0));

            if w > 0 && h > 0 {
                return Ok(ParsedContent::Image {
                    data: cached_png,
                    width: w,
                    height: h,
                    format: ImageFormat::Png,
                    exif: None,
                });
            }
        }

        let mmap = MmapFile::open(path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
        let bytes = mmap.as_bytes();
        validate_psd_supported(bytes)?;
        let psd =
            psd::Psd::from_bytes(bytes).map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        let width = psd.width();
        let height = psd.height();

        if width == 0 || height == 0 {
            return Err(ParseError::ParseFailed(
                "Invalid PSD dimensions (0x0)".to_string(),
            ));
        }

        // 2. Try composite image first (pre-rendered by Photoshop with all blend modes and effects)
        let composite = psd.rgba();
        let rgba = if !composite.is_empty() {
            composite
        } else if !psd.layers().is_empty() {
            // 3. Fallback: Flatten visible layers
            match psd.flatten_layers_rgba(&|(_, layer)| layer.visible()) {
                Ok(data) if !data.is_empty() => data,
                _ => psd
                    .flatten_layers_rgba(&|(_, _)| true)
                    .map_err(|e| ParseError::ParseFailed(e.to_string()))?,
            }
        } else {
            psd.flatten_layers_rgba(&|(_, _)| true)
                .map_err(|e| ParseError::ParseFailed(e.to_string()))?
        };

        if rgba.is_empty() {
            return Err(ParseError::ParseFailed("Empty PSD pixel data".to_string()));
        }

        let mut png_data = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png_data);
        image::ImageEncoder::write_image(
            encoder,
            &rgba,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        // 4. Save to persistent disk cache
        let _ = crate::core::disk_cache::put_bytes("psd", path, "png", &png_data);

        Ok(ParsedContent::Image {
            data: png_data,
            width,
            height,
            format: ImageFormat::Png,
            exif: None,
        })
    }
}

fn read_be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_i16(bytes: &[u8], offset: usize) -> Option<i16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(i16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Guards against `psd` 0.3.5 panicking (`unimplemented!()`) on ZIP-compressed
/// layers or composite image data, which would abort the daemon under
/// `panic = "abort"`.
fn validate_psd_supported(bytes: &[u8]) -> Result<(), ParseError> {
    // Let `psd::Psd::from_bytes` return structured errors for non-PSD or truncated headers.
    if bytes.len() < 26 || bytes.get(0..4) != Some(b"8BPS") || read_be_u16(bytes, 4) != Some(1) {
        return Ok(());
    }

    let mut pos = 26usize;

    // Color Mode Data section
    let Some(color_mode_len) = read_be_u32(bytes, pos) else {
        return Ok(());
    };
    pos = match pos
        .checked_add(4)
        .and_then(|p| p.checked_add(color_mode_len as usize))
    {
        Some(p) => p,
        None => return Ok(()),
    };

    // Image Resources section
    let Some(image_resources_len) = read_be_u32(bytes, pos) else {
        return Ok(());
    };
    pos = match pos
        .checked_add(4)
        .and_then(|p| p.checked_add(image_resources_len as usize))
    {
        Some(p) => p,
        None => return Ok(()),
    };

    // Layer and Mask Information section
    let Some(layer_mask_len) = read_be_u32(bytes, pos) else {
        return Ok(());
    };
    let Some(lm_start) = pos.checked_add(4) else {
        return Ok(());
    };
    let Some(img_data_pos) = lm_start.checked_add(layer_mask_len as usize) else {
        return Ok(());
    };

    if layer_mask_len >= 4 {
        let mut lm_pos = lm_start;
        if read_be_u32(bytes, lm_pos).is_some() {
            lm_pos = match lm_pos.checked_add(4) {
                Some(p) => p,
                None => return Ok(()),
            };
            // `psd` 0.3.5 ignores `layer_info_len` and reads `layer_count` unconditionally
            // whenever the layer and mask section is non-empty.
            if layer_mask_len >= 6
                && let Some(raw_layer_count) = read_be_i16(bytes, lm_pos)
            {
                lm_pos = match lm_pos.checked_add(2) {
                    Some(p) => p,
                    None => return Ok(()),
                };
                let layer_count = raw_layer_count.unsigned_abs() as usize;
                let mut channel_lengths: Vec<u32> = Vec::new();
                let mut total_channel_bytes = 0usize;

                for _ in 0..layer_count {
                    // top/left/bottom/right (16 bytes) + channel_count (2 bytes)
                    let Some(channel_count) =
                        lm_pos.checked_add(16).and_then(|p| read_be_u16(bytes, p))
                    else {
                        return Ok(());
                    };
                    lm_pos = match lm_pos.checked_add(18) {
                        Some(p) => p,
                        None => return Ok(()),
                    };

                    for _ in 0..channel_count {
                        let Some(channel_len) =
                            lm_pos.checked_add(2).and_then(|p| read_be_u32(bytes, p))
                        else {
                            return Ok(());
                        };
                        if channel_len < 2 {
                            return Err(ParseError::ParseFailed(
                                "Invalid PSD layer channel length".to_string(),
                            ));
                        }
                        lm_pos = match lm_pos.checked_add(6) {
                            Some(p) => p,
                            None => return Ok(()),
                        };
                        total_channel_bytes =
                            match total_channel_bytes.checked_add(channel_len as usize) {
                                Some(total) => total,
                                None => {
                                    return Err(ParseError::ParseFailed(
                                        "Invalid PSD layer channel length".to_string(),
                                    ));
                                }
                            };
                        if lm_pos
                            .checked_add(total_channel_bytes)
                            .is_none_or(|end| end > bytes.len())
                        {
                            return Err(ParseError::ParseFailed(
                                "Truncated PSD layer channel data".to_string(),
                            ));
                        }
                        channel_lengths.push(channel_len);
                    }

                    // blend sig (4) + blend key (4) + opacity (1) + clipping (1) + flags (1) + filler (1)
                    lm_pos = match lm_pos.checked_add(12) {
                        Some(p) => p,
                        None => return Ok(()),
                    };
                    let Some(extra_len) = read_be_u32(bytes, lm_pos) else {
                        return Ok(());
                    };
                    lm_pos = match lm_pos
                        .checked_add(4)
                        .and_then(|p| p.checked_add(extra_len as usize))
                    {
                        Some(p) => p,
                        None => return Ok(()),
                    };
                }

                for channel_len in channel_lengths {
                    let Some(compression) = read_be_u16(bytes, lm_pos) else {
                        return Ok(());
                    };
                    if channel_len > 2 && matches!(compression, 2 | 3) {
                        return Err(ParseError::ParseFailed(
                            "Unsupported PSD layer compression (ZIP)".to_string(),
                        ));
                    }
                    lm_pos = match lm_pos.checked_add(channel_len as usize) {
                        Some(p) => p,
                        None => return Ok(()),
                    };
                }
            }
        }
    }

    // Image Data section compression
    if let Some(compression) = read_be_u16(bytes, img_data_pos)
        && matches!(compression, 2 | 3)
    {
        return Err(ParseError::ParseFailed(
            "Unsupported PSD image compression (ZIP)".to_string(),
        ));
    }

    Ok(())
}

#[cfg(test)]
#[path = "parser_tests.rs"]
mod tests;
