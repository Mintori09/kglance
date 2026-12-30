use kglance_markdown::parser::{Block, flatten_inlines};

use super::tests_support::test_data_file;
use super::*;

use std::fs::File;
use std::io::BufReader;

#[test]
#[ignore = "requires KGLANCE_TEST_DATA pointing to a directory with sample EPUBs"]
fn test_comprehensive_scan_why_nations_fail_epub() {
    let Some(epub_path) = test_data_file("Vì sao các quốc gia thất bại.epub") else {
        panic!("set KGLANCE_TEST_DATA to a directory containing the sample EPUBs");
    };

    println!("\n=== STARTING COMPREHENSIVE SCAN OF WHY NATIONS FAIL EPUB ===");

    // 1. Check TOC / Chapters metadata via EpubParser
    let parser = EpubParser;
    let res = parser
        .parse_epub(&epub_path)
        .expect("EpubParser must parse EPUB");
    let mut violations = Vec::new();

    let ParsedEpub {
        chapters, title, ..
    } = res;
    println!("Book Title: {title}");
    println!("Total TOC chapters extracted: {}", chapters.len());

    for (idx, (ch_title, level, anchor, href, _)) in chapters.iter().enumerate() {
        println!("  [TOC #{idx:02}] (L{level}) href='{href}' anchor={anchor:?}: '{ch_title}'");

        if ch_title.contains("****") {
            violations.push(format!("TOC #{idx} title contains '****': '{ch_title}'"));
        }
        if ch_title.contains("~~~~") {
            violations.push(format!("TOC #{idx} title contains '~~~~': '{ch_title}'"));
        }
        if ch_title.contains("</u>") || ch_title.contains("<u>") {
            violations.push(format!(
                "TOC #{idx} title contains unhandled u tag: '{ch_title}'"
            ));
        }
    }

    // 2. Open EPUB archive directly and list all HTML/XHTML entries
    let file = File::open(&epub_path).expect("Failed to open EPUB file");
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).expect("Failed to open zip");
    let opf_path = read_container_opf_path(&mut archive).expect("OPF path missing");
    let opf_xml = read_archive_entry_string(&mut archive, &opf_path).unwrap_or_default();
    let stylesheet_map = load_all_stylesheets(&mut archive, &opf_path, &opf_xml);

    let html_entries: Vec<String> = (0..archive.len())
        .filter_map(|i| {
            let entry = archive.by_index(i).ok()?;
            let name = entry.name().ok()?.to_string();
            if name.ends_with(".html") || name.ends_with(".xhtml") {
                Some(name)
            } else {
                None
            }
        })
        .collect();

    println!("\nFound {} HTML/XHTML files in EPUB.", html_entries.len());

    fn check_markdown_leaks(md: &str, loc: &str, violations: &mut Vec<String>) {
        if md.contains("****") {
            violations.push(format!(
                "{loc}: contains '****' -> snippet: {}",
                md.chars().take(120).collect::<String>()
            ));
        }
        if md.contains("******") {
            violations.push(format!(
                "{loc}: contains '******' -> snippet: {}",
                md.chars().take(120).collect::<String>()
            ));
        }
        if md.contains("~~~~") {
            violations.push(format!(
                "{loc}: contains '~~~~' -> snippet: {}",
                md.chars().take(120).collect::<String>()
            ));
        }
        // Check for orphaned </u> or mismatched underline tags
        let open_u_count = md.matches("<u>").count();
        let close_u_count = md.matches("</u>").count();
        if open_u_count != close_u_count {
            violations.push(format!(
                "{loc}: mismatched underline tags (<u>: {open_u_count}, </u>: {close_u_count})"
            ));
        }
    }

    use kglance_markdown::parser::flatten_inlines_visual;

    fn check_visual_text(visual: &str, loc: &str, violations: &mut Vec<String>) {
        if visual.contains("****") {
            violations.push(format!(
                "{loc} [Visual]: contains '****' -> snippet: {}",
                visual.chars().take(120).collect::<String>()
            ));
        }
        if visual.contains("~~~~") {
            violations.push(format!(
                "{loc} [Visual]: contains '~~~~' -> snippet: {}",
                visual.chars().take(120).collect::<String>()
            ));
        }
        if visual.contains("</u>") || visual.contains("<u>") {
            violations.push(format!(
                "{loc} [Visual]: leaked raw u tag in visual text -> snippet: {}",
                visual.chars().take(120).collect::<String>()
            ));
        }
    }

    fn check_block(b: &Block, loc: &str, violations: &mut Vec<String>) {
        match b {
            Block::Heading { content, .. } => {
                let md = flatten_inlines(content);
                check_markdown_leaks(&md, &format!("{loc} [Heading MD]"), violations);
                let visual = flatten_inlines_visual(content);
                check_visual_text(&visual, loc, violations);
            }
            Block::Paragraph(content) => {
                let md = flatten_inlines(content);
                check_markdown_leaks(&md, &format!("{loc} [Paragraph MD]"), violations);
                let visual = flatten_inlines_visual(content);
                check_visual_text(&visual, loc, violations);
            }
            Block::List { items, .. } => {
                for (item_i, item) in items.iter().enumerate() {
                    let md = flatten_inlines(&item.content);
                    check_markdown_leaks(
                        &md,
                        &format!("{loc} [List item {item_i} MD]"),
                        violations,
                    );
                    let visual = flatten_inlines_visual(&item.content);
                    check_visual_text(&visual, &format!("{loc} [List item {item_i}]"), violations);
                }
            }
            Block::Table(tbl) => {
                for h in &tbl.headers {
                    let md = flatten_inlines(&h.content);
                    check_markdown_leaks(&md, &format!("{loc} [Table Header MD]"), violations);
                    let visual = flatten_inlines_visual(&h.content);
                    check_visual_text(&visual, &format!("{loc} [Table Header]"), violations);
                }
                for row in &tbl.rows {
                    for cell in row {
                        let md = flatten_inlines(&cell.content);
                        check_markdown_leaks(&md, &format!("{loc} [Table Cell MD]"), violations);
                        let visual = flatten_inlines_visual(&cell.content);
                        check_visual_text(&visual, &format!("{loc} [Table Cell]"), violations);
                    }
                }
            }
            Block::Quote(blocks) => {
                for (q_i, q_b) in blocks.iter().enumerate() {
                    check_block(q_b, &format!("{loc} [Quote block {q_i}]"), violations);
                }
            }
            Block::FootnoteDefinition { content, .. } => {
                for (f_i, f_b) in content.iter().enumerate() {
                    check_block(f_b, &format!("{loc} [Footnote block {f_i}]"), violations);
                }
            }
            _ => {}
        }
    }

    for entry_name in &html_entries {
        let html = read_archive_entry_string(&mut archive, entry_name)
            .unwrap_or_else(|_| panic!("Failed to read {entry_name}"));

        // 1. Raw markdown conversion check
        let md = super::html::convert_html_to_markdown_with_stylesheet(&html, &stylesheet_map);
        check_markdown_leaks(&md, &format!("{entry_name} (raw md)"), &mut violations);

        // 2. High-level load_chapter_content_and_images_from_epub check
        let file_href = if let Some(stripped) = entry_name.strip_prefix("OEBPS/") {
            stripped
        } else {
            entry_name.as_str()
        };

        if let Ok((blocks, _, _)) =
            load_chapter_content_and_images_from_epub(&epub_path, file_href, None)
        {
            for (b_idx, b) in blocks.iter().enumerate() {
                check_block(
                    b,
                    &format!("{entry_name} (Block #{b_idx})"),
                    &mut violations,
                );
            }
        } else {
            violations.push(format!(
                "load_chapter_content_and_images_from_epub failed for {file_href}"
            ));
        }
    }

    println!("\n=== SCAN RESULTS ===");
    println!("Total violations detected: {}", violations.len());
    for v in &violations {
        println!("  - {v}");
    }

    assert!(
        violations.is_empty(),
        "Detected {} typography/markdown leak violations:\n{:#?}",
        violations.len(),
        violations
    );
    println!("=== SCAN PASSED PERFECTLY ===");
}
