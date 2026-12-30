use kglance_feature_common::parser::html::convert_html_to_markdown;
use kglance_markdown::parser::{Block, flatten_inlines, parse_to_blocks};

use super::*;

use std::fs::File;
use std::io::Write;

#[test]
fn test_epub_anchor_find_block_index() {
    let html = r#"
        <html>
        <body>
            <p>Intro paragraph before section</p>
            <h1 id="sec2">Section 2 Title</h1>
            <p>Content of section 2</p>
            <div id="sub_sec">
                <h2>Sub section</h2>
            </div>
        </body>
        </html>
    "#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    // Anchor "sec2" should find the block index of the heading or directly after
    let idx = super::find_block_index(&blocks, Some("sec2"), None);
    assert!(idx.is_some(), "Anchor 'sec2' must be found");
    let target_block = &blocks[idx.unwrap()];
    if let Block::Heading { content, .. } = target_block {
        let text = flatten_inlines(content);
        assert_eq!(text, "Section 2 Title");
    } else {
        panic!("Expected Heading block, got {:?}", target_block);
    }

    // Anchor "sub_sec" inside div should be found
    let sub_idx = super::find_block_index(&blocks, Some("sub_sec"), None);
    assert!(sub_idx.is_some(), "Anchor 'sub_sec' must be found");
}

#[test]
fn test_epub_nested_directory_image_resolution() {
    use crate::parser::load_chapter_content_and_images_from_epub;

    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join(format!("test_nested_img_{}.epub", std::process::id()));

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);
    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();

    zip.start_file("OEBPS/content.opf", options).unwrap();
    zip.write_all(br#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Nested</dc:title></metadata><manifest><item id="ch1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/><item id="fig" href="images/fig1.png" media-type="image/png"/></manifest><spine><itemref idref="ch1"/></spine></package>"#).unwrap();

    // Chapter in OEBPS/text/ch1.xhtml referencing ../images/fig1.png
    zip.start_file("OEBPS/text/ch1.xhtml", options).unwrap();
    zip.write_all(br#"<html><body><h1>Chapter 1</h1><p><img src="../images/fig1.png" alt="Fig 1"/></p></body></html>"#).unwrap();

    let sample_png = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
    zip.start_file("OEBPS/images/fig1.png", options).unwrap();
    zip.write_all(&sample_png).unwrap();

    zip.finish().unwrap();

    let loaded = load_chapter_content_and_images_from_epub(&test_epub_path, "text/ch1.xhtml", None);
    assert!(
        loaded.is_ok(),
        "Chapter and images should load successfully"
    );
    let (blocks, images, _) = loaded.unwrap();
    assert!(!blocks.is_empty());
    assert!(
        images.contains_key("OEBPS/images/fig1.png")
            || images.contains_key("../images/fig1.png")
            || images.contains_key("fig1.png"),
        "Nested relative image ../images/fig1.png must be correctly extracted into images"
    );

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_epub_sbo_rt_content_not_displayed() {
    use crate::parser::html::convert_html_to_markdown;
    use kglance_markdown::parser::{
        flatten_inlines_visual, is_standalone_anchor_block, parse_to_blocks, strip_anchor_tags,
    };

    let html = r#"
        <html xmlns="http://www.w3.org/1999/xhtml">
        <body>
            <a id="sbo-rt-content"></a>
            <h1>Chapter 1: Getting Started</h1>
            <p><a id="sec1"></a>Here is the first paragraph with some details.</p>
        </body>
        </html>
    "#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    assert!(!blocks.is_empty());
    // Block 0 corresponds to the standalone anchor <a id="sbo-rt-content"></a>
    assert!(
        is_standalone_anchor_block(&blocks[0]),
        "The sbo-rt-content block should be identified as a standalone anchor block"
    );

    // Flattening visual representation should not contain the raw anchor tag
    for block in &blocks {
        if let Block::Heading { content, .. } | Block::Paragraph(content) = block {
            let visual = flatten_inlines_visual(content);
            assert!(
                !visual.contains("<a id="),
                "Visual representation must not contain raw <a id= tags, found: {visual}"
            );
            assert!(
                !visual.contains("</a>"),
                "Visual representation must not contain raw </a> tags, found: {visual}"
            );
        }
    }

    assert_eq!(strip_anchor_tags(r#"<a id="sbo-rt-content"></a>"#), "");
    assert_eq!(strip_anchor_tags(r#"<a id="sbo-rt-content"/>"#), "");
    assert_eq!(
        strip_anchor_tags(r#"<a id="sbo-rt-content"></a>Hello"#),
        "Hello"
    );
}

#[test]
fn test_epub_various_anchor_formats() {
    let html = r#"
        <html>
        <body>
            <h1>Chapter Title</h1>
            <p>Intro text</p>
            <p><a id="empty_a"/>Empty anchor before paragraph</p>
            <h2><span id="span_id">Section with Span ID</span></h2>
            <p>Span section body</p>
            <h3 xml:id="xml_heading">Heading with xml:id</h3>
            <p>XML body</p>
            <div id="encoded space">
                <h4>Section with Space</h4>
            </div>
        </body>
        </html>
    "#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    // 1. Empty tag anchor <a id="empty_a"/>
    let idx1 = super::find_block_index(&blocks, Some("empty_a"), None);
    assert!(
        idx1.is_some(),
        "Self-closing <a id='empty_a'/> must be found"
    );

    // 2. <span id="span_id"> inside heading
    let idx2 = super::find_block_index(&blocks, Some("span_id"), None);
    assert!(idx2.is_some(), "<span id='span_id'> must be found");

    // 3. xml:id attribute
    let idx3 = super::find_block_index(&blocks, Some("xml_heading"), None);
    assert!(idx3.is_some(), "xml:id='xml_heading' must be found");

    // 4. URL-encoded anchor matching
    let idx4 = super::find_block_index(&blocks, Some("encoded%20space"), None);
    assert!(
        idx4.is_some(),
        "URL-encoded anchor 'encoded%20space' must match 'encoded space'"
    );
}

#[test]
fn test_epub_toc_heading_resolution() {
    let html = r#"
        <!DOCTYPE html>
        <html>
        <body>
            <p>Introductory remarks before chapter.</p>
            <h1>Chapter 1: The Beginning</h1>
            <p>Body paragraph 1.</p>
            <h2 id="sec1-1">1.1&nbsp;First Steps</h2>
            <p>Section 1 body.</p>
            <h2 id="sec1-2">1.2 Second Steps</h2>
            <p>Section 2 body.</p>
            <h3>1.2.1 Deep Details</h3>
            <p>Deep details body.</p>
        </body>
        </html>
    "#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    // 1. With anchor: id="sec1-1"
    let idx_1_1 = super::find_block_index(&blocks, Some("sec1-1"), Some("1.1 First Steps"));
    assert!(idx_1_1.is_some(), "Anchor 'sec1-1' must be resolved");

    // 2. Without anchor, matching title with non-breaking space &nbsp;
    let idx_nbsp = super::find_block_index(&blocks, None, Some("1.1\u{a0}First Steps"));
    assert_eq!(
        idx_nbsp, idx_1_1,
        "Non-breaking space title must resolve to the same heading"
    );

    // 3. Sub-heading without anchor, matching by title
    let idx_deep = super::find_block_index(&blocks, None, Some("1.2.1 Deep Details"));
    assert!(idx_deep.is_some(), "Deep Details must be resolved by title");
    assert!(
        idx_deep.unwrap() > idx_1_1.unwrap(),
        "Sub-heading must be further down in blocks"
    );
}

#[test]
fn test_epub_img_tag_with_dimensions_and_remote_url() {
    use kglance_markdown::parser::parse_to_blocks;

    let html = r#"
        <html xmlns="http://www.w3.org/1999/xhtml">
        <body>
            <p>Kanji illustration:</p>
            <img src="https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/6e29.gif" width="90" alt="温" />
            <p>Another image:</p>
            <img src="images/fig1.png" style="width: 150px; height: 100px" alt="Figure 1" />
        </body>
        </html>
    "#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);

    let img_blocks: Vec<&Block> = blocks
        .iter()
        .filter(|b| matches!(b, Block::Image { .. }))
        .collect();

    assert_eq!(img_blocks.len(), 2);

    match img_blocks[0] {
        Block::Image {
            alt,
            path,
            width,
            height,
            ..
        } => {
            assert_eq!(alt, "温");
            assert_eq!(
                path,
                "https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/6e29.gif"
            );
            assert_eq!(*width, Some(90));
            assert_eq!(*height, None);
        }
        _ => panic!("Expected Block::Image"),
    }

    match img_blocks[1] {
        Block::Image {
            alt,
            path,
            width,
            height,
            ..
        } => {
            assert_eq!(alt, "Figure 1");
            assert_eq!(path, "images/fig1.png");
            assert_eq!(*width, Some(150));
            assert_eq!(*height, Some(100));
        }
        _ => panic!("Expected Block::Image"),
    }
}

#[test]
fn test_epub_parser_preamble_spine_items_before_ncx() {
    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join(format!(
        "test_preamble_{}.epub",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));

    let file = std::fs::File::create(&test_epub_path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();

    zip.start_file("mimetype", options).unwrap();
    zip.write_all(b"application/epub+zip").unwrap();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(
        br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#,
    )
    .unwrap();

    zip.start_file("OEBPS/content.opf", options).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="utf-8"?>
<package version="2.0" unique-identifier="BookId" xmlns="http://www.idpf.org/2007/opf">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Preamble Test Book</dc:title>
  </metadata>
  <manifest>
    <item id="cover" href="cover.xhtml" media-type="application/xhtml+xml"/>
    <item id="quotes" href="quotes.xhtml" media-type="application/xhtml+xml"/>
    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="cover"/>
    <itemref idref="quotes"/>
    <itemref idref="ch1"/>
  </spine>
</package>"#,
    )
    .unwrap();

    zip.start_file("OEBPS/toc.ncx", options).unwrap();
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <navMap>
    <navPoint id="nav1" playOrder="1">
      <navLabel><text>Chương 1</text></navLabel>
      <content src="ch1.xhtml"/>
    </navPoint>
  </navMap>
</ncx>"#
            .as_bytes(),
    )
    .unwrap();

    zip.start_file("OEBPS/cover.xhtml", options).unwrap();
    zip.write_all(
        "<html><head><title>Cover</title></head><body><h1>Bia sach</h1></body></html>".as_bytes(),
    )
    .unwrap();

    zip.start_file("OEBPS/quotes.xhtml", options).unwrap();
    zip.write_all(
        "<html><head><title>Danh ngon</title></head><body><p>Thoi gian la vang.</p></body></html>"
            .as_bytes(),
    )
    .unwrap();

    zip.start_file("OEBPS/ch1.xhtml", options).unwrap();
    zip.write_all(
        "<html><head><title>Chương 1</title></head><body><h1>Chương 1</h1><p>Noi dung chinh.</p></body></html>"
            .as_bytes(),
    )
    .unwrap();

    zip.finish().unwrap();

    let parser = EpubParser;
    let res = parser.parse_epub(&test_epub_path).unwrap();

    let ParsedEpub { chapters, .. } = res;
    assert_eq!(
        chapters.len(),
        3,
        "Phải có 3 chapters: cover, quotes, và ch1"
    );
    assert_eq!(chapters[0].0, "Bia sach");
    assert_eq!(chapters[0].3, "cover.xhtml");
    assert!(
        !chapters[0].4.is_empty(),
        "Chapter 0 ban đầu phải được nạp blocks"
    );

    assert_eq!(chapters[1].0, "Danh ngon");
    assert_eq!(chapters[1].3, "quotes.xhtml");

    assert_eq!(chapters[2].0, "Chương 1");
    assert_eq!(chapters[2].3, "ch1.xhtml");

    let _ = std::fs::remove_file(test_epub_path);
}
