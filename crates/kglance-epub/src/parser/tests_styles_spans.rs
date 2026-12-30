use kglance_feature_common::parser::html::convert_html_to_markdown;
use kglance_markdown::parser::{Block, Inline, flatten_inlines, parse_to_blocks};

use super::tests_support::test_data_file;
use super::*;
use std::collections::HashMap;

#[test]
fn test_coalesce_adjacent_formatting_spans_vietnamese() {
    let mut stylesheet = HashMap::new();
    stylesheet.insert(
        "t15".to_string(),
        css::BlockStyle {
            is_bold: true,
            ..Default::default()
        },
    );
    stylesheet.insert(
        "t5".to_string(),
        css::BlockStyle {
            is_bold: true,
            ..Default::default()
        },
    );
    stylesheet.insert(
        "t3".to_string(),
        css::BlockStyle {
            is_bold: true,
            ..Default::default()
        },
    );

    // 1. Nguyễn Quang A
    let html1 = r#"<p><span class="t15">Nguy</span><span class="t15">ễn Quang A</span></p>"#;
    let md1 = super::html::convert_html_to_markdown_with_stylesheet(html1, &stylesheet);
    assert_eq!(md1, "**Nguyễn Quang A**");

    // 2. Kenneth J. Arrow, giải Nobel
    let html2 = r#"<p>- <span class="t5">Kenneth J. Arrow, gi</span><span class="t5">ải Nobel Kinh tế, 1972</span>.</p>"#;
    let md2 = super::html::convert_html_to_markdown_with_stylesheet(html2, &stylesheet);
    assert_eq!(md2, "\\- **Kenneth J. Arrow, giải Nobel Kinh tế, 1972**.");

    // 3. Vì sao các Quốc gia Thất bại
    let html3 =
        r#"<p><span class="t3">Vì sao các Qu</span><span class="t3">ốc gia Thất bại</span></p>"#;
    let md3 = super::html::convert_html_to_markdown_with_stylesheet(html3, &stylesheet);
    assert_eq!(md3, "**Vì sao các Quốc gia Thất bại**");

    // 4. Verify against the real EPUB chapters 009.html and 003.html (opt-in).
    if let Some(epub_path) = test_data_file("Vì sao các quốc gia thất bại.epub") {
        let (blocks_009, _, _) =
            load_chapter_content_and_images_from_epub(&epub_path, "Text/009.html", None)
                .expect("Must load 009.html");
        let all_text_009: Vec<_> = blocks_009
            .iter()
            .filter_map(|b| match b {
                Block::Paragraph(inlines) => Some(flatten_inlines(inlines)),
                _ => None,
            })
            .collect();
        assert!(
            all_text_009
                .iter()
                .any(|t| t.contains("Nguyễn Quang A") && !t.contains("****")),
            "009.html must contain clean 'Nguyễn Quang A' without spurious ****: {all_text_009:?}"
        );

        let (blocks_003, _, _) =
            load_chapter_content_and_images_from_epub(&epub_path, "Text/003.html", None)
                .expect("Must load 003.html");
        let all_text_003: Vec<_> = blocks_003
            .iter()
            .filter_map(|b| match b {
                Block::Paragraph(inlines) => Some(flatten_inlines(inlines)),
                _ => None,
            })
            .collect();
        assert!(
            all_text_003
                .iter()
                .any(|t| t.contains("Quốc gia Thất bại") && !t.contains("****")),
            "003.html must contain clean 'Quốc gia Thất bại' without spurious ****: {all_text_003:?}"
        );
        assert!(
            all_text_003
                .iter()
                .any(|t| t.contains("giải Nobel Kinh tế") && !t.contains("****")),
            "003.html must contain clean 'giải Nobel Kinh tế' without spurious ****: {all_text_003:?}"
        );
    }
}

#[test]
fn test_block_style_inherits_from_child_spans() {
    let html = r#"<p class="p26"><span class="t27">Chương 15: Hiểu sự Thịnh vượng</span></p>"#;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    let mut stylesheet = HashMap::new();
    stylesheet.insert(
        "p26".to_string(),
        css::BlockStyle {
            align: css::TextAlign::Center,
            ..Default::default()
        },
    );
    stylesheet.insert(
        "t27".to_string(),
        css::BlockStyle {
            is_bold: true,
            font_scale: Some(1.2),
            ..Default::default()
        },
    );

    let styles = extract_blocks_styles(html, &blocks, &stylesheet);
    let s = styles.get(&0).expect("Block 0 must have styles");
    assert_eq!(s.align, css::TextAlign::Center);
    assert!(s.is_bold, "Block should inherit bold from child span");
    assert_eq!(
        s.font_scale,
        Some(1.2),
        "Block should inherit font_scale from child span"
    );
}

#[test]
fn test_block_style_does_not_inherit_drop_cap_from_child_spans_on_body_paragraph() {
    let html = r#"<p class="p2"><span class="t1">T</span>HÀNH PHỐ NOGALES bị cắt đôi bởi một hàng rào. Nếu bạn đứng cạnh nó và nhìn theo hướng bắc, bạn sẽ thấy Nogales, Arizona, nằm ở Quận Santa Cruz. Thu nhập của hộ gia đình trung bình ở đó là khoảng 30.000 USD một năm. Hầu hết trẻ vị thành niên ở trường học, và đa số những người lớn là những người đã tốt nghiệp trung học.</p>"#;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    let mut stylesheet = HashMap::new();
    stylesheet.insert(
        "p2".to_string(),
        css::BlockStyle {
            text_indent: 0.0,
            ..Default::default()
        },
    );
    stylesheet.insert(
        "t1".to_string(),
        css::BlockStyle {
            is_bold: true,
            font_scale: Some(1.3),
            ..Default::default()
        },
    );

    let styles = extract_blocks_styles(html, &blocks, &stylesheet);
    if let Some(s) = styles.get(&0) {
        assert!(
            !s.is_bold,
            "Body paragraph should NOT inherit bold from drop-cap span"
        );
        assert_eq!(
            s.font_scale, None,
            "Body paragraph should NOT inherit font_scale from drop-cap span"
        );
    }

    // Paragraph with class="h" should NOT be falsely recognized as a heading candidate
    let html_h = r#"<p class="h"><span class="t1">A</span> short text.</p>"#;
    let md_h = convert_html_to_markdown(html_h);
    let blocks_h = parse_to_blocks(&md_h);
    let styles_h = extract_blocks_styles(html_h, &blocks_h, &stylesheet);
    if let Some(s) = styles_h.get(&0) {
        assert!(
            !s.is_bold,
            "Paragraph with class='h' must NOT inherit drop-cap bold"
        );
    }
}

#[test]
fn test_heading_with_br_keeps_multiline_softbreak() {
    let html = r#"<h1 class="h11">1.<br />GẦN THẾ VÀ VẪN RẤT KHÁC NHAU</h1>"#;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    assert_eq!(blocks.len(), 1, "Must produce exactly one block");
    if let Block::Heading { level, content, .. } = &blocks[0] {
        assert_eq!(*level, 1);
        assert!(
            content.iter().any(|i| matches!(i, Inline::HardBreak)),
            "Heading must contain Inline::HardBreak for <br>"
        );
    } else {
        panic!("Block must be a Heading");
    }
}

#[test]
#[ignore = "requires KGLANCE_TEST_DATA pointing to a directory with sample EPUBs"]
fn test_epub_chapter_1_opening_paragraph_not_polluted_by_drop_cap() {
    let Some(epub_path) = test_data_file("Vì sao các quốc gia thất bại.epub") else {
        panic!("set KGLANCE_TEST_DATA to a directory containing the sample EPUBs");
    };
    let (blocks, _, styles) =
        load_chapter_content_and_images_from_epub(&epub_path, "Text/011.html", None)
            .expect("Must load 011.html");

    // Check heading has softbreak
    let mut found_h1 = false;
    for b in &blocks {
        if let Block::Heading { level, content, .. } = b
            && *level == 1
        {
            assert!(
                content.iter().any(|i| matches!(i, Inline::HardBreak)),
                "Chapter 1 heading should contain HardBreak for <br>"
            );
            found_h1 = true;
            break;
        }
    }
    assert!(found_h1, "Must find H1 in 011.html");

    // Check opening paragraph: NOGALES
    let mut found_para = false;
    for (i, b) in blocks.iter().enumerate() {
        if let Block::Paragraph(inlines) = b {
            let text = flatten_inlines(inlines);
            if text.contains("NOGALES") {
                if let Some(s) = styles.get(&i) {
                    assert!(
                        !s.is_bold,
                        "Opening paragraph must NOT be bold (no drop cap pollution)"
                    );
                    assert_ne!(
                        s.font_scale,
                        Some(1.3),
                        "Opening paragraph must NOT inherit drop-cap 1.3x scale"
                    );
                    assert_eq!(
                        s.font_scale,
                        Some(1.09),
                        "Opening paragraph must keep standard p tag 1.09x scale"
                    );
                }
                found_para = true;
                break;
            }
        }
    }
    assert!(found_para, "Must find NOGALES paragraph in 011.html");
}

#[test]
fn test_epub_chapter1_heading_center_and_tag_selector() {
    let css = r#"
        h1 {
            text-align: center;
            font-weight: bold;
            font-size: 145%;
        }
        .p9 {
            text-indent: 1.2em;
            text-align: center;
        }
    "#;
    let stylesheet = css::parse_stylesheet(css);
    assert!(
        stylesheet.contains_key("h1"),
        "Must parse tag selector 'h1'"
    );
    assert!(
        stylesheet.contains_key("p9"),
        "Must parse class selector 'p9'"
    );

    let h1_style = stylesheet.get("h1").unwrap();
    assert_eq!(h1_style.align, css::TextAlign::Center);
    assert!(h1_style.is_bold);
    assert_eq!(h1_style.font_scale, Some(1.45));

    if let Some(epub_path) = test_data_file("Vì sao các quốc gia thất bại.epub") {
        let (blocks, _, styles) =
            load_chapter_content_and_images_from_epub(&epub_path, "Text/011.html", None)
                .expect("Must load 011.html");

        let mut found_h1 = false;
        let mut found_subheading = false;

        for (i, b) in blocks.iter().enumerate().take(10) {
            match b {
                Block::Heading {
                    level: 1, content, ..
                } => {
                    let text = flatten_inlines(content);
                    if text.contains("1. GẦN THẾ VÀ VẪN RẤT KHÁC NHAU") {
                        let s = styles.get(&i).expect("H1 block must have style");
                        assert_eq!(s.align, css::TextAlign::Center, "H1 must be centered");
                        assert!(s.is_bold, "H1 must be bold");
                        assert_eq!(s.text_indent, 0.0, "Centered H1 must have text_indent = 0");
                        found_h1 = true;
                    }
                }
                Block::Paragraph(inlines) => {
                    let text = flatten_inlines(inlines);
                    if text.contains("NỀN KINH TẾ CỦA RIO GRANDE") {
                        let s = styles.get(&i).expect("Subheading must have style");
                        assert_eq!(
                            s.align,
                            css::TextAlign::Center,
                            "Subheading must be centered"
                        );
                        assert_eq!(
                            s.text_indent, 0.0,
                            "Centered subheading must have text_indent normalized to 0"
                        );
                        found_subheading = true;
                    }
                }
                _ => {}
            }
        }

        assert!(found_h1, "Must find centered H1 in 011.html");
        assert!(
            found_subheading,
            "Must find centered subheading in 011.html"
        );
    }
}
