pub mod constants;
pub mod content;
pub mod helpers;
pub mod lightbox;
pub mod sidebar;

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;

use iced::widget::column;
use iced::{Element, Length};
use kglance_core::config::{EpubReadingMode, MarkdownLineBreakMode, RubyDisplayMode};
use kglance_markdown::parser::{Block, flatten_inlines_visual};
use kglance_markdown::types::MarkdownState;
use kglance_messages::Message;
use kglance_theme::AppTheme;
use kglance_ui::render_context::RenderContext;
use kglance_ui::sidebar::with_sidebar_layout;

use crate::types::EpubState;
use crate::view::content::build_epub_content;
use crate::view::sidebar::render_chapter_sidebar;

pub trait EpubMarkdownHost {
    fn effective_content_width(
        &self,
        max_text_width: Option<f32>,
        window_width: f32,
        sidebar_visible: bool,
        sidebar_width: f32,
    ) -> f32;

    fn render_range(&self, md_state: &MarkdownState, offsets: &[f32]) -> Range<usize>;

    fn render_block<'a>(
        &self,
        index: usize,
        block: &'a Block,
        state: &'a MarkdownState,
        ctx: &RenderContext<'_>,
    ) -> Element<'a, Message>;

    fn block_margin_with_next(&self, current: &Block, next: Option<&Block>, font_size: f32) -> f32;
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
    host: &dyn EpubMarkdownHost,
) -> Element<'a, Message> {
    let search_counter = Cell::new(0);
    let block_counter = Cell::new(0);

    let active_blocks = state.active_blocks(reading_mode);
    let footnotes: HashMap<String, String> = active_blocks
        .iter()
        .filter_map(|b| {
            if let Block::FootnoteDefinition { label, content } = b {
                let mut parts = Vec::new();
                for block in content {
                    if let Block::Paragraph(inlines) = block {
                        parts.push(flatten_inlines_visual(inlines));
                    }
                }
                Some((label.clone(), parts.join(" ")))
            } else {
                None
            }
        })
        .collect();

    let content_width = host.effective_content_width(
        max_text_width,
        window_width,
        state.sidebar_visible,
        state.sidebar_width,
    );

    let ctx = RenderContext {
        next_block_index: &block_counter,
        selection_range: state.markdown_state.selection_range,
        drag_active: state.markdown_state.is_dragging_selection
            || state.markdown_state.is_mouse_held,
        search_query: &state.markdown_state.search_query,
        active_match: state.markdown_state.search_match_index,
        counter: &search_counter,
        theme,
        palette: theme.palette(),
        modern: kglance_theme::modern::palette_for(theme),
        font_size,
        font_family,
        font_family_mono,
        ruby_display_mode,
        line_break_mode: MarkdownLineBreakMode::Space,
        footnotes: Some(&footnotes),
        result_popup: false,
        show_heading_divider: false,
        is_epub: true,
        epub_override_book_font,
        content_width,
        active_audio_id: state.markdown_state.active_audio_id.as_deref(),
        audio_playing: state.markdown_state.active_audio_playing,
        audio_loading: state.markdown_state.active_audio_loading,
        audio_position_secs: state.markdown_state.active_audio_position_secs,
        audio_duration_secs: state.markdown_state.active_audio_duration_secs,
        audio_error: state.markdown_state.active_audio_error.as_deref(),
    };

    let main_content = build_epub_content(state, reading_mode, &ctx, max_text_width, host);
    let main_view = column![main_content].height(Length::Fill);

    with_sidebar_layout(
        state.sidebar_visible && !state.chapters.is_empty(),
        state.sidebar_resizing,
        theme,
        || render_chapter_sidebar(state, theme, font_family),
        main_view.into(),
        Message::SidebarDragStarted,
    )
}
