use std::io::Write;
use std::path::Path;

use super::*;

fn build_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"8BPS");
    bytes.extend_from_slice(&1u16.to_be_bytes()); // Version 1
    bytes.extend_from_slice(&[0u8; 6]); // Reserved
    bytes.extend_from_slice(&3u16.to_be_bytes()); // 3 channels (RGB)
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&8u16.to_be_bytes()); // Depth: 8 bits
    bytes.extend_from_slice(&3u16.to_be_bytes()); // Mode: RGB (3)
    bytes
}

fn build_single_layer_psd(
    color_mode_data: &[u8],
    image_resources: &[u8],
    layer_info_len_override: Option<u32>,
    layer_count: i16,
    channel_len: u32,
    extra_data: &[u8],
    layer_compression: u16,
) -> Vec<u8> {
    let mut psd_bytes = build_header(1, 1);

    psd_bytes.extend_from_slice(&(color_mode_data.len() as u32).to_be_bytes());
    psd_bytes.extend_from_slice(color_mode_data);

    psd_bytes.extend_from_slice(&(image_resources.len() as u32).to_be_bytes());
    psd_bytes.extend_from_slice(image_resources);

    let mut layer_info = Vec::new();
    layer_info.extend_from_slice(&layer_count.to_be_bytes());
    layer_info.extend_from_slice(&[0u8; 16]); // rect
    layer_info.extend_from_slice(&1u16.to_be_bytes()); // 1 channel
    layer_info.extend_from_slice(&0i16.to_be_bytes()); // channel id: red
    layer_info.extend_from_slice(&channel_len.to_be_bytes());
    layer_info.extend_from_slice(b"8BIM"); // blend sig
    layer_info.extend_from_slice(b"norm"); // blend key
    layer_info.extend_from_slice(&[255, 0, 0, 0]); // opacity, clipping, flags, filler
    layer_info.extend_from_slice(&(extra_data.len() as u32).to_be_bytes());
    layer_info.extend_from_slice(extra_data);
    layer_info.extend_from_slice(&layer_compression.to_be_bytes());
    layer_info.push(0x42);

    let declared_layer_info_len = layer_info_len_override.unwrap_or(layer_info.len() as u32);
    let mut layer_mask = Vec::new();
    layer_mask.extend_from_slice(&declared_layer_info_len.to_be_bytes());
    layer_mask.extend_from_slice(&layer_info);

    psd_bytes.extend_from_slice(&(layer_mask.len() as u32).to_be_bytes());
    psd_bytes.extend_from_slice(&layer_mask);

    psd_bytes.extend_from_slice(&0u16.to_be_bytes()); // Raw image data
    psd_bytes.extend_from_slice(&[255, 128, 64]);
    psd_bytes
}

fn parse_temp_psd(bytes: &[u8]) -> Result<ParsedContent, ParseError> {
    let mut tmp = tempfile::Builder::new().suffix(".psd").tempfile().unwrap();
    tmp.write_all(bytes).unwrap();
    PsdParser.parse(tmp.path())
}

fn assert_parse_failed_contains(err: ParseError, expected: &str) {
    match err {
        ParseError::ParseFailed(msg) => {
            assert!(
                msg.contains(expected),
                "expected error containing {expected:?}, got {msg:?}"
            );
        }
        other => panic!("expected ParseError::ParseFailed, got {other:?}"),
    }
}

#[test]
fn supports_psd_extension() {
    let parser = PsdParser;
    assert!(parser.is_supported(Path::new("design.psd")));
    assert!(parser.is_supported(Path::new("artwork.PSD")));
    assert!(!parser.is_supported(Path::new("large.psb")));
    assert!(!parser.is_supported(Path::new("image.png")));
}

#[test]
fn test_parse_minimal_psd() {
    let mut psd_bytes = build_header(1, 1);
    psd_bytes.extend_from_slice(&0u32.to_be_bytes()); // Color Mode Data
    psd_bytes.extend_from_slice(&0u32.to_be_bytes()); // Image Resources
    psd_bytes.extend_from_slice(&0u32.to_be_bytes()); // Layer and Mask Information
    psd_bytes.extend_from_slice(&0u16.to_be_bytes()); // Compression: 0 (Raw)
    psd_bytes.extend_from_slice(&[255, 128, 64]); // R=255, G=128, B=64

    let result = parse_temp_psd(&psd_bytes).expect("parse minimal psd");
    match result {
        ParsedContent::Image {
            data,
            width,
            height,
            format,
            exif,
        } => {
            assert_eq!(width, 1);
            assert_eq!(height, 1);
            assert!(matches!(format, ImageFormat::Png));
            assert!(exif.is_none());
            assert!(!data.is_empty());

            let decoded = image::load_from_memory(&data).expect("decode generated png");
            assert_eq!(decoded.width(), 1);
            assert_eq!(decoded.height(), 1);
        }
        _ => panic!("Expected ParsedContent::Image variant"),
    }
}

#[test]
fn test_parse_invalid_psd() {
    let result = parse_temp_psd(b"not a valid psd file");
    assert!(result.is_err());
}

#[test]
fn test_parse_psd_disk_cache() {
    let mut psd_bytes = build_header(2, 2);
    psd_bytes.extend_from_slice(&0u32.to_be_bytes());
    psd_bytes.extend_from_slice(&0u32.to_be_bytes());
    psd_bytes.extend_from_slice(&0u32.to_be_bytes());
    psd_bytes.extend_from_slice(&0u16.to_be_bytes());
    psd_bytes.extend_from_slice(&[200; 12]); // 2x2 RGB

    let mut tmp = tempfile::Builder::new().suffix(".psd").tempfile().unwrap();
    tmp.write_all(&psd_bytes).unwrap();

    let parser = PsdParser;
    let result1 = parser.parse(tmp.path()).expect("first parse");
    let result2 = parser.parse(tmp.path()).expect("cached parse");

    match (result1, result2) {
        (
            ParsedContent::Image {
                width: w1,
                height: h1,
                data: d1,
                ..
            },
            ParsedContent::Image {
                width: w2,
                height: h2,
                data: d2,
                ..
            },
        ) => {
            assert_eq!(w1, w2);
            assert_eq!(h1, h2);
            assert_eq!(d1, d2);
            assert_eq!(w1, 2);
            assert_eq!(h1, 2);
        }
        _ => panic!("Expected Image variant"),
    }
}

#[test]
fn test_rejects_zip_compressed_psd_layer_without_panicking() {
    for compression in [2u16, 3u16] {
        let psd_bytes = build_single_layer_psd(&[], &[], None, 1, 3, &[], compression);
        let err = parse_temp_psd(&psd_bytes).unwrap_err();
        assert_parse_failed_contains(err, "Unsupported PSD layer compression (ZIP)");
    }
}

#[test]
fn test_rejects_zip_compressed_psd_layer_with_negative_count_and_nonzero_sections() {
    let psd_bytes = build_single_layer_psd(&[1, 2, 3, 4], &[5, 6], None, -1, 3, &[7, 8, 9, 10], 3);
    let err = parse_temp_psd(&psd_bytes).unwrap_err();
    assert_parse_failed_contains(err, "Unsupported PSD layer compression (ZIP)");
}

#[test]
fn test_rejects_zip_compressed_psd_layer_when_layer_info_len_is_zero() {
    let psd_bytes = build_single_layer_psd(&[], &[], Some(0), 1, 3, &[], 2);
    let err = parse_temp_psd(&psd_bytes).unwrap_err();
    assert_parse_failed_contains(err, "Unsupported PSD layer compression (ZIP)");
}

#[test]
fn test_rejects_invalid_and_truncated_channel_lengths() {
    let too_short = build_single_layer_psd(&[], &[], None, 1, 1, &[], 0);
    assert_parse_failed_contains(
        parse_temp_psd(&too_short).unwrap_err(),
        "Invalid PSD layer channel length",
    );

    let truncated = build_single_layer_psd(&[], &[], None, 1, 10_000, &[], 0);
    assert_parse_failed_contains(
        parse_temp_psd(&truncated).unwrap_err(),
        "Truncated PSD layer channel data",
    );
}

#[test]
fn test_rejects_zip_compressed_psd_image_data_without_panicking() {
    for compression in [2u16, 3u16] {
        let mut psd_bytes = build_header(1, 1);
        psd_bytes.extend_from_slice(&0u32.to_be_bytes());
        psd_bytes.extend_from_slice(&0u32.to_be_bytes());
        psd_bytes.extend_from_slice(&0u32.to_be_bytes());
        psd_bytes.extend_from_slice(&compression.to_be_bytes());
        psd_bytes.extend_from_slice(&[0, 1, 2]);

        let err = parse_temp_psd(&psd_bytes).unwrap_err();
        assert_parse_failed_contains(err, "Unsupported PSD image compression (ZIP)");
    }
}

#[test]
fn test_psd_parser_disables_preload() {
    assert!(!PsdParser.capabilities().allow_preload);
}
