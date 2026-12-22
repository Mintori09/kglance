mod flatten;
mod frontmatter;
mod handle;
pub(crate) mod html;
mod layout;
pub mod layout_constants;
mod mdz;
mod mermaid;
mod split;
mod svg;
mod table_preprocess;
mod types;

#[cfg(test)]
mod ruby_tests;
#[cfg(test)]
mod syntax_doc_tests;
#[cfg(test)]
mod tests;

pub use flatten::{
    flatten_inlines, flatten_inlines_plain, flatten_inlines_toc, flatten_inlines_visual,
    is_empty_anchor_html, is_standalone_anchor_block, strip_anchor_tags, strip_anchor_tags_cow,
};
pub use handle::{parse_markdown, parse_to_blocks};
pub use layout::{
    block_margin, block_margin_with_next, calculate_column_weights, estimated_block_height,
    estimated_block_height_with_next, estimated_block_height_with_next_and_mode, extract_toc,
    extract_toc_from_offsets, extract_toc_with_mode, inlines_metrics, inlines_metrics_with_mode,
    intrinsic_block_height, intrinsic_block_height_with_mode, is_caption_paragraph,
    rescale_markdown_scroll_y, rescale_markdown_scroll_y_with_mode, slugify,
};
pub use mermaid::{MermaidTheme, is_mmdc_available, is_pele_available, render_mermaid_to_png};
pub use svg::render_svg_to_png;
pub use types::{
    AlertKind, Block, BlockLayout, FlowItem, ImageRowItem, Inline, ListItem, TableBlock, TableCell,
    collect_all_image_paths, collect_all_math_formulas, collect_image_paths, collect_math_formulas,
};

use std::path::Path;

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;

pub struct MarkdownParser;

impl MarkdownParser {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MarkdownParser {
    fn default() -> Self {
        Self::new()
    }
}

pub const EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mdwn", "mkd", "mkdn", "mdz"];

impl PreviewParser for MarkdownParser {
    fn supported_extensions(&self) -> &[&str] {
        EXTENSIONS
    }

    fn is_supported(&self, path: &Path) -> bool {
        path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            self.supported_extensions()
                .iter()
                .any(|ext| e.eq_ignore_ascii_case(ext))
        })
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let is_mdz = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("mdz"));
        if is_mdz {
            return mdz::parse_mdz(path);
        }

        let parent = path.parent().unwrap_or(Path::new("."));
        let mmap = crate::core::MmapFile::open(path)
            .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        let raw = mmap
            .as_str()
            .map_err(|e| ParseError::ParseFailed(format!("Invalid UTF-8: {e}")))?
            .to_string();

        let (blocks, images) = handle::parse_markdown(&raw, parent);

        Ok(ParsedContent::Markdown {
            content: raw,
            images,
            blocks,
        })
    }
}
