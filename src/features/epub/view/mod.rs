pub use kglance_epub::view::constants;
pub mod content;
pub mod helpers;
pub mod lightbox;
pub mod sidebar;

use std::cell::Cell;

use iced::widget::column;
use iced::{Element, Length};

use crate::core::types::EpubState;
use crate::features::epub::view::content::build_epub_content;
use crate::features::epub::view::helpers::clamp_active_chapter;
use crate::features::epub::view::sidebar::render_chapter_sidebar;
use crate::features::markdown::Block;
use crate::ui::types::RenderContext;
use kglance_messages::Message;
use kglance_ui::sidebar::with_sidebar_layout;

#[allow(clippy::too_many_arguments)]
pub fn view_epub<'a>(
    state: &'a EpubState,
    font_size: f32,
    theme: crate::ui::theme::AppTheme,
    font_family: Option<&str>,
    font_family_mono: Option<&str>,
    max_text_width: Option<f32>,
    ruby_display_mode: crate::core::config::RubyDisplayMode,
    epub_override_book_font: bool,
    reading_mode: crate::core::config::EpubReadingMode,
    window_width: f32,
) -> Element<'a, Message> {
    let active_chapter = clamp_active_chapter(state);
    let search_counter = Cell::new(0);
    let block_counter = Cell::new(0);

    let active_blocks = state.active_blocks(reading_mode);
    let footnotes: std::collections::HashMap<String, String> = active_blocks
        .iter()
        .filter_map(|b| {
            if let Block::FootnoteDefinition { label, content } = b {
                let mut parts = Vec::new();
                for block in content {
                    if let Block::Paragraph(inlines) = block {
                        parts.push(crate::parsers::markdown::flatten_inlines_visual(inlines));
                    }
                }
                Some((label.clone(), parts.join(" ")))
            } else {
                None
            }
        })
        .collect();

    let content_width = crate::features::markdown::effective_content_width(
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
        modern: crate::ui::theme::modern::palette_for(theme),
        font_size,
        font_family,
        font_family_mono,
        ruby_display_mode,
        line_break_mode: crate::core::config::MarkdownLineBreakMode::Space,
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

    let main_content =
        build_epub_content(state, active_chapter, reading_mode, &ctx, max_text_width);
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
