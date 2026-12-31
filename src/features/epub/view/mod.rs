pub use kglance_epub::view::constants;
pub use kglance_epub::view::content;
pub mod helpers;
pub mod lightbox;
pub mod sidebar;

use std::ops::Range;

use iced::Element;

use crate::core::config::{EpubReadingMode, RubyDisplayMode};
use crate::core::types::{EpubState, MarkdownState};
use crate::features::markdown::Block;
use crate::ui::theme::AppTheme;
use crate::ui::types::RenderContext;
use kglance_epub::view::EpubMarkdownHost;
use kglance_messages::Message;

struct RootMarkdownHost;

impl EpubMarkdownHost for RootMarkdownHost {
    fn effective_content_width(
        &self,
        max_text_width: Option<f32>,
        window_width: f32,
        sidebar_visible: bool,
        sidebar_width: f32,
    ) -> f32 {
        crate::features::markdown::effective_content_width(
            max_text_width,
            window_width,
            sidebar_visible,
            sidebar_width,
        )
    }

    fn render_range(&self, md_state: &MarkdownState, offsets: &[f32]) -> Range<usize> {
        crate::features::markdown::view::window::render_range(
            &md_state.virtual_window,
            offsets,
            md_state.scroll_y,
            md_state.viewport_height,
        )
    }

    fn render_block<'a>(
        &self,
        index: usize,
        block: &'a Block,
        state: &'a MarkdownState,
        ctx: &RenderContext<'_>,
    ) -> Element<'a, Message> {
        crate::features::markdown::view::render_block(index, block, state, ctx)
    }

    fn block_margin_with_next(&self, current: &Block, next: Option<&Block>, font_size: f32) -> f32 {
        crate::features::markdown::view::block_margin_with_next(current, next, font_size)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn view_epub<'a>(
    state: &'a EpubState,
    font_size: f32,
    theme: AppTheme,
    font_family: Option<&str>,
    font_family_mono: Option<&str>,
    max_text_width: Option<f32>,
    ruby_display_mode: RubyDisplayMode,
    epub_override_book_font: bool,
    reading_mode: EpubReadingMode,
    window_width: f32,
) -> Element<'a, Message> {
    kglance_epub::view::view_epub(
        state,
        font_size,
        theme,
        font_family,
        font_family_mono,
        max_text_width,
        ruby_display_mode,
        epub_override_book_font,
        reading_mode,
        window_width,
        &RootMarkdownHost,
    )
}
