use kglance_feature_common::parser::html::convert_html_to_markdown;
use kglance_markdown::parser::{Block, flatten_inlines, parse_to_blocks};

use super::*;

#[test]
fn test_convert_html_oreilly_callout_alerts() {
    use kglance_markdown::parser::AlertKind;

    let html = r#"<div data-type="note" epub:type="note"><h6>Note</h6>
<p>Throughout the book, I use the term <em>Node</em> instead of <em>Node.js</em> for brevity.</p>
</div>
<div data-type="tip"><h6>Tip</h6>
<p>I decided to give Node a spin and learn more about it.</p>
</div>
<div data-type="warning" epub:type="warning"><h6>Warning</h6>
<p>Add-ons are not supported with ES module imports.</p>
</div>"#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 3);

    match &blocks[0] {
        Block::Alert { kind, content } => {
            assert_eq!(*kind, AlertKind::Note);
            assert!(format!("{content:?}").contains("Throughout the book, I use the term"));
            assert!(format!("{content:?}").contains("Node"));
        }
        _ => panic!("Expected Alert block for note, got: {:?}", blocks[0]),
    }

    match &blocks[1] {
        Block::Alert { kind, content } => {
            assert_eq!(*kind, AlertKind::Tip);
            assert!(format!("{content:?}").contains("I decided to give Node a spin"));
        }
        _ => panic!("Expected Alert block for tip, got: {:?}", blocks[1]),
    }

    match &blocks[2] {
        Block::Alert { kind, content } => {
            assert_eq!(*kind, AlertKind::Warning);
            assert!(format!("{content:?}").contains("Add-ons are not supported"));
        }
        _ => panic!("Expected Alert block for warning, got: {:?}", blocks[2]),
    }
}

#[test]
fn test_convert_html_oreilly_sidebar() {
    let html = r#"<aside data-type="sidebar" epub:type="sidebar"><div class="sidebar" id="id222">
<h1>Node on Windows</h1>
<p>All the examples are designed for a macOS environment.</p>
</div></aside>"#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);

    match &blocks[0] {
        Block::Quote(sub_blocks) => {
            assert!(!sub_blocks.is_empty());
            assert!(format!("{sub_blocks:?}").contains("Node on Windows"));
            assert!(format!("{sub_blocks:?}").contains("macOS environment"));
        }
        _ => panic!("Expected Quote block for sidebar, got: {:?}", blocks[0]),
    }
}

#[test]
fn test_convert_html_figure_caption() {
    let html = r#"<figure><div id="fig_101" class="figure">
<img src="assets/enjs_0101.png" alt="enjs 0101" width="1728" height="531"/>
<h6><span class="label">Figure 1-1. </span>Node’s REPL mode</h6>
</div></figure>"#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    // Block 0: <a id="fig_101"></a> anchor, Block 1: Image, Block 2: Caption
    assert_eq!(blocks.len(), 3);

    match &blocks[1] {
        Block::Image { path, .. } => {
            assert_eq!(path, "assets/enjs_0101.png");
        }
        _ => panic!("Expected Image block, got: {:?}", blocks[1]),
    }

    match &blocks[2] {
        Block::Paragraph(inlines) => {
            let text = flatten_inlines(inlines);
            assert!(text.contains("Figure 1-1. Node’s REPL mode"));
        }
        _ => panic!(
            "Expected Paragraph block with caption, got: {:?}",
            blocks[2]
        ),
    }
}

#[test]
fn test_convert_html_li_with_newline_and_span() {
    let html = r#"<ul class="stafflist">
    <li>
      <span class="staffrole">Acquisitions Editor:</span> Amanda Quinn
    </li>
    <li>
      <span class="staffrole">Development Editor:</span> Jeff Bleiel
    </li>
    <li>
      <span class="staffrole">Production Editor:</span>
       Gregory Hyman
    </li>
  </ul>"#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);

    match &blocks[0] {
        Block::List { items, ordered, .. } => {
            assert!(!ordered);
            assert_eq!(items.len(), 3);
            let item0_text = flatten_inlines(&items[0].content);
            assert!(
                item0_text.contains("Acquisitions Editor: Amanda Quinn"),
                "Expected item 0 to contain full text without split, got: {item0_text}"
            );
            let item1_text = flatten_inlines(&items[1].content);
            assert!(
                item1_text.contains("Development Editor: Jeff Bleiel"),
                "Expected item 1 to contain full text without split, got: {item1_text}"
            );
            let item2_text = flatten_inlines(&items[2].content);
            assert!(
                item2_text.contains("Production Editor: Gregory Hyman"),
                "Expected item 2 to contain full text without split, got: {item2_text}"
            );
        }
        _ => panic!("Expected List block, got: {:?}", blocks[0]),
    }
}

#[test]
fn test_code_tags_ending_with_consonant_not_corrupted_by_normalize_nfc() {
    let html = r#"<p>The <code>.editor</code> command is one of many REPL commands that you can see by<a data-type="indexterm" id="id458"></a> typing the <code>.help</code> command:</p>"#;

    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("`.editor`"),
        "`.editor` must preserve its closing backtick, got: {md}"
    );
    assert!(
        md.contains("`.help`"),
        "`.help` must preserve its closing backtick, got: {md}"
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            // Check that .editor is parsed as Inline::Code
            let has_editor_code = inlines
                .iter()
                .any(|inline| matches!(inline, kglance_markdown::parser::Inline::Code(c) if c == ".editor"));
            assert!(
                has_editor_code,
                "Expected Inline::Code(\".editor\") in inlines: {inlines:?}"
            );

            let has_help_code = inlines
                .iter()
                .any(|inline| matches!(inline, kglance_markdown::parser::Inline::Code(c) if c == ".help"));
            assert!(
                has_help_code,
                "Expected Inline::Code(\".help\") in inlines: {inlines:?}"
            );
        }
        _ => panic!("Expected Paragraph block, got: {:?}", blocks[0]),
    }
}

#[test]
fn test_code_tags_ending_with_vowel_not_corrupted_into_grave_accent() {
    let html = r#"<p>run it with the <code>node</code> command, <code>file</code>, <code>date</code>, and <code>true</code>.</p>"#;

    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("`node`"),
        "`node` must not be corrupted to `nodè, got: {md}"
    );
    assert!(
        md.contains("`file`"),
        "`file` must not be corrupted to `filè, got: {md}"
    );
    assert!(
        md.contains("`date`"),
        "`date` must not be corrupted to `datè, got: {md}"
    );
    assert!(
        md.contains("`true`"),
        "`true` must not be corrupted to `truè, got: {md}"
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            let has_node_code = inlines.iter().any(
                |inline| matches!(inline, kglance_markdown::parser::Inline::Code(c) if c == "node"),
            );
            assert!(
                has_node_code,
                "Expected Inline::Code(\"node\") in inlines: {inlines:?}"
            );
        }
        _ => panic!("Expected Paragraph block, got: {:?}", blocks[0]),
    }
}

#[test]
fn test_convert_html_definition_list() {
    let html = r#"
<dl>
  <dt>Arrange</dt>
  <dd><p>This section is the setup. It's where we prepare the environment.</p></dd>
  <dt>Act</dt>
  <dd><p>This is where the actual action takes place.</p></dd>
  <dt>Assert</dt>
  <dd><p>This is where we check the result.</p></dd>
</dl>
"#;

    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("- **Arrange**: This section is the setup."),
        "Expected formatted bullet definition, got:\n{md}"
    );
    assert!(
        md.contains("- **Act**: This is where the actual action takes place."),
        "Expected formatted bullet definition, got:\n{md}"
    );
    assert!(
        md.contains("- **Assert**: This is where we check the result."),
        "Expected formatted bullet definition, got:\n{md}"
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1, "Should parse into a single List block");
    match &blocks[0] {
        Block::List { items, ordered, .. } => {
            assert!(!ordered);
            assert_eq!(items.len(), 3);
        }
        _ => panic!("Expected List block, got: {:?}", blocks[0]),
    }
}

#[test]
fn test_convert_html_callout_list_images() {
    let html = r##"
<dl class="calloutlist">
<dt><a class="co" id="callout_CO1-1" href="#co_CO1-1"><img src="assets/1.png" alt="1" width="12" height="12"/></a></dt>
<dd><p>Updates the package lists.</p></dd>
<dt><a class="co" id="callout_CO1-2" href="#co_CO1-2"><img src="assets/2.png" alt="2" width="12" height="12"/></a></dt>
<dd><p>Installs required tools.</p></dd>
</dl>
"##;

    let md = convert_html_to_markdown(html);
    assert!(
        md.contains("[①](#co_CO1-1)**: Updates the package lists."),
        "Expected callout circle symbol ① in bullet list item, got:\n{md}"
    );
    assert!(
        md.contains("[②](#co_CO1-2)**: Installs required tools."),
        "Expected callout circle symbol ② in bullet list item, got:\n{md}"
    );

    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::List { items, .. } => {
            assert_eq!(items.len(), 2);
        }
        _ => panic!("Expected List block, got: {:?}", blocks[0]),
    }
}

#[test]
fn test_epub_find_block_index_image_anchor() {
    let blocks = vec![
        Block::Paragraph(vec![kglance_markdown::parser::Inline::Text(
            "Intro paragraph".to_string(),
        )]),
        Block::Image {
            alt: "Figure 8-1: Node test runner architecture".to_string(),
            path: "images/fig_801.png".to_string(),
            link_url: Some("#fig_801".to_string()),
            width: Some(600),
            height: Some(400),
        },
    ];

    let found = super::find_block_index(&blocks, Some("fig_801"), None);
    assert_eq!(found, Some(1));
}

#[test]
fn test_dialogue_dash_paragraph_not_converted_to_bullet_list() {
    let html = r#"<p class="calibre3">Nhóm dịch: Tiên Huyễn</p>
<p class="calibre3">- Bản đế?</p>
<p class="calibre3">Lý Nhiên và Nhạc Kiếm Ly liếc nhìn nhau, trái tim đột nhiên nhảy dựng..</p>
<p class="calibre3">- Xin hỏi rốt cuộc Ngài là ai?</p>"#;

    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 4, "Expected 4 separate paragraphs, not List");

    match &blocks[1] {
        Block::Paragraph(inlines) => {
            let t = flatten_inlines(inlines);
            assert!(
                t.starts_with("- "),
                "Must preserve dash in dialogue, got: {t}"
            );
        }
        other => panic!("Expected Paragraph for dialogue dash, got: {other:?}"),
    }

    match &blocks[3] {
        Block::Paragraph(inlines) => {
            let t = flatten_inlines(inlines);
            assert!(
                t.starts_with("- "),
                "Must preserve dash in dialogue, got: {t}"
            );
        }
        other => panic!("Expected Paragraph for dialogue dash, got: {other:?}"),
    }
}

#[test]
fn test_pre_with_callout_links() {
    let html = r##"<pre translate="no" data-type="programlisting" data-code-language="js"><code class="kr">const</code><code> </code><code class="nx">saveNewPassword</code><code> </code><code class="o">=</code><code> </code><code class="p">(</code><code class="nx">password</code><code class="p">)</code><code> </code><code class="o">=&gt;</code><code> </code><code class="p">{</code><code>
  </code><code class="nx">mockDB</code><code class="p">.</code><code class="nx">hash</code><code> </code><code class="o">=</code><code> </code><code class="nx">bcrypt</code><code class="p">.</code><code class="nx">hashSync</code><code class="p">(</code><code class="nx">password</code><code class="p">,</code><code> </code><code class="mi">10</code><code class="p">)</code><code class="p">;</code><code> </code><a class="co" id="co_build_a_secure_local_password_manager_CO4-1" href="#callout_build_a_secure_local_password_manager_CO4-1"><img src="assets/1.png" alt="1" width="12" height="12"/></a><code>
  </code><code class="nx">console</code><code class="p">.</code><code class="nx">log</code><code class="p">(</code><code class="s2">&quot;Password has been saved!&quot;</code><code class="p">)</code><code class="p">;</code><code> </code><a class="co" id="co_build_a_secure_local_password_manager_CO4-2" href="#callout_build_a_secure_local_password_manager_CO4-2"><img src="assets/2.png" alt="2" width="12" height="12"/></a><code>
</code><code class="p">}</code><code class="p">;</code></pre>"##;
    let md = convert_html_to_markdown(html);
    assert!(!md.starts_with("<a id="));
    assert!(md.contains("mockDB.hash = bcrypt.hashSync(password, 10);  ①"));
    assert!(md.contains("console.log(\"Password has been saved!\");  ②"));
}

#[test]
fn test_calloutlist_spacing() {
    let html = r##"<dl class="calloutlist">
<dt><a class="co" id="callout_1" href="#co_1"><img src="assets/1.png" alt="1" width="12" height="12"/></a></dt>
<dd><p>This is the name of your project.</p></dd>
<dt><a class="co" id="callout_2" href="#co_2"><img src="assets/2.png" alt="2" width="12" height="12"/></a></dt>
<dd><p><em>index.js</em> is where your application will start.</p></dd>
</dl>"##;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1, "Expected single List block");
    match &blocks[0] {
        Block::List {
            ordered: false,
            items,
            ..
        } => {
            assert_eq!(items.len(), 2);
            let item1 = flatten_inlines(&items[0].content);
            assert!(item1.contains("①"));
            assert!(item1.contains("This is the name of your project."));
            let item2 = flatten_inlines(&items[1].content);
            assert!(item2.contains("②"));
            assert!(item2.contains("index.js"));
            assert!(item2.contains("where your application will start."));
        }
        other => panic!("Expected List block, got: {other:?}"),
    }
}

#[test]
fn test_ol_with_p_conversion() {
    let html = r#"<ol>
<li>
<p>Download the appropriate installer for your Mac.</p>
</li>
<li>
<p>Open the downloaded file and drag the VS Code icon to the <em>Applications</em> folder.</p>
</li>
<li>
<p>Open VS Code from the <em>Applications</em> folder.</p>
</li>
</ol>"#;
    let md = convert_html_to_markdown(html);
    let blocks = parse_to_blocks(&md);
    assert_eq!(blocks.len(), 1, "Expected single ordered List block");
    match &blocks[0] {
        Block::List {
            ordered: true,
            start_number: 1,
            items,
        } => {
            assert_eq!(items.len(), 3);
            assert!(
                flatten_inlines(&items[0].content).contains("Download the appropriate installer")
            );
            assert!(flatten_inlines(&items[1].content).contains("Open the downloaded file"));
            assert!(flatten_inlines(&items[2].content).contains("Open VS Code"));
        }
        other => panic!("Expected List block, got: {other:?}"),
    }
}

#[test]
fn test_resolve_relative_path_leading_slash_preserves_parent() {
    let base = "OEBPS/content.opf";
    let relative = "/images/cover.jpg";
    let resolved = opf::resolve_relative_path(base, relative);
    assert_eq!(resolved, "OEBPS/images/cover.jpg");

    let relative_no_slash = "images/cover.jpg";
    let resolved_no_slash = opf::resolve_relative_path(base, relative_no_slash);
    assert_eq!(resolved_no_slash, "OEBPS/images/cover.jpg");
}

#[test]
fn test_extract_first_paragraph_snippet_skips_non_p_tags() {
    use kglance_feature_common::parser::html::extract_first_paragraph_snippet;

    let html = r#"
        <picture>
            <source srcset="image.webp" type="image/webp">
            <img src="image.jpg" alt="test">
        </picture>
        <pre><code>some code block</code></pre>
        <p>This is the actual first paragraph of the chapter.</p>
    "#;
    let snippet = extract_first_paragraph_snippet(html);
    assert_eq!(
        snippet,
        Some("This is the actual first paragraph of th...".to_string())
    );
}

#[test]
fn test_epub3_navpoints_intra_document_anchor_inheritance() {
    let nav_html = r##"
        <nav epub:type="toc">
            <ol>
                <li><a href="text/part1.xhtml">Part 1</a></li>
                <li><a href="#section1">Section 1 (intra-document)</a></li>
                <li><a href="#section2">Section 2 (intra-document)</a></li>
            </ol>
        </nav>
    "##;
    let navpoints = crate::parser::ncx::extract_epub3_navpoints(nav_html);
    assert_eq!(navpoints.len(), 3);
    assert_eq!(navpoints[0].2, "text/part1.xhtml");
    assert_eq!(navpoints[0].3, None);

    assert_eq!(navpoints[1].2, "text/part1.xhtml");
    assert_eq!(navpoints[1].3.as_deref(), Some("section1"));

    assert_eq!(navpoints[2].2, "text/part1.xhtml");
    assert_eq!(navpoints[2].3.as_deref(), Some("section2"));
}
