pub mod flatten;
pub mod frontmatter;
pub mod handle;
pub mod html;
pub mod latex;
mod latex_commands;
pub mod layout;
pub mod layout_constants;
pub mod mermaid;
pub mod split;
pub mod svg;
pub mod table_preprocess;
pub mod types;

#[cfg(test)]
mod ruby_tests;

pub use flatten::{
    flatten_inlines, flatten_inlines_plain, flatten_inlines_toc, flatten_inlines_visual,
    is_empty_anchor_html, is_standalone_anchor_block, strip_anchor_tags, strip_anchor_tags_cow,
};
pub use handle::{parse_markdown, parse_to_blocks};
pub use latex::render_latex_to_text;
pub use layout::{
    block_margin, block_margin_with_next, calculate_column_weights, estimated_block_height,
    estimated_block_height_with_next, estimated_block_height_with_next_and_mode, extract_toc,
    extract_toc_from_offsets, extract_toc_with_mode, inlines_metrics, inlines_metrics_with_mode,
    intrinsic_block_height, intrinsic_block_height_with_mode, is_caption_paragraph,
    rescale_markdown_scroll_y, rescale_markdown_scroll_y_with_mode, slugify,
};
pub use mermaid::{
    MermaidTheme, is_mmdc_available, is_pele_available, render_mermaid_blocks,
    render_mermaid_to_png,
};
pub use svg::render_svg_to_png;
pub use types::{
    AlertKind, Block, BlockLayout, FlowItem, ImageRowItem, Inline, ListItem, TableBlock, TableCell,
    collect_all_image_paths, collect_all_math_formulas, collect_image_paths, collect_math_formulas,
};
