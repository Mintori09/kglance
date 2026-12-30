use kglance_feature_common::parser::html::{
    convert_html_to_markdown, convert_html_to_markdown_with_stylesheet, extract_html_blocks_meta,
};
use kglance_markdown::parser::{Block, Inline, parse_to_blocks};

use super::*;

#[test]
fn test_display_none_html_and_meta_filtering() {
    let css = r#"
        .invisible {
            display: none;
        }
        #hidden-banner {
            display: none;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);

    let html = r#"
        <div class="container">
            <h1>Visible Title</h1>
            <p class="invisible">This paragraph is hidden via class</p>
            <div id="hidden-banner">
                <p>Hidden inside div#hidden-banner</p>
            </div>
            <p style="display: none">Inline hidden paragraph</p>
            <p hidden>HTML5 hidden attribute</p>
            <p>Visible content <span>Visible inline</span> <span style="display:none">Hidden span</span></p>
        </div>
    "#;

    let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
    assert!(md.contains("Visible Title"));
    assert!(md.contains("Visible content"));
    assert!(md.contains("Visible inline"));
    assert!(!md.contains("This paragraph is hidden via class"));
    assert!(!md.contains("Hidden inside div#hidden-banner"));
    assert!(!md.contains("Inline hidden paragraph"));
    assert!(!md.contains("HTML5 hidden attribute"));
    assert!(!md.contains("Hidden span"));

    // Verify extract_html_blocks_meta correctly filters out hidden blocks
    let metas = extract_html_blocks_meta(html, Some(&stylesheet_map));
    let non_empty_metas: Vec<_> = metas.into_iter().filter(|m| !m.is_empty).collect();
    // Only <h1>Visible Title</h1> and <p>Visible content...</p>
    assert_eq!(non_empty_metas.len(), 2);
    assert_eq!(non_empty_metas[0].tag, "h1");
    assert_eq!(non_empty_metas[1].tag, "p");
}

#[test]
fn test_list_style_type_none_rendering_flag() {
    let css = r#"
        ul.no-bullet {
            list-style-type: none;
        }
        #nav-list {
            list-style: none;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);

    let html = r#"
        <ul class="no-bullet">
            <li>First item</li>
            <li>Second item</li>
        </ul>
        <ol id="nav-list">
            <li>Numbered one</li>
        </ol>
    "#;

    let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
    let blocks = parse_to_blocks(&md);
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

    // Style for first list (ul)
    let ul_style = styles.get(&0).expect("ul style should exist");
    assert!(ul_style.list_style_type_none);

    // Style for second list (ol)
    let ol_style = styles.get(&1).expect("ol style should exist");
    assert!(ol_style.list_style_type_none);
}

#[test]
fn test_void_tags_and_unclosed_tags_hidden_handling() {
    let css = r#"
        .invisible {
            display: none;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);

    // 1. Void tag <img class="invisible"> followed by regular paragraph
    let html_img = r#"
        <div>
            <img class="invisible" src="test.png">
            <p>Paragraph after hidden void img must remain visible</p>
        </div>
    "#;
    let md_img = convert_html_to_markdown_with_stylesheet(html_img, &stylesheet_map);
    assert!(!md_img.contains("test.png"));
    assert!(md_img.contains("Paragraph after hidden void img must remain visible"));

    let metas_img = extract_html_blocks_meta(html_img, Some(&stylesheet_map));
    let non_empty_img: Vec<_> = metas_img.into_iter().filter(|m| !m.is_empty).collect();
    assert_eq!(non_empty_img.len(), 1);
    assert_eq!(non_empty_img[0].tag, "p");

    // 2. Hidden container containing void tags <img src="x"><br> followed by visible p
    let html_container = r#"
        <div style="display:none">
            <img src="x">
            <br>
        </div>
        <p>Visible</p>
    "#;
    let md_container = convert_html_to_markdown_with_stylesheet(html_container, &stylesheet_map);
    assert!(!md_container.contains("![image](x)"));
    assert!(md_container.contains("Visible"));

    let metas_container = extract_html_blocks_meta(html_container, Some(&stylesheet_map));
    let non_empty_container: Vec<_> = metas_container
        .into_iter()
        .filter(|m| !m.is_empty)
        .collect();
    assert_eq!(non_empty_container.len(), 1);
    assert_eq!(non_empty_container[0].tag, "p");
}

#[test]
fn test_id_selector_camel_case_preservation() {
    let css = r#"
        #HeaderTitle {
            font-weight: bold;
            text-align: center;
        }
    "#;
    let map = css::parse_stylesheet(css);
    assert!(map.contains_key("#HeaderTitle"));

    let res =
        css::resolve_block_style(Some("h1"), &[], &[], Some("HeaderTitle"), None, &map, false);
    assert_eq!(res.align, css::TextAlign::Center);
    assert!(res.is_bold);
}

#[test]
fn test_vertical_align_super_sub_and_sub_tag() {
    use kglance_feature_common::parser::html::to_subscript_unicode;

    // 1. Unicode subscript helper test
    assert_eq!(to_subscript_unicode("0123456789+-=()"), "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎");
    assert_eq!(to_subscript_unicode("h2o"), "ₕ₂ₒ");

    // 2. <sub> tag output
    let html_sub = "<p>Formula: H<sub>2</sub>O and x<sub>i+1</sub></p>";
    let md_sub = convert_html_to_markdown(html_sub);
    assert!(md_sub.contains("H₂O"));
    assert!(md_sub.contains("xᵢ₊₁"));
    assert!(!md_sub.contains('~'));

    // 3. <span> with inline style vertical-align: sub
    let html_span_sub = r#"<p>Formula: H<span style="vertical-align: sub;">2</span>O</p>"#;
    let md_span_sub = convert_html_to_markdown(html_span_sub);
    assert!(md_span_sub.contains("H₂O"));

    // 4. <span> with inline style vertical-align: super footnote
    let html_span_sup_fn =
        r#"<p>Some claim<span style="vertical-align: super;">1</span> explained.</p>"#;
    let md_span_sup_fn = convert_html_to_markdown(html_span_sup_fn);
    assert!(md_span_sup_fn.contains("[^1]"));

    // 5. <span> with stylesheet vertical-align: super / sub
    let css = r#"
        .footnote-ref {
            vertical-align: super;
        }
        .chem-sub {
            vertical-align: sub;
        }
    "#;
    let map = css::parse_stylesheet(css);
    let html_css = r#"<p>Water H<span class="chem-sub">2</span>O is vital<span class="footnote-ref">2</span>.</p>"#;
    let md_css = convert_html_to_markdown_with_stylesheet(html_css, &map);
    assert!(md_css.contains("H₂O"));
    assert!(md_css.contains("[^2]"));
}

#[test]
fn test_body_style_inheritance_in_extract_blocks_styles() {
    let css = r#"
        body {
            line-height: 1.7;
            font-family: "Georgia", serif;
        }
        .special {
            text-align: center;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    let html = r#"
        <body>
            <p>Normal paragraph inheriting body style</p>
            <p class="special">Special centered paragraph</p>
        </body>
    "#;
    let blocks = parse_to_blocks(&convert_html_to_markdown_with_stylesheet(
        html,
        &stylesheet_map,
    ));
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

    // Both paragraphs should inherit body line_height and font_family
    let p0_style = styles.get(&0).expect("block 0 should have style");
    assert_eq!(p0_style.line_height, Some(1.7));
    assert_eq!(p0_style.font_family.as_deref(), Some("Georgia"));

    let p1_style = styles.get(&1).expect("block 1 should have style");
    assert_eq!(p1_style.line_height, Some(1.7));
    assert_eq!(p1_style.font_family.as_deref(), Some("Georgia"));
    assert_eq!(p1_style.align, css::TextAlign::Center);
}

#[test]
fn test_body_style_no_box_model_leakage() {
    let css = r#"
        body {
            line-height: 1.6;
            margin: 20px;
            padding: 15px;
            text-indent: 2em;
        }
        .custom {
            text-align: right;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    let html = r#"
        <body>
            <p>Normal paragraph inheriting typography only</p>
            <p class="custom">Custom aligned</p>
        </body>
    "#;
    let blocks = parse_to_blocks(&convert_html_to_markdown_with_stylesheet(
        html,
        &stylesheet_map,
    ));
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

    let p0_style = styles.get(&0).expect("block 0 should have style");
    assert_eq!(p0_style.line_height, Some(1.6));
    // Box model properties MUST NOT leak from body
    assert_eq!(p0_style.margin_top, None);
    assert_eq!(p0_style.margin_bottom, None);
    assert_eq!(p0_style.margin_left, None);
    assert_eq!(p0_style.margin_right, None);
    assert_eq!(p0_style.padding_top, None);
    assert_eq!(p0_style.text_indent, 0.0);

    let p1_style = styles.get(&1).expect("block 1 should have style");
    assert_eq!(p1_style.line_height, Some(1.6));
    assert_eq!(p1_style.align, css::TextAlign::Right);
    assert_eq!(p1_style.margin_top, None);
    assert_eq!(p1_style.padding_top, None);
}

#[test]
fn test_nested_spans_vertical_align() {
    let html = r#"<p>Outer <span style="vertical-align: super;">A<span style="font-style: italic;">B</span>C</span> done.</p>"#;
    let md = convert_html_to_markdown(html);
    // Outer super contains A, *B*, and C, which formats to superscript
    assert!(md.contains("Outer"));
    assert!(md.contains("done."));
}

#[test]
fn test_epub_css_colors_and_highlights() {
    let css = r#"
        .colored {
            color: #0070c0;
        }
        .highlighted {
            background-color: yellow;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    assert_eq!(
        stylesheet_map.get("colored").and_then(|s| s.color),
        Some([0, 112, 192, 255])
    );
    assert_eq!(
        stylesheet_map
            .get("highlighted")
            .and_then(|s| s.background_color),
        Some([255, 255, 0, 255])
    );

    let html =
        r#"<p>Text with <span class="colored">blue color</span> and <mark>highlight</mark>.</p>"#;
    let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
    assert!(md.contains("color:#0070c0"));
    assert!(md.contains("background-color:#ffff00"));

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            let has_styled = inlines.iter().any(|i| match i {
                Inline::Styled {
                    color, background, ..
                } => *color == Some([0, 112, 192, 255]) || *background == Some([255, 255, 0, 255]),
                _ => false,
            });
            assert!(has_styled, "Should contain Inline::Styled variants");
        }
        _ => panic!("Expected paragraph block"),
    }
}

#[test]
fn test_epub_meaningful_text_detection() {
    let empty_blocks = vec![
        Block::Paragraph(vec![Inline::Text(
            "<a id=\"book-content\"></a>".to_string(),
        )]),
        Block::Paragraph(vec![Inline::Text(
            "<a id=\"sbo-rt-content\"></a>".to_string(),
        )]),
        Block::Image {
            alt: String::new(),
            path: "assets/cover.png".to_string(),
            link_url: None,
            width: Some(1200),
            height: Some(1574),
        },
    ];
    assert!(!super::blocks_contain_meaningful_text(&empty_blocks));

    let readable_blocks = vec![
        Block::Heading {
            level: 1,
            content: vec![Inline::Text("Efficient Node.js".to_string())],
            align_center: false,
        },
        Block::Paragraph(vec![Inline::Text(
            "A Beyond-the-Basics Guide to Node programming".to_string(),
        )]),
    ];
    assert!(super::blocks_contain_meaningful_text(&readable_blocks));
}
