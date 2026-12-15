use kglance::core::navigation::scan_sibling_files;
use kglance::engine::build_registry;
use std::fs::File;

#[test]
fn test_sibling_files_scanner() {
    let temp = std::env::temp_dir().join("kglance_scan_test");
    let _ = std::fs::create_dir_all(&temp);
    File::create(temp.join("a.png")).unwrap();
    File::create(temp.join("b.txt")).unwrap();
    File::create(temp.join("c.exe")).unwrap();

    let registry = build_registry();
    let siblings = scan_sibling_files(&temp.join("a.png").to_string_lossy(), |p| {
        registry.parsers.iter().any(|parser| parser.is_supported(p))
    });
    assert_eq!(siblings.len(), 2);
    assert!(siblings.iter().any(|p| p.ends_with("a.png")));
    assert!(siblings.iter().any(|p| p.ends_with("b.txt")));

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn test_registry_extensions_have_non_fallback_icon() {
    let registry = build_registry();
    let mut missing = Vec::new();
    for parser in &registry.parsers {
        for ext in parser.supported_extensions() {
            let filename = format!("sample.{ext}");
            let icon = kglance_theme::icon_theme::icon_for_entry(&filename, false);
            if icon == "application-octet-stream" {
                missing.push(*ext);
            }
        }
    }
    assert!(
        missing.is_empty(),
        "Extensions fell back to default icon in kglance-theme/src/icon_theme.rs: {missing:?}"
    );
}

#[test]
fn test_registry_capabilities() {
    use kglance_core::storage::limit::{GB, MB};
    use std::path::Path;

    let registry = build_registry();

    let pdf = Path::new("doc.pdf");
    assert!(registry.is_slow_to_parse(pdf));
    assert_eq!(registry.preview_size_limit(pdf), 500 * MB);
    assert!(!registry.is_preloadable(pdf));

    for path in [Path::new("book.epub"), Path::new("comic.cbz")] {
        assert_eq!(registry.preview_size_limit(path), 500 * MB);
        assert!(!registry.is_preloadable(path));
    }

    let stl = Path::new("model.stl");
    assert_eq!(registry.preview_size_limit(stl), 100 * MB);
    assert!(!registry.is_preloadable(stl));

    let zip = Path::new("archive.zip");
    assert!(registry.is_slow_to_parse(zip));
    assert_eq!(registry.preview_size_limit(zip), 2 * GB);
    assert!(registry.is_preloadable(zip));

    let txt = Path::new("notes.txt");
    assert!(!registry.is_slow_to_parse(txt));
    assert_eq!(registry.preview_size_limit(txt), 10 * GB);
    assert!(registry.is_preloadable(txt));
}
