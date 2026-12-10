use super::*;
use std::fs::{self, File};
use std::io::Write;

#[test]
fn classify_media_extension_distinguishes_audio_video_image() {
    for ext in ["mp3", "M4A", "wav", "ogg", "flac", "opus", "aac"] {
        assert_eq!(
            classify_media_extension(ext),
            Some(MediaKind::Audio),
            "expected Audio for {ext}"
        );
    }
    for ext in ["mp4", "webm", "mkv", "mov", "m3u8"] {
        assert_eq!(
            classify_media_extension(ext),
            Some(MediaKind::Video),
            "expected Video for {ext}"
        );
    }
    assert_eq!(classify_media_extension("png"), Some(MediaKind::Image));
    assert_eq!(classify_media_extension("pdf"), Some(MediaKind::Pdf));
    assert_eq!(classify_media_extension("txt"), None);

    assert_eq!(
        classify_media_source("https://cdn.example.com/live/stream.m3u8?token=abc"),
        Some(MediaKind::Video)
    );
    assert_eq!(
        classify_media_source("assets/track.mp3#t=10"),
        Some(MediaKind::Audio)
    );
}

#[test]
fn test_is_media_extension_and_file() {
    assert!(is_media_extension("png"));
    assert!(is_media_extension("JPG"));
    assert!(is_media_extension("jpeg"));
    assert!(is_media_extension("svg"));
    assert!(is_media_extension("webp"));
    assert!(is_media_extension("pdf"));
    assert!(!is_media_extension("md"));
    assert!(!is_media_extension("rs"));

    assert!(is_media_file(Path::new("image.png")));
    assert!(is_media_file(Path::new("/path/to/diagram.SVG")));
    assert!(!is_media_file(Path::new("document.md")));
}

#[test]
fn test_decode_percent_str() {
    assert_eq!(decode_percent_str("test%20image.png"), "test image.png");
    assert_eq!(
        decode_percent_str("Ch%C6%B0%C6%A1ng%204.png"),
        "Chương 4.png"
    );
    assert_eq!(decode_percent_str("plain_text.jpg"), "plain_text.jpg");
    assert_eq!(decode_percent_str("broken%2"), "broken%2");
}

#[test]
fn test_parse_wikilink() {
    // 1. Simple image embed
    let w1 = parse_wikilink("![[image.png]]").unwrap();
    assert_eq!(
        w1,
        ParsedWikilink::Image {
            target: "image.png".into(),
            alt: "image.png".into(),
            width: None,
            height: None,
        }
    );

    // 2. Image embed with width
    let w2 = parse_wikilink("![[assets/chart.png|450]]").unwrap();
    assert_eq!(
        w2,
        ParsedWikilink::Image {
            target: "assets/chart.png".into(),
            alt: "assets/chart.png".into(),
            width: Some(450),
            height: None,
        }
    );

    // 3. Image embed with width x height
    let w3 = parse_wikilink("![[photo.jpg|800x600]]").unwrap();
    assert_eq!(
        w3,
        ParsedWikilink::Image {
            target: "photo.jpg".into(),
            alt: "photo.jpg".into(),
            width: Some(800),
            height: Some(600),
        }
    );

    // 4. Image embed with custom alt
    let w4 = parse_wikilink("![[diagram.svg|System Architecture]]").unwrap();
    assert_eq!(
        w4,
        ParsedWikilink::Image {
            target: "diagram.svg".into(),
            alt: "System Architecture".into(),
            width: None,
            height: None,
        }
    );

    // 5. Internal note link without alias
    let l1 = parse_wikilink("[[My Note]]").unwrap();
    assert_eq!(
        l1,
        ParsedWikilink::Link {
            target: "My Note".into(),
            label: "My Note".into(),
        }
    );

    // 6. Internal note link with alias
    let l2 = parse_wikilink("[[My Note|Display Title]]").unwrap();
    assert_eq!(
        l2,
        ParsedWikilink::Link {
            target: "My Note".into(),
            label: "Display Title".into(),
        }
    );
}

#[test]
fn test_vault_detection_and_resolution() {
    let temp_dir = tempfile::tempdir().unwrap();
    let vault_root = temp_dir.path().join("MyVault");
    fs::create_dir_all(vault_root.join(".obsidian")).unwrap();
    fs::create_dir_all(vault_root.join("notes/deep")).unwrap();
    fs::create_dir_all(vault_root.join("_image/archive")).unwrap();

    // Create an image in _image/archive
    let img_path = vault_root.join("_image/archive/sample_chart.jpg");
    File::create(&img_path)
        .unwrap()
        .write_all(b"fake-image")
        .unwrap();

    // Create a note in notes/deep/
    let note_path = vault_root.join("notes/deep/meeting.md");
    File::create(&note_path)
        .unwrap()
        .write_all(b"# Meeting")
        .unwrap();

    // 1. Detect vault
    let detected = find_vault_root(&note_path);
    assert_eq!(detected, Some(vault_root.clone()));

    // 2. Resolve vault-relative path: "_image/archive/sample_chart.jpg"
    let resolved = resolve_vault_path("_image/archive/sample_chart.jpg", &note_path);
    assert_eq!(resolved, Some(img_path.clone()));

    // 3. Resolve path starting with slash: "/_image/archive/sample_chart.jpg"
    let resolved_slash = resolve_vault_path("/_image/archive/sample_chart.jpg", &note_path);
    assert_eq!(resolved_slash, Some(img_path.clone()));

    // 4. Resolve filename only via index: "sample_chart.jpg"
    let resolved_filename = resolve_vault_path("sample_chart.jpg", &note_path);
    assert_eq!(resolved_filename, Some(img_path.clone()));

    // 5. Resolve wikilink embed with dimension: "![[sample_chart.jpg|300]]"
    let resolved_wikilink = resolve_vault_path("![[sample_chart.jpg|300]]", &note_path);
    assert_eq!(resolved_wikilink, Some(img_path.clone()));

    // 6. Resolve extension fallback: note refers to ".png" but file is ".jpg"
    let resolved_ext_mismatch = resolve_vault_path("sample_chart.png", &note_path);
    assert_eq!(resolved_ext_mismatch, Some(img_path.clone()));
}

#[test]
fn test_resolve_against_local_vault_attachments() {
    let temp_dir = tempfile::tempdir().unwrap();
    let vault_root = temp_dir.path().join("MyVault");
    fs::create_dir_all(vault_root.join(".obsidian")).unwrap();
    let notes_dir = vault_root.join("notes");
    fs::create_dir_all(&notes_dir).unwrap();

    // 1. Attachment stored next to the note (note-relative resolution).
    let note = notes_dir.join("Chương 6. Phụ thuộc hàm.md");
    fs::write(&note, "# Note").unwrap();
    let attachment = notes_dir.join("att.iY_fpIo1vupv5U-RgbGiMiF6u8MT3Q8K_7UGs_7Quco.jpg");
    fs::write(&attachment, b"img").unwrap();

    let resolved = resolve_vault_path("att.iY_fpIo1vupv5U-RgbGiMiF6u8MT3Q8K_7UGs_7Quco.jpg", &note);
    assert_eq!(resolved.as_deref(), Some(attachment.as_path()));

    // 2. Extension fallback: note refers to ".png" but file on disk is ".jpg".
    let note_2 = notes_dir.join("Bookmarks.md");
    fs::write(&note_2, "# Bookmarks").unwrap();
    let image_dir = vault_root.join("_image");
    fs::create_dir_all(&image_dir).unwrap();
    let actual_image = image_dir.join("plasma-reddit-feeder.jpg");
    fs::write(&actual_image, b"img").unwrap();

    let resolved = resolve_vault_path("_image/plasma-reddit-feeder.png", &note_2);
    assert_eq!(resolved.as_deref(), Some(actual_image.as_path()));
}

#[test]
fn test_resolve_vault_path_preserves_existing_absolute_path() {
    let temp_dir = tempfile::tempdir().unwrap();
    let vault_root = temp_dir.path().join("MyVault");
    fs::create_dir_all(vault_root.join(".obsidian")).unwrap();
    fs::create_dir_all(vault_root.join("other/images")).unwrap();
    fs::create_dir_all(vault_root.join("notes/sub/images")).unwrap();

    let other_img = vault_root.join("other/images/01.jpg");
    let local_img = vault_root.join("notes/sub/images/01.jpg");
    fs::write(&other_img, b"other").unwrap();
    fs::write(&local_img, b"local").unwrap();

    let note_path = vault_root.join("notes/sub/note.md");
    fs::write(&note_path, "# Note").unwrap();

    let resolved = resolve_vault_path(&local_img.to_string_lossy(), &note_path);
    assert_eq!(resolved, Some(local_img));
}
