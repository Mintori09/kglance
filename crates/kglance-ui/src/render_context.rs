use std::cell::Cell;

use kglance_theme::AppTheme;

pub struct RenderContext<'a> {
    pub next_block_index: &'a Cell<usize>,
    pub selection_range: Option<crate::selectable_text::SelectionRange>,
    pub drag_active: bool,
    pub search_query: &'a str,
    pub active_match: usize,
    pub counter: &'a Cell<usize>,
    pub theme: AppTheme,
    /// Colours for content; differs from `theme.palette()` in the Modern style.
    pub palette: &'static kglance_theme::ColorPalette,
    /// Modern UI tokens.
    pub modern: &'static kglance_theme::modern::ModernPalette,
    pub font_size: f32,
    pub font_family: Option<&'a str>,
    pub font_family_mono: Option<&'a str>,
    pub ruby_display_mode: kglance_core::config::RubyDisplayMode,
    pub line_break_mode: kglance_core::config::MarkdownLineBreakMode,
    pub footnotes: Option<&'a std::collections::HashMap<String, String>>,
    pub result_popup: bool,
    pub show_heading_divider: bool,
    pub is_epub: bool,
    pub epub_override_book_font: bool,
    pub content_width: f32,
    pub active_audio_id: Option<&'a str>,
    pub audio_playing: bool,
    pub audio_loading: bool,
    pub audio_position_secs: f64,
    pub audio_duration_secs: f64,
    pub audio_error: Option<&'a str>,
}

impl<'a> RenderContext<'a> {
    #[inline]
    pub fn alloc_block_index(&self) -> Option<usize> {
        let idx = self.next_block_index.get();
        self.next_block_index.set(idx + 1);
        Some(idx)
    }
}
