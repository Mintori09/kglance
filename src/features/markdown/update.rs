use crate::app::messages::Message;
use crate::core::{KglanceState, PreviewData};
use crate::parsers::markdown::Block;
use iced::Task;
use iced::widget::operation;

pub trait MarkdownHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn current_content(&self) -> Option<&PreviewData>;
    fn split_state_and_content(&mut self) -> (&mut KglanceState, Option<&PreviewData>);
    fn ctrl_held(&self) -> bool;
    fn shift_held(&self) -> bool;
    fn record_read_position(&mut self);
    fn commit_config_change(&mut self, context: &str);
    fn show_toast(&mut self, message: String) -> Task<Message>;
    fn close_file_tree(&mut self);
}

/// Dynamic lookahead offset in pixels for active TOC item and EPUB chapter detection.
///
/// Scales with the user's active font size so heading activation stays visually aligned
/// at ~2-3 lines of text regardless of zoom level or display density.
pub(crate) fn heading_active_detection_offset_y(font_size: f32) -> f32 {
    (font_size * 2.5).clamp(40.0, 100.0)
}

/// Estimated height of an item row in the Table of Contents sidebar.
pub(crate) const TOC_ROW_HEIGHT: f32 = 28.0;

/// Estimates the rendered visual height of a TOC heading button in the markdown sidebar.
pub(crate) fn estimate_toc_entry_height(
    text: &str,
    level: u8,
    has_subheadings: bool,
    sidebar_width: f32,
) -> f32 {
    let indent = if has_subheadings {
        (level.saturating_sub(1) as f32) * crate::ui::components::sidebar::INDENT_PER_LEVEL
    } else {
        0.0
    };
    let font_size = crate::ui::components::sidebar::SIDEBAR_ENTRY_FONT_SIZE;
    // Reserved horizontal space: container padding (8*2) + entry padding (4*2) + indent + chevron/placeholder (15 + 4)
    let extra_w = 16.0 + 8.0 + indent + if has_subheadings { 19.0 } else { 0.0 };
    let available_w = (sidebar_width - extra_w).max(80.0);

    let approx_text_w: f32 = text
        .chars()
        .map(|c| match c {
            '\u{0300}'..='\u{036F}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}' => 0.0,
            '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE4F}'
            | '\u{FF01}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFE6}' => font_size * 1.0,
            'A'..='Z' => font_size * 0.65,
            _ => font_size * 0.54,
        })
        .sum();
    let lines = (approx_text_w / available_w).ceil().clamp(1.0, 5.0);

    let line_height = font_size * 1.35;
    let content_h = lines * line_height;
    (8.0 + content_h).max(TOC_ROW_HEIGHT)
}

/// Calculates the target scroll offset in the TOC container for an active entry position.
pub(crate) fn calculate_toc_target_scroll_y(
    state: &crate::core::MarkdownState,
    active_pos: usize,
) -> f32 {
    let sidebar_w = if state.sidebar_width > 0.0 {
        state.sidebar_width
    } else {
        240.0
    };
    let vh = state.viewport_height;
    let center_offset = if vh > 0.0 {
        (vh * 0.40).max(60.0)
    } else {
        100.0
    };

    let has_subheadings = state.toc.iter().any(|entry| {
        state
            .toc
            .iter()
            .skip_while(|e| e.block_index != entry.block_index)
            .nth(1)
            .map(|next_entry| next_entry.level > entry.level)
            .unwrap_or(false)
    });

    let mut accumulated_y = 8.0; // container_padding
    let mut skip_until_level: Option<u8> = None;

    for (index, entry) in state.toc.iter().enumerate() {
        if let Some(target_level) = skip_until_level {
            if entry.level > target_level {
                if index == active_pos {
                    return (accumulated_y - center_offset).max(0.0);
                }
                continue;
            }
            skip_until_level = None;
        }

        let entry_h =
            estimate_toc_entry_height(&entry.text, entry.level, has_subheadings, sidebar_w);

        if index == active_pos {
            let entry_center = accumulated_y + (entry_h * 0.5);
            return (entry_center - center_offset).max(0.0);
        }

        let has_children = state
            .toc
            .get(index + 1)
            .map(|next| next.level > entry.level)
            .unwrap_or(false);

        let is_collapsed = state.collapsed_headings.contains(&entry.block_index);
        if is_collapsed && has_children {
            skip_until_level = Some(entry.level);
        }

        accumulated_y += entry_h + crate::ui::components::sidebar::SIDEBAR_ITEM_SPACING;
    }

    (accumulated_y - center_offset).max(0.0)
}

/// Finds the index of the currently active TOC entry corresponding to `scroll_y`.
pub(crate) fn find_active_toc_index(
    toc: &[crate::core::types::TocEntry],
    scroll_y: f32,
    detection_offset: f32,
) -> Option<usize> {
    toc.iter()
        .rposition(|e| e.y_offset <= scroll_y + detection_offset)
}

fn scroll_toc_to_active(
    state: &mut crate::core::MarkdownState,
    scroll_y: f32,
    detection_offset: f32,
) -> Task<Message> {
    if !state.toc_visible || state.toc.is_empty() {
        return Task::none();
    }
    let active_pos = find_active_toc_index(&state.toc, scroll_y, detection_offset);
    if active_pos == state.last_active_toc_index {
        return Task::none();
    }
    state.last_active_toc_index = active_pos;

    if let Some(pos) = active_pos {
        let target_y = calculate_toc_target_scroll_y(state, pos);
        operation::scroll_to(
            "toc_scroll",
            operation::AbsoluteOffset {
                x: 0.0,
                y: target_y,
            },
        )
    } else {
        Task::none()
    }
}

pub(crate) fn active_markdown_state(app: &impl MarkdownHost) -> &crate::core::MarkdownState {
    if matches!(app.current_content(), Some(PreviewData::Epub { .. })) {
        &app.state().epub.markdown_state
    } else {
        &app.state().markdown
    }
}

pub(crate) fn active_markdown_state_mut(
    app: &mut impl MarkdownHost,
) -> &mut crate::core::MarkdownState {
    if matches!(app.current_content(), Some(PreviewData::Epub { .. })) {
        &mut app.state_mut().epub.markdown_state
    } else {
        &mut app.state_mut().markdown
    }
}

pub fn handle_toc_toggled(app: &mut impl MarkdownHost) -> Task<Message> {
    app.state_mut().markdown.toc_visible = !app.state().markdown.toc_visible;
    if app.state().markdown.toc_visible {
        app.close_file_tree();
    }
    let (state, content) = app.split_state_and_content();
    if let Some(crate::core::PreviewData::Markdown { blocks, .. }) = content {
        let content_width = state.markdown_content_width();
        let font_size = state.font_size;
        let line_break_mode = state.config.ui.markdown_line_break_mode;
        crate::features::markdown::recompute_markdown_layout(
            &mut state.markdown,
            blocks,
            font_size,
            content_width,
            line_break_mode,
        );
    }
    let y = app.state().markdown.scroll_y;
    operation::scroll_to("content_scroll", operation::AbsoluteOffset { x: 0.0, y })
}

pub fn handle_toc_toggle_collapse(app: &mut impl MarkdownHost, idx: usize) -> Task<Message> {
    if app.state_mut().markdown.collapsed_headings.contains(&idx) {
        app.state_mut().markdown.collapsed_headings.remove(&idx);
    } else {
        app.state_mut().markdown.collapsed_headings.insert(idx);
    }
    Task::none()
}

pub fn handle_toc_heading_clicked(app: &mut impl MarkdownHost, idx: usize) -> Task<Message> {
    let font_size = app.state().font_size;
    let state = active_markdown_state_mut(app);
    let y = state
        .block_y_offsets
        .get(idx)
        .map(|&block_y| {
            if idx == 0 {
                0.0
            } else {
                crate::parsers::markdown::layout_constants::CONTENT_PADDING + block_y
            }
        })
        .unwrap_or_else(|| {
            state
                .toc
                .iter()
                .find(|e| e.block_index == idx)
                .map(|e| e.y_offset)
                .unwrap_or(0.0)
        });
    let max_y =
        crate::core::scroll::max_scroll_y(state.total_content_height, state.viewport_height);
    state.scroll_controller.stop(state.scroll_y);
    state
        .smooth_scroll
        .start_navigation(state.scroll_y, y, max_y);
    if !state.smooth_scroll.is_animating {
        let new_y = state.smooth_scroll.position_y();
        state.scroll_y = new_y;
        let detection_offset = heading_active_detection_offset_y(font_size);
        let toc_task = scroll_toc_to_active(state, new_y, detection_offset);
        app.record_read_position();
        let scroll_task = operation::scroll_to(
            "content_scroll",
            operation::AbsoluteOffset { x: 0.0, y: new_y },
        );
        Task::batch([scroll_task, toc_task])
    } else {
        Task::none()
    }
}

pub fn handle_markdown_scrolled(
    app: &mut impl MarkdownHost,
    y: f32,
    viewport_height: f32,
    content_height: f32,
) -> Task<Message> {
    if app.ctrl_held() {
        return Task::none();
    }
    let font_size = app.state().font_size;
    let is_epub = matches!(app.current_content(), Some(PreviewData::Epub { .. }));
    let (is_epub_continuous, toc_target_y) = {
        let state = active_markdown_state_mut(app);
        let delta_vh = (state.viewport_height - viewport_height).abs();
        state.viewport_height = viewport_height;
        if content_height > 0.0 {
            let is_not_virtualized = state.block_y_offsets.is_empty()
                || state.block_y_offsets.len()
                    <= crate::features::markdown::view::VIRTUAL_THRESHOLD;
            if is_not_virtualized {
                state.total_content_height = content_height;
            }
        }

        let is_interrupted = state.scroll_controller.check_interruption(y);
        if !is_interrupted
            && (state.smooth_scroll.is_animating
                || state.scroll_controller.is_animating()
                || state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging)
        {
            return Task::none();
        }

        let delta_y = (state.scroll_y - y).abs();
        if delta_y < 4.0 && delta_vh < 1.0 {
            return Task::none();
        }

        state.smooth_scroll.stop(y);
        state.scroll_controller.stop(y);
        state.scroll_y = y;

        let toc_y = if state.toc_visible && !state.toc.is_empty() {
            let detection_offset = heading_active_detection_offset_y(font_size);
            let active_pos = find_active_toc_index(&state.toc, y, detection_offset);
            if active_pos != state.last_active_toc_index {
                state.last_active_toc_index = active_pos;
                active_pos.map(|pos| calculate_toc_target_scroll_y(state, pos))
            } else {
                None
            }
        } else {
            None
        };
        (is_epub, toc_y)
    };

    let epub_task = if is_epub_continuous {
        sync_epub_active_chapter_on_scroll(app, y)
    } else {
        Task::none()
    };

    let toc_task = if let Some(target_y) = toc_target_y {
        operation::scroll_to(
            "toc_scroll",
            operation::AbsoluteOffset {
                x: 0.0,
                y: target_y,
            },
        )
    } else {
        Task::none()
    };
    app.record_read_position();
    Task::batch([toc_task, epub_task])
}

pub fn handle_search_toggle(app: &mut impl MarkdownHost) -> Task<Message> {
    let s = &mut app.state_mut().markdown;
    s.toc_visible = true;
    s.sidebar_tab = crate::features::markdown::types::MarkdownSidebarTab::Search;
    s.search_visible = true;
    operation::focus("md_sidebar_search_input")
}

pub fn handle_sidebar_tab_changed(
    app: &mut impl MarkdownHost,
    tab: crate::features::markdown::types::MarkdownSidebarTab,
) -> Task<Message> {
    let s = &mut app.state_mut().markdown;
    s.sidebar_tab = tab;
    if tab == crate::features::markdown::types::MarkdownSidebarTab::Search {
        operation::focus("md_sidebar_search_input")
    } else {
        Task::none()
    }
}

pub fn handle_search_result_clicked(
    app: &mut impl MarkdownHost,
    match_idx: usize,
) -> Task<Message> {
    jump_to_search_match(app, match_idx)
}

fn jump_to_search_match(app: &mut impl MarkdownHost, match_idx: usize) -> Task<Message> {
    let s = &mut app.state_mut().markdown;
    let count = if !s.search_matches.is_empty() {
        s.search_matches.len()
    } else {
        s.search_match_blocks.len()
    };
    if count == 0 || match_idx >= count {
        return Task::none();
    }
    s.search_match_index = match_idx;
    s.search_info = format!("{}/{}", match_idx + 1, count);
    let block_idx = if let Some(m) = s.search_matches.get(match_idx) {
        m.block_index
    } else {
        s.search_match_blocks[match_idx]
    };
    let raw_block_y = s.block_y_offsets.get(block_idx).copied().unwrap_or(0.0);
    let vh = s.viewport_height;
    let offset_padding = if vh > 0.0 {
        (vh * 0.25).max(40.0)
    } else {
        40.0
    };
    let target_y = (raw_block_y - offset_padding).max(0.0);
    let max_y = crate::core::scroll::max_scroll_y(s.total_content_height, vh);
    let clamped_y = if max_y > 0.0 {
        target_y.clamp(0.0, max_y)
    } else {
        target_y
    };

    s.scroll_controller.stop(s.scroll_y);
    s.smooth_scroll
        .start_navigation(s.scroll_y, clamped_y, max_y);
    s.scroll_y = clamped_y;

    crate::features::markdown::view::window::sync_window(
        &mut s.virtual_window,
        &s.block_y_offsets,
        clamped_y,
        vh,
        crate::features::markdown::view::VIRTUAL_THRESHOLD,
    );

    operation::scroll_to(
        "content_scroll",
        operation::AbsoluteOffset {
            x: 0.0,
            y: clamped_y,
        },
    )
}

pub fn handle_search_query_changed(app: &mut impl MarkdownHost, query: String) -> Task<Message> {
    let (state, content) = app.split_state_and_content();
    let s = &mut state.markdown;
    s.search_query = query.clone();
    s.search_match_index = 0;
    if query.trim().is_empty() {
        s.search_match_count = 0;
        s.search_match_blocks.clear();
        s.search_matches.clear();
        s.search_info.clear();
    } else if let Some(PreviewData::Markdown { blocks, .. }) = content {
        let matches = super::search::search_blocks(blocks, &query);
        let count = matches.len();
        let match_blocks: Vec<usize> = matches.iter().map(|m| m.block_index).collect();
        s.search_match_count = count;
        s.search_match_blocks = match_blocks;
        s.search_matches = matches;
        s.search_info = if count > 0 {
            format!("1/{}", count)
        } else {
            String::new()
        };
    }
    Task::none()
}

pub fn handle_search_next(app: &mut impl MarkdownHost) -> Task<Message> {
    let count = if !app.state().markdown.search_matches.is_empty() {
        app.state().markdown.search_matches.len()
    } else {
        app.state().markdown.search_match_blocks.len()
    };
    if count > 0 {
        let next_idx = (app.state().markdown.search_match_index + 1) % count;
        return jump_to_search_match(app, next_idx);
    }
    Task::none()
}

pub fn handle_search_prev(app: &mut impl MarkdownHost) -> Task<Message> {
    let count = if !app.state().markdown.search_matches.is_empty() {
        app.state().markdown.search_matches.len()
    } else {
        app.state().markdown.search_match_blocks.len()
    };
    if count > 0 {
        let prev_idx = if app.state().markdown.search_match_index == 0 {
            count - 1
        } else {
            app.state().markdown.search_match_index - 1
        };
        return jump_to_search_match(app, prev_idx);
    }
    Task::none()
}

pub fn handle_search_closed(app: &mut impl MarkdownHost) -> Task<Message> {
    let s = &mut app.state_mut().markdown;
    s.search_visible = false;
    s.search_query.clear();
    s.search_match_count = 0;
    s.search_match_index = 0;
    s.search_match_blocks.clear();
    s.search_matches.clear();
    s.search_info.clear();
    s.sidebar_tab = crate::features::markdown::types::MarkdownSidebarTab::Toc;
    Task::none()
}

pub fn handle_selection_changed(
    app: &mut impl MarkdownHost,
    selected: Option<String>,
) -> Task<Message> {
    active_markdown_state_mut(app).selected_text = selected;
    Task::none()
}

pub fn handle_selection_drag_start(
    app: &mut impl MarkdownHost,
    block: usize,
    offset: usize,
) -> Task<Message> {
    if !app.state_mut().selection_menu.is_busy() {
        app.state_mut().selection_menu.hide();
    }
    let s = active_markdown_state_mut(app);
    if s.is_dragging_selection && s.selection_range.is_some() {
        return handle_selection_drag_update(app, block, offset);
    }
    let start_pt = crate::core::SelectionPoint { block, offset };
    s.selection_range = Some(crate::core::SelectionRange {
        start: start_pt,
        end: start_pt,
    });
    s.is_dragging_selection = true;
    s.selected_text = None;
    s.selection_started_in_press = true;
    Task::none()
}

pub fn handle_selection_drag_update(
    app: &mut impl MarkdownHost,
    block: usize,
    offset: usize,
) -> Task<Message> {
    let pt = crate::core::SelectionPoint { block, offset };
    let s = active_markdown_state_mut(app);
    if s.selection_range.is_none() {
        s.selection_range = Some(crate::core::SelectionRange { start: pt, end: pt });
        s.is_dragging_selection = true;
    } else if let Some(range) = &mut s.selection_range {
        range.end = pt;
    }
    // Note: Do not reconstruct full selected_text string during drag to prevent 60fps rebuild/allocation lag.
    // Text is reconstructed on drag_end or Ctrl+C.
    Task::none()
}

pub fn handle_selection_drag_end(app: &mut impl MarkdownHost) -> Task<Message> {
    let s = active_markdown_state_mut(app);
    s.is_dragging_selection = false;
    s.auto_scroll_delta = None;
    if let Some(range) = s.selection_range
        && (range.start.block, range.start.offset) == (range.end.block, range.end.offset)
    {
        s.selection_range = None;
        s.selected_text = None;
    }
    update_selected_text_from_range(app);

    // Don't overwrite the popup while a background action is loading or streaming.
    if app.state().selection_menu.is_busy() {
        return Task::none();
    }

    if app.state().config.selection_menu.enabled
        && let Some(text) = active_markdown_state(app).selected_text.as_deref()
    {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let pos = app
                .state()
                .last_cursor_position
                .unwrap_or(iced::Point::new(100.0, 100.0));
            app.state_mut().selection_menu =
                crate::core::selection_action::SelectionMenuState::Toolbar {
                    pos,
                    selected_text: trimmed.to_string(),
                };
        }
    }
    Task::none()
}

pub fn handle_selection_clear(app: &mut impl MarkdownHost) -> Task<Message> {
    if !app.state_mut().selection_menu.is_busy() {
        app.state_mut().selection_menu.hide();
    }
    let s = active_markdown_state_mut(app);
    s.selection_range = None;
    s.is_dragging_selection = false;
    s.auto_scroll_delta = None;
    s.selected_text = None;
    Task::none()
}

pub fn handle_select_all(app: &mut impl MarkdownHost) -> Task<Message> {
    let blocks: &[Block] = match &app.current_content() {
        Some(PreviewData::Markdown { blocks, .. }) => blocks.as_slice(),
        Some(PreviewData::Epub { .. }) => app
            .state()
            .epub
            .active_blocks(app.state().config.ui.epub_reading_mode),
        _ => return Task::none(),
    };

    if blocks.is_empty() {
        return Task::none();
    }
    let lines = collect_indexed_lines(blocks);
    let Some((&last_block, _)) = lines.last_key_value() else {
        return Task::none();
    };
    let range = crate::core::SelectionRange {
        start: crate::core::SelectionPoint {
            block: 0,
            offset: 0,
        },
        end: crate::core::SelectionPoint {
            block: last_block,
            offset: 999_999,
        },
    };
    let text = extract_lines_from_indexed_map(&lines, range.start, range.end);

    let s = active_markdown_state_mut(app);
    s.selection_range = Some(range);
    s.is_dragging_selection = false;
    s.auto_scroll_delta = None;
    s.selected_text = text;
    Task::none()
}

pub fn handle_auto_scroll_tick(app: &mut impl MarkdownHost) -> Task<Message> {
    let Some(delta) = active_markdown_state(app).auto_scroll_delta else {
        return Task::none();
    };

    let s = active_markdown_state_mut(app);
    let new_y = (s.scroll_y + delta).max(0.0);
    s.scroll_y = new_y;
    s.scroll_controller.stop(new_y);
    s.smooth_scroll.stop(new_y);

    let total_blocks = match &app.current_content() {
        Some(PreviewData::Markdown { blocks, .. }) => blocks.len(),
        Some(PreviewData::Epub { .. }) => app
            .state()
            .epub
            .active_blocks(app.state().config.ui.epub_reading_mode)
            .len(),
        _ => 0,
    };
    if total_blocks > 0 {
        let target_block = if delta > 0.0 {
            (total_blocks - 1) * 1000
        } else {
            0
        };
        let target_offset = if delta > 0.0 { 999_999 } else { 0 };

        let s = active_markdown_state_mut(app);
        if let Some(range) = &mut s.selection_range {
            range.end = crate::core::SelectionPoint {
                block: target_block,
                offset: target_offset,
            };
            update_selected_text_from_range(app);
        }
    }

    iced::widget::operation::scroll_to(
        "content_scroll",
        iced::widget::operation::AbsoluteOffset { x: 0.0, y: new_y },
    )
}

pub fn start_smooth_scroll(state: &mut crate::core::MarkdownState, target_y: f32) {
    let max_y =
        crate::core::scroll::max_scroll_y(state.total_content_height, state.viewport_height);
    state.scroll_controller.stop(state.scroll_y);
    state
        .smooth_scroll
        .start_navigation(state.scroll_y, target_y, max_y);
}

pub fn handle_table_scrolled(
    app: &mut impl MarkdownHost,
    block_index: usize,
    x: f32,
) -> Task<Message> {
    let state = active_markdown_state_mut(app);
    state.table_scroll_offsets.insert(block_index, x);
    Task::none()
}

fn find_table_under_cursor<'a>(
    blocks: &'a [Block],
    state: &crate::core::MarkdownState,
    cursor: iced::Point,
) -> Option<(usize, &'a crate::parsers::markdown::TableBlock)> {
    if state.block_y_offsets.is_empty() {
        return None;
    }

    let pad_top = crate::parsers::markdown::layout_constants::CONTENT_PADDING;
    let page_y = cursor.y + state.scroll_y - pad_top;
    if page_y < 0.0 {
        return None;
    }

    // Binary search the block index whose offset is <= page_y
    let block_idx = match state.block_y_offsets.binary_search_by(|probe| {
        probe
            .partial_cmp(&page_y)
            .unwrap_or(std::cmp::Ordering::Equal)
    }) {
        Ok(idx) => idx,
        Err(idx) => idx.saturating_sub(1),
    };

    if block_idx >= blocks.len() {
        return None;
    }

    // Check if the block is indeed a Table
    if let Block::Table(table) = &blocks[block_idx] {
        let block_top = state.block_y_offsets[block_idx];
        let block_height = state
            .block_layouts
            .get(block_idx)
            .map_or(0.0, |l| l.effective_height());
        let block_bottom = block_top + block_height;

        if page_y >= block_top && page_y <= block_bottom {
            return Some((block_idx, table));
        }
    }

    None
}

pub fn handle_smooth_wheel_scrolled(
    app: &mut impl MarkdownHost,
    delta: iced::mouse::ScrollDelta,
) -> Task<Message> {
    let win_w = app.state().current_window_size.width;
    let win_h = app.state().current_window_size.height;
    if app.state().selection_menu.is_cursor_inside(
        app.state().last_cursor_position,
        win_w,
        win_h,
        &app.state().config.selection_menu.custom_actions,
    ) {
        return Task::none();
    }
    if app.ctrl_held() {
        return Task::none();
    }

    let font_size = app.state().font_size;
    let state = active_markdown_state_mut(app);
    if state.viewport_height <= 0.0 {
        return Task::none();
    }
    let vh = state.viewport_height;
    let extent = crate::core::scroll::ViewportExtent {
        content_height: state.total_content_height,
        viewport_height: vh,
    };
    let max_y = extent.max_scroll_y();

    match delta {
        iced::mouse::ScrollDelta::Lines { x, y } => {
            let (x, y) = if app.shift_held() && x.abs() <= f32::EPSILON && y.abs() > f32::EPSILON {
                (y, 0.0)
            } else {
                (x, y)
            };
            let mut table_task = Task::none();
            if x.abs() > f32::EPSILON
                && let Some(cursor) = app.state().last_cursor_position
            {
                let maybe_table_info = match &app.current_content() {
                    Some(PreviewData::Markdown { blocks, .. }) => {
                        let state = &app.state().markdown;
                        find_table_under_cursor(blocks, state, cursor)
                            .map(|(idx, tbl)| (idx, tbl.clone()))
                    }
                    Some(PreviewData::Epub { .. }) => {
                        let blocks = app
                            .state()
                            .epub
                            .active_blocks(app.state().config.ui.epub_reading_mode);
                        let state = &app.state().epub.markdown_state;
                        find_table_under_cursor(blocks, state, cursor)
                            .map(|(idx, tbl)| (idx, tbl.clone()))
                    }
                    _ => None,
                };

                if let Some((table_idx, table)) = maybe_table_info {
                    let content_w = (win_w - 60.0).max(100.0);
                    let total_table_w =
                        crate::features::markdown::view::components::estimate_table_total_width(
                            &table, font_size, content_w,
                        );
                    let max_scroll_x = (total_table_w - content_w).max(0.0);
                    let state = active_markdown_state_mut(app);
                    let curr_x = state
                        .table_scroll_offsets
                        .get(&table_idx)
                        .copied()
                        .unwrap_or(0.0);
                    let step_x = -x * (font_size * 4.0);
                    let next_x = (curr_x + step_x).clamp(0.0, max_scroll_x);

                    if (next_x - curr_x).abs() > f32::EPSILON {
                        state.table_scroll_offsets.insert(table_idx, next_x);
                        table_task = iced::widget::operation::scroll_to(
                            crate::features::markdown::view::components::table_scroll_id(table_idx),
                            iced::widget::operation::AbsoluteOffset { x: next_x, y: 0.0 },
                        );
                    }
                }
            }

            let state = active_markdown_state_mut(app);
            if y.abs() > f32::EPSILON {
                state.scroll_controller.stop(state.scroll_y);
                let line_height =
                    (vh * crate::core::scroll::WHEEL_SCROLL_VIEWPORT_FRACTION).clamp(50.0, 240.0);
                let prev_y = state.scroll_y;
                let step = -y * line_height;
                state.smooth_scroll.start_interactive(prev_y, step, max_y);
                if !state.smooth_scroll.is_animating() {
                    let new_y = state.smooth_scroll.position_y();
                    if (new_y - prev_y).abs() > f32::EPSILON {
                        state.scroll_y = new_y;
                        let scroll_task = iced::widget::operation::scroll_to(
                            "content_scroll",
                            iced::widget::operation::AbsoluteOffset { x: 0.0, y: new_y },
                        );
                        let detection_offset = heading_active_detection_offset_y(font_size);
                        let toc_task = scroll_toc_to_active(state, new_y, detection_offset);
                        let epub_task = sync_epub_active_chapter_on_scroll(app, new_y);
                        app.record_read_position();
                        return Task::batch([scroll_task, toc_task, epub_task, table_task]);
                    }
                }
            }
            table_task
        }
        iced::mouse::ScrollDelta::Pixels { x, y } => {
            let (x, y) = if app.shift_held() && x.abs() <= f32::EPSILON && y.abs() > f32::EPSILON {
                (y, 0.0)
            } else {
                (x, y)
            };
            let mut table_task = Task::none();
            let scaled_delta_x = -x * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER;
            let scaled_delta_y = -y * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER;

            if scaled_delta_x.abs() > f32::EPSILON
                && let Some(cursor) = app.state().last_cursor_position
            {
                let content_w = (win_w - 60.0).max(100.0);
                let maybe_table_info = match &app.current_content() {
                    Some(PreviewData::Markdown { blocks, .. }) => {
                        let state = &app.state().markdown;
                        find_table_under_cursor(blocks, state, cursor).map(|(idx, tbl)| {
                            let w = crate::features::markdown::view::components::estimate_table_total_width(
                                tbl, font_size, content_w,
                            );
                            (idx, w)
                        })
                    }
                    Some(PreviewData::Epub { .. }) => {
                        let blocks = app
                            .state()
                            .epub
                            .active_blocks(app.state().config.ui.epub_reading_mode);
                        let state = &app.state().epub.markdown_state;
                        find_table_under_cursor(blocks, state, cursor).map(|(idx, tbl)| {
                            let w = crate::features::markdown::view::components::estimate_table_total_width(
                                tbl, font_size, content_w,
                            );
                            (idx, w)
                        })
                    }
                    _ => None,
                };

                if let Some((table_idx, total_table_w)) = maybe_table_info {
                    let content_w = match &app.current_content() {
                        Some(PreviewData::Markdown { .. }) => app.state().markdown_content_width(),
                        Some(PreviewData::Epub { .. }) => app.state().epub_content_width(),
                        _ => win_w - 60.0,
                    };
                    let max_scroll_x = (total_table_w - content_w).max(0.0);
                    let state = active_markdown_state_mut(app);
                    let curr_x = state
                        .table_scroll_offsets
                        .get(&table_idx)
                        .copied()
                        .unwrap_or(0.0);
                    let next_x = (curr_x + scaled_delta_x).clamp(0.0, max_scroll_x);

                    if (next_x - curr_x).abs() > f32::EPSILON {
                        state.table_scroll_offsets.insert(table_idx, next_x);
                        table_task = iced::widget::operation::scroll_to(
                            crate::features::markdown::view::components::table_scroll_id(table_idx),
                            iced::widget::operation::AbsoluteOffset { x: next_x, y: 0.0 },
                        );
                    }
                }
            }

            let now = std::time::Instant::now();
            let state = active_markdown_state_mut(app);
            state.scroll_controller.set_position_y(state.scroll_y);
            state.scroll_controller.handle_input(
                crate::core::scroll::ScrollInput::Motion {
                    delta_x: scaled_delta_x,
                    delta_y: scaled_delta_y,
                    time: now,
                },
                extent,
            );

            let new_y = state.scroll_controller.position_y();
            state.scroll_y = new_y;
            state.smooth_scroll.stop(new_y);

            let scroll_task = iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: new_y },
            );
            let detection_offset = heading_active_detection_offset_y(font_size);
            let toc_task = scroll_toc_to_active(state, new_y, detection_offset);
            let epub_task = sync_epub_active_chapter_on_scroll(app, new_y);
            app.record_read_position();
            Task::batch([scroll_task, toc_task, epub_task, table_task])
        }
    }
}

pub(crate) fn sync_epub_active_chapter_on_scroll(
    app: &mut impl MarkdownHost,
    current_y: f32,
) -> Task<Message> {
    if matches!(app.current_content(), Some(PreviewData::Epub { .. }))
        && app.state().config.ui.epub_reading_mode
            == crate::core::config::EpubReadingMode::Continuous
        && !app.state().epub.chapter_block_offsets.is_empty()
    {
        let offsets = &app.state().epub.markdown_state.block_y_offsets;
        let detection_offset = heading_active_detection_offset_y(app.state().font_size);
        let target_y = current_y + detection_offset;
        let visible_block_idx = match offsets.binary_search_by(|probe| {
            probe
                .partial_cmp(&target_y)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            Ok(idx) => idx,
            Err(idx) => idx.saturating_sub(1),
        };

        let target_offsets = if !app.state().epub.chapter_target_offsets.is_empty() {
            &app.state().epub.chapter_target_offsets
        } else {
            &app.state().epub.chapter_block_offsets
        };

        let next_idx = target_offsets.partition_point(|&offset| offset <= visible_block_idx);
        let ch_idx = next_idx
            .saturating_sub(1)
            .min(app.state().epub.chapters.len().saturating_sub(1));

        let prev_active = app.state_mut().epub.active_chapter;
        app.state_mut().epub.active_chapter = ch_idx;

        // Auto-expand ancestors if newly active or previously collapsed
        if ch_idx < app.state().epub.chapters.len() {
            let mut curr_level = app.state().epub.chapters[ch_idx].level;
            for parent_idx in (0..ch_idx).rev() {
                let p_level = app.state().epub.chapters[parent_idx].level;
                if p_level < curr_level {
                    app.state_mut().epub.collapsed_chapters.remove(&parent_idx);
                    curr_level = p_level;
                    if p_level <= 1 {
                        break;
                    }
                }
            }
        }

        // Only dispatch sidebar scroll when active chapter changes or sidebar is visible
        if prev_active != ch_idx && app.state().epub.sidebar_visible {
            let target_sidebar_y =
                crate::features::epub::view::sidebar::calculate_chapter_target_scroll_y(
                    &app.state().epub,
                    ch_idx,
                );
            return operation::scroll_to(
                "chapter_scroll",
                operation::AbsoluteOffset {
                    x: 0.0,
                    y: target_sidebar_y,
                },
            );
        }
    }
    Task::none()
}

pub fn handle_smooth_scroll_tick(
    app: &mut impl MarkdownHost,
    now: std::time::Instant,
) -> Task<Message> {
    let font_size = app.state().font_size;
    let state = active_markdown_state_mut(app);
    let extent = crate::core::scroll::ViewportExtent {
        content_height: state.total_content_height,
        viewport_height: state.viewport_height,
    };
    let max_y = extent.max_scroll_y();

    // 1. Check ScrollController (touchpad kinetic fling, spring physics & robust timeout)
    if (state.scroll_controller.is_animating()
        || state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging)
        && let Some(next_y) = state.scroll_controller.update(now, extent)
    {
        state.scroll_y = next_y;
        state.smooth_scroll.stop(next_y);
        let is_finished = !state.scroll_controller.is_animating();

        let scroll_task = if is_finished && next_y >= max_y - 1.0 {
            iced::widget::operation::snap_to(
                "content_scroll",
                iced::widget::operation::RelativeOffset { x: 0.0, y: 1.0 },
            )
        } else if is_finished && next_y <= 0.5 {
            state.scroll_y = 0.0;
            state.scroll_controller.stop(0.0);
            iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: 0.0 },
            )
        } else {
            iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: next_y },
            )
        };

        let detection_offset = heading_active_detection_offset_y(font_size);
        let toc_task = scroll_toc_to_active(state, next_y, detection_offset);
        let epub_task = sync_epub_active_chapter_on_scroll(app, next_y);

        if is_finished {
            app.record_read_position();
        }

        return Task::batch([scroll_task, toc_task, epub_task]);
    }

    // 2. Check SmoothScroller (smooth lines and keyboard navigation)
    let target_y = state.smooth_scroll.target_y();
    if let Some(next_y) = state.smooth_scroll.tick(state.scroll_y, now, max_y) {
        state.scroll_y = next_y;
        state.scroll_controller.set_position_y(next_y);
        let is_finished = !state.smooth_scroll.is_animating;

        let scroll_task = if is_finished {
            if target_y >= max_y - 1.0 {
                operation::snap_to(
                    "content_scroll",
                    operation::RelativeOffset { x: 0.0, y: 1.0 },
                )
            } else if target_y <= 0.5 {
                state.scroll_y = 0.0;
                state.smooth_scroll.stop(0.0);
                operation::scroll_to(
                    "content_scroll",
                    operation::AbsoluteOffset { x: 0.0, y: 0.0 },
                )
            } else {
                iced::widget::operation::scroll_to(
                    "content_scroll",
                    iced::widget::operation::AbsoluteOffset { x: 0.0, y: next_y },
                )
            }
        } else {
            iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: next_y },
            )
        };

        let detection_offset = heading_active_detection_offset_y(font_size);
        let toc_task = scroll_toc_to_active(state, next_y, detection_offset);
        let epub_task = sync_epub_active_chapter_on_scroll(app, next_y);

        if is_finished {
            app.record_read_position();
        }

        Task::batch([scroll_task, toc_task, epub_task])
    } else {
        Task::none()
    }
}

pub fn handle_touchpad_gesture_ended(
    _app: &mut impl MarkdownHost,
    _event_time: std::time::Instant,
) -> Task<Message> {
    Task::none()
}

pub(crate) fn update_selected_text_from_range(app: &mut impl MarkdownHost) {
    let range = active_markdown_state(app).selection_range;
    let Some(range) = range else {
        return;
    };
    let selected = match &app.current_content() {
        Some(PreviewData::Markdown { blocks, .. }) => build_selected_text(blocks, range),
        Some(PreviewData::Epub { .. }) => {
            let blocks = app
                .state()
                .epub
                .active_blocks(app.state().config.ui.epub_reading_mode);
            build_selected_text(blocks, range)
        }
        _ => None,
    };
    active_markdown_state_mut(app).selected_text = selected;
}

struct CopyLine {
    prefix: Option<String>,
    text: String,
    suffix: Option<String>,
    blank_before: bool,
    table_separator: Option<String>,
}

fn table_separator_line(num_cols: usize) -> String {
    let mut s = String::with_capacity(num_cols * 4 + 2);
    s.push('|');
    for _ in 0..num_cols.max(1) {
        s.push_str("---|");
    }
    s
}

pub(crate) fn char_boundary(text: &str, idx: usize) -> usize {
    let mut i = idx.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn collect_indexed_lines(blocks: &[Block]) -> std::collections::BTreeMap<usize, CopyLine> {
    let mut indexed_blocks: std::collections::BTreeMap<usize, CopyLine> =
        std::collections::BTreeMap::new();
    for (i, block) in blocks.iter().enumerate() {
        let mut next_idx = index_block_base(i);
        collect_indexed_plain_texts(&mut next_idx, block, &mut indexed_blocks);
    }
    indexed_blocks
}

pub(crate) fn build_selected_text(
    blocks: &[Block],
    range: crate::core::SelectionRange,
) -> Option<String> {
    let (start_pt, end_pt) =
        if (range.start.block, range.start.offset) <= (range.end.block, range.end.offset) {
            (range.start, range.end)
        } else {
            (range.end, range.start)
        };

    let indexed_blocks = collect_indexed_lines(blocks);
    extract_lines_from_indexed_map(&indexed_blocks, start_pt, end_pt)
}

fn extract_lines_from_indexed_map(
    indexed_blocks: &std::collections::BTreeMap<usize, CopyLine>,
    start_pt: crate::core::SelectionPoint,
    end_pt: crate::core::SelectionPoint,
) -> Option<String> {
    let mut result = String::new();
    let mut first_line = true;
    let mut prev_blk_idx: Option<usize> = None;
    for (&blk_idx, line) in indexed_blocks {
        if blk_idx < start_pt.block || blk_idx > end_pt.block {
            continue;
        }

        let is_start = blk_idx == start_pt.block;
        let is_end = blk_idx == end_pt.block;

        let text = &line.text;
        let (include_prefix, include_suffix, slice_start, slice_end) = if is_start && is_end {
            let start = char_boundary(text, start_pt.offset);
            let end = char_boundary(text, end_pt.offset);
            (start == 0, end >= text.len(), start, end)
        } else if is_start {
            let start = char_boundary(text, start_pt.offset);
            (start == 0, true, start, text.len())
        } else if is_end {
            let end = char_boundary(text, end_pt.offset);
            (true, end >= text.len(), 0, end)
        } else {
            (true, true, 0, text.len())
        };

        let slice = if slice_start < slice_end {
            &text[slice_start..slice_end]
        } else {
            ""
        };

        let is_table_cell_continuation = match prev_blk_idx {
            Some(prev) => {
                (blk_idx == prev + 1)
                    && (blk_idx % 1000 != 0)
                    && line.prefix.as_deref() == Some(" | ")
            }
            None => false,
        };

        if !first_line {
            if line.blank_before {
                result.push_str("\n\n");
            } else if !is_table_cell_continuation && !result.ends_with('\n') {
                result.push('\n');
            }
        }

        if let Some(separator) = &line.table_separator
            && prev_blk_idx == Some(blk_idx - 1)
        {
            result.push_str(separator);
            result.push('\n');
        }

        if include_prefix && let Some(p) = &line.prefix {
            result.push_str(p);
        }
        result.push_str(slice);
        if include_suffix && let Some(s) = &line.suffix {
            result.push_str(s);
        }
        first_line = false;
        prev_blk_idx = Some(blk_idx);
    }

    if result.is_empty() {
        None
    } else {
        Some(result)
    }
}

fn index_block_base(index: usize) -> usize {
    index * 1000
}

#[inline]
fn alloc_index(next_idx: &mut usize) -> usize {
    let idx = *next_idx;
    *next_idx += 1;
    idx
}

fn collect_indexed_plain_texts(
    next_idx: &mut usize,
    block: &crate::parsers::markdown::Block,
    map: &mut std::collections::BTreeMap<usize, CopyLine>,
) {
    match block {
        crate::parsers::markdown::Block::Frontmatter(entries) => {
            for (key, value) in entries {
                let blk = alloc_index(next_idx);
                map.insert(
                    blk,
                    CopyLine {
                        prefix: None,
                        text: format!("{key}: {value}"),
                        suffix: None,
                        blank_before: false,
                        table_separator: None,
                    },
                );
            }
        }
        crate::parsers::markdown::Block::Heading { level, content, .. } => {
            let blk = alloc_index(next_idx);
            let hashes = "#".repeat((*level as usize).min(6));
            let text = crate::parsers::markdown::flatten_inlines_visual(content);
            map.insert(
                blk,
                CopyLine {
                    prefix: Some(format!("{hashes} ")),
                    text,
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
        }
        crate::parsers::markdown::Block::Paragraph(content) => {
            if !crate::parsers::markdown::is_standalone_anchor_block(block) {
                let blk = alloc_index(next_idx);
                let text = crate::parsers::markdown::flatten_inlines_visual(content);
                if !text.is_empty() {
                    map.insert(
                        blk,
                        CopyLine {
                            prefix: None,
                            text,
                            suffix: None,
                            blank_before: false,
                            table_separator: None,
                        },
                    );
                }
            }
        }
        crate::parsers::markdown::Block::CodeBlock { lang, code, .. } => {
            let lang_str = lang.as_deref().unwrap_or("");
            let open_idx = alloc_index(next_idx);
            map.insert(
                open_idx,
                CopyLine {
                    prefix: None,
                    text: format!("```{lang_str}"),
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
            let code_idx = alloc_index(next_idx);
            map.insert(
                code_idx,
                CopyLine {
                    prefix: None,
                    text: code.clone(),
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
            let close_idx = alloc_index(next_idx);
            map.insert(
                close_idx,
                CopyLine {
                    prefix: None,
                    text: "```".to_string(),
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
        }
        crate::parsers::markdown::Block::List {
            ordered,
            start_number,
            items,
        } => {
            collect_list_plain_texts(next_idx, *ordered, *start_number, items, map, 0);
        }
        crate::parsers::markdown::Block::Quote(sub_blocks) => {
            collect_quote_plain_texts(next_idx, sub_blocks, map, "> ");
        }
        crate::parsers::markdown::Block::Alert { content, .. } => {
            for sub_block in content {
                collect_indexed_plain_texts(next_idx, sub_block, map);
            }
        }
        crate::parsers::markdown::Block::FootnoteDefinition { content, .. } => {
            for sub_block in content {
                collect_indexed_plain_texts(next_idx, sub_block, map);
            }
        }
        crate::parsers::markdown::Block::Mermaid { lines, .. } => {
            let open_idx = alloc_index(next_idx);
            map.insert(
                open_idx,
                CopyLine {
                    prefix: None,
                    text: "```mermaid".to_string(),
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
            for line in lines {
                let line_idx = alloc_index(next_idx);
                map.insert(
                    line_idx,
                    CopyLine {
                        prefix: None,
                        text: line.clone(),
                        suffix: None,
                        blank_before: false,
                        table_separator: None,
                    },
                );
            }
            let close_idx = alloc_index(next_idx);
            map.insert(
                close_idx,
                CopyLine {
                    prefix: None,
                    text: "```".to_string(),
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
        }
        crate::parsers::markdown::Block::Table(table) => {
            let col_count = if table.headers.is_empty() {
                table.rows.first().map_or(1, |r| r.len())
            } else {
                table.headers.len()
            };
            let num_cols = if col_count == 0 { 1 } else { col_count };

            for (i, header) in table.headers.iter().enumerate() {
                let cell_idx = alloc_index(next_idx);
                let text = crate::parsers::markdown::flatten_inlines_visual(&header.content);
                let prefix = if i == 0 { "| " } else { " | " };
                let suffix = if i + 1 == table.headers.len() {
                    Some(" |".to_string())
                } else {
                    None
                };
                map.insert(
                    cell_idx,
                    CopyLine {
                        prefix: Some(prefix.to_string()),
                        text,
                        suffix,
                        blank_before: false,
                        table_separator: None,
                    },
                );
            }

            for (row_idx, row_data) in table.rows.iter().enumerate() {
                let num_cells = row_data.len();
                for (j, cell) in row_data.iter().enumerate() {
                    let cell_idx = alloc_index(next_idx);
                    let text = crate::parsers::markdown::flatten_inlines_visual(&cell.content);
                    let prefix = if j == 0 { "| " } else { " | " };
                    let suffix = if j + 1 == num_cells {
                        Some(" |".to_string())
                    } else {
                        None
                    };
                    let separator = if row_idx == 0 && j == 0 {
                        Some(table_separator_line(num_cols))
                    } else {
                        None
                    };
                    map.insert(
                        cell_idx,
                        CopyLine {
                            prefix: Some(prefix.to_string()),
                            text,
                            suffix,
                            blank_before: false,
                            table_separator: separator,
                        },
                    );
                }
            }
        }
        crate::parsers::markdown::Block::StyledHtml { text, style } => {
            if style.display != crate::features::common::parser::css::Display::None
                && !style.is_hidden
            {
                let blk = alloc_index(next_idx);
                map.insert(
                    blk,
                    CopyLine {
                        prefix: None,
                        text: text.clone(),
                        suffix: None,
                        blank_before: false,
                        table_separator: None,
                    },
                );
            }
        }
        crate::parsers::markdown::Block::Html(html) => {
            let trimmed = html.trim();
            if !crate::parsers::markdown::is_empty_anchor_html(trimmed)
                && !(trimmed.starts_with("<!--") && trimmed.ends_with("-->"))
            {
                let blk = alloc_index(next_idx);
                map.insert(
                    blk,
                    CopyLine {
                        prefix: None,
                        text: html.clone(),
                        suffix: None,
                        blank_before: false,
                        table_separator: None,
                    },
                );
            }
        }
        crate::parsers::markdown::Block::Math(latex) => {
            let blk = alloc_index(next_idx);
            let rendered_text =
                crate::features::markdown::view::components::inline_spans::render_latex_to_text(
                    latex,
                );
            map.insert(
                blk,
                CopyLine {
                    prefix: None,
                    text: format!("$$\n{rendered_text}\n$$"),
                    suffix: None,
                    blank_before: true,
                    table_separator: None,
                },
            );
        }
        crate::parsers::markdown::Block::Image { .. }
        | crate::parsers::markdown::Block::InlineFlow { .. }
        | crate::parsers::markdown::Block::HorizontalRule => {}
    }
}

fn collect_list_plain_texts(
    next_idx: &mut usize,
    ordered: bool,
    start_number: u64,
    items: &[crate::parsers::markdown::ListItem],
    map: &mut std::collections::BTreeMap<usize, CopyLine>,
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    for (idx, item) in items.iter().enumerate() {
        let has_direct_content =
            !item.content.is_empty() || item.is_task.is_some() || item.sub_blocks.is_empty();

        if has_direct_content {
            let item_blk = alloc_index(next_idx);
            let raw_prefix = if let Some(checked) = item.is_task {
                if checked {
                    "[x] ".to_string()
                } else {
                    "[ ] ".to_string()
                }
            } else if ordered {
                format!("{}. ", start_number + idx as u64)
            } else {
                "- ".to_string()
            };
            let prefix = format!("{indent}{raw_prefix}");
            let text = crate::parsers::markdown::flatten_inlines_visual(&item.content);
            map.insert(
                item_blk,
                CopyLine {
                    prefix: Some(prefix),
                    text,
                    suffix: None,
                    blank_before: false,
                    table_separator: None,
                },
            );
        }

        let next_depth = if has_direct_content { depth + 1 } else { depth };
        for sub_block in item.sub_blocks.iter() {
            if let crate::parsers::markdown::Block::List {
                ordered: sub_ord,
                start_number: sub_start,
                items: sub_items,
            } = sub_block
            {
                collect_list_plain_texts(
                    next_idx, *sub_ord, *sub_start, sub_items, map, next_depth,
                );
            } else {
                collect_indexed_plain_texts(next_idx, sub_block, map);
            }
        }
    }
}

fn collect_quote_plain_texts(
    next_idx: &mut usize,
    sub_blocks: &[crate::parsers::markdown::Block],
    map: &mut std::collections::BTreeMap<usize, CopyLine>,
    quote_prefix: &str,
) {
    for sub_block in sub_blocks {
        let before = map.len();

        if let crate::parsers::markdown::Block::Quote(inner_blocks) = sub_block {
            let inner_prefix = format!("{quote_prefix}> ");
            collect_quote_plain_texts(next_idx, inner_blocks, map, &inner_prefix);
        } else {
            collect_indexed_plain_texts(next_idx, sub_block, map);
        }

        for k in map.keys().skip(before).copied().collect::<Vec<_>>() {
            if let Some(line) = map.get_mut(&k) {
                line.prefix = Some(match line.prefix.take() {
                    Some(p) => format!("{quote_prefix}{p}"),
                    None => quote_prefix.to_string(),
                });
            }
        }
    }
}

pub const FONT_MIN: f32 = 8.0;
pub const FONT_MAX: f32 = 48.0;

pub fn zoom_markdown_font(app: &mut impl MarkdownHost, direction: f32) -> Option<Task<Message>> {
    let target = app.state().font_size + direction;
    rescale_markdown_font(app, target)
}

pub fn rescale_markdown_font(app: &mut impl MarkdownHost, new_size: f32) -> Option<Task<Message>> {
    let old_size = app.state().font_size;
    let new_size = new_size.clamp(FONT_MIN, FONT_MAX);
    if (new_size - old_size).abs() < f32::EPSILON {
        return Some(Task::none());
    }
    app.state_mut().font_size = new_size;

    app.commit_config_change("markdown config updated");

    app.state_mut()
        .toasts
        .retain(|t| !t.message.starts_with("Font Size:"));
    let toast = app.show_toast(format!("Font Size: {:.0}px", new_size));

    let (state, content) = app.split_state_and_content();
    let scroll_task = match content {
        Some(PreviewData::Markdown { blocks, .. }) => {
            let content_width = state.markdown_content_width();
            let new_scroll_y = crate::features::markdown::rescale_and_update_markdown_layout(
                &mut state.markdown,
                blocks,
                old_size,
                new_size,
                content_width,
            );
            iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset {
                    x: 0.0,
                    y: new_scroll_y,
                },
            )
        }
        Some(PreviewData::Epub { .. }) => {
            let epub_content_width = app.state().epub_content_width();
            let reading_mode = app.state_mut().config.ui.epub_reading_mode;
            let epub = &mut app.state_mut().epub;
            let blocks = if reading_mode == crate::core::config::EpubReadingMode::Continuous {
                epub.continuous_blocks.as_slice()
            } else {
                let active_chapter = epub.active_chapter;
                epub.chapters
                    .get(active_chapter)
                    .map_or([].as_slice(), |c| c.blocks.as_slice())
            };
            if !blocks.is_empty() {
                let new_scroll_y = crate::features::markdown::rescale_and_update_markdown_layout(
                    &mut epub.markdown_state,
                    blocks,
                    old_size,
                    new_size,
                    epub_content_width,
                );
                iced::widget::operation::scroll_to(
                    "content_scroll",
                    iced::widget::operation::AbsoluteOffset {
                        x: 0.0,
                        y: new_scroll_y,
                    },
                )
            } else {
                Task::none()
            }
        }
        _ => Task::none(),
    };

    Some(Task::batch([scroll_task, toast]))
}

pub const MIN_PAGE_WIDTH: f32 = 400.0;
pub const MAX_PAGE_WIDTH: f32 = 2400.0;
pub const PAGE_WIDTH_STEP: f32 = 40.0;
pub const DEFAULT_PAGE_WIDTH: f32 = 820.0;

pub fn zoom_markdown_page_width(app: &mut impl MarkdownHost, delta: f32) -> Option<Task<Message>> {
    let current_width = app
        .state()
        .markdown_max_text_width()
        .unwrap_or(DEFAULT_PAGE_WIDTH);
    let target = (current_width + delta).clamp(MIN_PAGE_WIDTH, MAX_PAGE_WIDTH);
    rescale_markdown_page_width(app, target)
}

pub fn rescale_markdown_page_width(
    app: &mut impl MarkdownHost,
    new_width: f32,
) -> Option<Task<Message>> {
    let old_width = app.state().config.ui.max_text_width;
    let clamped_width = new_width.clamp(MIN_PAGE_WIDTH, MAX_PAGE_WIDTH);
    if let Some(old) = old_width
        && (clamped_width - old).abs() < f32::EPSILON
    {
        return Some(Task::none());
    }
    app.state_mut().config.ui.max_text_width = Some(clamped_width);

    app.commit_config_change("markdown config updated");

    app.state_mut()
        .toasts
        .retain(|t| !t.message.starts_with("Page Width:"));
    let toast = app.show_toast(format!("Page Width: {clamped_width:.0}px"));

    let (state, content) = app.split_state_and_content();
    let scroll_task = match content {
        Some(PreviewData::Markdown { blocks, .. }) => {
            let s = state.font_size;
            let content_width = state.markdown_content_width();
            let new_scroll_y = crate::features::markdown::rescale_and_update_markdown_layout(
                &mut state.markdown,
                blocks,
                s,
                s,
                content_width,
            );
            iced::widget::operation::scroll_to(
                "content_scroll",
                iced::widget::operation::AbsoluteOffset {
                    x: 0.0,
                    y: new_scroll_y,
                },
            )
        }
        Some(PreviewData::Epub { .. }) => {
            let s = app.state().font_size;
            let epub_content_width = app.state().epub_content_width();
            let reading_mode = app.state_mut().config.ui.epub_reading_mode;
            let epub = &mut app.state_mut().epub;
            let blocks = if reading_mode == crate::core::config::EpubReadingMode::Continuous {
                epub.continuous_blocks.as_slice()
            } else {
                let active_chapter = epub.active_chapter;
                epub.chapters
                    .get(active_chapter)
                    .map_or([].as_slice(), |c| c.blocks.as_slice())
            };
            if !blocks.is_empty() {
                let new_scroll_y = crate::features::markdown::rescale_and_update_markdown_layout(
                    &mut epub.markdown_state,
                    blocks,
                    s,
                    s,
                    epub_content_width,
                );
                iced::widget::operation::scroll_to(
                    "content_scroll",
                    iced::widget::operation::AbsoluteOffset {
                        x: 0.0,
                        y: new_scroll_y,
                    },
                )
            } else {
                Task::none()
            }
        }
        _ => Task::none(),
    };

    Some(Task::batch([scroll_task, toast]))
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
