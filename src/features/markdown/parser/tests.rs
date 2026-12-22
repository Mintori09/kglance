use super::*;
use std::io::Write;

fn text(s: &str) -> Inline {
    Inline::Text(s.to_string())
}

fn code(s: &str) -> Inline {
    Inline::Code(s.to_string())
}

#[test]
fn parses_basic_markdown() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    write!(tmp, "# Hello\n\nThis is **bold** and `code`").unwrap();
    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();
    match result {
        ParsedContent::Markdown {
            content, images, ..
        } => {
            assert!(content.contains("Hello"));
            assert!(images.is_empty());
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn test_inline_math_in_spans() {
    let inlines = vec![
        text("Result: "),
        Inline::InlineMath("\\Rightarrow".to_string()),
        text(" done"),
    ];
    let flat = flatten_inlines_visual(&inlines);
    assert_eq!(flat, "Result: ⇒ done");
}

#[test]
fn parses_inline_bold_and_code_in_paragraph() {
    let blocks = parse_to_blocks("This is **bold** and `code`");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert_eq!(inlines.len(), 4);
            assert!(matches!(inlines[0], Inline::Text(_)));
            assert!(matches!(inlines[1], Inline::Bold(_)));
            assert!(matches!(inlines[2], Inline::Text(_)));
            assert!(matches!(inlines[3], Inline::Code(_)));
        }
        _ => panic!("expected Paragraph"),
    }
}

#[test]
fn parses_inline_italic_and_link() {
    let blocks = parse_to_blocks("*italic* and [link](https://example.com)");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(matches!(inlines[0], Inline::Italic(_)));
            match &inlines[2] {
                Inline::Link { text, url } => {
                    assert_eq!(url, "https://example.com");
                    assert_eq!(flatten_inlines(text), "link");
                }
                _ => panic!("expected Link"),
            }
        }
        _ => panic!("expected Paragraph"),
    }
}

#[test]
fn parses_strikethrough() {
    let blocks = parse_to_blocks("~~struck~~");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(matches!(inlines[0], Inline::Strikethrough(_)));
            assert_eq!(flatten_inlines_plain(&inlines[0..1]), "struck");
            assert_eq!(flatten_inlines(&inlines[0..1]), "~~struck~~");
        }
        _ => panic!("expected Paragraph"),
    }
}

#[test]
fn flatten_inlines_visual_matches_rendered_text() {
    let blocks = parse_to_blocks("**đậm** chữ `code` [link](https://example.com)");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert_eq!(flatten_inlines_visual(inlines), "đậm chữ code link");
        }
        _ => panic!("expected Paragraph"),
    }
}

#[test]
fn parses_image_block_from_markdown() {
    let blocks = parse_to_blocks("![alt text](path/to/image.png)");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image {
            alt,
            path,
            link_url,
            width,
            height,
        } => {
            assert_eq!(alt, "alt text");
            assert_eq!(path, "path/to/image.png");
            assert_eq!(*link_url, None);
            assert_eq!(*width, None);
            assert_eq!(*height, None);
        }
        _ => panic!("expected Block::Image, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_image_with_remote_url() {
    let blocks = parse_to_blocks("![remote](https://example.com/image.png)");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image {
            alt,
            path,
            link_url,
            width,
            height,
        } => {
            assert_eq!(alt, "remote");
            assert_eq!(path, "https://example.com/image.png");
            assert_eq!(*link_url, None);
            assert_eq!(*width, None);
            assert_eq!(*height, None);
        }
        _ => panic!("expected Block::Image, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_image_wrapped_in_link() {
    let md = "[![](https://substackcdn.com/image/fetch/$s_!Iv61!,w_1456,c_limit,f_auto,q_auto:good,fl_progressive:steep/https%3A%2F%2Fsubstack-post-media.s3.amazonaws.com%2Fpublic%2Fimages%2Fd4156dcc-b807-40e7-bb9f-772755365378_3024x3024.jpeg)](https://substackcdn.com/image/fetch/%24s_%21Iv61%21%2Cf_auto%2Cq_auto%3Agood%2Cfl_progressive%3Asteep/https%3A//substack-post-media.s3.amazonaws.com/public/images/d4156dcc-b807-40e7-bb9f-772755365378_3024x3024.jpeg)";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image {
            alt,
            path,
            link_url,
            ..
        } => {
            assert_eq!(alt, "");
            assert!(path.contains("d4156dcc-b807-40e7-bb9f-772755365378"));
            assert!(link_url.is_some());
            assert!(
                link_url
                    .as_ref()
                    .unwrap()
                    .contains("d4156dcc-b807-40e7-bb9f-772755365378")
            );
        }
        _ => panic!("expected Block::Image, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_html_image_with_width_and_alt() {
    let md = r#"<img src="https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/6e29.gif" width="90" alt="温" />"#;
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image {
            alt,
            path,
            link_url,
            width,
            height,
        } => {
            assert_eq!(alt, "温");
            assert_eq!(
                path,
                "https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/6e29.gif"
            );
            assert_eq!(*link_url, None);
            assert_eq!(*width, Some(90));
            assert_eq!(*height, None);
        }
        _ => panic!("expected Block::Image, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_html_image_with_dimensions_and_units() {
    let md = r#"<img src="diagram.png" width="120px" height="80px" alt="Diagram" />"#;
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image {
            alt,
            path,
            link_url,
            width,
            height,
        } => {
            assert_eq!(alt, "Diagram");
            assert_eq!(path, "diagram.png");
            assert_eq!(*link_url, None);
            assert_eq!(*width, Some(120));
            assert_eq!(*height, Some(80));
        }
        _ => panic!("expected Block::Image, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_html_image_with_style_attribute() {
    let md = r#"<img src="styled.png" style="width: 250px; height: 150px" alt="Styled" />"#;
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image {
            alt,
            path,
            width,
            height,
            ..
        } => {
            assert_eq!(alt, "Styled");
            assert_eq!(path, "styled.png");
            assert_eq!(*width, Some(250));
            assert_eq!(*height, Some(150));
        }
        _ => panic!("expected Block::Image, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_inline_html_image_in_paragraph() {
    let md = "Prefix text <img src=\"https://example.com/icon.gif\" width=\"32\" alt=\"icon\" /> Suffix text";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::InlineFlow { items, .. } => {
            assert_eq!(items.len(), 3);
            assert!(matches!(&items[0], FlowItem::Text(_)));
            match &items[1] {
                FlowItem::Image(img) => {
                    assert_eq!(img.alt, "icon");
                    assert_eq!(img.path, "https://example.com/icon.gif");
                    assert_eq!(img.width, Some(32));
                    assert_eq!(img.height, None);
                }
                _ => panic!("expected FlowItem::Image, got {:?}", items[1]),
            }
            assert!(matches!(&items[2], FlowItem::Text(_)));
        }
        _ => panic!("expected Block::InlineFlow, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_obsidian_japanese_vocabulary_file_images() {
    let content = r#"# Kanji Vocab List

- **飾る (かざる)**:
  <img src="https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/98fe.gif" width="90" alt="飾" />
  To decorate, ornament.

- **遊ぶ (あそぶ)**:
  <img src="https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/904a.gif" width="90" alt="遊" />
  To play, enjoy.

- **書く (かく)**:
  ![kanji](https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/66f8.gif)
  To write.
"#;
    let blocks = parse_to_blocks(content);
    let images = collect_all_image_paths(&blocks);
    assert_eq!(images.len(), 3, "Must find all 3 stroke order images");
    assert!(images.iter().any(|img| img.contains("98fe.gif")));
    assert!(images.iter().any(|img| img.contains("904a.gif")));
    assert!(images.iter().any(|img| img.contains("66f8.gif")));
}

#[test]
fn parses_obsidian_wikilink_image_embeds() {
    let content = r#"# Obsidian Note

![[single_image.png]]

![[sized_image.png|500]]

![[rect_image.jpg|600x400]]

Some text with inline ![[inline.png|Alt text]] and a note link [[My Other Note|Click Here]].
"#;
    let blocks = parse_to_blocks(content);

    // Block 0: Heading
    assert!(matches!(&blocks[0], Block::Heading { .. }));

    // Block 1: Standalone image
    match &blocks[1] {
        Block::Image {
            alt,
            path,
            width,
            height,
            ..
        } => {
            assert_eq!(alt, "single_image.png");
            assert_eq!(path, "single_image.png");
            assert_eq!(*width, None);
            assert_eq!(*height, None);
        }
        _ => panic!(
            "expected Block::Image for single_image, got {:?}",
            blocks[1]
        ),
    }

    // Block 2: Sized image
    match &blocks[2] {
        Block::Image {
            alt,
            path,
            width,
            height,
            ..
        } => {
            assert_eq!(alt, "sized_image.png");
            assert_eq!(path, "sized_image.png");
            assert_eq!(*width, Some(500));
            assert_eq!(*height, None);
        }
        _ => panic!("expected Block::Image for sized_image, got {:?}", blocks[2]),
    }

    // Block 3: Dimensions width x height
    match &blocks[3] {
        Block::Image {
            alt,
            path,
            width,
            height,
            ..
        } => {
            assert_eq!(alt, "rect_image.jpg");
            assert_eq!(path, "rect_image.jpg");
            assert_eq!(*width, Some(600));
            assert_eq!(*height, Some(400));
        }
        _ => panic!("expected Block::Image for rect_image, got {:?}", blocks[3]),
    }

    // Block 4: Mixed paragraph with inline image and internal link
    match &blocks[4] {
        Block::InlineFlow { items, .. } => {
            assert!(
                items
                    .iter()
                    .any(|i| matches!(i, FlowItem::Image(img) if img.alt == "Alt text"))
            );
            assert!(items.iter().any(|i| matches!(i, FlowItem::Text(inlines) if inlines.iter().any(|inl| matches!(inl, Inline::Link { url, text } if url == "My Other Note" && text == &[Inline::Text("Click Here".into())])))));
        }
        _ => panic!(
            "expected Block::InlineFlow for mixed line, got {:?}",
            blocks[4]
        ),
    }
}

#[test]
fn test_markdown_parser_resolves_obsidian_vault_images() {
    let temp_dir = tempfile::tempdir().unwrap();
    let vault_root = temp_dir.path().join("ObsidianVault");
    std::fs::create_dir_all(vault_root.join(".obsidian")).unwrap();
    std::fs::create_dir_all(vault_root.join("notes/deep")).unwrap();
    std::fs::create_dir_all(vault_root.join("_image/archive")).unwrap();

    let img_path = vault_root.join("_image/archive/sample.png");
    std::fs::File::create(&img_path)
        .unwrap()
        .write_all(b"fake-image")
        .unwrap();

    let note_path = vault_root.join("notes/deep/my_note.md");
    let content = "# Note\n\n![[sample.png]]\n\n![standard](_image/archive/sample.png)\n";
    std::fs::File::create(&note_path)
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();

    let parser = MarkdownParser::new();
    let parsed = parser.parse(&note_path).unwrap();

    match parsed {
        ParsedContent::Markdown { images, blocks, .. } => {
            assert_eq!(images.len(), 2);
            assert_eq!(images[0].path, img_path.to_string_lossy());
            assert_eq!(images[1].path, img_path.to_string_lossy());
            assert_eq!(blocks.len(), 3);
            assert!(
                matches!(&blocks[1], Block::Image { path, .. } if path == &img_path.to_string_lossy())
            );
            assert!(
                matches!(&blocks[2], Block::Image { path, .. } if path == &img_path.to_string_lossy())
            );
        }
        _ => panic!("Expected ParsedContent::Markdown"),
    }
}

#[test]
fn extracts_math_formulas_from_blocks() {
    let md = r#"
# Heading

Some text with inline formula $x + y = z$.

$$
E = mc^2
$$

> Quote with formula:
> $$
> a^2 + b^2 = c^2
> $$

- List item
  $$
  \int_0^\infty e^{-x} dx = 1
  $$
"#;
    let blocks = parse_to_blocks(md);
    let formulas = super::types::collect_all_math_formulas(&blocks);
    assert_eq!(formulas.len(), 3);
    assert!(formulas.iter().any(|f| f.contains("E = mc^2")));
    assert!(formulas.iter().any(|f| f.contains("a^2 + b^2 = c^2")));
    assert!(formulas.iter().any(|f| f.contains(r"\int_0^\infty")));
}

#[test]
fn parses_list_item_with_html_image() {
    let md = "- **Thứ tự nét viết**:\n  <img src=\"https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/98fe.gif\" width=\"90\" alt=\"飾\" />\n";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::List { items, .. } => {
            assert_eq!(items.len(), 1);
            let item = &items[0];
            assert_eq!(item.sub_blocks.len(), 1);
            match &item.sub_blocks[0] {
                Block::InlineFlow {
                    items: flow_items,
                    align_center,
                } => {
                    assert!(!align_center);
                    assert_eq!(flow_items.len(), 2);
                    assert!(matches!(&flow_items[0], FlowItem::Text(_)));
                    match &flow_items[1] {
                        FlowItem::Image(img) => {
                            assert_eq!(img.alt, "飾");
                            assert_eq!(
                                img.path,
                                "https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/98fe.gif"
                            );
                            assert_eq!(img.width, Some(90));
                            assert_eq!(img.height, None);
                        }
                        other => panic!("expected FlowItem::Image, got {:?}", other),
                    }
                }
                _ => panic!(
                    "expected Block::InlineFlow in sub_blocks, got {:?}",
                    item.sub_blocks[0]
                ),
            }
        }
        _ => panic!("expected Block::List, got {:?}", blocks[0]),
    }

    let all_images = collect_all_image_paths(&blocks);
    assert_eq!(
        all_images,
        vec!["https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/98fe.gif".to_string()]
    );
}

#[test]
fn parses_list_item_with_multiple_html_images() {
    let md = "- **Thứ tự nét viết**:\n  <img src=\"https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/975e.gif\" width=\"90\" alt=\"非\" /> <img src=\"https://cdn.jsdelivr.net/gh/mistval/kanji_images@master/gifs/5e38.gif\" width=\"90\" alt=\"常\" />\n";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::List { items, .. } => {
            assert_eq!(items.len(), 1);
            let item = &items[0];
            assert_eq!(item.sub_blocks.len(), 1);
            match &item.sub_blocks[0] {
                Block::InlineFlow {
                    items: flow_items,
                    align_center,
                } => {
                    assert!(!align_center);
                    assert_eq!(flow_items.len(), 3);
                    assert!(matches!(&flow_items[0], FlowItem::Text(_)));
                    match &flow_items[1] {
                        FlowItem::Image(img) => {
                            assert_eq!(img.alt, "非");
                            assert_eq!(img.width, Some(90));
                        }
                        other => panic!("expected FlowItem::Image, got {:?}", other),
                    }
                    match &flow_items[2] {
                        FlowItem::Image(img) => {
                            assert_eq!(img.alt, "常");
                            assert_eq!(img.width, Some(90));
                        }
                        other => panic!("expected FlowItem::Image, got {:?}", other),
                    }
                }
                other => panic!("expected Block::InlineFlow, got {:?}", other),
            }
        }
        _ => panic!("expected Block::List, got {:?}", blocks[0]),
    }
}

#[test]
fn parses_p_align_center_side_by_side_images_with_percent_width() {
    let md = r#"<p align="center"><img src="a.png" width="49%" alt="A" /><img src="b.png" width="49%" alt="B" /></p>"#;
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::InlineFlow {
            items,
            align_center,
        } => {
            assert!(*align_center);
            assert_eq!(items.len(), 2);
            match &items[0] {
                FlowItem::Image(img) => {
                    assert_eq!(img.alt, "A");
                    assert_eq!(img.width_percent, Some(49.0));
                    assert_eq!(img.width, None);
                }
                other => panic!("expected FlowItem::Image, got {:?}", other),
            }
            match &items[1] {
                FlowItem::Image(img) => {
                    assert_eq!(img.alt, "B");
                    assert_eq!(img.width_percent, Some(49.0));
                    assert_eq!(img.width, None);
                }
                other => panic!("expected FlowItem::Image, got {:?}", other),
            }
        }
        other => panic!("expected Block::InlineFlow, got {:?}", other),
    }
}

#[test]
fn parses_p_align_center_mixed_images_and_text_into_inline_flow() {
    let md = r#"<p align="center"><img src="a.png" width="49%" /> vs <img src="b.png" width="49%" /></p>"#;
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::InlineFlow {
            items,
            align_center,
        } => {
            assert!(*align_center);
            assert_eq!(items.len(), 3);
            assert!(matches!(&items[0], FlowItem::Image(img) if img.width_percent == Some(49.0)));
            assert!(matches!(&items[1], FlowItem::Text(inlines) if inlines.len() == 1));
            assert!(matches!(&items[2], FlowItem::Image(img) if img.width_percent == Some(49.0)));
        }
        other => panic!("expected Block::InlineFlow, got {:?}", other),
    }
}

#[test]
fn parses_inline_images_with_text_into_inline_flow() {
    let md = "![a](a.png) text ![b](b.png)";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::InlineFlow {
            items,
            align_center,
        } => {
            assert!(!*align_center);
            assert_eq!(items.len(), 3);
            assert!(matches!(&items[0], FlowItem::Image(img) if img.alt == "a"));
            assert!(matches!(&items[1], FlowItem::Text(inlines) if !inlines.is_empty()));
            assert!(matches!(&items[2], FlowItem::Image(img) if img.alt == "b"));
        }
        other => panic!("expected Block::InlineFlow, got {:?}", other),
    }
}

#[test]
fn parses_code_block() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    write!(tmp, "```rust\nfn main() {{}}\n```").unwrap();
    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();
    match result {
        ParsedContent::Markdown { content, .. } => {
            assert!(content.contains("rust"));
            assert!(content.contains("fn main"));
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn parses_indented_code_block() {
    let md = "- **Bản tin:**\n\n  ```json\n  {\n    \"device_id\": \"string\"\n  }\n  ```";
    let blocks = parse_to_blocks(md);
    assert!(!blocks.is_empty());

    let direct_code_md = "```json\n{\n  \"device_id\": \"string\"\n}\n```";
    let direct_blocks = parse_to_blocks(direct_code_md);
    assert_eq!(direct_blocks.len(), 1);
    match &direct_blocks[0] {
        Block::CodeBlock { lang, code, .. } => {
            assert_eq!(lang.as_deref(), Some("json"));
            assert!(code.contains("\"device_id\": \"string\""));
        }
        _ => panic!("expected CodeBlock"),
    }
}

#[test]
fn extracts_images() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    write!(tmp, "![alt](image.png)").unwrap();
    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();
    match result {
        ParsedContent::Markdown { images, .. } => {
            assert_eq!(images.len(), 1);
            assert_eq!(images[0].alt_text, "alt");
            assert!(images[0].path.ends_with("image.png"));
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn supports_extension() {
    let parser = MarkdownParser::new();
    assert!(parser.is_supported(Path::new("test.md")));
    assert!(parser.is_supported(Path::new("test.markdown")));
    assert!(!parser.is_supported(Path::new("test.txt")));
}

#[test]
fn returns_error_for_nonexistent_file() {
    let parser = MarkdownParser::new();
    let result = parser.parse(Path::new("/nonexistent/file.md"));
    assert!(result.is_err());
}

#[test]
fn parses_large_markdown_file_over_3000_lines() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();

    let mut large_content = String::new();
    for i in 1..=3500 {
        if i % 100 == 0 {
            large_content.push_str(&format!("## Heading Level 2 at line {i}\n\n"));
        } else {
            large_content.push_str(
                "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor.\n",
            );
        }
    }

    write!(tmp, "{large_content}").unwrap();

    let parser = MarkdownParser::new();
    let start_time = std::time::Instant::now();
    let result = parser.parse(tmp.path()).unwrap();
    let duration = start_time.elapsed();

    match result {
        ParsedContent::Markdown {
            content, images, ..
        } => {
            assert!(content.contains("Heading Level 2 at line 3500"));
            assert_eq!(content.lines().count(), large_content.lines().count());
            assert!(images.is_empty());
            assert!(
                duration.as_millis() < 200,
                "Parsing took too long: {:?}",
                duration
            );
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn extracts_multiple_images_from_large_file() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    let parent_dir = tmp.path().parent().unwrap().to_path_buf();

    let mut large_content = String::new();
    large_content.push_str("![First Image](assets/img_first.png)\n");

    for i in 2..3100 {
        if i == 1500 {
            large_content.push_str("\n![Middle Image](assets/img_middle.jpg)\n\n");
        } else {
            large_content.push_str(
                "Testing parser stability with a massive volume of plain text structures.\n",
            );
        }
    }
    large_content.push_str("\n![Last Image](/absolute/path/img_last.svg)\n");

    write!(tmp, "{large_content}").unwrap();

    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();

    match result {
        ParsedContent::Markdown { images, .. } => {
            assert_eq!(images.len(), 3);
            assert_eq!(images[0].alt_text, "First Image");
            let expected_first_path = parent_dir
                .join("assets/img_first.png")
                .to_string_lossy()
                .to_string();
            assert_eq!(images[0].path, expected_first_path);

            assert_eq!(images[1].alt_text, "Middle Image");
            let expected_mid_path = parent_dir
                .join("assets/img_middle.jpg")
                .to_string_lossy()
                .to_string();
            assert_eq!(images[1].path, expected_mid_path);

            assert_eq!(images[2].alt_text, "Last Image");
            assert_eq!(images[2].path, "/absolute/path/img_last.svg");
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn handles_images_inside_code_blocks_in_large_file() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    let mut large_content = String::new();

    large_content.push_str("![Valid Image](valid.png)\n");
    for i in 2..3200 {
        if i == 1600 {
            large_content.push_str(
                "\n```markdown\nThis is a code block sample: ![Fake Image](fake.png)\n```\n\n",
            );
        } else {
            large_content.push_str("Standard text row filler.\n");
        }
    }

    write!(tmp, "{large_content}").unwrap();

    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();

    match result {
        ParsedContent::Markdown { images, .. } => {
            assert_eq!(images.len(), 1);
            assert_eq!(images[0].alt_text, "Valid Image");
            assert!(images[0].path.ends_with("valid.png"));
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn test_parse_heading_paragraph_to_blocks() {
    let md = "# Hello\n\nSome text";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 2);
    assert!(matches!(blocks[0], Block::Heading { level: 1, .. }));
    assert!(matches!(blocks[1], Block::Paragraph(_)));
}

#[test]
fn test_parse_code_block_to_blocks() {
    let md = "```rust\nfn main() {}\n```";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::CodeBlock { lang, code, .. } => {
            assert_eq!(lang.as_deref(), Some("rust"));
            assert!(code.contains("fn main"));
        }
        _ => panic!("expected CodeBlock block"),
    }
}

#[test]
fn test_parse_table() {
    let md = "| Left | Center | Right |\n|:---|:---:|---:|\n| C1 | C2 | C3 |";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Table(tbl) => {
            assert_eq!(tbl.headers.len(), 3);
            assert_eq!(flatten_inlines(&tbl.headers[0].content), "Left");
            assert_eq!(flatten_inlines(&tbl.headers[1].content), "Center");
            assert_eq!(flatten_inlines(&tbl.headers[2].content), "Right");
            assert_eq!(tbl.rows.len(), 1);
            assert_eq!(flatten_inlines(&tbl.rows[0][0].content), "C1");
            assert_eq!(flatten_inlines(&tbl.rows[0][1].content), "C2");
            assert_eq!(flatten_inlines(&tbl.rows[0][2].content), "C3");
            assert_eq!(tbl.alignments.len(), 3);
            assert_eq!(tbl.alignments[0], pulldown_cmark::Alignment::Left);
            assert_eq!(tbl.alignments[1], pulldown_cmark::Alignment::Center);
            assert_eq!(tbl.alignments[2], pulldown_cmark::Alignment::Right);
        }
        _ => panic!("expected Table block"),
    }
}

#[test]
fn test_parse_table_headers_only() {
    let md = "| A | B |\n|---|---|";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Table(tbl) => {
            assert_eq!(tbl.headers.len(), 2);
            assert!(tbl.rows.is_empty());
        }
        _ => panic!("expected Table block"),
    }
}

#[test]
fn test_table_column_weights_proportional_and_visual() {
    let md = "| Short | Bảng dữ liệu tiếng Việt rất dài có nhiều nội dung |\n|---|---|\n| 1 | 2 |";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    if let Block::Table(tbl) = &blocks[0] {
        assert_eq!(tbl.column_weights.len(), 2);
        assert!(tbl.column_weights[1] > tbl.column_weights[0]);
    } else {
        panic!("expected table block");
    }
}

#[test]
fn test_parse_unordered_list() {
    let md = "- Item A\n- Item B\n    - Nested";
    let blocks = parse_to_blocks(md);
    assert!(!blocks.is_empty());
    match &blocks[0] {
        Block::List { ordered, items, .. } => {
            assert!(!ordered);
            assert_eq!(items.len(), 2);
            assert!(
                items[0]
                    .content
                    .iter()
                    .any(|i| matches!(i, Inline::Text(t) if t.contains("Item A")))
            );
        }
        _ => panic!("expected List block"),
    }
}

#[test]
fn test_parse_ordered_list() {
    let md = "1. First\n2. Second";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::List { ordered, items, .. } => {
            assert!(ordered);
            assert_eq!(items.len(), 2);
        }
        _ => panic!("expected List block"),
    }
}

#[test]
fn test_parse_blockquote() {
    let md = "> hello\n> world";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Quote(inner) => {
            assert_eq!(inner.len(), 1);
            match &inner[0] {
                Block::Paragraph(inlines) => {
                    assert_eq!(flatten_inlines(inlines), "hello world");
                }
                _ => panic!("expected Paragraph in quote"),
            }
        }
        _ => panic!("expected Quote block"),
    }
}

#[test]
fn test_parse_horizontal_rule() {
    let md = "Before\n\n---\n\nAfter";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 3);
    assert!(matches!(blocks[0], Block::Paragraph(_)));
    assert!(matches!(blocks[1], Block::HorizontalRule));
    assert!(matches!(blocks[2], Block::Paragraph(_)));
}

#[test]
fn test_link_contains_url() {
    let md = "[Click](https://example.com)";
    let blocks = parse_to_blocks(md);
    let flat = flatten_inlines(match &blocks[0] {
        Block::Paragraph(inlines) => inlines,
        _ => panic!("expected Paragraph"),
    });
    assert!(flat.contains("example.com"));
    assert!(flat.contains("Click"));
}

#[test]
fn test_flatten_inlines_preserves_code() {
    let inlines = vec![text("use "), code("std::fs"), text(";")];
    let flat = flatten_inlines(&inlines);
    assert_eq!(flat, "use `std::fs`;");
}

// ── Mermaid tests ─────────────────────────────────────────────────────────

#[test]
fn mermaid_block_rendered_none_after_parse_to_blocks() {
    let md = "```mermaid\ngraph TD\nA-->B\n```";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Mermaid { lines, rendered } => {
            assert!(rendered.is_none(), "Mermaid block must start unrendered");
            assert_eq!(lines.join("\n"), "graph TD\nA-->B");
        }
        _ => panic!("expected Mermaid block"),
    }
}

#[test]
fn parse_returns_mermaid_blocks_unrendered() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    write!(
        tmp,
        "# Title\n\n```mermaid\ngraph LR\nA-->B\n```\n\nSome text."
    )
    .unwrap();
    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();
    match result {
        ParsedContent::Markdown { blocks, .. } => {
            assert_eq!(blocks.len(), 3, "heading + mermaid + paragraph");
            match &blocks[1] {
                Block::Mermaid { lines, rendered } => {
                    assert!(
                        rendered.is_none(),
                        "parse() must NOT render mermaid blocks synchronously"
                    );
                    assert!(lines.join(" ").contains("graph LR"));
                }
                other => panic!("expected Mermaid at index 1, got {other:?}"),
            }
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn multiple_mermaid_blocks_all_unrendered() {
    let md =
        "# M1\n\n```mermaid\ngraph TD\nA\n```\n\nText\n\n```mermaid\nsequenceDiagram\nA->>B\n```";
    let blocks = parse_to_blocks(md);
    let mermaid_count = blocks
        .iter()
        .filter(|b| matches!(b, Block::Mermaid { rendered, .. } if rendered.is_none()))
        .count();
    assert_eq!(mermaid_count, 2, "both mermaid blocks must be unrendered");
}

#[test]
fn non_mermaid_content_intact_after_parse() {
    let mut tmp = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    write!(
        tmp,
        "# Heading\n\nA paragraph.\n\n```rust\nfn main() {{}}\n```\n\n```mermaid\ngraph TD\nA-->B\n```"
    )
    .unwrap();
    let parser = MarkdownParser::new();
    let result = parser.parse(tmp.path()).unwrap();
    match result {
        ParsedContent::Markdown { blocks, .. } => {
            assert_eq!(blocks.len(), 4);
            assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
            assert!(matches!(&blocks[1], Block::Paragraph(_)));
            assert!(matches!(&blocks[2], Block::CodeBlock { .. }));
            assert!(matches!(
                 &blocks[3],
                 Block::Mermaid { rendered, .. } if rendered.is_none()
            ));
        }
        _ => panic!("expected Markdown variant"),
    }
}

#[test]
fn parses_svg_and_svg_xml_fenced_blocks() {
    let md = "```svg\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"></svg>\n```\n\n```svg+xml\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\"></svg>\n```\n\n```xml\n<root/>\n```";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 3);
    assert!(matches!(
        &blocks[0],
        Block::Svg { code, rendered: None } if code.contains("width=\"10\"")
    ));
    assert!(matches!(
        &blocks[1],
        Block::Svg { code, rendered: None } if code.contains("width=\"20\"")
    ));
    assert!(matches!(
        &blocks[2],
        Block::CodeBlock { lang: Some(l), .. } if l == "xml"
    ));
}

#[test]
fn render_mermaid_to_png_returns_valid_png() {
    let result = render_mermaid_to_png(
        "sequenceDiagram\nAlice->>Bob: Hello",
        None,
        crate::core::config::MermaidRenderer::Mmdr,
        crate::parsers::markdown::MermaidTheme::Light,
    );
    assert!(result.is_some(), "should render successfully in-process");

    let bg = resvg::tiny_skia::Color::from_rgba8(30, 30, 30, 255);
    let result_bg = render_mermaid_to_png(
        "graph TD\nA-->B",
        Some(bg),
        crate::core::config::MermaidRenderer::Mmdr,
        crate::parsers::markdown::MermaidTheme::Dark,
    );
    assert!(
        result_bg.is_some(),
        "should render successfully with background color"
    );
}

#[test]
fn mermaid_block_update_after_async_render() {
    let mut blocks = [
        Block::Mermaid {
            lines: vec!["graph TD".into(), "A-->B".into()],
            rendered: None,
        },
        Block::Mermaid {
            lines: vec!["sequenceDiagram".into(), "A->>B".into()],
            rendered: None,
        },
    ]
    .to_vec();

    let png_bytes = Some(vec![1, 2, 3]);
    if let Block::Mermaid {
        ref mut rendered, ..
    } = blocks[1]
    {
        *rendered = png_bytes;
    }

    assert!(matches!(&blocks[0], Block::Mermaid { rendered, .. } if rendered.is_none()));
    assert!(
        matches!(&blocks[1], Block::Mermaid { rendered, .. } if rendered.as_deref() == Some(&[1u8, 2, 3]))
    );
}

#[test]
fn markdown_state_caches_mermaid_handles_correctly() {
    use crate::core::MarkdownState;
    use iced::widget::image::Handle;

    let blocks = [
        Block::Heading {
            level: 1,
            content: vec![text("Title")],
            align_center: false,
        },
        Block::Mermaid {
            lines: vec!["graph TD".into(), "A-->B".into()],
            rendered: None,
        },
        Block::Paragraph(vec![text("Some text.")]),
        Block::Mermaid {
            lines: vec!["sequenceDiagram".into(), "A->>B".into()],
            rendered: None,
        },
        Block::Mermaid {
            lines: vec!["graph LR".into(), "C-->D".into()],
            rendered: None,
        },
    ];

    let mut state = MarkdownState::default();
    assert!(
        state.cached_mermaid_handles.is_empty(),
        "fresh MarkdownState must start with an empty HashMap"
    );

    for (i, block) in blocks.iter().enumerate() {
        if let Block::Mermaid {
            rendered: Some(_), ..
        } = block
        {
            state
                .cached_mermaid_handles
                .insert(i, Handle::from_bytes(vec![0, 0, 0, 255]));
        }
    }
    assert!(
        state.cached_mermaid_handles.is_empty(),
        "cache must be empty when no Mermaid block has rendered output yet"
    );

    state
        .cached_mermaid_handles
        .insert(1, Handle::from_rgba(2, 2, vec![128; 16]));

    assert_eq!(state.cached_mermaid_handles.len(), 1);
    assert!(
        state.cached_mermaid_handles.contains_key(&1),
        "handle must be stored under block index 1"
    );
    assert!(
        !state.cached_mermaid_handles.contains_key(&0),
        "non-Mermaid block (heading) must NOT have a cache entry"
    );
    assert!(
        !state.cached_mermaid_handles.contains_key(&3),
        "unrendered Mermaid block must NOT have a cache entry yet"
    );

    state
        .cached_mermaid_handles
        .insert(3, Handle::from_rgba(2, 2, vec![255; 16]));

    assert_eq!(
        state.cached_mermaid_handles.len(),
        2,
        "two handles cached after two Mermaid blocks rendered"
    );
    assert!(state.cached_mermaid_handles.contains_key(&3));

    state
        .cached_mermaid_handles
        .insert(1, Handle::from_rgba(4, 4, vec![64; 64]));

    assert_eq!(
        state.cached_mermaid_handles.len(),
        2,
        "replacing an existing handle must NOT increase HashMap size"
    );

    assert!(
        state.cached_mermaid_handles.contains_key(&1),
        "render_mermaid must find handle for block[1]"
    );
    assert!(
        state.cached_mermaid_handles.contains_key(&3),
        "render_mermaid must find handle for block[3]"
    );
    assert!(
        !state.cached_mermaid_handles.contains_key(&0),
        "render_mermaid must NOT find handle for heading block"
    );
    assert!(
        !state.cached_mermaid_handles.contains_key(&2),
        "render_mermaid must NOT find handle for paragraph block"
    );
    assert!(
        !state.cached_mermaid_handles.contains_key(&4),
        "render_mermaid must NOT find handle for unrendered Mermaid block"
    );
}

#[test]
fn markdown_state_ignores_non_mermaid_blocks() {
    use crate::core::MarkdownState;
    use iced::widget::image::Handle;

    let blocks = [
        Block::Paragraph(vec![text("Hello")]),
        Block::CodeBlock {
            lang: Some("rust".into()),
            title: None,
            code: "fn main() {}".into(),
        },
        Block::Table(TableBlock {
            headers: vec![TableCell {
                content: vec![text("A")],
            }],
            rows: vec![vec![TableCell {
                content: vec![text("1")],
            }]],
            column_weights: vec![100],
            alignments: vec![pulldown_cmark::Alignment::None],
        }),
    ];

    let mut state = MarkdownState::default();
    for (i, block) in blocks.iter().enumerate() {
        if let Block::Mermaid {
            rendered: Some(_), ..
        } = block
        {
            state
                .cached_mermaid_handles
                .insert(i, Handle::from_bytes(vec![0, 0, 0, 255]));
        }
    }
    assert!(
        state.cached_mermaid_handles.is_empty(),
        "cache must be empty when markdown has zero Mermaid blocks"
    );
}

// ── Math tests ────────────────────────────────────────────────────────────

#[test]
fn parses_inline_math() {
    let blocks = parse_to_blocks("Khoảng cách $D$ từ vị trí ban đầu");
    assert_eq!(blocks.len(), 1);
    if let Block::Paragraph(inlines) = &blocks[0] {
        let math = inlines.iter().find(|i| matches!(i, Inline::InlineMath(_)));
        assert!(math.is_some(), "should find InlineMath");
        if let Some(Inline::InlineMath(latex)) = math {
            assert_eq!(latex, "D");
        }
    } else {
        panic!("expected Paragraph");
    }
}

#[test]
fn parses_display_math() {
    let src = r"Before

$$
d = 2R \cdot \arcsin\left(\sqrt{\sin^2\left(\frac{\Delta \phi}{2}\right)}\right)
$$

After";
    let blocks = parse_to_blocks(src);
    assert_eq!(blocks.len(), 3, "three blocks");
    assert!(
        matches!(&blocks[1], Block::Math(_)),
        "should find Block::Math as second block"
    );
}

#[test]
fn parses_inline_math_with_text_and_le() {
    let src = "$10\\text{m} \\le D \\le 50\\text{m}$";
    let blocks = parse_to_blocks(src);
    assert_eq!(blocks.len(), 1);
    if let Block::Paragraph(inlines) = &blocks[0] {
        let math = inlines.iter().find(|i| matches!(i, Inline::InlineMath(_)));
        assert!(math.is_some(), "should find InlineMath");
    } else {
        panic!("expected Paragraph");
    }
}

#[test]
fn parses_greek_latex_in_list_items() {
    let src = "\
- $\\phi_1, \\phi_2$ là vĩ độ (latitude) của 2 điểm (tính bằng radian).
- $\\Delta \\phi = \\phi_2 - \\phi_1$.
- $\\Delta \\lambda = longitude_2 - longitude_1$ (chênh lệch kinh độ tính bằng radian).
- $R$ là bán kính Trái Đất (lấy xấp xỉ $6.371\\text{ km}$).";
    let blocks = parse_to_blocks(src);
    assert_eq!(blocks.len(), 1, "one list block");
    if let Block::List { items, .. } = &blocks[0] {
        assert_eq!(items.len(), 4, "four list items");
        for (i, item) in items.iter().enumerate() {
            let math_count = item
                .content
                .iter()
                .filter(|inline| matches!(inline, Inline::InlineMath(_)))
                .count();
            assert!(
                math_count >= 1,
                "item {i} should have at least one InlineMath, found {math_count}"
            );
        }
        let last_math_count = items[3]
            .content
            .iter()
            .filter(|inline| matches!(inline, Inline::InlineMath(_)))
            .count();
        assert_eq!(
            last_math_count, 2,
            "last item should have two InlineMath ($R$ and $6.371\\text{{ km}}$)"
        );
    } else {
        panic!("expected List block, got {:?}", blocks[0]);
    }
}

#[test]
fn test_standalone_taylor_series_display_math() {
    let src = "$$f(x) = \\sum_{n=0}^{\\infty} \\frac{f^{(n)}(x_0)}{n!} (x - x_0)^n = f(x_0) + f'(x_0)(x - x_0) + \\frac{f''(x_0)}{2!}(x - x_0)^2 + \\cdots + R_n(x)$$";
    let blocks = parse_to_blocks(src);
    assert_eq!(blocks.len(), 1, "should parse into 1 block");
    if let Block::Math(s) = &blocks[0] {
        let rendered =
            crate::features::markdown::view::components::inline_spans::render_latex_to_text(s);
        assert!(rendered.contains("∑"));
        assert!(rendered.contains("∞"));
        assert!(
            !rendered.contains("∈fty"),
            "Must not corrupt \\infty into ∈fty"
        );
        assert!(rendered.contains("⋯"));
        assert!(!rendered.contains("·s"), "Must not corrupt \\cdots into ·s");
        assert!(rendered.contains("(f⁽ⁿ⁾(x₀))/(n!)"));
    } else {
        panic!("expected Block::Math");
    }
}

#[test]
fn test_gauss_theorem_and_greek_math() {
    let src = "$$\\oiint_{S} F \\cdot n \\, dS = \\iiint_{V} (\\nabla \\cdot F) \\, dV$$";
    let blocks = parse_to_blocks(src);
    assert_eq!(blocks.len(), 1);
    if let Block::Math(s) = &blocks[0] {
        let rendered =
            crate::features::markdown::view::components::inline_spans::render_latex_to_text(s);
        assert!(rendered.contains("∯"));
        assert!(rendered.contains("∭"));
        assert!(rendered.contains("∇"));
        assert!(rendered.contains("·"));
    } else {
        panic!("expected Block::Math");
    }

    let xi_src = "$\\xi \\in (x_0, x)$";
    let blocks = parse_to_blocks(xi_src);
    if let Block::Paragraph(inlines) = &blocks[0] {
        let rendered =
            crate::features::markdown::view::components::inline_spans::render_latex_to_text(
                if let Inline::InlineMath(s) = &inlines[0] {
                    s
                } else {
                    ""
                },
            );
        assert_eq!(rendered, "ξ ∈ (x₀, x)");
    }
}

#[test]
fn test_matrix_math_in_list_item() {
    let src = "* Item:\n$$\\Sigma = \\begin{bmatrix} 1 & 0 \\\\ 0 & 1 \\end{bmatrix}$$";
    let blocks = parse_to_blocks(src);
    assert_eq!(blocks.len(), 1);
    if let Block::List { items, .. } = &blocks[0] {
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].sub_blocks.len(), 1);
        assert!(matches!(&items[0].sub_blocks[0], Block::Math(_)));
    } else {
        panic!("expected Block::List");
    }
}

#[test]
fn test_adjacent_text_and_display_math() {
    let src = "Hàm Log-Likelihood và công thức tối ưu MLE:\n$$\\hat{\\theta}_{\\text{MLE}} = \\arg\\max_{\\theta} \\ell(\\theta; \\mathcal{D})$$";
    let blocks = parse_to_blocks(src);
    assert_eq!(
        blocks.len(),
        2,
        "should split into Paragraph and Math block"
    );
    assert!(matches!(&blocks[0], Block::Paragraph(_)));
    assert!(matches!(&blocks[1], Block::Math(_)));
}

#[test]
fn test_latex_math_blocks_render_without_corruption() {
    let content = r#"# Math

$\infty$, $\cdot$, $a^2 + b^2 = c^2$

$$\int_0^\infty e^{-x} dx = 1$$

$$\sum_{i=1}^n i = \frac{n(n+1)}{2}$$

$$\vec{a} \cdot \vec{b} = |a||b|\cos\theta$$

Inline: $E = mc^2$, $F = ma$, $x \in \mathbb{R}$, $\alpha$, $\beta$, $\gamma$.
"#;
    let blocks = parse_to_blocks(content);
    assert!(!blocks.is_empty(), "Should parse blocks from document");

    let mut total_math = 0;
    for block in &blocks {
        match block {
            Block::Math(latex) => {
                total_math += 1;
                let text =
                    crate::features::markdown::view::components::inline_spans::render_latex_to_text(
                        latex,
                    );
                assert!(!text.contains("∈fty"), "Must not contain corrupted ∈fty");
                assert!(!text.contains("·s"), "Must not contain corrupted ·s");
            }
            Block::Paragraph(inlines) => {
                for inline in inlines {
                    if let Inline::InlineMath(latex) | Inline::DisplayMath(latex) = inline {
                        total_math += 1;
                        let text = crate::features::markdown::view::components::inline_spans::render_latex_to_text(latex);
                        assert!(!text.contains("∈fty"), "Must not contain corrupted ∈fty");
                        assert!(!text.contains("·s"), "Must not contain corrupted ·s");
                    }
                }
            }
            _ => {}
        }
    }
    assert!(
        total_math > 10,
        "Document should contain multiple math equations"
    );
}

#[test]
fn test_parse_gfm_alerts() {
    let md = "> [!NOTE]\n> This is a helpful note\n\n> [!WARNING]\n> Be careful!";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 2);
    match &blocks[0] {
        Block::Alert { kind, content } => {
            assert_eq!(*kind, AlertKind::Note);
            assert_eq!(content.len(), 1);
            if let Block::Paragraph(inlines) = &content[0] {
                assert_eq!(flatten_inlines(inlines), "This is a helpful note");
            } else {
                panic!("expected paragraph inside alert");
            }
        }
        _ => panic!("expected Alert block for note"),
    }
    match &blocks[1] {
        Block::Alert { kind, content } => {
            assert_eq!(*kind, AlertKind::Warning);
            assert_eq!(content.len(), 1);
            if let Block::Paragraph(inlines) = &content[0] {
                assert_eq!(flatten_inlines(inlines), "Be careful!");
            } else {
                panic!("expected paragraph inside alert");
            }
        }
        _ => panic!("expected Alert block for warning"),
    }
}

#[test]
fn test_parse_frontmatter() {
    let md = "---\ntitle: Document Title\nauthor: John Doe\n---\n\n# Body Heading\n\nSome text.";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 3);
    match &blocks[0] {
        Block::Frontmatter(entries) => {
            assert_eq!(entries.len(), 2);
            assert_eq!(
                entries[0],
                ("title".to_string(), "Document Title".to_string())
            );
            assert_eq!(entries[1], ("author".to_string(), "John Doe".to_string()));
        }
        _ => panic!("expected Frontmatter block"),
    }
    assert!(matches!(&blocks[1], Block::Heading { level: 1, .. }));
}

#[test]
fn test_parse_footnotes() {
    let md = "Here is a simple footnote[^1].\n\n[^1]: This is the footnote text.";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 2);
    if let Block::Paragraph(inlines) = &blocks[0] {
        let fn_ref = inlines
            .iter()
            .find(|i| matches!(i, Inline::FootnoteReference(_)));
        assert!(fn_ref.is_some(), "should find FootnoteReference");
        if let Some(Inline::FootnoteReference(label)) = fn_ref {
            assert_eq!(label, "1");
        }
    } else {
        panic!("expected Paragraph");
    }
    match &blocks[1] {
        Block::FootnoteDefinition { label, content } => {
            assert_eq!(label, "1");
            assert_eq!(content.len(), 1);
            if let Block::Paragraph(inlines) = &content[0] {
                assert_eq!(flatten_inlines(inlines), "This is the footnote text.");
            } else {
                panic!("expected paragraph inside footnote definition");
            }
        }
        _ => panic!("expected FootnoteDefinition block"),
    }
}

#[test]
fn test_slugify() {
    use super::layout::slugify;
    assert_eq!(slugify("Hello World!"), "hello-world");
    assert_eq!(
        slugify("Header With - Special_Chars & 123"),
        "header-with-special-chars-123"
    );
    assert_eq!(slugify("Tiêu Đề Tiếng Việt"), "tiêu-đề-tiếng-việt");
}

#[test]
fn test_rescale_markdown_scroll_y() {
    use std::collections::HashMap;
    let doc = "# Heading 1\n\nParagraph 1\n\nParagraph 2\n\n# Heading 2\n\nParagraph 3";
    let blocks = parse_to_blocks(doc);
    let image_sizes = HashMap::new();
    let content_width = 800.0;

    // scroll_y = 0 should remain 0
    let res = rescale_markdown_scroll_y(&blocks, 0.0, 14.0, 18.0, &image_sizes, content_width);
    assert_eq!(res, 0.0);

    // Zoom in (larger font size) should proportionally increase scroll_y
    let initial_y = 100.0;
    let zoomed_in_y =
        rescale_markdown_scroll_y(&blocks, initial_y, 14.0, 28.0, &image_sizes, content_width);
    assert!(zoomed_in_y > initial_y);

    // Zooming out should reverse the position back
    let zoomed_out_y = rescale_markdown_scroll_y(
        &blocks,
        zoomed_in_y,
        28.0,
        14.0,
        &image_sizes,
        content_width,
    );
    assert!((zoomed_out_y - initial_y).abs() < 1.0);
}

#[test]
fn test_inlines_metrics_accuracy() {
    use crate::features::markdown::parser::layout::inlines_metrics;
    let inlines = vec![
        Inline::Text("Hello ".to_string()),
        Inline::Bold(vec![Inline::Text("world".to_string())]),
        Inline::Text("! Multi\nline text with CJK: 漢字".to_string()),
    ];
    let (visual_units, lines) = inlines_metrics(&inlines);
    assert_eq!(lines, 2);
    assert_eq!(visual_units, 42);
}

#[test]
fn test_fast_rescale_and_update_markdown_layout_anchoring() {
    let doc =
        "# Chapter 1\n\nParagraph 1\n\nParagraph 2\n\n# Chapter 2\n\nParagraph 3\n\nParagraph 4";
    let blocks = parse_to_blocks(doc);
    let mut state = crate::core::types::MarkdownState::default();
    let content_width = 800.0;

    crate::features::markdown::state::recompute_markdown_layout(
        &mut state,
        &blocks,
        14.0,
        content_width,
        crate::core::config::MarkdownLineBreakMode::default(),
    );
    assert_eq!(state.block_y_offsets.len(), blocks.len());
    let initial_ch2_y = state.block_y_offsets[3];
    state.scroll_y = initial_ch2_y;

    // Rescale font from 14.0 to 20.0
    let new_y = crate::features::markdown::state::rescale_and_update_markdown_layout(
        &mut state,
        &blocks,
        14.0,
        20.0,
        content_width,
    );

    // New scroll_y should equal chapter 2's new y offset
    let new_ch2_y = state.block_y_offsets[3];
    assert_eq!(new_y, new_ch2_y);
    assert_eq!(state.scroll_y, new_ch2_y);
    assert!(new_ch2_y > initial_ch2_y);
}

#[test]
fn test_virtual_scroll_top_and_bottom_invariants() {
    use std::collections::HashMap;
    let mut content = String::new();
    for i in 0..100 {
        content.push_str(&format!(
            "## Heading {i}\n\n- Item 1\n- Item 2\n- Item 3\n- Item 4\n\n"
        ));
    }
    let blocks = parse_to_blocks(&content);
    let image_sizes = HashMap::new();
    let font_size = 14.0;
    let (offsets, total_content_height) = crate::features::markdown::compute_block_y_offsets(
        &blocks,
        font_size,
        &image_sizes,
        800.0,
        crate::core::config::MarkdownLineBreakMode::default(),
    );

    let content_padding = crate::ui::theme::scale_size(
        crate::features::markdown::view::components::STYLE
            .general
            .content_padding,
        font_size,
    );
    let padding_v = content_padding * 2.0;
    let blocks_total_height = (total_content_height - padding_v).max(0.0);

    let vh = 800.0f32;
    let max_y = (total_content_height - vh).max(0.0);
    const CHUNK_SIZE: usize = 8;
    const OVERSCAN_CHUNKS: usize = 2;

    // Test at top: y = 0
    {
        let view_top = 0.0f32;
        let _view_bottom = vh + vh * 1.2;
        let raw_first = offsets.partition_point(|&y| y < view_top).saturating_sub(1);
        let first_visible =
            raw_first.saturating_sub(OVERSCAN_CHUNKS * CHUNK_SIZE) / CHUNK_SIZE * CHUNK_SIZE;
        let top_height = if first_visible > 0 {
            offsets[first_visible]
        } else {
            0.0
        };
        assert_eq!(
            first_visible, 0,
            "Top invariant: first_visible must be 0 at scroll_y=0"
        );
        assert_eq!(
            top_height, 0.0,
            "Top invariant: top_height must be 0.0 at scroll_y=0"
        );
    }

    // Test at bottom: y = max_y
    {
        let scroll_y = max_y;
        let overscan_px = vh * 1.2;
        let view_bottom = scroll_y + vh + overscan_px;
        let raw_last = offsets
            .partition_point(|&y| y <= view_bottom)
            .min(blocks.len());
        let remaining_blocks = blocks.len().saturating_sub(raw_last);
        let dist_to_bottom = total_content_height - (scroll_y + vh);
        let is_near_bottom = raw_last + OVERSCAN_CHUNKS * CHUNK_SIZE >= blocks.len()
            || remaining_blocks <= CHUNK_SIZE * 2
            || dist_to_bottom <= overscan_px * 1.5;
        let last_visible = if is_near_bottom {
            blocks.len()
        } else {
            (raw_last + OVERSCAN_CHUNKS * CHUNK_SIZE)
                .min(blocks.len())
                .div_ceil(CHUNK_SIZE)
                * CHUNK_SIZE
        }
        .min(blocks.len());
        let bottom_height = if last_visible < blocks.len() {
            (blocks_total_height - offsets[last_visible]).max(0.0)
        } else {
            0.0
        };
        assert_eq!(
            last_visible,
            blocks.len(),
            "Bottom invariant: last_visible must reach blocks.len() at max_y"
        );
        assert_eq!(
            bottom_height, 0.0,
            "Bottom invariant: bottom_height must be 0.0 at max_y"
        );
    }

    // Invariance test: Total virtual column height is invariant across all scroll positions
    let mut prev_total_h: Option<f32> = None;
    for step in 0..=50 {
        let scroll_y = max_y * (step as f32 / 50.0);
        let overscan_px = vh * 1.2;
        let view_top = (scroll_y - overscan_px).max(0.0);
        let view_bottom = scroll_y + vh + overscan_px;

        let raw_first = offsets.partition_point(|&y| y < view_top).saturating_sub(1);
        let raw_last = offsets
            .partition_point(|&y| y <= view_bottom)
            .min(blocks.len());
        let remaining_blocks = blocks.len().saturating_sub(raw_last);
        let dist_to_bottom = total_content_height - (scroll_y + vh);
        let is_near_bottom = raw_last + OVERSCAN_CHUNKS * CHUNK_SIZE >= blocks.len()
            || remaining_blocks <= CHUNK_SIZE * 2
            || dist_to_bottom <= overscan_px * 1.5;

        let first_visible =
            raw_first.saturating_sub(OVERSCAN_CHUNKS * CHUNK_SIZE) / CHUNK_SIZE * CHUNK_SIZE;
        let last_visible = if is_near_bottom {
            blocks.len()
        } else {
            (raw_last + OVERSCAN_CHUNKS * CHUNK_SIZE)
                .min(blocks.len())
                .div_ceil(CHUNK_SIZE)
                * CHUNK_SIZE
        }
        .min(blocks.len());

        let top_height = if first_visible > 0 {
            offsets[first_visible]
        } else {
            0.0
        };
        let bottom_height = if last_visible < blocks.len() {
            (blocks_total_height - offsets[last_visible]).max(0.0)
        } else {
            0.0
        };

        let estimated_visible_h = offsets
            .get(last_visible)
            .copied()
            .unwrap_or(blocks_total_height)
            - offsets[first_visible];
        let computed_total_blocks_h = top_height + estimated_visible_h + bottom_height;
        let computed_total_h = computed_total_blocks_h + padding_v;

        assert!(
            (computed_total_h - total_content_height).abs() < 1.0,
            "Total virtual column height must remain invariant! Expected {total_content_height}, got {computed_total_h} at scroll_y={scroll_y}"
        );

        if let Some(prev) = prev_total_h {
            assert!(
                (computed_total_h - prev).abs() < 0.01,
                "Height must not fluctuate between scroll steps"
            );
        }
        prev_total_h = Some(computed_total_h);
    }
}

#[test]
fn test_list_with_nested_sub_blocks_height() {
    use crate::features::markdown::parser::types::{Block, Inline, ListItem};
    use crate::parsers::markdown::estimated_block_height;
    use std::collections::HashMap;

    let font_size = 14.0;
    let image_sizes = HashMap::new();

    let simple_item = ListItem {
        is_task: None,
        content: vec![Inline::Text("Simple item".to_string())],
        sub_blocks: Vec::new(),
    };
    let simple_list = Block::List {
        ordered: false,
        start_number: 1,
        items: vec![simple_item],
    };
    let simple_h = estimated_block_height(&simple_list, font_size, 0, &image_sizes, 800.0);

    let nested_item = ListItem {
        is_task: None,
        content: vec![Inline::Text("Parent item".to_string())],
        sub_blocks: vec![
            Block::Paragraph(vec![Inline::Text(
                "Nested description paragraph".to_string(),
            )]),
            Block::CodeBlock {
                lang: Some("rust".to_string()),
                title: None,
                code: "fn main() {\n    println!(\"hello\");\n}".to_string(),
            },
        ],
    };
    let nested_list = Block::List {
        ordered: false,
        start_number: 1,
        items: vec![nested_item],
    };
    let nested_h = estimated_block_height(&nested_list, font_size, 0, &image_sizes, 800.0);

    assert!(
        nested_h > simple_h + 50.0,
        "Nested list with sub_blocks must have significantly larger estimated height than simple list: {nested_h} vs {simple_h}"
    );
}

#[test]
fn test_anchor_tag_stripping() {
    assert_eq!(strip_anchor_tags(r#"<a id="sbo-rt-content"></a>"#), "");
    assert_eq!(strip_anchor_tags(r#"<a id="sbo-rt-content"/>"#), "");
    assert_eq!(strip_anchor_tags(r#"<a name="sbo-rt-content"></a>"#), "");
    assert_eq!(strip_anchor_tags(r#"</a>"#), "");
    assert_eq!(
        strip_anchor_tags(r#"<a id="sbo-rt-content"></a>Hello world"#),
        "Hello world"
    );
    assert_eq!(
        strip_anchor_tags(r#"Prefix <a id="foo"></a>Middle</a> Suffix"#),
        "Prefix Middle Suffix"
    );
    assert_eq!(
        strip_anchor_tags("Condition: a < b && c > d"),
        "Condition: a < b && c > d"
    );
    assert_eq!(
        strip_anchor_tags(r#"module<a id="id899"></a> <a id="id900"></a>  has"#),
        "module has"
    );
}

#[test]
fn test_standalone_anchor_blocks() {
    let block1 = Block::Paragraph(vec![Inline::Text(
        r#"<a id="sbo-rt-content"></a>"#.to_string(),
    )]);
    assert!(is_standalone_anchor_block(&block1));

    let block2 = Block::Html(r#"<a id="sbo-rt-content"/>"#.to_string());
    assert!(is_standalone_anchor_block(&block2));

    let block3 = Block::Paragraph(vec![
        Inline::Text(r#"<a id="sbo-rt-content">"#.to_string()),
        Inline::Text("</a>".to_string()),
    ]);
    assert!(is_standalone_anchor_block(&block3));

    let block4 = Block::Paragraph(vec![
        Inline::Text(r#"<a id="sbo-rt-content"></a>"#.to_string()),
        Inline::Text("Chapter 1".to_string()),
    ]);
    assert!(!is_standalone_anchor_block(&block4));
}

#[test]
fn test_nested_list_empty_direct_content() {
    let md = "1. Item 1\n   - 1. Subitem 1\n   - 2. Subitem 2";
    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::List { ordered, items, .. } => {
            assert!(ordered);
            assert_eq!(items.len(), 1);
            let item = &items[0];
            assert_eq!(item.sub_blocks.len(), 1);
            match &item.sub_blocks[0] {
                Block::List {
                    ordered: sub_ord,
                    items: sub_items,
                    ..
                } => {
                    assert!(!sub_ord);
                    assert_eq!(sub_items.len(), 2);
                    assert!(sub_items[0].content.is_empty());
                    assert_eq!(sub_items[0].sub_blocks.len(), 1);
                }
                _ => panic!("expected sub Block::List"),
            }
        }
        _ => panic!("expected Block::List"),
    }
}

#[test]
fn test_paragraph_height_estimation_prose() {
    use crate::parsers::markdown::estimated_block_height;
    use std::collections::HashMap;

    let font_size = 14.0;
    let image_sizes = HashMap::new();
    let content_width = 800.0;

    // Single-line paragraph within width (e.g. ~100 characters in 800px width)
    let p1 = Block::Paragraph(vec![Inline::Text(
        "Nhìn thấy thông báo này, lời từ chối bên mép hắn lại một lần nữa biến thành sự thỏa hiệp bất đắc dĩ.".to_string(),
    )]);
    let h1 = estimated_block_height(&p1, font_size, 0, &image_sizes, content_width);
    // 1 line * (14.0 * 1.55 = 21.7) + pad_v (6.0) + margin (10.0) = 37.7
    assert!((h1 - 37.7).abs() < 1e-3, "Expected ~37.7, got {h1}");

    // Short single line
    let p2 = Block::Paragraph(vec![Inline::Text("“Được rồi.”".to_string())]);
    let h2 = estimated_block_height(&p2, font_size, 1, &image_sizes, content_width);
    assert!((h2 - 37.7).abs() < 1e-3, "Expected ~37.7, got {h2}");

    // Multi-line paragraph exceeding single line capacity
    let p3 = Block::Paragraph(vec![Inline::Text(
        "Cố Thành Minh thầm nghĩ trong lòng: Ngay cả ngươi cũng hối thúc bản thảo mãnh liệt thế này thì làm sao ta nỡ từ chối được chứ?".to_string(),
    )]);
    let h3 = estimated_block_height(&p3, font_size, 2, &image_sizes, content_width);
    // 2 lines * 21.7 + 16.0 = 59.4
    assert!((h3 - 59.4).abs() < 1e-3, "Expected ~59.4, got {h3}");
}

#[test]
fn parses_inline_underline_html_tag() {
    let blocks = parse_to_blocks("<u>本当に助かった</u>とあるが");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Paragraph(inlines) => {
            assert!(
                inlines.iter().any(|i| match i {
                    Inline::Underline(subs) => {
                        matches!(&subs[0], Inline::Text(t) if t == "本当に助かった")
                    }
                    _ => false,
                }),
                "expected paragraph to contain Inline::Underline"
            );
        }
        _ => panic!("expected paragraph block"),
    }
}

#[test]
fn test_image_margin_with_caption_and_text() {
    let img = Block::Image {
        path: "test.png".to_string(),
        alt: "Diagram".to_string(),
        width: None,
        height: None,
        link_url: None,
    };
    let italic_caption = Block::Paragraph(vec![Inline::Italic(vec![Inline::Text(
        "Figure 1. Architecture".to_string(),
    )])]);
    let prefix_caption =
        Block::Paragraph(vec![Inline::Text("Hình 1: Mô hình dữ liệu".to_string())]);
    let normal_text = Block::Paragraph(vec![Inline::Text(
        "This is normal body text following the image.".to_string(),
    )]);
    let hr = Block::HorizontalRule;

    let font_size = 14.0;
    // With italic caption: Max 8.0 - 4.0 - 3.0 = 1.0
    let margin_caption1 = block_margin_with_next(&img, Some(&italic_caption), font_size);
    assert_eq!(margin_caption1, 1.0);

    // With prefix caption: Max 8.0 - 4.0 - 3.0 = 1.0
    let margin_caption2 = block_margin_with_next(&img, Some(&prefix_caption), font_size);
    assert_eq!(margin_caption2, 1.0);

    // With normal text: Max 16.0 - 4.0 - 3.0 = 9.0
    let margin_text = block_margin_with_next(&img, Some(&normal_text), font_size);
    assert_eq!(margin_text, 9.0);

    // With other block (HR): Standard image margin = 16.0
    let margin_hr = block_margin_with_next(&img, Some(&hr), font_size);
    assert_eq!(margin_hr, 16.0);

    // Without next block: Standard image margin = 16.0
    let margin_none = block_margin_with_next(&img, None, font_size);
    assert_eq!(margin_none, 16.0);
}

#[test]
fn test_compute_image_display_size_proportional_aspect_ratio() {
    use crate::features::markdown::parser::layout_constants::compute_image_display_size;

    // Case 1: Large image with explicit dims exceeding max_width (1728 x 769, max_w = 600.0)
    let (w, h) = compute_image_display_size(Some((1728, 769)), Some(1728), Some(769), 600.0);
    assert_eq!(w, Some(600.0));
    assert!((h.unwrap() - 267.01).abs() < 1e-2);

    // Case 2: Large image without cached size but with explicit dims (1728 x 769, max_w = 600.0)
    let (w2, h2) = compute_image_display_size(None, Some(1728), Some(769), 600.0);
    assert_eq!(w2, Some(600.0));
    assert!((h2.unwrap() - 267.01).abs() < 1e-2);

    // Case 3: Small image (300 x 200, max_w = 600.0)
    let (w3, h3) = compute_image_display_size(Some((300, 200)), None, None, 600.0);
    assert_eq!(w3, Some(300.0));
    assert_eq!(h3, Some(200.0));

    // Case 4: Image intrinsic height estimation matches proportional display height
    let block = Block::Image {
        path: "assets/enjs_0204.png".to_string(),
        alt: "enjs 0204".to_string(),
        width: Some(1728),
        height: Some(769),
        link_url: None,
    };
    let mut image_sizes = std::collections::HashMap::new();
    image_sizes.insert("assets/enjs_0204.png".to_string(), (1728, 769));

    let est_h = intrinsic_block_height(&block, 14.0, 0, &image_sizes, 800.0);
    // 267.01 + IMAGE_PADDING_V * 2 (8.0) = ~275.01
    assert!((est_h - 275.01).abs() < 1e-2);
}

#[test]
fn parses_table_with_multiline_fenced_code_block_in_cell() {
    let md = concat!(
        "| STT | Endpoint | Response | Errors |\n",
        "| :-: | :--- | :--- | :--- |\n",
        "| **1** | `PATCH /users/me` | ```json\n",
        "{\n",
        "  \"user\": {\n",
        "    \"id\": \"0193\"\n",
        "  }\n",
        "}\n",
        "```<br>*(Optional note)* | - `400`: Bad request |\n",
        "| **2** | `GET /profiles/:username` | ```json\n",
        "{\n",
        "  \"profile\": {}\n",
        "}\n",
        "``` | - `404`: Not found |\n",
    );

    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    let Block::Table(table) = &blocks[0] else {
        panic!("expected Table block");
    };
    assert_eq!(table.headers.len(), 4);
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.rows[0].len(), 4);
    assert_eq!(table.rows[1].len(), 4);

    assert_eq!(flatten_inlines(&table.rows[0][0].content), "**1**");
    assert_eq!(
        flatten_inlines(&table.rows[0][1].content),
        "`PATCH /users/me`"
    );
    assert_eq!(
        flatten_inlines(&table.rows[0][3].content),
        "- `400`: Bad request"
    );
    assert_eq!(flatten_inlines(&table.rows[1][0].content), "**2**");
    assert_eq!(
        flatten_inlines(&table.rows[1][3].content),
        "- `404`: Not found"
    );

    let has_code_and_break = table.rows[0][2]
        .content
        .iter()
        .any(|i| matches!(i, Inline::Code(s) if s.contains("\"id\": \"0193\"")))
        && table.rows[0][2]
            .content
            .iter()
            .any(|i| matches!(i, Inline::HardBreak));
    assert!(
        has_code_and_break,
        "expected inline code spans separated by HardBreak in cell: {:?}",
        table.rows[0][2].content
    );
}

#[test]
fn parses_table_with_pipes_and_backticks_in_multiline_cell_fence() {
    let md = concat!(
        "| Col1 | Code | Col3 |\n",
        "| --- | --- | --- |\n",
        "| A | ```ts\n",
        "type X = 'a' | 'b';\n",
        "const s = `hi`;\n",
        "``` | B |\n",
    );

    let blocks = parse_to_blocks(md);
    assert_eq!(blocks.len(), 1);
    let Block::Table(table) = &blocks[0] else {
        panic!("expected Table block");
    };
    assert_eq!(table.rows.len(), 1);
    assert_eq!(table.rows[0].len(), 3);
    assert_eq!(flatten_inlines(&table.rows[0][0].content), "A");
    assert_eq!(flatten_inlines(&table.rows[0][2].content), "B");
    assert!(
        table.rows[0][1]
            .content
            .iter()
            .any(|i| matches!(i, Inline::Code(s) if s == "type X = 'a' | 'b';")),
        "pipe inside code line must be preserved: {:?}",
        table.rows[0][1].content
    );
    assert!(
        table.rows[0][1]
            .content
            .iter()
            .any(|i| matches!(i, Inline::Code(s) if s == "const s = `hi`;")),
        "backticks inside code line must be preserved: {:?}",
        table.rows[0][1].content
    );
}

#[test]
fn table_preprocess_skips_top_level_code_blocks_and_unclosed_eof_fences() {
    let md_top_code = concat!(
        "```markdown\n",
        "| A | B |\n",
        "| --- | --- |\n",
        "| 1 | ```json\n",
        "{}\n",
        "``` |\n",
        "```\n",
    );
    let blocks = parse_to_blocks(md_top_code);
    assert_eq!(blocks.len(), 1);
    assert!(matches!(blocks[0], Block::CodeBlock { .. }));

    let md_unclosed = "| A | B |\n| --- | --- |\n| 1 | ```json\n{}\n";
    let blocks_unclosed = parse_to_blocks(md_unclosed);
    assert!(!blocks_unclosed.is_empty());
}

#[test]
fn readme_centered_div_preserves_all_four_shield_badges_as_images() {
    let md = r#"<div align="center">
  <img src="data/kglance.svg" alt="Kglance logo" width="96" height="96" />
  <h1>Kglance</h1>
  <p><strong>Near-instant file previews for Linux &amp; KDE Plasma 6, built in Rust and Iced.</strong></p>

  <p>
    <a href="https://github.com/Mintori09/kglance/releases/latest">
      <img src="https://img.shields.io/github/v/release/Mintori09/kglance?style=flat-square&color=blue" alt="Latest Release" />
    </a>
    <a href="https://github.com/Mintori09/kglance/actions/workflows/test-push.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/Mintori09/kglance/test-push.yml?branch=main&style=flat-square" alt="CI Status" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-AGPL--3.0--only-orange?style=flat-square" alt="License: AGPL-3.0-only" />
    </a>
    <img src="https://img.shields.io/badge/platform-Linux%20(Wayland%20%2F%20X11)-lightgrey?style=flat-square" alt="Platform: Linux" />
  </p>
</div>"#;

    let blocks = parse_to_blocks(md);
    assert!(
        blocks.iter().any(|b| matches!(
            b,
            Block::Heading {
                level: 1,
                align_center: true,
                ..
            }
        )),
        "heading inside <div align=\"center\"> should be centered"
    );
    let badge_flow = blocks.iter().find_map(|b| match b {
        Block::InlineFlow {
            items,
            align_center,
        } if items
            .iter()
            .any(|i| matches!(i, FlowItem::Image(img) if img.path.contains("img.shields.io"))) =>
        {
            Some((items, *align_center))
        }
        _ => None,
    });

    let (items, align_center) =
        badge_flow.expect("expected InlineFlow containing shields.io badges");
    assert!(align_center, "badge row should be centered");

    let images: Vec<(&str, Option<&str>)> = items
        .iter()
        .filter_map(|item| match item {
            FlowItem::Image(img) => Some((img.path.as_str(), img.link_url.as_deref())),
            FlowItem::Text(_) => None,
        })
        .collect();

    assert_eq!(
        images,
        vec![
            (
                "https://img.shields.io/github/v/release/Mintori09/kglance?style=flat-square&color=blue",
                Some("https://github.com/Mintori09/kglance/releases/latest"),
            ),
            (
                "https://img.shields.io/github/actions/workflow/status/Mintori09/kglance/test-push.yml?branch=main&style=flat-square",
                Some("https://github.com/Mintori09/kglance/actions/workflows/test-push.yml"),
            ),
            (
                "https://img.shields.io/badge/license-AGPL--3.0--only-orange?style=flat-square",
                Some("LICENSE"),
            ),
            (
                "https://img.shields.io/badge/platform-Linux%20(Wayland%20%2F%20X11)-lightgrey?style=flat-square",
                None,
            ),
        ]
    );
}

#[test]
fn styled_html_container_only_opening_tag_does_not_emit_empty_block() {
    let md = "<div style=\"border: 1px solid #ccc; padding: 12px;\">\n\n# Heading\n\n</div>";
    let blocks = parse_to_blocks(md);
    assert!(
        !blocks
            .iter()
            .any(|b| matches!(b, Block::StyledHtml { text, .. } if text.is_empty())),
        "empty styled HTML opening tag should not emit a phantom Block::StyledHtml"
    );
    assert!(
        blocks
            .iter()
            .any(|b| matches!(b, Block::Heading { level: 1, .. })),
        "markdown heading inside container should still be parsed"
    );
}

#[test]
fn styled_html_preserves_line_breaks_between_inner_tags() {
    let md = "<div style=\"padding: 8px;\"><p>Alpha</p><p>Beta<br>Gamma</p></div>";
    let blocks = parse_to_blocks(md);
    assert_eq!(
        blocks.len(),
        1,
        "single styled html block expected, got: {blocks:?}"
    );
    match &blocks[0] {
        Block::StyledHtml { text, .. } => {
            assert_eq!(text, "Alpha\nBeta\nGamma");
        }
        other => panic!("expected Block::StyledHtml, got {other:?}"),
    }
}

#[test]
fn parses_soft_break_distinct_from_hard_break() {
    let soft_blocks = parse_to_blocks("line1\nline2");
    assert_eq!(soft_blocks.len(), 1);
    match &soft_blocks[0] {
        Block::Paragraph(inlines) => {
            assert_eq!(
                inlines,
                &vec![
                    Inline::Text("line1".to_string()),
                    Inline::SoftBreak,
                    Inline::Text("line2".to_string()),
                ]
            );
        }
        other => panic!("expected Paragraph, got {other:?}"),
    }

    let hard_blocks = parse_to_blocks("line1  \nline2");
    assert_eq!(hard_blocks.len(), 1);
    match &hard_blocks[0] {
        Block::Paragraph(inlines) => {
            assert_eq!(
                inlines,
                &vec![
                    Inline::Text("line1".to_string()),
                    Inline::HardBreak,
                    Inline::Text("line2".to_string()),
                ]
            );
        }
        other => panic!("expected Paragraph, got {other:?}"),
    }
}

#[test]
fn parses_alert_without_leading_soft_break() {
    let blocks = parse_to_blocks("> [!NOTE]\n> body");
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Alert { kind, content } => {
            assert_eq!(*kind, AlertKind::Note);
            assert_eq!(content.len(), 1);
            match &content[0] {
                Block::Paragraph(inlines) => {
                    assert_eq!(*inlines, vec![Inline::Text("body".to_string())]);
                }
                other => panic!("expected Paragraph inside Alert, got {other:?}"),
            }
        }
        other => panic!("expected Alert, got {other:?}"),
    }
}

#[test]
fn intrinsic_block_height_for_audio_and_video() {
    let image_sizes = std::collections::HashMap::new();
    let audio = Block::Audio {
        src: "song.mp3".to_string(),
        title: Some("Song".to_string()),
    };
    let video = Block::Video {
        src: "clip.mp4".to_string(),
        title: Some("Clip".to_string()),
        poster: None,
    };

    assert_eq!(
        intrinsic_block_height(&audio, 14.0, 0, &image_sizes, 800.0),
        56.0
    );
    assert_eq!(
        intrinsic_block_height(&video, 14.0, 0, &image_sizes, 800.0),
        196.0
    );
}
