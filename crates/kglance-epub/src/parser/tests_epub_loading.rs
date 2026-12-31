use kglance_feature_common::parser::html::{
    convert_html_to_markdown, convert_html_to_markdown_with_stylesheet, extract_html_blocks_meta,
};
use kglance_markdown::parser::{Block, flatten_inlines, parse_to_blocks};

use super::tests_support::test_data_file;
use super::*;

#[test]
#[ignore = "requires KGLANCE_TEST_DATA pointing to a directory with sample EPUBs"]
fn test_epub_parse_efficient_nodejs_file_if_present() {
    let Some(path) = test_data_file(
        "Efficient Node_ js_ A Beyond-The-Basics Guide -- Samer Buna -- 2025 -- O'Reilly Media, Incorporated -- isbn13 9781098145194 -- 65b5aab642b8157b28fa78792d9db892 -- Anna’s Archive.epub",
    ) else {
        panic!("set KGLANCE_TEST_DATA to a directory containing the sample EPUBs");
    };

    let parser = super::EpubParser;
    let res = parser.parse_epub(&path).expect("Failed to parse EPUB");
    let ParsedEpub {
        chapters, images, ..
    } = res;

    assert!(!chapters.is_empty());
    // Chapter 0 is cover
    assert_eq!(chapters[0].0, "Cover");
    // At least one subsequent chapter has loaded blocks
    let has_loaded_readable = chapters.iter().skip(1).any(|ch| !ch.4.is_empty());
    assert!(
        has_loaded_readable,
        "Should have loaded blocks for first readable chapter"
    );
    // Images must contain cover image
    assert!(!images.is_empty());

    let (ch01_blocks, _ch01_images, ch01_styles) =
        super::load_chapter_content_and_images_from_epub(&path, "ch01.html", None)
            .expect("Failed to load ch01");
    // Verify that the body paragraph following Figure 1-1 (Block 45: "Node will read the line...")
    // is NOT polluted with italic or center alignment
    if let Some(p_block) = ch01_blocks.get(45) {
        let text = flatten_inlines(match p_block {
            Block::Paragraph(inlines) => inlines,
            _ => panic!("Expected Block::Paragraph at index 45"),
        });
        assert!(text.starts_with("Node will read the line"));
        if let Some(style) = ch01_styles.get(&45) {
            assert_ne!(
                style.align,
                css::TextAlign::Center,
                "Body paragraph following figure must not be centered"
            );
            assert!(
                !style.is_italic,
                "Body paragraph following figure must not be italicized"
            );
        }
    }

    // Verify paragraphs in ch01 do not have black color from `.p` class selector collision
    for (idx, block) in ch01_blocks.iter().enumerate() {
        if let Block::Paragraph(inlines) = block {
            let text = flatten_inlines(inlines);
            if (text.starts_with("In its core") || text.starts_with("However, this definition"))
                && let Some(style) = ch01_styles.get(&idx)
            {
                assert_ne!(
                    style.color,
                    Some([0, 0, 0, 255]),
                    "Paragraph at index {idx} must not have black color from .p collision"
                );
            }
        }
    }

    // Verify ch05.html around "Creating and Publishing Packages"
    let file = std::fs::File::open(path).unwrap();
    let reader = std::io::BufReader::new(file);
    let mut archive = zip::ZipArchive::new(reader).unwrap();
    let opf_path = super::read_container_opf_path(&mut archive).unwrap();
    let opf_xml = super::read_archive_entry_string(&mut archive, &opf_path).unwrap_or_default();
    let stylesheet_map = super::load_all_stylesheets(&mut archive, &opf_path, &opf_xml);
    let html = super::read_archive_entry_string(&mut archive, "OEBPS/ch05.html").unwrap();
    let md = convert_html_to_markdown_with_stylesheet(&html, &stylesheet_map);
    let blocks = parse_to_blocks(&md);
    let metas = extract_html_blocks_meta(&html, Some(&stylesheet_map));
    let non_empty_metas: Vec<_> = metas.into_iter().filter(|m| !m.is_empty).collect();
    println!(
        "TOTAL BLOCKS: {}, TOTAL NON-EMPTY METAS: {}",
        blocks.len(),
        non_empty_metas.len()
    );
    // Verify ch05.html paragraphs are strictly left aligned with 0 margin_left and standard font
    let styles = extract_blocks_styles(&html, &blocks, &stylesheet_map);
    for idx in 105..=110 {
        if let Some(style) = styles.get(&idx) {
            assert_eq!(
                style.align,
                css::TextAlign::Left,
                "Block {idx} must be left aligned"
            );
            assert_eq!(
                style.margin_left,
                Some(0.0),
                "Block {idx} must not have margin_left indentation from code block desync"
            );
            assert_ne!(
                style.font_family.as_deref(),
                Some("Ubuntu Mono"),
                "Block {idx} must not receive monospace font from pre desync"
            );
        }
    }
}

#[test]
fn test_css_class_tag_collision_no_black_color() {
    let css = r#"
        #sbo-rt-content pre code.p {
            color: #000000;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    let html = r#"
        <div id="sbo-rt-content">
            <p>Normal paragraph text</p>
        </div>
    "#;
    let blocks = parse_to_blocks(&convert_html_to_markdown_with_stylesheet(
        html,
        &stylesheet_map,
    ));
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);
    if let Some(p_style) = styles.get(&0) {
        assert_ne!(
            p_style.color,
            Some([0, 0, 0, 255]),
            "Tag <p> must not inherit color: #000 from class .p"
        );
    }
}

#[test]
fn test_callout_internal_heading_does_not_desync_blocks() {
    let css = r#"
        h1.main {
            font-size: 2em;
            text-align: center;
        }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    let html = r#"
        <body>
            <h1 class="main">Main Title</h1>
            <p>First paragraph</p>
            <div data-type="tip">
                <h6>Tip</h6>
                <p>Tip inner content</p>
            </div>
            <p>Second paragraph</p>
        </body>
    "#;
    let blocks = parse_to_blocks(&convert_html_to_markdown_with_stylesheet(
        html,
        &stylesheet_map,
    ));
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

    // Block 0: Heading Main Title (centered)
    assert!(matches!(&blocks[0], Block::Heading { .. }));
    let h_style = styles.get(&0).expect("heading style");
    assert_eq!(h_style.align, css::TextAlign::Center);

    // Block 1: First paragraph
    assert!(matches!(&blocks[1], Block::Paragraph(..)));

    // Block 2: Alert (Tip)
    assert!(matches!(&blocks[2], Block::Alert { .. }));

    // Block 3: Second paragraph MUST NOT inherit any heading or callout styles!
    assert!(matches!(&blocks[3], Block::Paragraph(..)));
    if let Some(p2_style) = styles.get(&3) {
        assert_ne!(
            p2_style.align,
            css::TextAlign::Center,
            "Second paragraph must not receive heading styles due to desync"
        );
    }
}

#[test]
fn test_convert_html_adjacent_code_tags_merged() {
    let html = r#"<p>Element <code class="inlineCode">&lt;</code><code class="inlineCode">div</code><code class="inlineCode"> id="app"/</code><code class="inlineCode">&gt;</code> rendered.</p>"#;
    let md = convert_html_to_markdown(html);
    assert_eq!(md, r#"Element `<div id="app"/>` rendered."#);

    let html_call = r#"<p>The <code class="inlineCode">onSubmit</code><code class="inlineCode">()</code> event.</p>"#;
    let md_call = convert_html_to_markdown(html_call);
    assert_eq!(md_call, "The `onSubmit()` event.");

    let html_path = r#"<p>Path: <code class="inlineCode">/</code><code class="inlineCode">api</code><code class="inlineCode">/videos</code> endpoint.</p>"#;
    let md_path = convert_html_to_markdown(html_path);
    assert_eq!(md_path, "Path: `/api/videos` endpoint.");

    // Real EPUB sample from Packt Spring Boot:
    let html_packt = r#"<li class="bulletList-level-1"><code class="inlineCode">&lt;</code><code class="inlineCode">div</code><code class="inlineCode"> id="app"/</code><code class="inlineCode">&gt;</code> is the element that the React component <code class="inlineCode">&lt;</code><code class="inlineCode">App</code><code class="inlineCode"> /</code><code class="inlineCode">&gt;</code> will be rendered at per the <code class="inlineCode">document.getElementById</code><code class="inlineCode">("app")</code> from earlier in this section.</li>"#;
    let md_packt = convert_html_to_markdown(html_packt);
    assert!(md_packt.contains("`<div id=\"app\"/>`"));
    assert!(md_packt.contains("`<App />`"));
    assert!(md_packt.contains("`document.getElementById(\"app\")`"));
    assert!(!md_packt.contains("``"));

    // Ensure separate code tags with actual text or space between them are NOT merged
    let html_separate = r#"<p>Call <code>foo()</code> or <code>bar()</code>.</p>"#;
    let md_separate = convert_html_to_markdown(html_separate);
    assert_eq!(md_separate, "Call `foo()` or `bar()`.");
}

#[test]

fn test_convert_html_coalesces_chapter_number_and_title() {
    let html = r#"<section class="chapter-first"><h1 class="chapterNumber" id="h1_3">1</h1>
<h1 class="chapterTitle" id="h1_4">Core Features of Spring Boot</h1>
<p class="normal">Rod Johnson</p></section>"#;
    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("# Chapter 1: Core Features of Spring Boot"),
        "Output was:\n{md}"
    );
    assert!(
        md.contains("<a id=\"h1_3\"></a>"),
        "Should preserve anchor h1_3. Output was:\n{md}"
    );
    assert!(
        md.contains("<a id=\"h1_4\"></a>"),
        "Should preserve anchor h1_4. Output was:\n{md}"
    );

    // Chapter 2 test with different IDs
    let html2 = r#"<section class="chapter"><h1 class="chapterNumber" id="h1_19">2</h1>
<h1 class="chapterTitle" id="h1_20">Creating Web and API Applications with Spring Boot</h1></section>"#;
    let md2 = convert_html_to_markdown(html2);
    assert!(
        md2.contains("# Chapter 2: Creating Web and API Applications with Spring Boot"),
        "Output was:\n{md2}"
    );
    assert!(
        md2.contains("<a id=\"h1_19\"></a>"),
        "Should preserve anchor h1_19. Output was:\n{md2}"
    );
    assert!(
        md2.contains("<a id=\"h1_20\"></a>"),
        "Should preserve anchor h1_20. Output was:\n{md2}"
    );
}

#[test]
fn test_convert_html_demotes_subheadings_when_chapter_title_present() {
    let html = r#"<section class="chapter">
<h1 class="chapterNumber" id="h1_3">1</h1>
<h1 class="chapterTitle" id="h1_4">Core Features of Spring Boot</h1>
<h1 class="heading-1" id="h1_5">Technical requirements</h1>
<h2 class="heading-2" id="h2_6">Installing Java 25</h2>
<p>Some text</p>
</section>"#;
    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("# Chapter 1: Core Features of Spring Boot"),
        "Output was:\n{md}"
    );
    assert!(
        md.contains("## Technical requirements"),
        "heading-1 should be demoted to level 2 (##). Output was:\n{md}"
    );
    assert!(
        md.contains("### Installing Java 25"),
        "heading-2 should be demoted to level 3 (###). Output was:\n{md}"
    );
    assert!(
        md.contains("<a id=\"h1_5\"></a>"),
        "Should preserve id h1_5. Output was:\n{md}"
    );
    assert!(
        md.contains("<a id=\"h2_6\"></a>"),
        "Should preserve id h2_6. Output was:\n{md}"
    );
}

#[test]
fn test_convert_html_does_not_demote_headings_without_chapter_title() {
    let html = r#"<section class="preface">
<h1 class="mainHeading" id="h1_1">Welcome</h1>
<h1 class="heading-1" id="h1_2">Learning Spring Boot 4</h1>
</section>"#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("# Welcome"), "Output was:\n{md}");
    assert!(
        md.contains("# Learning Spring Boot 4"),
        "heading-1 should remain level 1 (#) when no chapterTitle is present. Output was:\n{md}"
    );
    assert!(
        md.contains("<a id=\"h1_1\"></a>"),
        "Should preserve id h1_1. Output was:\n{md}"
    );
    assert!(
        md.contains("<a id=\"h1_2\"></a>"),
        "Should preserve id h1_2. Output was:\n{md}"
    );
}

#[test]
fn test_split_list_by_code_block_does_not_desync_following_paragraphs() {
    let css = r#"
        ol.steps { margin-left: 20px; }
        pre.snippet { font-family: "Courier"; }
        p.normal { font-family: "Crimson Pro"; font-size: 1.2em; }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    let html = r#"
        <ol class="steps">
          <li>Step 1
            <pre class="snippet"><code>npm install</code></pre>
          </li>
          <li>Step 2</li>
          <li>Step 3</li>
        </ol>
        <p class="normal">Paragraph 1 text</p>
        <p class="normal">Paragraph 2 text</p>
    "#;

    let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
    let blocks = parse_to_blocks(&md);
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

    // Verify blocks structure: List -> CodeBlock -> List continuation -> Paragraph 1 -> Paragraph 2
    assert!(blocks.len() >= 5);
    assert!(matches!(&blocks[0], Block::List { .. }));
    assert!(matches!(&blocks[1], Block::CodeBlock { .. }));
    assert!(matches!(&blocks[2], Block::List { .. }));
    assert!(matches!(&blocks[3], Block::Paragraph(..)));
    assert!(matches!(&blocks[4], Block::Paragraph(..)));

    // Paragraph 1 and Paragraph 2 MUST preserve p.normal style without desync
    let p1_style = styles.get(&3).expect("Paragraph 1 must have style");
    assert_eq!(p1_style.font_family.as_deref(), Some("Crimson Pro"));
    assert_eq!(p1_style.font_scale, Some(1.2));

    let p2_style = styles.get(&4).expect("Paragraph 2 must have style");
    assert_eq!(p2_style.font_family.as_deref(), Some("Crimson Pro"));
    assert_eq!(p2_style.font_scale, Some(1.2));
}

#[test]
fn test_custom_bullet_list_consumes_matching_p_metas() {
    let css = r#"
        p.normal { font-family: "Crimson Pro"; font-size: 1.1em; }
    "#;
    let stylesheet_map = css::parse_stylesheet(css);
    let html = r#"
        <p class="bullet">♦ Item 1</p>
        <p class="bullet">♦ Item 2</p>
        <p class="bullet">♦ Item 3</p>
        <p class="normal">Follow-up text</p>
    "#;

    let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
    let blocks = parse_to_blocks(&md);
    let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

    assert_eq!(blocks.len(), 2);
    assert!(matches!(&blocks[0], Block::List { .. }));
    assert!(matches!(&blocks[1], Block::Paragraph(..)));

    let p_style = styles.get(&1).expect("Follow-up text must have style");
    assert_eq!(p_style.font_family.as_deref(), Some("Crimson Pro"));
    assert_eq!(p_style.font_scale, Some(1.1));
}
