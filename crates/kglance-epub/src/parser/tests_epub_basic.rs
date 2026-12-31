use kglance_feature_common::parser::html::convert_html_to_markdown;
use kglance_markdown::parser::Block;

use super::*;

use std::fs::File;
use std::io::Write;

#[test]
fn test_parse_epub_with_embedded_image() {
    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join("test_kglance_image.epub");

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);

    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.as_bytes()).unwrap();

    zip.start_file("content.opf", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Test EPUB</dc:title></metadata><manifest><item id="item1" href="page.html" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="item1"/></spine></package>"#.as_bytes()).unwrap();

    zip.start_file("page.html", options).unwrap();
    zip.write_all(r#"<html><body><h1>Chapter 1</h1><p><img src="images/sample.png" alt="Sample"/></p></body></html>"#.as_bytes()).unwrap();

    zip.start_file("images/sample.png", options).unwrap();
    zip.write_all(&[137, 80, 78, 71, 13, 10, 26, 10]).unwrap();

    zip.finish().unwrap();

    let parser = EpubParser;
    let result = parser.parse_epub(&test_epub_path).unwrap();

    let ParsedEpub {
        chapters, images, ..
    } = result;
    assert_eq!(chapters.len(), 1);
    assert!(images.contains_key("images/sample.png"));
    assert!(images.contains_key("sample.png"));
    assert_eq!(
        images.get("sample.png").unwrap(),
        &[137, 80, 78, 71, 13, 10, 26, 10]
    );

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_lazy_spine_parsing_and_on_demand_content() {
    let temp_dir = std::env::temp_dir();
    let test_epub_path = temp_dir.join("test_kglance_lazy.epub");

    let file = File::create(&test_epub_path).unwrap();
    let mut zip = ::zip::ZipWriter::new(file);

    let options = ::zip::write::SimpleFileOptions::default();

    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/content.opf", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Lazy Test</dc:title><meta name="cover" content="cov-img"/></metadata><manifest><item id="cov-img" href="images/cover.png" media-type="image/png"/><item id="item1" href="ch1.xhtml" media-type="application/xhtml+xml"/><item id="item2" href="ch2.xhtml" media-type="application/xhtml+xml"/><item id="img2" href="images/ch2_img.png" media-type="image/png"/><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/></manifest><spine toc="ncx"><itemref idref="item1"/><itemref idref="item2"/></spine></package>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/toc.ncx", options).unwrap();
    zip.write_all(r#"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap><navPoint id="np1"><navLabel><text>First Chapter</text></navLabel><content src="ch1.xhtml"/></navPoint><navPoint id="np2"><navLabel><text>Second Chapter</text></navLabel><content src="ch2.xhtml#part2"/></navPoint></navMap></ncx>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/ch1.xhtml", options).unwrap();
    zip.write_all(
        r#"<html><body><h1>First Chapter</h1><p>Content of first chapter.</p></body></html>"#
            .as_bytes(),
    )
    .unwrap();

    zip.start_file("OEBPS/ch2.xhtml", options).unwrap();
    zip.write_all(r#"<html><body><h1 id="part2">Second Chapter</h1><p><img src="images/ch2_img.png" alt="Ch2"/></p></body></html>"#.as_bytes()).unwrap();

    zip.start_file("OEBPS/images/cover.png", options).unwrap();
    zip.write_all(&[1, 2, 3, 4]).unwrap();

    zip.start_file("OEBPS/images/ch2_img.png", options).unwrap();
    zip.write_all(&[5, 6, 7, 8]).unwrap();

    zip.finish().unwrap();

    let parser = EpubParser;
    let result = parser.parse_epub(&test_epub_path).unwrap();

    let ParsedEpub {
        chapters, images, ..
    } = &result;
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0].0, "First Chapter");
    assert_eq!(chapters[0].3, "ch1.xhtml");
    assert!(!chapters[0].4.is_empty(), "Chapter 0 must be parsed");

    assert_eq!(chapters[1].0, "Second Chapter");
    assert_eq!(chapters[1].3, "ch2.xhtml");
    assert_eq!(chapters[1].2.as_deref(), Some("part2"));
    assert!(
        chapters[1].4.is_empty(),
        "Chapter 1 must be lazy and empty initially"
    );

    // Selective images: cover must be extracted, but ch2_img.png must NOT be extracted
    assert!(images.contains_key("images/cover.png") || images.contains_key("cover.png"));
    assert!(!images.contains_key("images/ch2_img.png") && !images.contains_key("ch2_img.png"));

    // Now test parse_chapter_content on demand for chapter 2
    let file = File::open(&test_epub_path).unwrap();
    let mut archive = ::zip::ZipArchive::new(file).unwrap();
    let ch2_blocks = parse_chapter_content(
        &mut archive,
        "OEBPS/content.opf",
        "ch2.xhtml",
        Some("part2"),
    )
    .unwrap();

    assert!(!ch2_blocks.is_empty());
    let ch2_imgs = extract_images_from_blocks(&ch2_blocks);
    assert_eq!(ch2_imgs, vec!["images/ch2_img.png"]);

    let _ = std::fs::remove_file(test_epub_path);
}

#[test]
fn test_convert_html_table_to_markdown() {
    let html = r#"
        <table>
            <thead>
                <tr><th>Col 1</th><th>Col 2</th></tr>
            </thead>
            <tbody>
                <tr><td>Val 1 | special</td><td>Val 2</td></tr>
                <tr><td>Val 3</td><td>Val 4</td></tr>
            </tbody>
        </table>
    "#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("| Col 1 | Col 2 |"));
    assert!(md.contains("| --- | --- |"));
    assert!(md.contains(r"| Val 1 \| special | Val 2 |"));
    assert!(md.contains("| Val 3 | Val 4 |"));
}

#[test]
fn test_convert_html_table_with_caption_and_p_tags() {
    let html = r#"<table class="Basic-Table">
<caption><p class="TT" id="tab1-2"><span class="Heavy"><span class="SANS_Futura_Std_Heavy_B_11">Table 1-2:</span></span> <span class="SANS_Futura_Std_Book_11">Common Data Types</span></p></caption>
<thead>
<tr>
<th class="TCH" scope="col"><p class="TCH1"><span class="SANS_Futura_Std_Heavy_B_11">Data type</span></p></th>
<th class="TCH" scope="col"><p class="TCH1"><span class="SANS_Futura_Std_Heavy_B_11">Examples</span></p></th>
</tr>
</thead>
<tbody>
<tr>
<td class="TBF"><p class="TB1"><span class="SANS_Futura_Std_Book_11">Integer (int)</span></p></td>
<td class="TBF"><p class="TB1"><span class="SANS_TheSansMonoCd_W5Regular_11">-2</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">-1</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">0</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">1</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">2</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">3</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">4</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">5</span></p></td>
</tr>
<tr>
<td class="TB"><p class="TB1"><span class="SANS_Futura_Std_Book_11">Floating-point number (float)</span></p></td>
<td class="TB"><p class="TB1"><span class="SANS_TheSansMonoCd_W5Regular_11">-1.25</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">-1.0</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">-0.5</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">0.0</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">0.5</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">1.0</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">1.25</span></p></td>
</tr>
<tr>
<td class="TBL"><p class="TB1"><span class="SANS_Futura_Std_Book_11">String (str)</span></p></td>
<td class="TBL"><p class="TB1"><span class="SANS_TheSansMonoCd_W5Regular_11">'a'</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">'aa'</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">'aaa'</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">'Hello!'</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">'11 cats'</span><span class="SANS_Futura_Std_Book_11">,</span> <span class="SANS_TheSansMonoCd_W5Regular_11">'5'</span></p></td>
</tr>
</tbody>
</table>"#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("| Data type | Examples |"));
    assert!(md.contains("| --- | --- |"));
    assert!(md.contains("| Integer (int) | -2, -1, 0, 1, 2, 3, 4, 5 |"));

    let blocks = kglance_markdown::parser::parse_to_blocks(&md);
    let table_block = blocks.iter().find(|b| matches!(b, Block::Table(_)));
    assert!(
        table_block.is_some(),
        "Table must be parsed into Block::Table"
    );
    if let Some(Block::Table(tbl)) = table_block {
        assert_eq!(tbl.headers.len(), 2);
        assert_eq!(tbl.rows.len(), 3);
    }
}

#[test]
fn test_convert_html_table_with_colspan_and_align() {
    let html = r#"
        <table>
            <thead>
                <tr>
                    <th align="left">Col 1</th>
                    <th align="center">Col 2</th>
                    <th align="right">Col 3</th>
                </tr>
            </thead>
            <tbody>
                <tr>
                    <td colspan="2">Span two</td>
                    <td>Col 3 Val</td>
                </tr>
            </tbody>
        </table>
    "#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("| Col 1 | Col 2 | Col 3 |"));
    assert!(md.contains("| --- | :---: | ---: |"));
    assert!(md.contains("| Span two |  | Col 3 Val |"));
}

#[test]
fn test_convert_html_table_with_br_newlines() {
    let html = r#"
        <table>
            <tr><th>Header</th></tr>
            <tr><td>Line 1<br>Line 2</td></tr>
        </table>
    "#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("Line 1<br>Line 2") || md.contains("Line 1<br />Line 2"));
}

#[test]
fn test_convert_html_codeblock_to_markdown() {
    let html = r#"
        <pre><code class="language-rust">fn main() {
    println!("Hello");
}</code></pre>
    "#;
    let md = convert_html_to_markdown(html);
    assert!(md.contains("```rust"));
    assert!(md.contains("fn main() {"));
    assert!(md.contains("    println!(\"Hello\");"));
    assert!(md.contains("}"));
    assert!(md.contains("```"));
}

#[test]
fn test_convert_html_math_to_markdown() {
    let html_tex = r#"
        <math xmlns="http://www.w3.org/1998/Math/MathML" display="block">
            <semantics>
                <mrow><mi>E</mi><mo>=</mo><mi>m</mi><msup><mi>c</mi><mn>2</mn></msup></mrow>
                <annotation encoding="application/x-tex">E = mc^2</annotation>
            </semantics>
        </math>
    "#;
    let md_tex = convert_html_to_markdown(html_tex);
    assert!(md_tex.contains("$$E = mc^2$$"));

    let html_inline =
        r#"<p>Inline formula <span class="math inline">x + y = z</span> in text.</p>"#;
    let md_inline = convert_html_to_markdown(html_inline);
    assert!(md_inline.contains("$x + y = z$"));
}

#[test]
fn test_extract_epub3_navpoints() {
    let nav_html = r#"
        <?xml version="1.0" encoding="UTF-8"?>
        <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
        <body>
            <nav epub:type="toc" id="toc">
                <h1>Table of Contents</h1>
                <ol>
                    <li><a href="chapter1.xhtml">Chapter 1 - Introduction</a></li>
                    <li>
                        <a href="chapter2.xhtml">Chapter 2 - Methods</a>
                        <ol>
                            <li><a href="chapter2.xhtml#sec1">2.1 Sampling</a></li>
                            <li><a href="chapter2.xhtml#sec2">2.2 Analysis</a></li>
                        </ol>
                    </li>
                </ol>
            </nav>
        </body>
        </html>
    "#;
    let navpoints = crate::parser::ncx::extract_epub3_navpoints(nav_html);
    assert_eq!(navpoints.len(), 4);
    assert_eq!(navpoints[0].0, "Chapter 1 - Introduction");
    assert_eq!(navpoints[0].1, 1);
    assert_eq!(navpoints[0].2, "chapter1.xhtml");
    assert_eq!(navpoints[1].0, "Chapter 2 - Methods");
    assert_eq!(navpoints[1].1, 1);
    assert_eq!(navpoints[2].0, "2.1 Sampling");
    assert_eq!(navpoints[2].1, 2);
    assert_eq!(navpoints[2].3.as_deref(), Some("sec1"));
    assert_eq!(navpoints[3].0, "2.2 Analysis");
    assert_eq!(navpoints[3].1, 2);
    assert_eq!(navpoints[3].3.as_deref(), Some("sec2"));
}

#[test]
fn test_extract_epub3_navpoints_with_span_grouping() {
    let nav_html = r#"
        <nav epub:type="toc">
            <ol>
                <li>
                    <span>Part I: Foundations</span>
                    <ol>
                        <li><a href="c1.xhtml">Chapter 1</a></li>
                        <li><a href="c2.xhtml">Chapter 2</a></li>
                    </ol>
                </li>
                <li>
                    <span>Part II: Advanced</span>
                    <ol>
                        <li><a href="c3.xhtml">Chapter 3</a></li>
                    </ol>
                </li>
            </ol>
        </nav>
    "#;
    let navpoints = crate::parser::ncx::extract_epub3_navpoints(nav_html);
    assert_eq!(navpoints.len(), 5);
    // Part I span inherits first child's file
    assert_eq!(navpoints[0].0, "Part I: Foundations");
    assert_eq!(navpoints[0].1, 1);
    assert_eq!(navpoints[0].2, "c1.xhtml");

    assert_eq!(navpoints[1].0, "Chapter 1");
    assert_eq!(navpoints[1].1, 2);
    assert_eq!(navpoints[1].2, "c1.xhtml");

    assert_eq!(navpoints[2].0, "Chapter 2");
    assert_eq!(navpoints[2].1, 2);
    assert_eq!(navpoints[2].2, "c2.xhtml");

    // Part II span inherits c3.xhtml
    assert_eq!(navpoints[3].0, "Part II: Advanced");
    assert_eq!(navpoints[3].1, 1);
    assert_eq!(navpoints[3].2, "c3.xhtml");

    assert_eq!(navpoints[4].0, "Chapter 3");
    assert_eq!(navpoints[4].1, 2);
    assert_eq!(navpoints[4].2, "c3.xhtml");
}

#[test]
fn test_extract_nav_and_cover_href_multi_properties() {
    let opf_xml = r#"
        <package>
            <manifest>
                <item id="item-toc" href="nav.xhtml" properties="landmarks nav" media-type="application/xhtml+xml"/>
                <item id="item-cover" href="cover.jpg" properties="cover-image scripted" media-type="image/jpeg"/>
            </manifest>
        </package>
    "#;
    let nav_href = super::opf::extract_nav_href(opf_xml);
    assert_eq!(nav_href.as_deref(), Some("nav.xhtml"));

    let cover_href = super::opf::extract_cover_image_href(opf_xml);
    assert_eq!(cover_href.as_deref(), Some("cover.jpg"));
}

#[test]
fn test_extract_html_blocks_meta_includes_blockquote_and_aside() {
    let html = r#"
        <html xmlns="http://www.w3.org/1999/xhtml">
        <body>
            <blockquote class="famous-quote">Direct quote without p tag</blockquote>
            <p class="chapter-lead">Lead paragraph following quote</p>
            <aside class="sidebar-note">Sidebar aside note</aside>
            <p class="body-text">Normal body text</p>
        </body>
        </html>
    "#;
    let metas = kglance_feature_common::parser::html::extract_html_blocks_meta(html, None);
    let non_empty: Vec<_> = metas.into_iter().filter(|m| !m.is_empty).collect();
    assert_eq!(non_empty.len(), 4);
    assert_eq!(non_empty[0].tag, "blockquote");
    assert_eq!(non_empty[0].classes, vec!["famous-quote"]);
    assert_eq!(non_empty[1].tag, "p");
    assert_eq!(non_empty[1].classes, vec!["chapter-lead"]);
    assert_eq!(non_empty[2].tag, "aside");
    assert_eq!(non_empty[2].classes, vec!["sidebar-note"]);
    assert_eq!(non_empty[3].tag, "p");
    assert_eq!(non_empty[3].classes, vec!["body-text"]);
}

#[test]
fn test_extract_headings_from_html() {
    let html = r#"
        <html xmlns="http://www.w3.org/1999/xhtml">
        <body>
            <h1 id="intro">1. Giới thiệu</h1>
            <p>Nội dung giới thiệu...</p>
            <h2 id="background">1.1 Bối cảnh</h2>
            <p>Nội dung bối cảnh...</p>
            <h3 id="details">1.1.1 Chi tiết</h3>
            <p>Chi tiết...</p>
            <h2>1.2 Kết luận sơ bộ</h2>
        </body>
        </html>
    "#;
    let headings = super::html::extract_headings_from_html(html);
    assert_eq!(headings.len(), 4);
    assert_eq!(headings[0].title, "1. Giới thiệu");
    assert_eq!(headings[0].level, 1);
    assert_eq!(headings[0].id.as_deref(), Some("intro"));

    assert_eq!(headings[1].title, "1.1 Bối cảnh");
    assert_eq!(headings[1].level, 2);
    assert_eq!(headings[1].id.as_deref(), Some("background"));

    assert_eq!(headings[2].title, "1.1.1 Chi tiết");
    assert_eq!(headings[2].level, 3);
    assert_eq!(headings[2].id.as_deref(), Some("details"));

    assert_eq!(headings[3].title, "1.2 Kết luận sơ bộ");
    assert_eq!(headings[3].level, 2);
    assert_eq!(headings[3].id, None);
}

#[test]
fn test_convert_html_pre_span_highlight_codeblock() {
    let html = r#"
<pre><code><span class="syntax-all syntax-comment"><span class="bookspan">// Secure user authentication with result types
</span></span><span class="syntax-all syntax-keyword"><span class="bookspan">class</span></span> <span class="syntax-all syntax-entity"><span class="bookspan">AuthenticationService</span></span><span class="bookspan"> {
  </span><span class="syntax-all syntax-keyword"><span class="bookspan">async</span></span><span class="bookspan"> authenticateUser(</span><span class="syntax-all syntax-variable"><span class="bookspan">credentials</span></span><span class="syntax-all syntax-keyword"><span class="bookspan">:</span></span> <span class="syntax-all syntax-entity"><span class="bookspan">LoginCredentials</span></span><span class="bookspan">)</span><span class="syntax-all syntax-keyword"><span class="bookspan">:</span></span> <span class="syntax-all syntax-entity"><span class="bookspan">Promise</span></span><span class="bookspan">&lt;</span><span class="syntax-all syntax-entity"><span class="bookspan">Result</span></span><span class="bookspan">&lt;</span><span class="syntax-all syntax-entity"><span class="bookspan">AuthenticatedUser</span></span><span class="bookspan">, </span><span class="syntax-all syntax-entity"><span class="bookspan">AuthenticationError</span></span><span class="bookspan">&gt;&gt; {
    </span><span class="syntax-all syntax-keyword"><span class="bookspan">try</span></span><span class="bookspan"> {
      </span><span class="syntax-all syntax-keyword"><span class="bookspan">const</span></span><span class="bookspan"> validationResult </span><span class="syntax-all syntax-keyword"><span class="bookspan">=</span></span> <span class="syntax-all syntax-constant"><span class="bookspan">this</span></span><span class="bookspan">.</span><span class="syntax-all syntax-entity"><span class="bookspan">validateCredentials</span></span><span class="bookspan">(</span><span class="syntax-all syntax-parameter"><span class="bookspan">credentials</span></span><span class="bookspan">);
    }
  }
}</span></code></pre>
    "#;

    let md = convert_html_to_markdown(html);
    assert!(md.contains("```ts"));
    assert!(md.contains("// Secure user authentication with result types"));
    assert!(md.contains("class AuthenticationService {"));
    assert!(md.contains("async authenticateUser(credentials: LoginCredentials): Promise<Result<AuthenticatedUser, AuthenticationError>> {"));
}
