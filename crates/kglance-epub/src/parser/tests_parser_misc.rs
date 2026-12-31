use kglance_feature_common::parser::html::convert_html_to_markdown;
use kglance_markdown::parser::{Block, Inline, flatten_inlines, parse_to_blocks};

use super::*;

use super::tests_support::test_data_file;
use std::fs::File;
use std::io::Write;

#[test]
#[ignore = "requires KGLANCE_TEST_DATA pointing to a directory with sample EPUBs"]
fn test_packt_csrf_styling_uniformity_if_present() {
    let Some(path) = test_data_file(
        "Learning Spring Boot 4 - 4 Edition - Simplify the -- Wanderson Xesquevixos, Ranga Rao Karanam, Magnus Larsson, -- 2026 -- Packt -- 657ad18699818b1c33c0a6c6d7880e67 -- Anna’s Archive(1).epub",
    ) else {
        panic!("set KGLANCE_TEST_DATA to a directory containing the sample EPUBs");
    };
    let res = super::load_chapter_content_and_images_from_epub(&path, "Chapter_4.xhtml", None);
    let (blocks, _images, styles) = match res {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Error loading chapter: {e:?}");
            return;
        }
    };

    // Find the heading "To CSRF or not to CSRF, that is the question"
    let heading_idx = blocks
        .iter()
        .position(|b| match b {
            Block::Heading { content, .. } => {
                flatten_inlines(content).contains("To CSRF or not to CSRF")
            }
            _ => false,
        })
        .expect("Should find CSRF heading");

    // Check subsequent paragraphs around CSRF section
    for offset in 1..=6 {
        let idx = heading_idx + offset;
        if let Some(Block::Paragraph(_)) = blocks.get(idx) {
            let style = styles.get(&idx);
            assert!(style.is_some(), "Paragraph {idx} should have style");
            let s = style.unwrap();
            assert_eq!(
                s.font_family.as_deref(),
                Some("Crimson Pro"),
                "Paragraph {idx} should be Crimson Pro"
            );
        }
    }

    // Find hierarchical fashion block (from Chapter 71/78 screenshot)
    let pos = blocks
        .iter()
        .position(|b| match b {
            Block::Paragraph(inlines) => flatten_inlines(inlines).contains("hierarchical fashion"),
            _ => false,
        })
        .expect("Should find hierarchical fashion");

    // All paragraphs in this section should consistently be "Crimson Pro"
    for idx in pos..=(pos + 4) {
        if let Some(Block::Paragraph(_)) = blocks.get(idx) {
            let style = styles.get(&idx);
            assert!(style.is_some(), "Paragraph {idx} should have style");
            let s = style.unwrap();
            assert_eq!(
                s.font_family.as_deref(),
                Some("Crimson Pro"),
                "Paragraph {idx} should have Crimson Pro font"
            );
        }
    }

    // Verify Summary section (from Chapter 4 screenshot)
    let summary_pos = blocks
        .iter()
        .position(|b| match b {
            Block::Heading { content, .. } => flatten_inlines(content).contains("Summary"),
            _ => false,
        })
        .expect("Should find Summary heading");

    // Summary heading must be Jost font (heading font)
    let summary_style = styles
        .get(&summary_pos)
        .expect("Summary heading must have style");
    assert_eq!(
        summary_style.font_family.as_deref(),
        Some("Jost"),
        "Summary heading should be Jost"
    );

    // All paragraphs under Summary must consistently have Crimson Pro font (no desync or alternating styles)
    for offset in 1..=3 {
        let idx = summary_pos + offset;
        if let Some(Block::Paragraph(_)) = blocks.get(idx) {
            let style = styles
                .get(&idx)
                .unwrap_or_else(|| panic!("Summary paragraph {idx} must have style"));
            assert_eq!(
                style.font_family.as_deref(),
                Some("Crimson Pro"),
                "Summary paragraph {idx} should have Crimson Pro font"
            );
        }
    }
}

#[test]
fn test_normalize_for_matching_whitespace_and_casing() {
    use super::normalize_for_matching;

    let text = "  Chapter   1: \n  The   BEGINNING  ";
    assert_eq!(normalize_for_matching(text), "chapter 1: the beginning");

    let text_with_anchor = " <a id=\"intro\"></a>  Introduction  to  Oxiview ";
    assert_eq!(
        normalize_for_matching(text_with_anchor),
        "introduction to oxiview"
    );

    let empty = "    ";
    assert_eq!(normalize_for_matching(empty), "");
}

#[test]
fn test_find_block_index_exact_vs_substring_priority() {
    use super::find_block_index;
    use kglance_markdown::parser::{Block, Inline};

    let blocks = vec![
        Block::Heading {
            level: 2,
            content: vec![Inline::Text(
                "Chapter 1: Overview and Introduction".to_string(),
            )],
            align_center: false,
        },
        Block::Paragraph(vec![Inline::Text("Body paragraph here".to_string())]),
        Block::Heading {
            level: 1,
            content: vec![Inline::Text("Chapter 1".to_string())],
            align_center: false,
        },
    ];

    // Searching for "Chapter 1" should exact-match block index 2, not substring-match block index 0
    let exact_match = find_block_index(&blocks, None, Some("Chapter 1"));
    assert_eq!(exact_match, Some(2));

    // Searching for "Overview" has no exact heading, so it should match substring block index 0
    let substr_match = find_block_index(&blocks, None, Some("Overview"));
    assert_eq!(substr_match, Some(0));

    // Searching for "Body paragraph" has no heading match, falls back to paragraph block index 1
    let para_match = find_block_index(&blocks, None, Some("Body paragraph"));
    assert_eq!(para_match, Some(1));
}

#[test]
fn test_load_chapter_content_and_images_cached_roundtrip() {
    use super::load_chapter_content_and_images_cached;

    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join(format!("test_cached_css_{}.epub", std::process::id()));

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);
    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();

    zip.start_file("content.opf", options).unwrap();
    zip.write_all(br#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Cache Test</dc:title></metadata><manifest><item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/><item id="style" href="style.css" media-type="text/css"/></manifest><spine><itemref idref="ch1"/></spine></package>"#).unwrap();

    zip.start_file("style.css", options).unwrap();
    zip.write_all(
        br#"
        h1 { font-weight: bold; }
        .intro { text-align: center; }
    "#,
    )
    .unwrap();

    zip.start_file("ch1.xhtml", options).unwrap();
    zip.write_all(br#"<html><head><link rel="stylesheet" href="style.css"/></head><body><h1>Chapter Title</h1><p class="intro">Welcome</p></body></html>"#).unwrap();

    zip.finish().unwrap();

    let first_load =
        load_chapter_content_and_images_cached(&test_epub_path, "ch1.xhtml", None, None);
    assert!(first_load.is_ok(), "Initial chapter load must succeed");
    let ((blocks, _, styles), parsed_css) = first_load.unwrap();
    assert!(!blocks.is_empty());
    assert!(!styles.is_empty());
    assert!(
        parsed_css.is_some(),
        "Initial load without cache must return parsed stylesheets"
    );

    let cached_map = parsed_css.unwrap();
    assert!(cached_map.contains_key("tag:h1") || cached_map.contains_key("h1"));
    assert!(cached_map.contains_key(".intro") || cached_map.contains_key("intro"));

    let second_load = load_chapter_content_and_images_cached(
        &test_epub_path,
        "ch1.xhtml",
        None,
        Some(&cached_map),
    );
    assert!(second_load.is_ok(), "Cached chapter load must succeed");
    let ((blocks2, _, styles2), returned_css) = second_load.unwrap();
    assert_eq!(blocks2.len(), blocks.len());
    assert_eq!(styles2.len(), styles.len());
    assert!(
        returned_css.is_none(),
        "Subsequent load with cache must not re-parse stylesheets"
    );

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_epub_html_list_item_with_inline_math_images() {
    let html = r#"<li class="calibre7"><p class="calibre2"><img src="../Images/math_cab98031.svg" alt="" class="math-image"/>: the random variable <img src="../Images/math_557cf9a4.svg" alt="" class="math-image"/> follows distribution <img src="../Images/math_767a3c46.svg" alt="" class="math-image"/></p></li>"#;

    let mut math_map = std::collections::HashMap::new();
    math_map.insert("../Images/math_cab98031.svg".to_string(), "$X$".to_string());
    math_map.insert("../Images/math_557cf9a4.svg".to_string(), "$Y$".to_string());
    math_map.insert("../Images/math_767a3c46.svg".to_string(), "$P$".to_string());

    let processed_html =
        super::math::replace_math_images_in_html(html, |src| math_map.get(src).cloned());
    let md = convert_html_to_markdown(&processed_html);
    let blocks = parse_to_blocks(&md);

    assert_eq!(blocks.len(), 1, "Must produce a single list block");
    match &blocks[0] {
        Block::List { items, .. } => {
            assert_eq!(items.len(), 1, "Must contain exactly 1 list item");
            let item = &items[0];
            assert!(
                item.sub_blocks.is_empty(),
                "Sub blocks must be empty (not broken into sub-paragraphs)"
            );

            let has_math = item
                .content
                .iter()
                .any(|inline| matches!(inline, Inline::InlineMath(_)));
            let has_text = item
                .content
                .iter()
                .any(|inline| matches!(inline, Inline::Text(_)));
            assert!(has_math, "Item content must contain InlineMath");
            assert!(has_text, "Item content must contain Text");

            let math_count = item
                .content
                .iter()
                .filter(|i| matches!(i, Inline::InlineMath(_)))
                .count();
            assert_eq!(math_count, 3, "Must have exactly 3 inline math elements");
        }
        _ => panic!("Expected Block::List, found {:?}", blocks[0]),
    }
}

#[test]
fn test_epub_extract_latex_from_svg() {
    let svg_inline = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- $X \sim P$ -->
<svg width="20" height="15" viewBox="0 0 20 15" xmlns="http://www.w3.org/2000/svg">
</svg>"#;
    let latex1 = super::math::extract_latex_from_svg(svg_inline);
    assert_eq!(latex1, Some("$X \\sim P$".to_string()));

    let svg_display = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- \[
\frac{a}{b} + \sqrt{c}
\] -->
<svg width="100" height="50" xmlns="http://www.w3.org/2000/svg"></svg>"#;
    let latex2 = super::math::extract_latex_from_svg(svg_display);
    assert_eq!(latex2, Some("$$\\frac{a}{b} + \\sqrt{c}$$".to_string()));

    let svg_aligned = r#"<!-- \begin{aligned}
x &= 1 \\
y &= 2
\end{aligned} -->
<svg></svg>"#;
    let latex3 = super::math::extract_latex_from_svg(svg_aligned);
    assert_eq!(
        latex3,
        Some("$$\\begin{aligned}\nx &= 1 \\\\\ny &= 2\n\\end{aligned}$$".to_string())
    );

    let svg_no_comment = r#"<svg width="10" height="10"></svg>"#;
    assert_eq!(super::math::extract_latex_from_svg(svg_no_comment), None);
}

#[test]
fn test_epub_paragraph_with_consecutive_br_tags_preserves_single_block_and_styles() {
    let css = r#"
.calibre_ {
    display: block;
    text-align: left;
    margin: 1em 0 0;
}
.calibre_5 {
    display: block;
    text-align: justify;
    margin: 1em 0 0;
}
.calibre_6 {
    display: block;
    text-align: center;
    margin: 1em 0 0;
}
.calibre_7 {
    display: block;
    text-align: right;
    margin: 1em 0 0;
}
.calibre2 {
    display: block;
}
.calibre3 {
    color: gray;
    display: block;
    height: 2px;
}
"#;
    let html = r#"
<p id="filepos9882" class="calibre_"><span><span>The Hundred-Page Machine Learning Book</span></span></p>
<p class="calibre_5">Copyright © 2019 Andriy Burkov <br class="calibre2"/>
<br class="calibre2"/> All rights reserved. This book is distributed on the read first, buy later principle.</p>
<hr class="calibre3"/>
<p class="calibre_6"> To my parents: <br class="calibre2"/> Tatiana and Valeriy <br class="calibre2"/>
<br class="calibre2"/> and to my family: <br class="calibre2"/> daughters Catherine and Eva, <br class="calibre2"/> and brother Dmitriy </p>
<hr class="calibre3"/>
<p class="calibre_7">
<span>“All models are wrong, but some are useful.”</span>
<br class="calibre2"/> — <span>George Box</span>
<br class="calibre2"/>
<br class="calibre2"/>
<span>“If I had more time, I would have written a shorter letter.”</span>
<br class="calibre2"/> — <span>Blaise Pascal</span>
</p>
<hr class="calibre3"/>
<p class="calibre_6"> The book is distributed on the “read first, buy later” principle. </p>
"#;

    let stylesheet_map = super::css::parse_stylesheet(css);
    let md = super::html::convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
    let blocks = kglance_markdown::parser::parse_to_blocks(&md);
    assert_eq!(blocks.len(), 9);

    let styles = super::extract_blocks_styles(html, &blocks, &stylesheet_map);
    // Block 4: Dedication paragraph should be centered
    assert_eq!(
        styles.get(&4).map(|s| s.align),
        Some(super::css::TextAlign::Center)
    );
    // Block 6: Quotes paragraph should be right-aligned
    assert_eq!(
        styles.get(&6).map(|s| s.align),
        Some(super::css::TextAlign::Right)
    );
    // Block 8: Principle note paragraph should be centered
    assert_eq!(
        styles.get(&8).map(|s| s.align),
        Some(super::css::TextAlign::Center)
    );
}

#[test]
fn test_svg_desc_and_metadata_skipped() {
    let html = r#"
    <div class="svg_outer">
        <svg xmlns="http://www.w3.org/2000/svg" width="1392" height="690">
            <image xlink:href="../Images/0999_aws.png" width="1392" height="690"/>
            <desc>https://www.d2l.ai/_images/aws.png</desc>
            <metadata>Some metadata not to show</metadata>
        </svg>
    </div>
    <p>Open the EC2 console.</p>
    "#;

    let md = convert_html_to_markdown(html);
    assert!(
        !md.contains("https://www.d2l.ai/_images/aws.png"),
        "SVG <desc> text must be skipped: {md}"
    );
    assert!(
        !md.contains("Some metadata not to show"),
        "SVG <metadata> text must be skipped: {md}"
    );
    assert!(
        md.contains("Open the EC2 console."),
        "Visible text must be retained: {md}"
    );
    assert!(
        md.contains("../Images/0999_aws.png"),
        "Image tag must be converted: {md}"
    );
}

#[test]
#[ignore = "requires KGLANCE_TEST_DATA pointing to a directory with sample EPUBs"]
fn test_epub_parse_tu_tien_overflow_repro() {
    let Some(path) =
        test_data_file("Tu Tiên Ba Trăm Năm Đột Nhiên Phát Hiện Là Võ Hiệp - Cô Vân Phi Tụ.epub")
    else {
        panic!("set KGLANCE_TEST_DATA to a directory containing the sample EPUBs");
    };

    let parser = super::EpubParser;
    let res = parser.parse_epub(&path).expect("Failed to parse EPUB");
    let ParsedEpub { chapters, .. } = res;
    assert!(!chapters.is_empty());
}

#[test]
fn test_standalone_anchor_block() {
    use kglance_markdown::parser::is_empty_anchor_html;

    assert!(is_empty_anchor_html(r#"<a id="toc-C0"></a>"#));
    assert!(is_empty_anchor_html(r#"<a id="toc-C0"/>"#));

    assert!(!is_empty_anchor_html(r#"<a id="toc-C0">Chapter 1</a>"#));
}
