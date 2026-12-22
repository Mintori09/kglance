use std::fs::File;
use std::io::Write;
use std::path::Path;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::features::common::parser::traits::PreviewParser;
use crate::features::markdown::parser::MarkdownParser;

fn create_mdz(path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).expect("create mdz file");
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default();

    for (name, content) in entries {
        writer.start_file(*name, options).expect("start zip entry");
        writer.write_all(content).expect("write zip entry");
    }

    writer.finish().expect("finish zip");
}

#[test]
fn parses_index_md_and_resolves_bundled_image() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mdz_path = dir.path().join("sample.mdz");
    let fake_png = b"\x89PNG\r\n\x1a\n";

    create_mdz(
        &mdz_path,
        &[
            ("index.md", b"# Hello MDZ\n\n![pic](assets/pic.png)\n"),
            ("assets/pic.png", fake_png),
        ],
    );

    let parsed = parse_mdz(&mdz_path).expect("parse mdz");
    match parsed {
        ParsedContent::Markdown {
            content,
            images,
            blocks,
        } => {
            assert!(content.contains("# Hello MDZ"));
            assert!(!blocks.is_empty());
            assert_eq!(images.len(), 1);
            let img_path = Path::new(&images[0].path);
            assert!(img_path.is_file(), "extracted image should exist");
            assert_eq!(std::fs::read(img_path).expect("read image"), fake_png);
        }
        other => panic!("expected ParsedContent::Markdown, got {other:?}"),
    }
}

#[test]
fn respects_manifest_entry_point_in_subdirectory() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mdz_path = dir.path().join("manifest.mdz");

    create_mdz(
        &mdz_path,
        &[
            (
                "manifest.json",
                br#"{"spec":{"version":"1.2.0"},"entryPoint":"./docs/guide.md"}"#,
            ),
            ("index.md", b"# Wrong Entry\n"),
            ("docs/guide.md", b"# Guide\n\n![diagram](img/arch.png)\n"),
            ("docs/img/arch.png", b"png-bytes"),
        ],
    );

    let parsed = parse_mdz(&mdz_path).expect("parse mdz");
    match parsed {
        ParsedContent::Markdown {
            content, images, ..
        } => {
            assert!(content.contains("# Guide"));
            assert_eq!(images.len(), 1);
            assert!(Path::new(&images[0].path).is_file());
        }
        other => panic!("expected ParsedContent::Markdown, got {other:?}"),
    }
}

#[test]
fn falls_back_to_readme_then_shallowest_markdown() {
    let dir = tempfile::tempdir().expect("temp dir");
    let readme_mdz = dir.path().join("readme.mdz");
    create_mdz(
        &readme_mdz,
        &[
            ("nested/other.md", b"# Nested\n"),
            ("README.md", b"# Readme Entry\n"),
        ],
    );
    match parse_mdz(&readme_mdz).expect("parse readme mdz") {
        ParsedContent::Markdown { content, .. } => assert!(content.contains("# Readme Entry")),
        other => panic!("expected markdown, got {other:?}"),
    }

    let fallback_mdz = dir.path().join("fallback.mdz");
    create_mdz(
        &fallback_mdz,
        &[
            ("sub/deep.md", b"# Deep\n"),
            ("notes.markdown", b"# Top Level\n"),
        ],
    );
    match parse_mdz(&fallback_mdz).expect("parse fallback mdz") {
        ParsedContent::Markdown { content, .. } => assert!(content.contains("# Top Level")),
        other => panic!("expected markdown, got {other:?}"),
    }
}

#[test]
fn rejects_archive_without_markdown_and_invalid_zip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let empty_mdz = dir.path().join("no_md.mdz");
    create_mdz(&empty_mdz, &[("assets/data.bin", b"1234")]);
    assert!(matches!(
        parse_mdz(&empty_mdz),
        Err(ParseError::ParseFailed(_))
    ));

    let bad_mdz = dir.path().join("bad.mdz");
    std::fs::write(&bad_mdz, b"not a zip archive").expect("write bad file");
    assert!(matches!(
        parse_mdz(&bad_mdz),
        Err(ParseError::ParseFailed(_))
    ));
}

#[test]
fn ignores_zip_slip_entries() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mdz_path = dir.path().join("slip.mdz");
    let escaped_target = dir.path().join("escaped.txt");

    create_mdz(
        &mdz_path,
        &[
            ("index.md", b"# Safe\n"),
            ("../escaped.txt", b"should not escape"),
        ],
    );

    let parsed = parse_mdz(&mdz_path).expect("parse mdz with zip slip entry");
    assert!(matches!(parsed, ParsedContent::Markdown { .. }));
    assert!(!escaped_target.exists());
}

#[test]
fn markdown_parser_supports_mdz_case_insensitively() {
    let parser = MarkdownParser::new();
    assert!(parser.supported_extensions().contains(&"mdz"));
    assert!(parser.is_supported(Path::new("doc.mdz")));
    assert!(parser.is_supported(Path::new("DOC.MDZ")));
}

#[test]
fn ignores_non_markdown_manifest_entry_point_and_reserved_marker_dir() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mdz_path = dir.path().join("edge.mdz");

    let file = File::create(&mdz_path).expect("create mdz file");
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default();

    writer
        .add_directory(READY_MARKER, options)
        .expect("add reserved marker dir");
    writer
        .start_file("manifest.json", options)
        .expect("start manifest");
    writer
        .write_all(br#"{"entryPoint":"assets/pic.png"}"#)
        .expect("write manifest");
    writer
        .start_file("assets/pic.png", options)
        .expect("start png");
    writer.write_all(b"\x89PNG\r\n\x1a\n").expect("write png");
    writer.start_file("index.md", options).expect("start index");
    writer
        .write_all(b"# Fallback Index\n")
        .expect("write index");
    writer.finish().expect("finish zip");

    let parsed = parse_mdz(&mdz_path).expect("parse mdz");
    match parsed {
        ParsedContent::Markdown { content, .. } => assert!(content.contains("# Fallback Index")),
        other => panic!("expected markdown, got {other:?}"),
    }
}

#[test]
fn invalidates_cache_when_archive_changes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mdz_path = dir.path().join("update.mdz");

    create_mdz(&mdz_path, &[("index.md", b"# Version 1\n")]);
    match parse_mdz(&mdz_path).expect("parse v1") {
        ParsedContent::Markdown { content, .. } => assert!(content.contains("# Version 1")),
        other => panic!("expected markdown, got {other:?}"),
    }

    create_mdz(
        &mdz_path,
        &[("index.md", b"# Version 2 with more content\n")],
    );
    match parse_mdz(&mdz_path).expect("parse v2") {
        ParsedContent::Markdown { content, .. } => {
            assert!(content.contains("# Version 2 with more content"));
        }
        other => panic!("expected markdown, got {other:?}"),
    }
}
