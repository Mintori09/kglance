use kglance_feature_common::parser::html::{convert_html_to_markdown, decode_html_entities};
use kglance_markdown::parser::{Block, Inline, flatten_inlines, parse_to_blocks};

use super::ncx::extract_ncx_navpoints;
use super::*;
use std::collections::HashMap;

#[test]
fn test_decode_html_entities() {
    let text = "&#x201C;Cough. Let&#x2019;s talk.&#x201D; \\-Haha";
    assert_eq!(decode_html_entities(text), "“Cough. Let’s talk.” \\-Haha");
}

#[test]
fn test_convert_html_to_markdown() {
    let html = "<h1>Header 1</h1><p>&#x201C;Hello&#x201D; -World</p>";
    let md = convert_html_to_markdown(html);
    assert_eq!(md, "# Header 1\n\n“Hello” -World");
}

#[test]
fn test_normalize_nfc_vietnamese_decomposed() {
    let nfd_html = "<p>să´p thâ´y Kiê´m tiê´n bô´i bâ´t đă´c dĩ</p>";
    let md = convert_html_to_markdown(nfd_html);
    assert_eq!(md, "sắp thấy Kiếm tiến bối bất đắc dĩ");

    let nfd_html_2 = "<p>să´p thâ´y Kiê´m tiê`n bô´i bâ´t đă´c dĩ</p>";
    let md_2 = convert_html_to_markdown(nfd_html_2);
    assert_eq!(md_2, "sắp thấy Kiếm tiền bối bất đắc dĩ");
}

#[test]
fn test_convert_html_to_markdown_ruby() {
    let html =
        "<p><ruby>不<rt>ふ</rt></ruby><ruby>自<rt>じ</rt></ruby><ruby>由<rt>ゆう</rt></ruby>な</p>";
    let md = convert_html_to_markdown(html);
    assert_eq!(
        md,
        "<ruby>不<rt>ふ</rt></ruby><ruby>自<rt>じ</rt></ruby><ruby>由<rt>ゆう</rt></ruby>な"
    );

    let html_tabular = "<p><ruby>不<rt>ふ</rt>自<rt>じ</rt>由<rt>ゆう</rt></ruby>な</p>";
    let md_tab = convert_html_to_markdown(html_tabular);
    assert_eq!(
        md_tab,
        "<ruby>不<rt>ふ</rt></ruby><ruby>自<rt>じ</rt></ruby><ruby>由<rt>ゆう</rt></ruby>な"
    );

    let html_rp = "<p><ruby><rb>漢字</rb><rp>(</rp><rt>かんじ</rt><rp>)</rp></ruby></p>";
    let md_rp = convert_html_to_markdown(html_rp);
    assert_eq!(md_rp, "<ruby>漢字<rt>かんじ</rt></ruby>");

    let html_table =
        "<table><tr><th>単語</th></tr><tr><td><ruby>漢字<rt>かんじ</rt></ruby></td></tr></table>";
    let md_table = convert_html_to_markdown(html_table);
    assert!(md_table.contains("<ruby>漢字<rt>かんじ</rt></ruby>"));

    let html_unclosed = "<p><ruby>漢字<rt>かんじ</rt></p><p>次の段落</p>";
    let md_unclosed = convert_html_to_markdown(html_unclosed);
    assert!(md_unclosed.contains("<ruby>漢字<rt>かんじ</rt></ruby>"));
    assert!(md_unclosed.contains("次の段落"));
}

#[test]
fn test_convert_html_footnote_and_superscript() {
    let html = "<p>hấp dẫn hơn.<span class=\"text_1\"><sup class=\"calibre7\">2</sup></span></p>\n<p class=\"block_4\"><span class=\"text_1\"><sup class=\"calibre7\">1</sup></span>. Tên một chương trình truyền hình thực tế ở Mỹ...</p>\n<p class=\"block_4\"><span class=\"text_1\"><sup class=\"calibre7\">2</sup></span>. Tiện thể, tôi cần nói ngay: \"Tôi không có thời gian\"...</p>";
    let md = convert_html_to_markdown(html);
    assert_eq!(
        md,
        "hấp dẫn hơn.[^2]\n\n[^1]: Tên một chương trình truyền hình thực tế ở Mỹ...\n\n[^2]: Tiện thể, tôi cần nói ngay: \"Tôi không có thời gian\"..."
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 3);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(
                inlines
                    .iter()
                    .any(|i| matches!(i, Inline::FootnoteReference(lbl) if lbl == "2")),
                "Expected footnote reference '2'"
            );
        }
        _ => panic!("Expected Paragraph block"),
    }
    match &blocks[1] {
        Block::FootnoteDefinition { label, .. } => {
            assert_eq!(label, "1");
        }
        _ => panic!("Expected FootnoteDefinition for 1"),
    }
    match &blocks[2] {
        Block::FootnoteDefinition { label, .. } => {
            assert_eq!(label, "2");
        }
        _ => panic!("Expected FootnoteDefinition for 2"),
    }
}

#[test]
fn test_convert_html_custom_bullet_list() {
    let html = r#"<p class="block_4">Trong thời gian đó, tôi cũng làm các việc sau:</p>
<p class="block_4">♦ Loại bỏ hoàn toàn caffeine và rượu khỏi chế độ ăn.</p>
<p class="block_4">♦ Ăn ít đường nhất có thể.</p>
<p class="block_4">♦ Thường xuyên ăn các bữa nhỏ trong ngày để có năng lượng.</p>
<p class="block_4">♦ Dậy và ngủ mà không cần đặt báo thức.</p>
<p class="block_4">♦<span class="text_">&nbsp;2,5 giờ dành cho giải trí</span></p>
<p class="block_4">Ý đồ của thử nghiệm này rất đơn giản</p>"#;
    let md = convert_html_to_markdown(html);
    println!("DEBUG OREILLY MD:\n{md}");
    let blocks = parse_to_blocks(&md);
    for (i, b) in blocks.iter().enumerate() {
        println!("OREILLY BLOCK {i}: {b:?}");
    }
    assert_eq!(blocks.len(), 3);
    match &blocks[1] {
        Block::List { ordered, items, .. } => {
            assert!(!ordered);
            assert_eq!(items.len(), 5);
            assert!(flatten_inlines(&items[0].content).contains("Loại bỏ hoàn toàn caffeine"));
            assert!(
                flatten_inlines(&items[3].content).contains("Dậy và ngủ mà không cần đặt báo thức")
            );
            assert!(flatten_inlines(&items[4].content).contains("2,5 giờ dành cho giải trí"));
        }
        _ => panic!("Expected List block for custom bullets"),
    }
}

#[test]
fn test_quote_attribution_dash_not_converted_to_list() {
    let html = r#"<p class="block_">“Nếu thời gian là thứ đáng giá nhất, phí phạm thời gian hẳn phải là sự lãng phí ngông cuồng nhất.</p>
<p class="block_1">—<span class="text_">&nbsp;Benjamin Franklin</span></p>"#;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 2, "Expected 2 separate paragraphs");
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(flatten_inlines(inlines).contains("Nếu thời gian là thứ đáng giá nhất"));
        }
        _ => panic!("Expected Paragraph block for quote"),
    }
    match &blocks[1] {
        Block::Paragraph(inlines) => {
            let text = flatten_inlines(inlines);
            assert!(text.contains("—") || text.contains("Benjamin Franklin"));
            assert!(!text.starts_with("- "));
        }
        _ => panic!("Expected Paragraph block for attribution, not a List"),
    }
}

#[test]
fn test_convert_html_span_classes_to_markdown_formatting() {
    let html = r#"<p>Sách <span class="text_2">Getting Things Done</span> và <span class="text_">Hoàn thành</span>.</p>"#;
    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("*Getting Things Done*"),
        "text_2 should convert to italic markdown, got: {md}"
    );
    assert!(
        md.contains("**Hoàn thành**"),
        "text_ should convert to bold markdown, got: {md}"
    );

    let blocks = parse_to_blocks(&md);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(
                inlines.iter().any(|i| matches!(i, Inline::Italic(_))),
                "Expected Inline::Italic for text_2"
            );
            assert!(
                inlines.iter().any(|i| matches!(i, Inline::Bold(_))),
                "Expected Inline::Bold for text_"
            );
        }
        _ => panic!("Expected Paragraph block"),
    }
}

#[test]
fn test_extract_blocks_styles_list_desync_prevention() {
    let html = r#"<p class="block_left">Intro paragraph</p>
<p class="block_left">♦ Item 1</p>
<p class="block_left">♦ Item 2</p>
<p class="block_left">♦ Item 3</p>
<p class="block_center">Should remain center aligned</p>"#;
    let md = convert_html_to_markdown(html);
    println!("DEBUG OREILLY MD:\n{md}");
    let blocks = parse_to_blocks(&md);
    for (i, b) in blocks.iter().enumerate() {
        println!("OREILLY BLOCK {i}: {b:?}");
    }
    assert_eq!(blocks.len(), 3); // Intro, List (3 items), Center paragraph

    let mut stylesheet = HashMap::new();
    stylesheet.insert(
        "block_left".to_string(),
        css::BlockStyle {
            align: css::TextAlign::Left,
            text_indent: 0.0,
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
        "block_center".to_string(),
        css::BlockStyle {
            align: css::TextAlign::Center,
            text_indent: 0.0,
            is_bold: false,
            is_italic: false,
            is_uppercase: false,
            is_underline: false,
            is_strikethrough: false,
            font_scale: None,
            ..Default::default()
        },
    );

    let styles = extract_blocks_styles(html, &blocks, &stylesheet);
    // Block 0 is Intro (left)
    // Block 1 is List (left)
    // Block 2 must be Center, NOT left!
    let center_style = styles.get(&2);
    assert!(center_style.is_some(), "Block 2 must have style");
    assert_eq!(center_style.unwrap().align, css::TextAlign::Center);
}

#[test]
fn test_extract_ncx_navpoints() {
    let ncx_xml = r#"
        <ncx xmlns="http://www.daisy.org/z3986/2005/ncx/">
          <navMap>
            <navPoint id="n1">
              <navLabel><text>LỜI NÓI ĐẦU</text></navLabel>
              <content src="index_split_001.html"/>
            </navPoint>
            <navPoint id="n2">
              <navLabel><text>CHƯƠNG 1 - NHỮNG NGUYÊN TẮC CƠ BẢN</text></navLabel>
              <content src="index_split_001.html#filepos32808"/>
              <navPoint id="n2_1">
                <navLabel><text>Phần 1.1 - Chi tiết</text></navLabel>
                <content src="index_split_001.html#filepos35000"/>
              </navPoint>
            </navPoint>
          </navMap>
        </ncx>
    "#;
    let navpoints = extract_ncx_navpoints(ncx_xml);
    assert_eq!(navpoints.len(), 3);
    assert_eq!(navpoints[0].0, "LỜI NÓI ĐẦU");
    assert_eq!(navpoints[0].1, 1);
    assert_eq!(navpoints[1].0, "CHƯƠNG 1 - NHỮNG NGUYÊN TẮC CƠ BẢN");
    assert_eq!(navpoints[1].1, 1);
    assert_eq!(navpoints[1].3.as_deref(), Some("filepos32808"));
    assert_eq!(navpoints[2].0, "Phần 1.1 - Chi tiết");
    assert_eq!(navpoints[2].1, 2);
    assert_eq!(navpoints[2].3.as_deref(), Some("filepos35000"));
}

#[test]
fn test_convert_html_img_to_markdown() {
    let html =
        r#"<p>Paragraph text</p><img src="images/00001.jpg" alt="Habit Loop" class="calibre_59"/>"#;
    let md = convert_html_to_markdown(html);
    assert_eq!(md, "Paragraph text\n\n![Habit Loop](images/00001.jpg)");
}
