use kglance_feature_common::parser::html::convert_html_to_markdown;
use kglance_markdown::parser::{Block, Inline, flatten_inlines, parse_to_blocks};

use super::tests_support::test_data_file;
use super::*;
use std::collections::HashMap;
use std::io::Write;

#[test]
fn test_extract_blocks_styles_with_hr_table_and_list() {
    let html = r#"
        <h1 class="chapter_title">Chapter Title</h1>
        <hr class="separator"/>
        <p class="styled_para">Styled paragraph</p>
        <ul class="styled_list">
            <li>Item 1</li>
            <li>Item 2</li>
        </ul>
        <p class="final_para">Final paragraph</p>
    "#;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    let mut stylesheet = HashMap::new();
    stylesheet.insert(
        "chapter_title".to_string(),
        css::BlockStyle {
            align: css::TextAlign::Center,
            text_indent: 0.0,
            is_bold: true,
            is_italic: false,
            is_uppercase: false,
            is_underline: false,
            is_strikethrough: false,
            font_scale: None,
            ..Default::default()
        },
    );
    stylesheet.insert(
        "styled_para".to_string(),
        css::BlockStyle {
            align: css::TextAlign::Justify,
            text_indent: 20.0,
            is_bold: false,
            is_italic: false,
            is_uppercase: false,
            is_underline: false,
            is_strikethrough: false,
            font_scale: None,
            ..Default::default()
        },
    );
    stylesheet.insert(
        "final_para".to_string(),
        css::BlockStyle {
            align: css::TextAlign::Right,
            text_indent: 0.0,
            is_bold: false,
            is_italic: true,
            is_uppercase: false,
            is_underline: false,
            is_strikethrough: false,
            font_scale: None,
            ..Default::default()
        },
    );

    let styles = extract_blocks_styles(html, &blocks, &stylesheet);

    // Find block indices for heading, styled paragraph, and final paragraph
    let mut heading_idx = None;
    let mut styled_p_idx = None;
    let mut final_p_idx = None;

    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading { content, .. }
                if flatten_inlines(content).contains("Chapter Title") =>
            {
                heading_idx = Some(i);
            }
            Block::Paragraph(content) if flatten_inlines(content).contains("Styled paragraph") => {
                styled_p_idx = Some(i);
            }
            Block::Paragraph(content) if flatten_inlines(content).contains("Final paragraph") => {
                final_p_idx = Some(i);
            }
            _ => {}
        }
    }

    assert!(heading_idx.is_some());
    assert!(styled_p_idx.is_some());
    assert!(final_p_idx.is_some());

    let h_style = styles
        .get(&heading_idx.unwrap())
        .expect("Heading style missing");
    assert_eq!(h_style.align, css::TextAlign::Center);
    assert!(h_style.is_bold);

    let p_style = styles
        .get(&styled_p_idx.unwrap())
        .expect("Styled para style missing");
    assert_eq!(p_style.align, css::TextAlign::Justify);
    assert_eq!(p_style.text_indent, 20.0);

    let final_style = styles
        .get(&final_p_idx.unwrap())
        .expect("Final para style missing");
    assert_eq!(final_style.align, css::TextAlign::Right);
    assert!(final_style.is_italic);
}

#[test]
fn test_extract_selective_images_percent_encoded_path() {
    use std::io::Cursor;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    let mut buf = Vec::new();
    {
        let mut zip = ZipWriter::new(Cursor::new(&mut buf));
        let options = SimpleFileOptions::default();
        zip.start_file("OEBPS/images/my image with space.png", options)
            .unwrap();
        zip.write_all(b"fake image data").unwrap();
        zip.finish().unwrap();
    }

    let mut archive = zip::ZipArchive::new(Cursor::new(&buf)).unwrap();
    let blocks = vec![Block::Image {
        alt: "Image".to_string(),
        path: "images/my%20image%20with%20space.png".to_string(),
        link_url: None,
        width: None,
        height: None,
    }];

    let images = image::extract_selective_images(
        &mut archive,
        "OEBPS/content.opf",
        None,
        &blocks,
        Some("text/ch1.xhtml"),
    );

    // Verify image was found under the original percent-encoded block path
    assert!(
        images.contains_key("images/my%20image%20with%20space.png"),
        "Image mapping must contain original percent-encoded key"
    );
    assert_eq!(
        images.get("images/my%20image%20with%20space.png").unwrap(),
        b"fake image data"
    );
}

#[test]
fn test_convert_html_trailing_whitespace_inside_formatting_tags() {
    let html = r#"<p><span class="text_">Điều bạn sẽ rút ra:&nbsp;</span>Hiểu rõ những lý do sâu xa để trở nên năng suất hơn.</p>"#;
    let md = convert_html_to_markdown(html);
    assert!(
        md.starts_with("**Điều bạn sẽ rút ra:**"),
        "Delimiter must close before trailing whitespace to adhere to CommonMark right-flanking rules. Got: {md}"
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            // First inline must be bold, not text with literal `**`
            assert!(
                matches!(inlines[0], Inline::Bold(_)),
                "First inline should be parsed as Inline::Bold, got {:?}",
                inlines[0]
            );
        }
        other => panic!("Expected Paragraph block, got {other:?}"),
    }
}

#[test]
fn test_convert_html_leading_whitespace_inside_formatting_tags() {
    let html = r#"<p><span class="text_">Về bản chất, năng suất có nghĩa là bạn&nbsp;</span><span class="text_3">hoàn thành</span><span class="text_">&nbsp;được bao nhiêu.</span></p>"#;
    let md = convert_html_to_markdown(html);

    // Opening delimiter must come AFTER the leading non-breaking space (never `**\u{a0}được` or `** được`)
    assert!(
        !md.contains("**\u{a0}") && !md.contains("** được"),
        "Opening bold delimiter must come AFTER the leading whitespace, got: {md}"
    );
    assert!(
        md.contains("**được bao nhiêu.**"),
        "Delimiter should enclose 'được bao nhiêu.', got: {md}"
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            // There should be NO raw `**` text leaked in any inline
            for inline in inlines {
                if let Inline::Text(t) = inline {
                    assert!(
                        !t.contains("**"),
                        "Markdown delimiter `**` leaked as literal text: {t}"
                    );
                }
            }
        }
        other => panic!("Expected Paragraph block, got {other:?}"),
    }
}

#[test]
fn test_convert_html_table_cell_formatting() {
    let html = r#"<table>
        <tr>
            <th><b>Header 1</b></th>
            <th><i>Header 2</i></th>
        </tr>
        <tr>
            <td><u>Underlined</u> cell</td>
            <td><s>Strikethrough</s> &amp; <b>bold</b></td>
        </tr>
    </table>"#;

    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("**Header 1**"),
        "Table header bold missing: {md}"
    );
    assert!(
        md.contains("*Header 2*"),
        "Table header italic missing: {md}"
    );
    assert!(
        md.contains("<u>Underlined</u>"),
        "Table cell underline missing: {md}"
    );
    assert!(
        md.contains("~~Strikethrough~~"),
        "Table cell strikethrough missing: {md}"
    );
    assert!(md.contains("**bold**"), "Table cell bold missing: {md}");
}

#[test]
fn test_convert_html_u_and_ins_tags() {
    let html = "<p>This is <u>underlined</u> and <ins>inserted</ins> text.</p>";
    let md = convert_html_to_markdown(html);
    assert_eq!(md, "This is <u>underlined</u> and <u>inserted</u> text.");

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            let underline_count = inlines
                .iter()
                .filter(|i| matches!(i, Inline::Underline(_)))
                .count();
            assert_eq!(underline_count, 2);
        }
        other => panic!("Expected Paragraph block, got {other:?}"),
    }
}

#[test]
fn test_convert_html_span_style_text_decoration() {
    let html = r#"<p>Normal <span style="text-decoration: underline">underlined</span> and <span style="text-decoration: line-through">struck</span></p>"#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("<u>underlined</u>"));
    assert!(md.contains("~~struck~~"));

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(inlines.iter().any(|i| matches!(i, Inline::Underline(_))));
            assert!(
                inlines
                    .iter()
                    .any(|i| matches!(i, Inline::Strikethrough(_)))
            );
        }
        other => panic!("Expected Paragraph block, got {other:?}"),
    }
}

#[test]
fn test_convert_html_with_stylesheet_classes() {
    use super::html::convert_html_to_markdown_with_stylesheet;

    let css = r#"
        .u-class {
            text-decoration: underline;
        }
        .strike-class {
            text-decoration-line: line-through;
        }
    "#;
    let stylesheet = css::parse_stylesheet(css);
    let html = r#"<p><span class="u-class">underlined via class</span> and <span class="strike-class">struck via class</span></p>"#;

    let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet);
    assert!(md.contains("<u>underlined via class</u>"));
    assert!(md.contains("~~struck via class~~"));

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(inlines.iter().any(|i| matches!(i, Inline::Underline(_))));
            assert!(
                inlines
                    .iter()
                    .any(|i| matches!(i, Inline::Strikethrough(_)))
            );
        }
        other => panic!("Expected Paragraph block, got {other:?}"),
    }
}

#[test]
fn test_convert_html_nested_formatting() {
    let html = "<p><b><u>bold underline</u></b> and <u><i>italic underline</i></u></p>";
    let md = convert_html_to_markdown(html);

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            let has_bold_underline = inlines.iter().any(|i| match i {
                Inline::Bold(subs) => subs.iter().any(|s| matches!(s, Inline::Underline(_))),
                Inline::Underline(subs) => subs.iter().any(|s| matches!(s, Inline::Bold(_))),
                _ => false,
            });
            assert!(
                has_bold_underline,
                "Expected nested Bold and Underline inlines"
            );

            let has_italic_underline = inlines.iter().any(|i| match i {
                Inline::Italic(subs) => subs.iter().any(|s| matches!(s, Inline::Underline(_))),
                Inline::Underline(subs) => subs.iter().any(|s| matches!(s, Inline::Italic(_))),
                _ => false,
            });
            assert!(
                has_italic_underline,
                "Expected nested Italic and Underline inlines"
            );
        }
        other => panic!("Expected Paragraph block, got {other:?}"),
    }
}

#[test]
fn test_convert_html_empty_tags_no_leak() {
    let html = "<p><u></u><b></b><i></i>normal text</p>";
    let md = convert_html_to_markdown(html);
    assert_eq!(md, "normal text");
}

#[test]
fn test_block_style_underline_resolution() {
    let css = r#"
        p.underlined_para {
            text-decoration: underline;
        }
    "#;
    let stylesheet = css::parse_stylesheet(css);
    let html = r#"<p class="underlined_para">This is an entire underlined paragraph.</p>"#;
    let blocks = parse_to_blocks("This is an entire underlined paragraph.");
    let styles = extract_blocks_styles(html, &blocks, &stylesheet);
    assert_eq!(styles.len(), 1);
    let p_style = styles.get(&0).expect("expected style at index 0");
    assert!(p_style.is_underline);
}

#[test]
#[ignore = "requires KGLANCE_TEST_DATA pointing to a directory with sample EPUBs"]
fn test_epub_why_nations_fail_notes_chapter15_style() {
    let Some(epub_path) = test_data_file("Vì sao các quốc gia thất bại.epub") else {
        panic!("set KGLANCE_TEST_DATA to a directory containing the sample EPUBs");
    };
    let (blocks, _, styles) =
        load_chapter_content_and_images_from_epub(&epub_path, "Text/028.html", None)
            .expect("Must load 028.html");

    let mut found = false;
    for (i, b) in blocks.iter().enumerate() {
        if let Block::Paragraph(inlines) = b {
            let text = flatten_inlines(inlines);
            if text.contains("Chương 15:") {
                assert!(
                    !text.contains("****"),
                    "Text must not leak spurious asterisks: {text}"
                );
                let style = styles.get(&i);
                println!("FOUND CHUONG 15 AT BLOCK {i}: style = {style:?}, text = {text}");
                let s = style.expect("Chương 15 block must have style");
                assert_eq!(s.align, css::TextAlign::Center, "Must be centered");
                assert!(s.is_bold, "Must be bold");
                assert_eq!(s.font_scale, Some(1.2), "Must have 1.2x font scale");
                found = true;
                break;
            }
        }
    }
    assert!(found, "Must find Chương 15 block in 028.html");
}
