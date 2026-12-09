use crate::app::messages::Message;
use crate::core::{KglanceState, PreviewData};

pub trait TextHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn current_content(&self) -> Option<&PreviewData>;
    fn ctrl_held(&self) -> bool;
    fn commit_config_change(&mut self, context: &str);
    fn record_read_position(&mut self);
    fn show_toast(&mut self, message: impl Into<String>) -> Task<Message>;
    fn sync_global_menu(&mut self);
    fn close_file_tree(&mut self);
}
use crate::features::text::anchor::ViewportAnchor;
use crate::features::text::display_map::WrapMode;
use crate::features::text::indexer::IndexResult;
use crate::ui::components::code_viewer::SelectionRange;
use iced::Task;

pub const CONTENT_SCROLL_ID: &str = "content_scroll";

pub fn handle_selection_changed(
    host: &mut impl TextHost,
    selection: Option<SelectionRange>,
) -> Task<Message> {
    if selection.is_none() && !host.state_mut().selection_menu.is_busy() {
        host.state_mut().selection_menu.hide();
    }
    host.state_mut().text.selection = selection;
    Task::none()
}

pub fn handle_selection_drag_started(
    host: &mut impl TextHost,
    pos: crate::ui::components::code_viewer::TextPosition,
) -> Task<Message> {
    host.state_mut().text.is_dragging_selection = true;
    host.state_mut().text.drag_start = Some(pos);
    Task::none()
}

pub fn handle_selection_drag_ended(host: &mut impl TextHost) -> Task<Message> {
    host.state_mut().text.is_dragging_selection = false;
    host.state_mut().text.auto_scroll_delta = None;
    host.state_mut().text.drag_start = None;

    if host.state_mut().selection_menu.is_busy() {
        return Task::none();
    }

    if host.state_mut().config.selection_menu.enabled
        && let Some(text) = host.state_mut().text.selected_text()
    {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let pos = host
                .state()
                .last_cursor_position
                .unwrap_or(iced::Point::new(100.0, 100.0));
            host.state_mut().selection_menu =
                crate::core::selection_action::SelectionMenuState::Toolbar {
                    pos,
                    selected_text: trimmed.to_string(),
                };
        }
    }

    Task::none()
}

pub fn handle_auto_scroll(
    host: &mut impl TextHost,
    delta: Option<f32>,
    cursor: iced::Point,
) -> Task<Message> {
    host.state_mut().text.auto_scroll_delta = delta;
    host.state_mut().text.drag_last_cursor = cursor;
    Task::none()
}

pub fn handle_auto_scroll_tick(host: &mut impl TextHost) -> Task<Message> {
    let Some(delta) = host.state_mut().text.auto_scroll_delta else {
        return Task::none();
    };

    let text_state = &mut host.state_mut().text;
    let max_y = crate::core::scroll::max_scroll_y(
        text_state.total_content_height,
        text_state.viewport_height,
    );
    let new_scroll_y = (text_state.scroll_y + delta).clamp(0.0, max_y);
    let scroll_delta = (new_scroll_y - text_state.scroll_y).abs();

    if scroll_delta < 0.1 {
        if let Some(start_pos) = text_state.drag_start {
            if delta > 0.0 {
                let total_lines = text_state.document.total_lines();
                if total_lines > 0 {
                    let last_line = total_lines.saturating_sub(1);
                    let last_col = text_state.document.get_line(last_line).chars().count();
                    text_state.selection = Some(SelectionRange::new(
                        start_pos,
                        crate::ui::components::code_viewer::TextPosition::new(last_line, last_col),
                    ));
                }
            } else if delta < 0.0 {
                text_state.selection = Some(SelectionRange::new(
                    start_pos,
                    crate::ui::components::code_viewer::TextPosition::new(0, 0),
                ));
            }
        }
        return Task::none();
    }

    text_state.scroll_y = new_scroll_y;
    text_state.smooth_scroll.stop(new_scroll_y);
    text_state.scroll_controller.stop(new_scroll_y);

    let theme = host.state_mut().app_theme;
    update_tokens_for_viewport(&mut host.state_mut().text, new_scroll_y, theme);

    if let Some(start_pos) = host.state_mut().text.drag_start {
        let cursor_pt = host.state_mut().text.drag_last_cursor;
        let rel_x = cursor_pt.x.max(0.0);
        let rel_y = (cursor_pt.y + new_scroll_y).max(0.0);
        let state = host.state_mut();
        let current_pos = crate::ui::components::code_viewer::selection::hit_test_position(
            &state.text.document,
            Some(&state.text.display_map),
            state.config.ui.word_wrap,
            state.font_size,
            iced::Point::new(rel_x, rel_y),
        );
        state.text.selection = Some(SelectionRange::new(start_pos, current_pos));
    }

    iced::widget::operation::scroll_to(
        CONTENT_SCROLL_ID,
        iced::widget::operation::AbsoluteOffset {
            x: 0.0,
            y: new_scroll_y,
        },
    )
}

pub fn handle_tokens_ready(host: &mut impl TextHost, result: IndexResult) -> Task<Message> {
    if result.version == host.state_mut().text.cached_tokens_version {
        host.state_mut().text.cached_tokens = result.spans;
        host.state_mut().text.cached_tokens_start_line = result.start_line;
    }
    Task::none()
}

pub fn handle_search_query_changed(host: &mut impl TextHost, query: String) -> Task<Message> {
    host.state_mut().text.search_query = query.clone();
    host.state_mut().text.search_matches.clear();
    host.state_mut().text.search_match_index = 0;

    if query.is_empty() {
        host.state_mut().text.search_info = String::new();
        return Task::none();
    }

    let query_lower = query.to_lowercase();
    let state = host.state_mut();
    let total_lines = state.text.document.total_lines();
    for line_idx in 0..total_lines {
        let mut found_cols = Vec::new();
        {
            let line_text = state.text.document.get_line(line_idx);
            let line_lower = line_text.to_lowercase();
            let mut start_search = 0;
            while let Some(found_byte) = line_lower[start_search..].find(&query_lower) {
                let actual_byte = start_search + found_byte;
                let col = line_text[..actual_byte].chars().count() + 1;
                found_cols.push((line_idx + 1, col));
                start_search = actual_byte + query_lower.len().max(1);
            }
        }
        state.text.search_matches.extend(found_cols);
    }

    let match_count = host.state_mut().text.search_matches.len();
    if match_count > 0 {
        host.state_mut().text.search_info = format!("1/{match_count}");
    } else {
        host.state_mut().text.search_info = "0/0".to_string();
    }

    Task::none()
}

pub fn update_tokens_for_viewport(
    text_state: &mut crate::core::TextState,
    y: f32,
    theme: crate::ui::theme::AppTheme,
) {
    let total_lines = text_state.document.total_lines();
    if total_lines == 0 {
        return;
    }

    if text_state.syntax_cache.current_theme() != Some(theme) {
        text_state.cached_tokens.clear();
        text_state.syntax_cache.set_theme(theme);
    }

    if text_state.cached_tokens_start_line == 0 && text_state.cached_tokens.len() >= total_lines {
        return;
    }

    let (visible_start_vrow, visible_end_vrow) =
        text_state
            .display_map
            .compute_visible_range(y, text_state.viewport_height, 0);

    let (visible_start, _) = text_state
        .display_map
        .visual_row_to_line(visible_start_vrow);
    let (visible_end, _) = text_state
        .display_map
        .visual_row_to_line(visible_end_vrow.saturating_sub(1));

    let current_start = text_state.cached_tokens_start_line;
    let current_end = current_start + text_state.cached_tokens.len();

    let threshold = 5;
    let needs_update = text_state.cached_tokens.is_empty()
        || (current_start > 0 && visible_start < current_start + threshold)
        || visible_end + threshold >= current_end;

    if needs_update {
        let overscan = 80;
        let start_line = visible_start.saturating_sub(overscan);
        let end_line = (visible_end + overscan).min(total_lines.saturating_sub(1));

        let spans = text_state.syntax_cache.get_or_tokenize_range(
            start_line,
            end_line,
            &text_state.document,
            theme,
        );
        text_state.cached_tokens = spans;
        text_state.cached_tokens_start_line = start_line;
    }
}

pub fn handle_search_next(host: &mut impl TextHost) -> Task<Message> {
    let match_count = host.state_mut().text.search_matches.len();
    if match_count == 0 {
        return Task::none();
    }

    host.state_mut().text.search_match_index =
        (host.state_mut().text.search_match_index + 1) % match_count;
    let idx = host.state_mut().text.search_match_index;
    host.state_mut().text.search_info = format!("{}/{}", idx + 1, match_count);

    if let Some(&(line_num, _)) = host.state_mut().text.search_matches.get(idx) {
        let line_idx = line_num.saturating_sub(1);
        let target_y = host.state_mut().text.display_map.get_line_y(line_idx);
        let text_state = &mut host.state_mut().text;
        let max_y = crate::core::scroll::max_scroll_y(
            text_state.total_content_height,
            text_state.viewport_height,
        );
        text_state.scroll_controller.stop(text_state.scroll_y);
        text_state
            .smooth_scroll
            .start_navigation(text_state.scroll_y, target_y, max_y);
        let theme = host.state_mut().app_theme;
        update_tokens_for_viewport(&mut host.state_mut().text, target_y, theme);
    }

    Task::none()
}

pub fn handle_search_prev(host: &mut impl TextHost) -> Task<Message> {
    let match_count = host.state_mut().text.search_matches.len();
    if match_count == 0 {
        return Task::none();
    }

    host.state_mut().text.search_match_index = if host.state_mut().text.search_match_index == 0 {
        match_count - 1
    } else {
        host.state_mut().text.search_match_index - 1
    };
    let idx = host.state_mut().text.search_match_index;
    host.state_mut().text.search_info = format!("{}/{}", idx + 1, match_count);

    if let Some(&(line_num, _)) = host.state_mut().text.search_matches.get(idx) {
        let line_idx = line_num.saturating_sub(1);
        let target_y = host.state_mut().text.display_map.get_line_y(line_idx);
        let text_state = &mut host.state_mut().text;
        let max_y = crate::core::scroll::max_scroll_y(
            text_state.total_content_height,
            text_state.viewport_height,
        );
        text_state.scroll_controller.stop(text_state.scroll_y);
        text_state
            .smooth_scroll
            .start_navigation(text_state.scroll_y, target_y, max_y);
        let theme = host.state_mut().app_theme;
        update_tokens_for_viewport(&mut host.state_mut().text, target_y, theme);
    }

    Task::none()
}

pub fn handle_search_closed(host: &mut impl TextHost) -> Task<Message> {
    host.state_mut().text.search_visible = false;
    host.state_mut().text.search_query.clear();
    host.state_mut().text.search_matches.clear();
    host.state_mut().text.search_info.clear();
    let y = host.state_mut().text.scroll_y;
    iced::widget::operation::scroll_to(
        CONTENT_SCROLL_ID,
        iced::widget::operation::AbsoluteOffset { x: 0.0, y },
    )
}

pub fn handle_wrap_toggled(host: &mut impl TextHost) -> Task<Message> {
    host.state_mut().config.ui.word_wrap = !host.state_mut().config.ui.word_wrap;
    let wrap_mode = if host.state_mut().config.ui.word_wrap {
        WrapMode::Word
    } else {
        WrapMode::None
    };
    let state = host.state_mut();
    let vw = state.text.display_map.viewport_width;
    let font_size = state.font_size;
    state
        .text
        .display_map
        .update_geometry(&state.text.document, vw, font_size, wrap_mode);
    state.text.total_content_height = state.text.display_map.total_content_height();

    let text_state = &mut host.state_mut().text;
    let target_y = text_state
        .display_map
        .get_line_y(text_state.anchor.logical_line)
        + text_state.anchor.visual_offset_px;
    let max_y = crate::core::scroll::max_scroll_y(
        text_state.total_content_height,
        text_state.viewport_height,
    );
    let new_scroll_y = target_y.clamp(0.0, max_y);

    text_state.smooth_scroll.stop(new_scroll_y);
    text_state.scroll_controller.stop(new_scroll_y);
    text_state.scroll_y = new_scroll_y;

    let theme = host.state_mut().app_theme;
    update_tokens_for_viewport(&mut host.state_mut().text, new_scroll_y, theme);

    host.commit_config_change("text config updated");

    iced::widget::operation::scroll_to(
        CONTENT_SCROLL_ID,
        iced::widget::operation::AbsoluteOffset {
            x: 0.0,
            y: new_scroll_y,
        },
    )
}

pub fn handle_text_scrolled(
    host: &mut impl TextHost,
    viewport: iced::widget::scrollable::Viewport,
) -> Task<Message> {
    if host.ctrl_held() {
        return Task::none();
    }
    let y = viewport.absolute_offset().y;
    let vw = viewport.bounds().width;
    let vh = viewport.bounds().height;
    let total_h = viewport.content_bounds().height;

    handle_text_scrolled_values(host, y, vw, vh, total_h)
}

pub fn handle_text_scrolled_values(
    host: &mut impl TextHost,
    y: f32,
    vw: f32,
    vh: f32,
    total_h: f32,
) -> Task<Message> {
    let state = host.state_mut();
    let wrap_mode = if state.config.ui.word_wrap {
        WrapMode::Word
    } else {
        WrapMode::None
    };
    let font_size = state.font_size;
    let text_state = &mut state.text;
    if vh > 0.0 {
        text_state.viewport_height = vh;
    }
    if total_h > 0.0 {
        text_state.total_content_height = total_h;
    }
    if vw > 0.0 && (vw - text_state.display_map.viewport_width).abs() > 20.0 {
        text_state
            .display_map
            .update_geometry(&text_state.document, vw, font_size, wrap_mode);
        text_state.total_content_height = text_state.display_map.total_content_height();
    }

    let is_interrupted = text_state.scroll_controller.check_interruption(y);
    let is_animating = !is_interrupted
        && (text_state.smooth_scroll.is_animating
            || text_state.scroll_controller.is_animating()
            || text_state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging);
    if is_animating {
        return Task::none();
    }

    let delta_y = (text_state.scroll_y - y).abs();
    let delta_vh = (text_state.viewport_height - vh).abs();
    if delta_y < 1.0 && delta_vh < 1.0 {
        return Task::none();
    }

    text_state.smooth_scroll.stop(y);
    text_state.scroll_controller.stop(y);
    text_state.scroll_y = y;

    // Update Viewport Anchor
    let line_height = font_size * 1.35;
    text_state.anchor =
        ViewportAnchor::from_scroll_y(y, line_height, text_state.document.total_lines());

    let theme = host.state_mut().app_theme;
    update_tokens_for_viewport(&mut host.state_mut().text, y, theme);

    host.record_read_position();
    Task::none()
}

pub fn handle_text_state_wheel_scrolled(
    text_state: &mut crate::core::TextState,
    theme: crate::ui::theme::AppTheme,
    scroll_id: &'static str,
    delta: iced::mouse::ScrollDelta,
) -> Task<Message> {
    if text_state.viewport_height <= 0.0 {
        return Task::none();
    }
    let vh = text_state.viewport_height;
    let extent = crate::core::scroll::ViewportExtent {
        content_height: text_state.total_content_height,
        viewport_height: vh,
    };
    let max_y = extent.max_scroll_y();

    match delta {
        iced::mouse::ScrollDelta::Lines { y, .. } => {
            if y.abs() > f32::EPSILON {
                text_state.scroll_controller.stop(text_state.scroll_y);
                let line_height =
                    (vh * crate::core::scroll::WHEEL_SCROLL_VIEWPORT_FRACTION).clamp(50.0, 240.0);
                let prev_y = text_state.scroll_y;
                let step = -y * line_height;
                text_state
                    .smooth_scroll
                    .start_interactive(prev_y, step, max_y);
                if !text_state.smooth_scroll.is_animating() {
                    let new_y = text_state.smooth_scroll.position_y();
                    if (new_y - prev_y).abs() > f32::EPSILON {
                        text_state.scroll_y = new_y;
                        update_tokens_for_viewport(text_state, new_y, theme);
                        return iced::widget::operation::scroll_to(
                            scroll_id,
                            iced::widget::operation::AbsoluteOffset { x: 0.0, y: new_y },
                        );
                    }
                }
            }
            Task::none()
        }
        iced::mouse::ScrollDelta::Pixels { x, y } => {
            let now = std::time::Instant::now();
            let scaled_delta_y = -y * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER;
            let scaled_delta_x = -x * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER;

            text_state
                .scroll_controller
                .set_position_y(text_state.scroll_y);
            text_state.scroll_controller.handle_input(
                crate::core::scroll::ScrollInput::Motion {
                    delta_x: scaled_delta_x,
                    delta_y: scaled_delta_y,
                    time: now,
                },
                extent,
            );

            let new_y = text_state.scroll_controller.position_y();
            text_state.scroll_y = new_y;
            text_state.smooth_scroll.stop(new_y);
            update_tokens_for_viewport(text_state, new_y, theme);

            iced::widget::operation::scroll_to(
                scroll_id,
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: new_y },
            )
        }
    }
}

pub fn handle_wheel_scrolled(
    host: &mut impl TextHost,
    delta: iced::mouse::ScrollDelta,
) -> Task<Message> {
    let win_w = host.state_mut().current_window_size.width;
    let win_h = host.state_mut().current_window_size.height;
    let state = host.state();
    if state.selection_menu.is_cursor_inside(
        state.last_cursor_position,
        win_w,
        win_h,
        &state.config.selection_menu.custom_actions,
    ) {
        return Task::none();
    }
    if host.ctrl_held() {
        return Task::none();
    }
    let theme = host.state_mut().app_theme;
    let prev_y = host.state_mut().text.scroll_y;
    let task = handle_text_state_wheel_scrolled(
        &mut host.state_mut().text,
        theme,
        CONTENT_SCROLL_ID,
        delta,
    );
    if !host.state_mut().text.smooth_scroll.is_animating()
        && (host.state_mut().text.scroll_y - prev_y).abs() > f32::EPSILON
    {
        host.record_read_position();
    }
    task
}

pub fn advance_text_state_smooth_scroll(
    text_state: &mut crate::core::TextState,
    theme: crate::ui::theme::AppTheme,
    scroll_id: &'static str,
    now: std::time::Instant,
) -> (Task<Message>, bool) {
    let extent = crate::core::scroll::ViewportExtent {
        content_height: text_state.total_content_height,
        viewport_height: text_state.viewport_height,
    };
    let max_y = extent.max_scroll_y();

    // 1. ScrollController check
    if (text_state.scroll_controller.is_animating()
        || text_state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging)
        && let Some(next_y) = text_state.scroll_controller.update(now, extent)
    {
        text_state.scroll_y = next_y;
        text_state.smooth_scroll.stop(next_y);
        let is_finished = !text_state.scroll_controller.is_animating();
        update_tokens_for_viewport(text_state, next_y, theme);

        let scroll_task = if is_finished && next_y >= max_y - 0.05 {
            iced::widget::operation::snap_to(
                scroll_id,
                iced::widget::operation::RelativeOffset { x: 0.0, y: 1.0 },
            )
        } else if is_finished && next_y <= 0.05 {
            iced::widget::operation::snap_to(
                scroll_id,
                iced::widget::operation::RelativeOffset { x: 0.0, y: 0.0 },
            )
        } else {
            iced::widget::operation::scroll_to(
                scroll_id,
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: next_y },
            )
        };

        return (scroll_task, is_finished);
    }

    // 2. SmoothScroller check (keyboard navigation & discrete wheel step)
    if let Some(next_y) = text_state
        .smooth_scroll
        .tick(text_state.scroll_y, now, max_y)
    {
        text_state.scroll_y = next_y;
        text_state.scroll_controller.set_position_y(next_y);
        let is_finished = !text_state.smooth_scroll.is_animating;
        update_tokens_for_viewport(text_state, next_y, theme);

        let scroll_task = if is_finished && next_y >= max_y - 0.05 {
            iced::widget::operation::snap_to(
                scroll_id,
                iced::widget::operation::RelativeOffset { x: 0.0, y: 1.0 },
            )
        } else if is_finished && next_y <= 0.05 {
            iced::widget::operation::snap_to(
                scroll_id,
                iced::widget::operation::RelativeOffset { x: 0.0, y: 0.0 },
            )
        } else {
            iced::widget::operation::scroll_to(
                scroll_id,
                iced::widget::operation::AbsoluteOffset { x: 0.0, y: next_y },
            )
        };

        return (scroll_task, is_finished);
    }

    (Task::none(), false)
}

pub fn handle_smooth_scroll_tick(
    host: &mut impl TextHost,
    now: std::time::Instant,
) -> Task<Message> {
    let theme = host.state_mut().app_theme;
    let (task, finished) =
        advance_text_state_smooth_scroll(&mut host.state_mut().text, theme, CONTENT_SCROLL_ID, now);
    if finished {
        host.record_read_position();
    }
    task
}

pub fn handle_toggle_outline(host: &mut impl TextHost) -> Task<Message> {
    host.state_mut().text.outline_visible = !host.state_mut().text.outline_visible;
    if host.state_mut().text.outline_visible {
        host.close_file_tree();
    }

    let win_w = if host.state_mut().current_window_size.width > 0.0 {
        host.state_mut().current_window_size.width
    } else if host.state_mut().window_width > 0.0 {
        host.state_mut().window_width
    } else {
        1024.0
    };
    let sidebar_w =
        if host.state_mut().text.outline_visible && host.state_mut().text.sidebar_width > 0.0 {
            host.state_mut().text.sidebar_width
        } else {
            0.0
        };
    let available_w = (win_w - sidebar_w).max(200.0);
    let wrap_mode = if host.state_mut().config.ui.word_wrap {
        WrapMode::Word
    } else {
        WrapMode::None
    };

    let state = host.state_mut();
    let old_scroll_y = state.text.scroll_y;
    let font_size = state.font_size;
    let new_scroll_y = if state.config.ui.word_wrap {
        let (top_vrow, _) = state.text.display_map.compute_visible_range(
            old_scroll_y,
            state.text.viewport_height,
            0,
        );
        let (top_line, _) = state.text.display_map.visual_row_to_line(top_vrow);
        let line_top_y = state.text.display_map.get_line_y(top_line);
        let offset = (old_scroll_y - line_top_y).max(0.0);

        state.text.display_map.update_geometry(
            &state.text.document,
            available_w,
            font_size,
            wrap_mode,
        );
        state.text.total_content_height = state.text.display_map.total_content_height();

        let new_line_top_y = state.text.display_map.get_line_y(top_line);
        new_line_top_y + offset
    } else {
        state.text.display_map.update_geometry(
            &state.text.document,
            available_w,
            font_size,
            wrap_mode,
        );
        state.text.total_content_height = state.text.display_map.total_content_height();
        old_scroll_y
    };

    let max_y = crate::core::scroll::max_scroll_y(
        host.state_mut().text.total_content_height,
        host.state_mut().text.viewport_height,
    );
    let clamped_y = new_scroll_y.clamp(0.0, max_y);
    host.state_mut().text.scroll_y = clamped_y;
    host.state_mut().text.smooth_scroll.stop(clamped_y);
    host.state_mut().text.scroll_controller.stop(clamped_y);

    let theme = host.state_mut().app_theme;
    update_tokens_for_viewport(&mut host.state_mut().text, clamped_y, theme);

    iced::widget::operation::scroll_to(
        CONTENT_SCROLL_ID,
        iced::widget::operation::AbsoluteOffset {
            x: 0.0,
            y: clamped_y,
        },
    )
}

pub fn handle_symbol_clicked(host: &mut impl TextHost, line_number: usize) -> Task<Message> {
    let line_idx = line_number.saturating_sub(1);
    let target_y = host.state_mut().text.display_map.get_line_y(line_idx);

    let text_state = &mut host.state_mut().text;
    let max_y = crate::core::scroll::max_scroll_y(
        text_state.total_content_height,
        text_state.viewport_height,
    );
    text_state
        .smooth_scroll
        .start_navigation(text_state.scroll_y, target_y, max_y);
    let theme = host.state_mut().app_theme;
    update_tokens_for_viewport(&mut host.state_mut().text, target_y, theme);
    Task::none()
}

pub fn handle_goto_line_toggle(host: &mut impl TextHost) -> Task<Message> {
    host.state_mut().text.goto_line_visible = !host.state_mut().text.goto_line_visible;
    let y = host.state_mut().text.scroll_y;
    let scroll_task = iced::widget::operation::scroll_to(
        CONTENT_SCROLL_ID,
        iced::widget::operation::AbsoluteOffset { x: 0.0, y },
    );
    if host.state_mut().text.goto_line_visible {
        host.state_mut().text.search_visible = false;
        host.state_mut().text.goto_line_query.clear();
        Task::batch([
            iced::widget::operation::focus(crate::ui::components::search_bar::GOTO_LINE_INPUT_ID),
            scroll_task,
        ])
    } else {
        host.state_mut().text.goto_line_query.clear();
        scroll_task
    }
}

pub fn handle_goto_line_query_changed(host: &mut impl TextHost, query: String) -> Task<Message> {
    host.state_mut().text.goto_line_query = query;
    Task::none()
}

pub fn handle_goto_line_submitted(host: &mut impl TextHost) -> Task<Message> {
    let query = host.state_mut().text.goto_line_query.trim();
    if let Ok(line) = query.parse::<usize>() {
        let total_lines = host.state_mut().text.document.total_lines().max(1);
        let target_line = line.clamp(1, total_lines);
        let line_idx = target_line - 1;
        let target_y = host.state_mut().text.display_map.get_line_y(line_idx);

        let text_state = &mut host.state_mut().text;
        let max_y = crate::core::scroll::max_scroll_y(
            text_state.total_content_height,
            text_state.viewport_height,
        );
        text_state
            .smooth_scroll
            .start_navigation(text_state.scroll_y, target_y, max_y);
        let theme = host.state_mut().app_theme;
        update_tokens_for_viewport(&mut host.state_mut().text, target_y, theme);

        host.state_mut().text.goto_line_visible = false;
        host.state_mut().text.goto_line_query.clear();
    }
    Task::none()
}

pub fn handle_goto_line_closed(host: &mut impl TextHost) -> Task<Message> {
    host.state_mut().text.goto_line_visible = false;
    host.state_mut().text.goto_line_query.clear();
    let y = host.state_mut().text.scroll_y;
    iced::widget::operation::scroll_to(
        CONTENT_SCROLL_ID,
        iced::widget::operation::AbsoluteOffset { x: 0.0, y },
    )
}

pub fn handle_toggle_word_wrap(host: &mut impl TextHost) -> Option<Task<Message>> {
    if !matches!(
        host.current_content(),
        Some(
            crate::core::PreviewData::Text { .. }
                | crate::core::PreviewData::Json { .. }
                | crate::core::PreviewData::Typst { .. }
        )
    ) {
        return None;
    }

    host.state_mut().config.ui.word_wrap = !host.state_mut().config.ui.word_wrap;
    let wrap_mode = if host.state_mut().config.ui.word_wrap {
        WrapMode::Word
    } else {
        WrapMode::None
    };
    let win_w = if host.state_mut().current_window_size.width > 0.0 {
        host.state_mut().current_window_size.width
    } else if host.state_mut().window_width > 0.0 {
        host.state_mut().window_width
    } else {
        1024.0
    };
    let sidebar_w =
        if host.state_mut().text.outline_visible && host.state_mut().text.sidebar_width > 0.0 {
            host.state_mut().text.sidebar_width
        } else {
            0.0
        };
    let available_w = (win_w - sidebar_w).max(200.0);

    let state = host.state_mut();
    let font_size = state.font_size;
    let theme = state.app_theme;
    state
        .text
        .display_map
        .update_geometry(&state.text.document, available_w, font_size, wrap_mode);
    state.text.total_content_height = state.text.display_map.total_content_height();

    let text_scroll_y = state.text.scroll_y;
    update_tokens_for_viewport(&mut state.text, text_scroll_y, theme);

    if matches!(
        host.current_content(),
        Some(crate::core::PreviewData::Json { .. })
    ) {
        let state = host.state_mut();
        state.json.raw_text.display_map.update_geometry(
            &state.json.raw_text.document,
            win_w,
            font_size,
            wrap_mode,
        );
        state.json.raw_text.total_content_height =
            state.json.raw_text.display_map.total_content_height();
        let json_scroll_y = state.json.raw_text.scroll_y;
        update_tokens_for_viewport(&mut state.json.raw_text, json_scroll_y, theme);
    } else if matches!(
        host.current_content(),
        Some(crate::core::PreviewData::Typst { .. })
    ) {
        let state = host.state_mut();
        state.typst.source_text.display_map.update_geometry(
            &state.typst.source_text.document,
            win_w,
            font_size,
            wrap_mode,
        );
        host.state_mut().typst.source_text.total_content_height = host
            .state()
            .typst
            .source_text
            .display_map
            .total_content_height();
        let typst_scroll_y = host.state_mut().typst.source_text.scroll_y;
        update_tokens_for_viewport(
            &mut host.state_mut().typst.source_text,
            typst_scroll_y,
            theme,
        );
    }

    host.commit_config_change("word-wrap preference");
    host.sync_global_menu();

    Some(Task::none())
}

pub fn rescale_text_geometry(
    text_state: &mut crate::core::TextState,
    old_font_size: f32,
    new_font_size: f32,
    word_wrap: bool,
    fallback_window_width: f32,
    theme: crate::ui::theme::AppTheme,
) -> f32 {
    let wrap_mode = if word_wrap {
        WrapMode::Word
    } else {
        WrapMode::None
    };
    let vp_w = if text_state.display_map.viewport_width > 0.0 {
        text_state.display_map.viewport_width
    } else {
        fallback_window_width.max(800.0)
    };

    let old_lh = (old_font_size * 1.35).max(1.0);
    let new_lh = (new_font_size * 1.35).max(1.0);

    let old_scroll_y = text_state.scroll_y.max(0.0);
    let old_vrow = (old_scroll_y / old_lh).floor() as usize;

    let new_scroll_y = if text_state.display_map.total_visual_rows == 0
        || old_vrow >= text_state.display_map.total_visual_rows
    {
        old_scroll_y * (new_font_size / old_font_size)
    } else {
        let (anchor_line, sub_row) = text_state.display_map.visual_row_to_line(old_vrow);
        let visual_offset = (old_scroll_y - (old_vrow as f32 * old_lh)).max(0.0);
        let frac = (visual_offset / old_lh).clamp(0.0, 1.0);

        text_state.display_map.update_geometry(
            &text_state.document,
            vp_w,
            new_font_size,
            wrap_mode,
        );

        let new_start_vrow = text_state.display_map.line_to_visual_row(anchor_line);
        let new_vrow = new_start_vrow + sub_row;
        (new_vrow as f32 * new_lh + frac * new_lh).max(0.0)
    };

    text_state
        .display_map
        .update_geometry(&text_state.document, vp_w, new_font_size, wrap_mode);
    text_state.total_content_height = text_state.display_map.total_content_height();

    text_state.scroll_y = new_scroll_y;
    text_state.anchor =
        ViewportAnchor::from_scroll_y(new_scroll_y, new_lh, text_state.document.total_lines());

    update_tokens_for_viewport(text_state, new_scroll_y, theme);
    new_scroll_y
}

pub const FONT_MIN: f32 = 8.0;
pub const FONT_MAX: f32 = 48.0;

pub fn zoom_text_font(host: &mut impl TextHost, direction: f32) -> Option<Task<Message>> {
    let target = host.state_mut().font_size + direction;
    rescale_text_font(host, target)
}

pub fn rescale_text_font(host: &mut impl TextHost, new_size: f32) -> Option<Task<Message>> {
    let old_size = host.state_mut().font_size;
    let new_size = new_size.clamp(FONT_MIN, FONT_MAX);
    if (new_size - old_size).abs() < f32::EPSILON {
        return Some(Task::none());
    }
    host.state_mut().font_size = new_size;

    host.commit_config_change("text config updated");

    host.state_mut()
        .toasts
        .retain(|t| !t.message.starts_with("Font Size:"));
    let toast = host.show_toast(format!("Font Size: {:.0}px", new_size));

    let win_w = host.state_mut().current_window_size.width;
    let theme = host.state_mut().app_theme;
    let word_wrap = host.state_mut().config.ui.word_wrap;
    let new_scroll_y = rescale_text_geometry(
        &mut host.state_mut().text,
        old_size,
        new_size,
        word_wrap,
        win_w,
        theme,
    );
    let scroll_task = iced::widget::operation::scroll_to(
        "content_scroll",
        iced::widget::operation::AbsoluteOffset {
            x: 0.0,
            y: new_scroll_y,
        },
    );
    Some(Task::batch([scroll_task, toast]))
}

pub fn rescale_typst_font(host: &mut impl TextHost, new_size: f32) -> Option<Task<Message>> {
    let old_size = host.state_mut().font_size;
    let new_size = new_size.clamp(FONT_MIN, FONT_MAX);
    if (new_size - old_size).abs() < f32::EPSILON {
        return Some(Task::none());
    }
    host.state_mut().font_size = new_size;

    host.commit_config_change("text config updated");

    host.state_mut()
        .toasts
        .retain(|t| !t.message.starts_with("Font Size:"));
    let toast = host.show_toast(format!("Font Size: {:.0}px", new_size));

    let win_w = host.state_mut().current_window_size.width;
    let theme = host.state_mut().app_theme;
    let word_wrap = host.state_mut().config.ui.word_wrap;
    let new_scroll_y = rescale_text_geometry(
        &mut host.state_mut().typst.source_text,
        old_size,
        new_size,
        word_wrap,
        win_w,
        theme,
    );
    let scroll_task = iced::widget::operation::scroll_to(
        "typst_source_scroll",
        iced::widget::operation::AbsoluteOffset {
            x: 0.0,
            y: new_scroll_y,
        },
    );
    Some(Task::batch([scroll_task, toast]))
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
