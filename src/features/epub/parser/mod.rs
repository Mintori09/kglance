use std::path::Path;

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;

pub use kglance_epub::parser::*;

impl PreviewParser for EpubParser {
    fn supported_extensions(&self) -> &[&str] {
        EXTENSIONS
    }

    fn capabilities(&self) -> kglance_core::ParserCapabilities {
        kglance_core::ParserCapabilities {
            is_slow: false,
            max_file_size: 500 * kglance_core::storage::limit::MB,
            allow_preload: false,
        }
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        match self.parse_epub(path) {
            Ok(parsed) => Ok(ParsedContent::Epub {
                title: parsed.title,
                author: parsed.author,
                chapters: parsed.chapters,
                images: parsed.images,
            }),
            Err(EpubParseError::ParseFailed(msg)) => Err(ParseError::ParseFailed(msg)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kglance_feature_common::parser::html::convert_html_to_markdown_with_stylesheet;
    use kglance_markdown::parser::{Block, is_standalone_anchor_block, parse_to_blocks};

    #[test]
    fn test_packt_bullet_and_paragraph_typography_uniformity() {
        let css = r#"
            #sbo-rt-content p.normal {
                font-family: "Crimson Pro";
                font-size: 10.5pt;
                line-height: 13.75pt;
            }
            #sbo-rt-content ul.bulletList-level-1 {
                font-family: "Crimson Pro";
                font-size: 10.5pt;
                line-height: 14.225pt;
            }
        "#;
        let stylesheet_map = css::parse_stylesheet(css);
        let html = r#"
            <div id="sbo-rt-content">
                <ul class="bulletList-level-1">
                    <li class="bulletList-level-1">Option 3: If a class has but one constructor</li>
                </ul>
                <p class="normal">With VideoService injected into HomeController, we can update.</p>
            </div>
        "#;

        let md = convert_html_to_markdown_with_stylesheet(html, &stylesheet_map);
        let blocks = parse_to_blocks(&md);
        let styles = extract_blocks_styles(html, &blocks, &stylesheet_map);

        assert_eq!(blocks.len(), 3);
        assert!(is_standalone_anchor_block(&blocks[0]));
        assert!(matches!(&blocks[1], Block::List { .. }));
        assert!(matches!(&blocks[2], Block::Paragraph(..)));

        let list_style = styles.get(&1);
        let para_style = styles.get(&2).expect("Paragraph must have style");

        let next_idx = std::cell::Cell::new(0);
        let counter = std::cell::Cell::new(0);
        let ctx = crate::ui::types::RenderContext {
            next_block_index: &next_idx,
            selection_range: None,
            drag_active: false,
            search_query: "",
            active_match: 0,
            counter: &counter,
            theme: crate::ui::theme::AppTheme::default(),
            palette: crate::ui::theme::AppTheme::default().palette(),
            modern: crate::ui::theme::modern::palette_for(crate::ui::theme::AppTheme::default()),
            font_size: 16.0,
            font_family: None,
            font_family_mono: None,
            ruby_display_mode: crate::core::config::RubyDisplayMode::Hidden,
            line_break_mode: crate::core::config::MarkdownLineBreakMode::Space,
            footnotes: None,
            result_popup: false,
            show_heading_divider: true,
            is_epub: true,
            epub_override_book_font: false,
            content_width: 800.0,
            active_audio_id: None,
            audio_playing: false,
            audio_loading: false,
            audio_position_secs: 0.0,
            audio_duration_secs: 0.0,
            audio_error: None,
        };

        let list_font_size =
            crate::features::markdown::view::components::inline::resolve_body_font_size(
                list_style.and_then(|s| s.font_scale),
                &ctx,
            );
        let para_font_size =
            crate::features::markdown::view::components::inline::resolve_body_font_size(
                para_style.font_scale,
                &ctx,
            );

        assert_eq!(
            list_font_size, para_font_size,
            "List and paragraph body text must have identical font sizes"
        );
        assert_eq!(
            para_font_size, 16.0,
            "Print-oriented 10.5pt must normalize to user base font size 16.0px"
        );
    }

    #[test]
    fn test_preview_parser_error_message_not_double_prefixed() {
        let path = std::path::Path::new("/nonexistent/kglance-missing.epub");
        let io_err = std::fs::File::open(path).expect_err("missing fixture must fail");
        let expected = format!("Failed to open {}: {io_err}", path.display());
        let err = EpubParser
            .parse(path)
            .expect_err("missing EPUB must fail to parse");
        assert!(
            matches!(err, ParseError::ParseFailed(ref msg) if msg == &expected),
            "expected ParseFailed({expected:?}), got {err:?}"
        );
    }

    #[test]
    fn test_epub_svg_rasterization_to_png() {
        use crate::features::epub::state::rasterize_svg_to_png;

        let svg_bytes = br#"<svg width="120" height="80" xmlns="http://www.w3.org/2000/svg">
            <rect width="120" height="80" fill="blue" />
        </svg>"#;

        let result = rasterize_svg_to_png(svg_bytes);
        assert!(result.is_some(), "SVG rasterization must succeed");
        let (png_bytes, (w, h)) = result.unwrap();
        assert_eq!(w, 120);
        assert_eq!(h, 80);
        assert!(
            png_bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            "Output must be valid PNG format"
        );
    }
}
