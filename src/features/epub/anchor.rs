use crate::core::types::EpubState;
pub use kglance_epub::anchor::{
    EpubReadingAnchor, capture_continuous_anchor_from, capture_single_chapter_anchor_from,
    chapter_header_blocks_count, continuous_chapter_start_and_header, find_chapter_index_by_file,
    needs_chapter_separator, parse_link_target, resolve_continuous_anchor_scroll_y_from,
    resolve_single_chapter_anchor_scroll_y_from,
};

/// Captures the active chapter, local block index, and intra-block pixel offset from Continuous mode.
pub fn capture_continuous_anchor(epub: &EpubState) -> EpubReadingAnchor {
    capture_continuous_anchor_from(
        epub.markdown_state.scroll_y,
        &epub.markdown_state.block_y_offsets,
        &epub.chapters,
        &epub.chapter_block_offsets,
        epub.active_chapter,
    )
}

/// Captures the active chapter, local block index, and intra-block pixel offset from SingleChapter mode.
pub fn capture_single_chapter_anchor(epub: &EpubState) -> EpubReadingAnchor {
    capture_single_chapter_anchor_from(
        epub.markdown_state.scroll_y,
        &epub.markdown_state.block_y_offsets,
        epub.active_chapter,
        epub.chapters.len(),
    )
}

/// Resolves the target scroll Y in Continuous mode for a given anchor.
pub fn resolve_continuous_anchor_scroll_y(epub: &EpubState, anchor: &EpubReadingAnchor) -> f32 {
    let max_y = crate::core::scroll::max_scroll_y(
        epub.markdown_state.total_content_height,
        epub.markdown_state.viewport_height,
    );
    resolve_continuous_anchor_scroll_y_from(
        &epub.chapters,
        &epub.chapter_block_offsets,
        &epub.markdown_state.block_y_offsets,
        max_y,
        anchor,
    )
}

/// Resolves the target scroll Y in SingleChapter mode for a given anchor.
pub fn resolve_single_chapter_anchor_scroll_y(epub: &EpubState, anchor: &EpubReadingAnchor) -> f32 {
    let max_y = crate::core::scroll::max_scroll_y(
        epub.markdown_state.total_content_height,
        epub.markdown_state.viewport_height,
    );
    resolve_single_chapter_anchor_scroll_y_from(&epub.markdown_state.block_y_offsets, max_y, anchor)
}
