use crate::core::config::MarkdownLineBreakMode;
use crate::core::types::{KglanceState, MarkdownState};
use crate::parsers::markdown::layout_constants as lc;
use crate::parsers::markdown::{
    Block, BlockLayout, estimated_block_height_with_next_and_mode, extract_toc_with_mode,
    flatten_inlines,
};
use std::collections::HashMap;
use std::sync::Arc;

pub fn effective_content_width(
    max_text_width: Option<f32>,
    window_width: f32,
    sidebar_visible: bool,
    sidebar_width: f32,
) -> f32 {
    let win_w = if window_width > 0.0 {
        window_width
    } else {
        1000.0
    };
    let sb = if sidebar_visible { sidebar_width } else { 0.0 };
    let padding_h = lc::CONTENT_PADDING * 2.0;
    let available_window_width = (win_w - sb - padding_h).max(300.0);

    match max_text_width {
        Some(max_w) if max_w > 0.0 => {
            let max_content_w = (max_w - padding_h).max(300.0);
            available_window_width.min(max_content_w)
        }
        _ => available_window_width,
    }
}

pub fn compute_block_layouts(
    blocks: &[Block],
    font_size: f32,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) -> (Vec<BlockLayout>, Vec<f32>, f32) {
    let padding_v = lc::CONTENT_PADDING * 2.0;
    let num_blocks = blocks.len();
    let mut layouts = Vec::with_capacity(num_blocks);
    let mut offsets = Vec::with_capacity(num_blocks);

    if num_blocks > 1000 {
        use rayon::prelude::*;
        let heights: Vec<f32> = (0..num_blocks)
            .into_par_iter()
            .map(|i| {
                let block = &blocks[i];
                let next_block = blocks.get(i + 1);
                estimated_block_height_with_next_and_mode(
                    block,
                    next_block,
                    font_size,
                    i,
                    image_sizes,
                    content_width,
                    line_break_mode,
                )
            })
            .collect();

        let mut y: f32 = 0.0;
        for est_h in heights {
            offsets.push(y);
            layouts.push(BlockLayout::new(est_h));
            y += est_h;
        }
        (layouts, offsets, y + padding_v)
    } else {
        let mut y: f32 = 0.0;
        for (i, block) in blocks.iter().enumerate() {
            offsets.push(y);
            let est_h = estimated_block_height_with_next_and_mode(
                block,
                blocks.get(i + 1),
                font_size,
                i,
                image_sizes,
                content_width,
                line_break_mode,
            );
            layouts.push(BlockLayout::new(est_h));
            y += est_h;
        }
        (layouts, offsets, y + padding_v)
    }
}

pub fn rebuild_block_offsets(layouts: &[BlockLayout], _font_size: f32) -> (Vec<f32>, f32) {
    let padding_v = lc::CONTENT_PADDING * 2.0;
    let mut offsets = Vec::with_capacity(layouts.len());
    let mut y: f32 = 0.0;
    for layout in layouts {
        offsets.push(y);
        y += layout.effective_height();
    }
    (offsets, y + padding_v)
}

pub fn update_block_offsets_in_place(
    layouts: &[BlockLayout],
    offsets: &mut Vec<f32>,
    min_changed_idx: usize,
) -> f32 {
    let padding_v = lc::CONTENT_PADDING * 2.0;
    if offsets.len() != layouts.len() {
        let (new_offsets, total_h) = rebuild_block_offsets(layouts, 0.0);
        *offsets = new_offsets;
        return total_h;
    }

    let mut y = if min_changed_idx > 0 {
        offsets[min_changed_idx - 1] + layouts[min_changed_idx - 1].effective_height()
    } else {
        0.0
    };

    for i in min_changed_idx..layouts.len() {
        offsets[i] = y;
        y += layouts[i].effective_height();
    }
    y + padding_v
}

pub fn invalidate_markdown_geometry(state: &mut MarkdownState) {
    for layout in &mut state.block_layouts {
        layout.invalidate_measurement();
    }
}

pub fn apply_measured_block_heights(
    state: &mut MarkdownState,
    measurements: &[(usize, f32)],
    _font_size: f32,
) -> f32 {
    if measurements.is_empty() || state.block_layouts.is_empty() {
        return state.scroll_y;
    }

    // 1. Identify Anchor Block (first block at or immediately before current scroll_y)
    let old_offsets = &state.block_y_offsets;
    let anchor_idx = if !old_offsets.is_empty() {
        old_offsets
            .partition_point(|&y| y <= state.scroll_y)
            .saturating_sub(1)
    } else {
        0
    };
    let old_anchor_y = old_offsets.get(anchor_idx).copied().unwrap_or(0.0);

    // 2. Batch update measured heights and compute delta if single block changed
    let mut min_changed_idx = usize::MAX;
    let mut changed_count = 0;
    let mut single_delta = 0.0;

    for &(idx, measured_h) in measurements {
        if let Some(layout) = state.block_layouts.get_mut(idx)
            && layout.measured_height != Some(measured_h)
        {
            let old_effective = layout.effective_height();
            layout.measured_height = Some(measured_h);
            let new_effective = layout.effective_height();
            single_delta += new_effective - old_effective;
            min_changed_idx = min_changed_idx.min(idx);
            changed_count += 1;
        }
    }

    if min_changed_idx == usize::MAX {
        return state.scroll_y;
    }

    // 3. Fast Vectorized In-Place Prefix Update:
    // When only one continuous block changed, we can apply SIMD vectorized linear addition.
    let new_total_h =
        if changed_count == 1 && state.block_y_offsets.len() == state.block_layouts.len() {
            for offset in &mut state.block_y_offsets[min_changed_idx + 1..] {
                *offset += single_delta;
            }
            state.total_content_height + single_delta
        } else {
            update_block_offsets_in_place(
                &state.block_layouts,
                &mut state.block_y_offsets,
                min_changed_idx,
            )
        };
    let new_anchor_y = state
        .block_y_offsets
        .get(anchor_idx)
        .copied()
        .unwrap_or(0.0);
    let delta = new_anchor_y - old_anchor_y;

    state.total_content_height = new_total_h;

    for entry in &mut state.toc {
        if let Some(&block_y) = state.block_y_offsets.get(entry.block_index) {
            entry.y_offset = lc::CONTENT_PADDING + block_y;
        }
    }

    // 4. Scroll Anchoring Invariant: Anchor screen Y remains unchanged (Δ_anchor ≈ 0)
    if delta.abs() > 0.001 {
        let max_y = crate::core::scroll::max_scroll_y(new_total_h, state.viewport_height);
        let new_scroll_y = (state.scroll_y + delta).clamp(0.0, max_y);
        state.scroll_y = new_scroll_y;

        if state.scroll_controller.is_animating() {
            let cur_pos = state.scroll_controller.position_y();
            let cur_tgt = state.scroll_controller.target_y();
            state
                .scroll_controller
                .set_position_y((cur_pos + delta).clamp(0.0, max_y));
            state.scroll_controller.target_y = (cur_tgt + delta).clamp(0.0, max_y);
        } else {
            state.scroll_controller.set_position_y(new_scroll_y);
        }

        if state.smooth_scroll.is_animating {
            let cur_pos = state.smooth_scroll.position_y();
            let cur_tgt = state.smooth_scroll.target_y();
            state
                .smooth_scroll
                .set_position_y((cur_pos + delta).clamp(0.0, max_y));
            state.smooth_scroll.target_y = (cur_tgt + delta).clamp(0.0, max_y);
        } else {
            state.smooth_scroll.set_position_y(new_scroll_y);
        }
    }

    state.scroll_y
}

pub fn recompute_markdown_layout(
    state: &mut MarkdownState,
    blocks: &[Block],
    font_size: f32,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) {
    recompute_markdown_layout_internal(
        state,
        blocks,
        font_size,
        content_width,
        line_break_mode,
        false,
    );
}

pub fn force_recompute_markdown_layout(
    state: &mut MarkdownState,
    blocks: &[Block],
    font_size: f32,
    content_width: f32,
) {
    let mode = state.layout_line_break_mode;
    recompute_markdown_layout_internal(state, blocks, font_size, content_width, mode, true);
}

fn recompute_markdown_layout_internal(
    state: &mut MarkdownState,
    blocks: &[Block],
    font_size: f32,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
    force: bool,
) {
    const WIDTH_EPSILON: f32 = 1.0;
    const FONT_EPSILON: f32 = 0.1;

    if !force
        && state.block_layouts.len() == blocks.len()
        && (state.layout_content_width - content_width).abs() < WIDTH_EPSILON
        && (state.layout_font_size - font_size).abs() < FONT_EPSILON
        && state.layout_line_break_mode == line_break_mode
    {
        return;
    }

    let (mut layouts, offsets, total_h) = compute_block_layouts(
        blocks,
        font_size,
        &state.cached_image_sizes,
        content_width,
        line_break_mode,
    );

    // When forced (e.g. image size updated in cache), preserve accurate measured_height
    // for non-image blocks that haven't changed size.
    if force && layouts.len() == state.block_layouts.len() {
        for (i, block) in blocks.iter().enumerate() {
            let has_image = match block {
                Block::Image { .. } | Block::InlineFlow { .. } => true,
                Block::Paragraph(inlines) => inlines
                    .iter()
                    .any(|inl| matches!(inl, crate::parsers::markdown::Inline::Image { .. })),
                _ => false,
            };
            if !has_image {
                layouts[i].measured_height = state.block_layouts[i].measured_height;
            }
        }
    }

    let (offsets, total_h) = if force {
        rebuild_block_offsets(&layouts, font_size)
    } else {
        (offsets, total_h)
    };

    if state.toc.is_empty() {
        state.toc = crate::parsers::markdown::extract_toc_from_offsets(blocks, &offsets);
    } else {
        for entry in &mut state.toc {
            if let Some(&y) = offsets.get(entry.block_index) {
                entry.y_offset = lc::CONTENT_PADDING + y;
            }
        }
    }
    state.block_layouts = layouts;
    state.block_y_offsets = offsets;
    state.total_content_height = total_h;
    state.layout_content_width = content_width;
    state.layout_font_size = font_size;
    state.layout_line_break_mode = line_break_mode;
}

/// Block index at the top of the viewport and how far into it the viewport is.
fn scroll_anchor(state: &MarkdownState, blocks: &[Block]) -> Option<(usize, f32)> {
    if state.block_y_offsets.is_empty()
        || state.block_y_offsets.len() != blocks.len()
        || state.scroll_y <= 0.0
    {
        return None;
    }
    let idx = state
        .block_y_offsets
        .partition_point(|&y| y <= state.scroll_y)
        .saturating_sub(1);
    let old_anchor_y = state.block_y_offsets[idx];
    let old_block_h = if idx + 1 < state.block_y_offsets.len() {
        state.block_y_offsets[idx + 1] - old_anchor_y
    } else {
        state
            .block_layouts
            .get(idx)
            .map_or(0.0, BlockLayout::effective_height)
    };
    let progress = if old_block_h > 0.0 {
        ((state.scroll_y - old_anchor_y) / old_block_h).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((idx, progress))
}

fn anchored_scroll_y(state: &MarkdownState, idx: usize, progress: f32) -> f32 {
    let new_anchor_y = state.block_y_offsets.get(idx).copied().unwrap_or(0.0);
    let new_block_h = state
        .block_layouts
        .get(idx)
        .map_or(0.0, BlockLayout::effective_height);
    (new_anchor_y + progress * new_block_h).max(0.0)
}

fn set_scroll_y(state: &mut MarkdownState, y: f32) -> f32 {
    state.scroll_y = y;
    state.scroll_controller.stop(y);
    state.smooth_scroll.stop(y);
    y
}

pub fn rescale_and_update_markdown_layout(
    state: &mut MarkdownState,
    blocks: &[Block],
    old_size: f32,
    new_size: f32,
    content_width: f32,
) -> f32 {
    if blocks.is_empty() {
        return 0.0;
    }

    let anchor = scroll_anchor(state, blocks);
    let line_break_mode = state.layout_line_break_mode;

    recompute_markdown_layout(state, blocks, new_size, content_width, line_break_mode);

    let new_scroll_y = if let Some((idx, progress)) = anchor {
        anchored_scroll_y(state, idx, progress)
    } else if state.scroll_y <= 0.0 {
        0.0
    } else {
        crate::parsers::markdown::rescale_markdown_scroll_y_with_mode(
            blocks,
            state.scroll_y,
            old_size,
            new_size,
            &state.cached_image_sizes,
            content_width,
            line_break_mode,
        )
    };

    set_scroll_y(state, new_scroll_y)
}

pub fn compute_block_y_offsets(
    blocks: &[Block],
    font_size: f32,
    image_sizes: &HashMap<String, (u32, u32)>,
    content_width: f32,
    line_break_mode: MarkdownLineBreakMode,
) -> (Vec<f32>, f32) {
    let (_, offsets, total_h) = compute_block_layouts(
        blocks,
        font_size,
        image_sizes,
        content_width,
        line_break_mode,
    );
    (offsets, total_h)
}

pub fn populate_state(state: &mut KglanceState, blocks: &[Block]) {
    let fs = state.font_size;
    let mut words = 0;
    let mut chars = 0;

    for b in blocks {
        match b {
            Block::Heading { content, .. } | Block::Paragraph(content) => {
                let text = flatten_inlines(content);
                words += text.split_whitespace().count();
                chars += text.chars().count();
            }
            Block::CodeBlock { code, .. } | Block::Math(code) => {
                words += code.split_whitespace().count();
                chars += code.chars().count();
            }
            _ => {}
        }
    }

    let mins = (words as f32 / 200.0).ceil() as usize;

    let old_toc_visible = state.markdown.toc_visible;
    let old_collapsed = std::mem::take(&mut state.markdown.collapsed_headings);
    let mut old_mermaid = std::mem::take(&mut state.markdown.cached_mermaid_handles);
    let mut old_svg = std::mem::take(&mut state.markdown.cached_svg_handles);
    let mut old_diagram_source = std::mem::take(&mut state.markdown.diagram_source_blocks);
    let mut old_image_h = std::mem::take(&mut state.markdown.cached_image_handles);
    let mut old_image_s = std::mem::take(&mut state.markdown.cached_image_sizes);
    let mut old_animated_gifs = std::mem::take(&mut state.markdown.animated_gifs);
    let old_anim_start = state.markdown.animation_start_time;

    // Retain only images and mermaids present in current document to prevent memory leak across files
    let current_images: std::collections::HashSet<String> =
        crate::features::epub::parser::extract_images_from_blocks(blocks)
            .into_iter()
            .collect();
    old_image_h.retain(|path, _| current_images.contains(path));
    old_image_s.retain(|path, _| current_images.contains(path));
    old_animated_gifs.retain(|path, _| current_images.contains(path));

    let current_mermaid_indices: std::collections::HashSet<usize> = blocks
        .iter()
        .enumerate()
        .filter_map(|(idx, b)| matches!(b, Block::Mermaid { .. }).then_some(idx))
        .collect();
    old_mermaid.retain(|idx, _| current_mermaid_indices.contains(idx));

    let current_svg_indices: std::collections::HashSet<usize> = blocks
        .iter()
        .enumerate()
        .filter_map(|(idx, b)| matches!(b, Block::Svg { .. }).then_some(idx))
        .collect();
    old_svg.retain(|idx, _| current_svg_indices.contains(idx));
    old_diagram_source
        .retain(|idx| current_mermaid_indices.contains(idx) || current_svg_indices.contains(idx));

    let old_sidebar_w = state.markdown.sidebar_width;
    let old_gen = Arc::clone(&state.markdown.generation_id);
    let old_svg_gen = Arc::clone(&state.markdown.svg_generation_id);

    let sidebar_w = if old_sidebar_w > 0.0 {
        old_sidebar_w
    } else {
        220.0
    };
    let content_width = effective_content_width(
        state.markdown_max_text_width(),
        state.window_width,
        old_toc_visible,
        sidebar_w,
    );

    let line_break_mode = state.config.ui.markdown_line_break_mode;
    // Compute cumulative Y offsets and block layouts for virtual rendering (one pass over blocks).
    let (block_layouts, block_y_offsets, total_content_height) =
        compute_block_layouts(blocks, fs, &old_image_s, content_width, line_break_mode);

    state.markdown = MarkdownState {
        toc: extract_toc_with_mode(blocks, fs, &old_image_s, content_width, line_break_mode),
        toc_visible: old_toc_visible,
        sidebar_tab: crate::features::markdown::types::MarkdownSidebarTab::default(),
        sidebar_width: sidebar_w,
        sidebar_resizing: false,
        sidebar_drag_start_x: None,
        sidebar_drag_start_width: 220.0,
        collapsed_headings: old_collapsed,
        scroll_y: 0.0,
        active_audio_id: None,
        active_audio_playing: false,
        active_audio_loading: false,
        active_audio_position_secs: 0.0,
        active_audio_duration_secs: 0.0,
        active_audio_error: None,
        video_lightbox: None,
        cached_mermaid_handles: old_mermaid,
        cached_svg_handles: old_svg,
        diagram_source_blocks: old_diagram_source,
        cached_image_handles: old_image_h,
        cached_image_sizes: old_image_s,
        animated_gifs: old_animated_gifs,
        animation_start_time: old_anim_start,
        word_count: words,
        char_count: chars,
        reading_time_mins: mins,
        block_layouts,
        block_y_offsets,
        virtual_window: 0..0,
        total_content_height,
        viewport_height: if state.window_height > 0.0 {
            state.window_height
        } else if state.markdown.viewport_height > 0.0 {
            state.markdown.viewport_height
        } else {
            800.0
        },
        layout_content_width: content_width,
        layout_font_size: fs,
        layout_line_break_mode: line_break_mode,
        generation_id: old_gen,
        svg_generation_id: old_svg_gen,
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
        smooth_scroll: crate::core::types::SmoothScrollState::default(),
        touchpad_tracker: crate::core::scroll::TouchpadGestureTracker::default(),
        scroll_controller: crate::core::scroll::ScrollController::default(),
        block_styles: HashMap::new(),
        table_scroll_offsets: HashMap::new(),
        pending_measurements: Vec::new(),
        last_active_toc_index: None,
    };

    for (i, block) in blocks.iter().enumerate() {
        match block {
            Block::Mermaid {
                rendered: Some(png),
                ..
            } => {
                state
                    .markdown
                    .cached_mermaid_handles
                    .insert(i, iced::widget::image::Handle::from_bytes(png.clone()));
            }
            Block::Svg {
                rendered: Some(png),
                ..
            } => {
                state
                    .markdown
                    .cached_svg_handles
                    .insert(i, iced::widget::image::Handle::from_bytes(png.clone()));
            }
            _ => {}
        }
    }
    state.file_type_text = "Markdown Document".to_string();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effective_content_width_max_text_width_override() {
        let padding = lc::CONTENT_PADDING * 2.0;
        // When max_text_width is set, it limits content width but subtracts padding
        let w = effective_content_width(Some(800.0), 1600.0, true, 250.0);
        assert_eq!(w, 800.0 - padding);

        // When window is narrower than max_text_width, window constraint applies
        let w_narrow = effective_content_width(Some(800.0), 400.0, false, 0.0);
        assert_eq!(w_narrow, 400.0 - padding);
    }

    #[test]
    fn test_effective_content_width_sidebar_behavior() {
        let padding = lc::CONTENT_PADDING * 2.0;

        // Sidebar visible
        let w_with_sb = effective_content_width(None, 1200.0, true, 220.0);
        assert_eq!(w_with_sb, 1200.0 - 220.0 - padding);

        // Sidebar hidden
        let w_no_sb = effective_content_width(None, 1200.0, false, 220.0);
        assert_eq!(w_no_sb, 1200.0 - padding);
    }

    #[test]
    fn test_effective_content_width_clamping_and_fallback() {
        // Very small window respects minimum 300px
        let w_min = effective_content_width(None, 200.0, true, 100.0);
        assert_eq!(w_min, 300.0);

        // Window width 0.0 triggers 1000.0 fallback
        let padding = lc::CONTENT_PADDING * 2.0;
        let w_zero = effective_content_width(None, 0.0, false, 0.0);
        assert_eq!(w_zero, 1000.0 - padding);
    }

    #[test]
    fn test_block_layout_effective_height_and_invalidation() {
        let mut layout = BlockLayout::new(50.0);
        assert_eq!(layout.effective_height(), 50.0);
        assert_eq!(layout.measured_height, None);

        layout.measured_height = Some(72.5);
        assert_eq!(layout.effective_height(), 72.5);

        layout.invalidate_measurement();
        assert_eq!(layout.effective_height(), 50.0);
        assert_eq!(layout.measured_height, None);
    }

    #[test]
    fn test_apply_measured_block_heights_scroll_anchoring() {
        let mut state = MarkdownState {
            block_layouts: vec![
                BlockLayout::new(100.0), // block 0: [0, 100)
                BlockLayout::new(100.0), // block 1: [100, 200)
                BlockLayout::new(100.0), // block 2: [200, 300)
                BlockLayout::new(100.0), // block 3: [300, 400)
                BlockLayout::new(100.0), // block 4: [400, 500)
                BlockLayout::new(100.0), // block 5: [500, 600)
            ],
            block_y_offsets: vec![0.0, 100.0, 200.0, 300.0, 400.0, 500.0],
            total_content_height: 600.0,
            scroll_y: 250.0, // viewport is scrolled into block 2
            viewport_height: 200.0,
            ..Default::default()
        };

        // Screen Y of anchor (block 2) before update:
        // anchor_screen_y = offset[2] - scroll_y = 200.0 - 250.0 = -50.0
        let anchor_screen_y_before = state.block_y_offsets[2] - state.scroll_y;

        // Suppose blocks 0 and 1 actually measured 120px each (+20px each = +40px before anchor)
        let measurements = vec![(0, 120.0), (1, 120.0)];
        let new_scroll_y = apply_measured_block_heights(&mut state, &measurements, 14.0);

        // Anchor is block 2, whose offset is now 0 + 120 + 120 = 240.0 (+40px)
        assert_eq!(state.block_y_offsets[2], 240.0);
        // new_scroll_y should be 250.0 + 40.0 = 290.0
        assert_eq!(new_scroll_y, 290.0);
        assert_eq!(state.scroll_y, 290.0);

        // Verify Invariant: Screen Y of anchor block after update must match before update
        let anchor_screen_y_after = state.block_y_offsets[2] - state.scroll_y;
        assert!(
            (anchor_screen_y_after - anchor_screen_y_before).abs() < 0.001,
            "Anchor screen Y must be preserved: before={anchor_screen_y_before}, after={anchor_screen_y_after}"
        );
    }

    #[test]
    fn test_invalidate_markdown_geometry() {
        let mut state = MarkdownState {
            block_layouts: vec![
                BlockLayout {
                    estimated_height: 100.0,
                    measured_height: Some(150.0),
                },
                BlockLayout {
                    estimated_height: 200.0,
                    measured_height: Some(250.0),
                },
            ],
            ..Default::default()
        };

        invalidate_markdown_geometry(&mut state);
        assert_eq!(state.block_layouts[0].measured_height, None);
        assert_eq!(state.block_layouts[1].measured_height, None);
        assert_eq!(state.block_layouts[0].effective_height(), 100.0);
        assert_eq!(state.block_layouts[1].effective_height(), 200.0);
    }

    #[test]
    fn test_apply_measured_block_heights_updates_toc_offsets() {
        let mut state = MarkdownState {
            block_layouts: vec![
                BlockLayout::new(50.0),  // block 0 (Heading): [0, 50)
                BlockLayout::new(100.0), // block 1 (Paragraph): [50, 150)
                BlockLayout::new(50.0),  // block 2 (Heading): [150, 200)
            ],
            block_y_offsets: vec![0.0, 50.0, 150.0],
            toc: vec![
                crate::core::TocEntry {
                    level: 1,
                    text: "H1".to_string(),
                    block_index: 0,
                    y_offset: lc::CONTENT_PADDING + 0.0,
                },
                crate::core::TocEntry {
                    level: 2,
                    text: "H2".to_string(),
                    block_index: 2,
                    y_offset: lc::CONTENT_PADDING + 150.0,
                },
            ],
            total_content_height: 200.0 + lc::CONTENT_PADDING * 2.0,
            ..Default::default()
        };

        // Paragraph measured 160px (+60px)
        let measurements = vec![(1, 160.0)];
        apply_measured_block_heights(&mut state, &measurements, 14.0);

        assert_eq!(state.block_y_offsets[2], 210.0);
        assert_eq!(state.toc[1].y_offset, lc::CONTENT_PADDING + 210.0);
    }

    #[test]
    fn test_recompute_markdown_layout_fast_path_guard() {
        let blocks = vec![Block::Paragraph(vec![
            crate::parsers::markdown::Inline::Text("Test content".into()),
        ])];
        let mut state = MarkdownState::default();

        // Lần 1: tính toán bình thường
        recompute_markdown_layout(
            &mut state,
            &blocks,
            14.0,
            800.0,
            MarkdownLineBreakMode::default(),
        );
        assert_eq!(state.block_layouts.len(), 1);
        assert_eq!(state.layout_content_width, 800.0);
        assert_eq!(state.layout_font_size, 14.0);

        // Giả lập block được đo đạc chính xác
        state.block_layouts[0].measured_height = Some(99.0);

        // Lần 2: gọi lại với cùng kích thước -> fast-path guard return ngay, giữ nguyên measured_height
        recompute_markdown_layout(
            &mut state,
            &blocks,
            14.0,
            800.4,
            MarkdownLineBreakMode::default(),
        );
        assert_eq!(state.block_layouts[0].measured_height, Some(99.0));

        // Lần 3: gọi với content_width thay đổi đáng kể (> 1.0) -> recompute làm mất measured_height cũ
        recompute_markdown_layout(
            &mut state,
            &blocks,
            14.0,
            810.0,
            MarkdownLineBreakMode::default(),
        );
        assert_eq!(state.block_layouts[0].measured_height, None);
        assert_eq!(state.layout_content_width, 810.0);

        // Lần 4: đổi line_break_mode -> recompute vượt qua fast-path guard
        state.block_layouts[0].measured_height = Some(99.0);
        recompute_markdown_layout(
            &mut state,
            &blocks,
            14.0,
            810.0,
            MarkdownLineBreakMode::Space,
        );
        assert_eq!(state.block_layouts[0].measured_height, None);
        assert_eq!(state.layout_line_break_mode, MarkdownLineBreakMode::Space);
    }

    #[test]
    fn test_force_recompute_markdown_layout_on_image_load() {
        let img_path = "/home/user/notes/images/figure1.png".to_string();
        let blocks = vec![
            Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
                "Paragraph 1".into(),
            )]),
            Block::Image {
                alt: "Test image".into(),
                path: img_path.clone(),
                width: None,
                height: None,
                link_url: None,
            },
            Block::Paragraph(vec![crate::parsers::markdown::Inline::Text(
                "Paragraph 2".into(),
            )]),
        ];

        let mut state = MarkdownState::default();
        recompute_markdown_layout(
            &mut state,
            &blocks,
            14.0,
            800.0,
            MarkdownLineBreakMode::default(),
        );
        let initial_total_h = state.total_content_height;
        let initial_p2_offset = state.block_y_offsets[2];

        // Giả lập block 0 đã được đo đạc chính xác
        state.block_layouts[0].measured_height = Some(45.0);

        // Ảnh load xong: kích thước 800x600 được lưu vào cached_image_sizes
        state.cached_image_sizes.insert(img_path, (800, 600));

        // recompute thường bị fast-path chặn vì width/font_size không đổi
        recompute_markdown_layout(
            &mut state,
            &blocks,
            14.0,
            800.0,
            MarkdownLineBreakMode::default(),
        );
        assert_eq!(state.total_content_height, initial_total_h);

        // force_recompute_markdown_layout vượt qua guard và cập nhật đúng kích thước
        force_recompute_markdown_layout(&mut state, &blocks, 14.0, 800.0);
        assert!(
            state.total_content_height > initial_total_h,
            "total_content_height must expand after image decoded: was {initial_total_h}, now {}",
            state.total_content_height
        );
        assert_eq!(
            state.block_layouts[0].measured_height,
            Some(45.0),
            "Non-image block measured_height must be preserved"
        );
        assert_eq!(
            state.block_layouts[1].measured_height, None,
            "Image block measured_height should be cleared for fresh layout"
        );
        assert!(
            state.block_y_offsets[2] > initial_p2_offset,
            "Block 2 offset must shift down: was {initial_p2_offset}, now {}",
            state.block_y_offsets[2]
        );
    }
}
