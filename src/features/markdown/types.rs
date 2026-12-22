use crate::core::scroll::{ScrollController, TouchpadGestureTracker};
use crate::core::types::SmoothScrollState;
use crate::parsers::markdown::BlockLayout;
use iced::widget::image;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

#[derive(Debug, Clone)]
pub struct TocEntry {
    pub level: u8,
    pub text: String,
    pub block_index: usize,
    pub y_offset: f32,
}

pub use kglance_ui::selectable_text::{SelectionPoint, SelectionRange};

pub use kglance_core::shared_types::MarkdownSidebarTab;

#[derive(Debug, Clone)]
pub struct VideoLightboxState {
    pub src: String,
    pub title: String,
    pub loading: bool,
    pub error: Option<String>,
}

pub const MAX_IMAGE_HANDLES: usize = 64;
pub const MAX_MERMAID_HANDLES: usize = 32;
pub const MAX_SVG_HANDLES: usize = 32;

#[derive(Debug, Clone)]
pub struct MarkdownState {
    pub cached_mermaid_handles: HashMap<usize, image::Handle>,
    pub cached_svg_handles: HashMap<usize, image::Handle>,
    pub diagram_source_blocks: HashSet<usize>,
    pub cached_image_handles: HashMap<String, image::Handle>,
    pub cached_image_sizes: HashMap<String, (u32, u32)>,
    pub animated_gifs: HashMap<String, Arc<crate::features::image::AnimatedGif>>,
    pub animation_start_time: Option<std::time::Instant>,
    pub toc: Vec<TocEntry>,
    pub toc_visible: bool,
    pub sidebar_tab: MarkdownSidebarTab,
    pub sidebar_width: f32,
    pub sidebar_resizing: bool,
    pub sidebar_drag_start_x: Option<f32>,
    pub sidebar_drag_start_width: f32,
    pub collapsed_headings: HashSet<usize>,
    pub scroll_y: f32,
    pub word_count: usize,
    pub char_count: usize,
    pub reading_time_mins: usize,
    pub search_visible: bool,
    pub search_query: String,
    pub search_match_count: usize,
    pub search_match_index: usize,
    pub search_match_blocks: Vec<usize>,
    pub search_matches: Vec<super::search::SearchMatchItem>,
    pub search_info: String,
    pub selected_text: Option<String>,
    pub selection_range: Option<SelectionRange>,
    pub is_dragging_selection: bool,
    pub is_mouse_held: bool,
    pub selection_started_in_press: bool,
    pub auto_scroll_delta: Option<f32>,
    pub drag_last_y: f32,
    /// `block_layouts[i]` stores the estimated and measured height for block `i`.
    pub block_layouts: Vec<BlockLayout>,
    /// `block_y_offsets[i]` is the pixel Y where block `i` starts.
    pub block_y_offsets: Vec<f32>,
    /// Range of blocks currently rendered when the document is virtualized.
    /// Empty means "not yet computed" or "not virtualized".
    pub virtual_window: std::ops::Range<usize>,
    /// Total estimated height of all content (sum of all block heights).
    pub total_content_height: f32,
    /// Height of the visible scroll viewport; updated on scroll events.
    pub viewport_height: f32,
    /// Content width used when current block layouts were computed.
    pub layout_content_width: f32,
    /// Font size used when current block layouts were computed.
    pub layout_font_size: f32,
    /// Line break mode used when current block layouts were computed.
    pub layout_line_break_mode: crate::core::config::MarkdownLineBreakMode,
    /// Atomic generation ID specifically for background markdown tasks (mermaid, images).
    pub generation_id: Arc<AtomicUsize>,
    /// Atomic generation ID specifically for inline SVG renders (bumped on theme/chapter/mode switch).
    pub svg_generation_id: Arc<AtomicUsize>,
    pub smooth_scroll: SmoothScrollState,
    pub touchpad_tracker: TouchpadGestureTracker,
    pub scroll_controller: ScrollController,
    /// Styles for rendered blocks (alignment, indentation, bold), keyed by block index.
    pub block_styles: HashMap<usize, crate::features::epub::parser::css::BlockStyle>,
    /// Horizontal scroll offsets for markdown tables, keyed by block index.
    pub table_scroll_offsets: HashMap<usize, f32>,
    /// Pending measured block heights batched for atomic update.
    pub pending_measurements: Vec<(usize, f32)>,
    /// Last active TOC index to avoid redundant TOC scroll operations.
    pub last_active_toc_index: Option<usize>,
    /// Active inline audio block id (`"{block_index}:{src}"`).
    pub active_audio_id: Option<String>,
    pub active_audio_playing: bool,
    pub active_audio_loading: bool,
    pub active_audio_position_secs: f64,
    pub active_audio_duration_secs: f64,
    /// Error message for the active inline audio block, if any.
    pub active_audio_error: Option<String>,
    /// Active single-video lightbox modal state, if open.
    pub video_lightbox: Option<VideoLightboxState>,
}

impl Default for MarkdownState {
    fn default() -> Self {
        Self {
            cached_mermaid_handles: HashMap::new(),
            cached_svg_handles: HashMap::new(),
            diagram_source_blocks: HashSet::new(),
            cached_image_handles: HashMap::new(),
            cached_image_sizes: HashMap::new(),
            animated_gifs: HashMap::new(),
            animation_start_time: None,
            toc: Vec::new(),
            toc_visible: false,
            sidebar_tab: MarkdownSidebarTab::default(),
            sidebar_width: 250.0,
            sidebar_resizing: false,
            sidebar_drag_start_x: None,
            sidebar_drag_start_width: 250.0,
            collapsed_headings: HashSet::new(),
            scroll_y: 0.0,
            word_count: 0,
            char_count: 0,
            reading_time_mins: 0,
            search_visible: false,
            search_query: String::new(),
            search_match_count: 0,
            search_match_index: 0,
            search_match_blocks: Vec::new(),
            search_matches: Vec::new(),
            search_info: String::new(),
            selected_text: None,
            selection_range: None,
            is_dragging_selection: false,
            is_mouse_held: false,
            selection_started_in_press: false,
            auto_scroll_delta: None,
            drag_last_y: 0.0,
            block_layouts: Vec::new(),
            block_y_offsets: Vec::new(),
            virtual_window: 0..0,
            total_content_height: 0.0,
            viewport_height: 800.0,
            layout_content_width: 0.0,
            layout_font_size: 0.0,
            layout_line_break_mode: crate::core::config::MarkdownLineBreakMode::default(),
            generation_id: Arc::new(AtomicUsize::new(0)),
            svg_generation_id: Arc::new(AtomicUsize::new(0)),
            smooth_scroll: SmoothScrollState::default(),
            touchpad_tracker: TouchpadGestureTracker::default(),
            scroll_controller: ScrollController::default(),
            block_styles: HashMap::new(),
            table_scroll_offsets: HashMap::new(),
            pending_measurements: Vec::new(),
            last_active_toc_index: None,
            active_audio_id: None,
            active_audio_playing: false,
            active_audio_loading: false,
            active_audio_position_secs: 0.0,
            active_audio_duration_secs: 0.0,
            active_audio_error: None,
            video_lightbox: None,
        }
    }
}
