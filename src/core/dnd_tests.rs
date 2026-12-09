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
fn build_file_drag_request_offers_uri_and_mime_for_image_file() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("sample.jpg");
    std::fs::write(&img_path, b"fake-jpeg-bytes").unwrap();

    let req = build_file_drag_request(&img_path, None).unwrap();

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

#[test]
fn build_file_drag_request_skips_png_encoding_for_svg() {
    let dir = tempfile::tempdir().unwrap();
    let svg_path = dir.path().join("vector.svg");
    std::fs::write(&svg_path, b"<svg/>").unwrap();

    let req = build_file_drag_request(&svg_path, None).unwrap();
    assert_eq!(
        req.mime_types,
        vec![
            "text/uri-list",
            "image/svg+xml",
            "text/plain;charset=utf-8",
            "text/plain",
        ]
    );
    assert!((req.provider)("image/png").is_none());

    let avif_path = dir.path().join("photo.avif");
    std::fs::write(&avif_path, b"fake-avif").unwrap();
    let avif_req = build_file_drag_request(&avif_path, None).unwrap();
    assert_eq!(
        avif_req.mime_types,
        vec![
            "text/uri-list",
            "image/avif",
            "text/plain;charset=utf-8",
            "text/plain",
        ]
    );
    assert!((avif_req.provider)("image/png").is_none());
}

#[test]
fn build_file_drag_request_offers_uri_and_plain_path_for_non_image_files_and_dirs() {
    let dir = tempfile::tempdir().unwrap();
    let pdf_path = dir.path().join("document.pdf");
    std::fs::write(&pdf_path, b"%PDF-1.7").unwrap();

    let file_req = build_file_drag_request(&pdf_path, None).unwrap();
    assert_eq!(
        file_req.mime_types,
        vec!["text/uri-list", "text/plain;charset=utf-8", "text/plain"]
    );
    let uri = String::from_utf8((file_req.provider)("text/uri-list").unwrap()).unwrap();
    assert!(uri.ends_with("/document.pdf\r\n"));
    let plain = String::from_utf8((file_req.provider)("text/plain").unwrap()).unwrap();
    assert_eq!(plain, pdf_path.to_string_lossy());

    let dir_req = build_file_drag_request(dir.path(), None).unwrap();
    assert_eq!(
        dir_req.mime_types,
        vec!["text/uri-list", "text/plain;charset=utf-8", "text/plain"]
    );
    let dir_uri = String::from_utf8((dir_req.provider)("text/uri-list").unwrap()).unwrap();
    assert!(dir_uri.starts_with("file://"));
}

#[test]
fn materialize_temp_dnd_file_writes_sanitized_file_with_inferred_ext_and_cleans_up() {
    let png_magic = b"\x89PNG\r\n\x1a\nfake-png-data";
    let path = materialize_temp_dnd_file("my/diagram: #1?", png_magic, None).unwrap();
    assert!(path.exists());
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("png"));
    assert_eq!(std::fs::read(&path).unwrap(), png_magic);

    let fallback_path = materialize_temp_dnd_file("", b"raw-bytes", Some("webp")).unwrap();
    assert!(fallback_path.exists());
    assert_eq!(
        fallback_path.extension().and_then(|e| e.to_str()),
        Some("webp")
    );

    cleanup_temp_dnd_dir();
    assert!(!path.exists());
    assert!(!fallback_path.exists());
}
