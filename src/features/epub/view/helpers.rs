use crate::core::types::EpubState;
pub use kglance_epub::view::helpers::*;

pub fn clamp_active_chapter(state: &EpubState) -> usize {
    clamp_active_chapter_index(state.active_chapter, state.chapters.len())
}
