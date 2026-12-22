use crate::core::{KglanceState, PreviewData};

pub trait EpubHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn current_content(&self) -> Option<&PreviewData>;
    fn split_state_and_content_mut(&mut self) -> (&mut KglanceState, Option<&mut PreviewData>);
    fn ctrl_held(&self) -> bool;
    fn record_read_position(&mut self);
    fn close_file_tree(&mut self);
}
use crate::app::messages::Message;
use iced::Task;
use iced::widget::operation;

use super::anchor::*;

pub fn handle_sidebar_toggled(host: &mut impl EpubHost) -> Task<Message> {
    host.state_mut().epub.sidebar_visible = !host.state_mut().epub.sidebar_visible;
    if host.state_mut().epub.sidebar_visible {
        host.close_file_tree();
    }

    let is_continuous = host.state_mut().config.ui.epub_reading_mode
        == crate::core::config::EpubReadingMode::Continuous;
    let anchor = if is_continuous {
        capture_continuous_anchor(&host.state_mut().epub)
    } else {
        capture_single_chapter_anchor(&host.state_mut().epub)
    };

    let state = host.state_mut();
    let content_width = state.epub_content_width();
    let font_size = state.font_size;

    if is_continuous {
        crate::features::markdown::recompute_markdown_layout(
            &mut state.epub.markdown_state,
            &state.epub.continuous_blocks,
            font_size,
            content_width,
            crate::core::config::MarkdownLineBreakMode::Space,
        );
    } else {
        let idx = state.epub.active_chapter;
        if let Some(active_ch) = state.epub.chapters.get(idx) {
            crate::features::markdown::recompute_markdown_layout(
                &mut state.epub.markdown_state,
                &active_ch.blocks,
                font_size,
                content_width,
                crate::core::config::MarkdownLineBreakMode::Space,
            );
        }
    }

    let new_y = if is_continuous {
        resolve_continuous_anchor_scroll_y(&host.state_mut().epub, &anchor)
    } else {
        resolve_single_chapter_anchor_scroll_y(&host.state_mut().epub, &anchor)
    };

    host.state_mut().epub.scroll_y = new_y;
    host.state_mut().epub.markdown_state.scroll_y = new_y;
    host.state_mut()
        .epub
        .markdown_state
        .scroll_controller
        .stop(new_y);
    host.state_mut()
        .epub
        .markdown_state
        .smooth_scroll
        .stop(new_y);
    host.record_read_position();

    operation::scroll_to(
        "content_scroll",
        operation::AbsoluteOffset { x: 0.0, y: new_y },
    )
}

pub fn ensure_chapter_loaded(host: &mut impl EpubHost, idx: usize) {
    if host.state_mut().config.ui.epub_reading_mode
        == crate::core::config::EpubReadingMode::Continuous
    {
        return;
    }
    if idx < host.state_mut().epub.chapters.len() {
        if host.state_mut().epub.chapters[idx].blocks.is_empty() {
            let path_str = host.state_mut().file_name.clone();
            let chapter_file_href = host.state_mut().epub.chapters[idx].file_href.clone();
            let chapter_anchor = host.state_mut().epub.chapters[idx].anchor.clone();

            let existing_blocks = host
                .state_mut()
                .epub
                .chapters
                .iter()
                .find(|ch| ch.file_href == chapter_file_href && !ch.blocks.is_empty())
                .map(|ch| ch.blocks.clone());

            if let Some(blocks) = existing_blocks {
                if let Some(crate::core::PreviewData::Epub {
                    chapters: preview_chapters,
                    ..
                }) = host.split_state_and_content_mut().1
                {
                    for preview_ch in preview_chapters.iter_mut() {
                        if preview_ch.file_href == chapter_file_href {
                            preview_ch.blocks = blocks.clone();
                        }
                    }
                }
                for ch in host.state_mut().epub.chapters.iter_mut() {
                    if ch.file_href == chapter_file_href {
                        ch.blocks = blocks.clone();
                    }
                }
            } else if !path_str.is_empty() {
                let path = std::path::Path::new(&path_str);
                let cached_css = if !host.state_mut().epub.cached_stylesheets.is_empty() {
                    Some(&host.state_mut().epub.cached_stylesheets)
                } else {
                    None
                };
                if let Ok(((new_blocks, new_images, new_styles), parsed_css)) =
                    crate::features::epub::parser::load_chapter_content_and_images_cached(
                        path,
                        &chapter_file_href,
                        chapter_anchor.as_deref(),
                        cached_css,
                    )
                {
                    if let Some(css) = parsed_css {
                        host.state_mut().epub.cached_stylesheets = css;
                    }
                    if let Some(crate::core::PreviewData::Epub {
                        images,
                        chapters: preview_chapters,
                        ..
                    }) = host.split_state_and_content_mut().1
                    {
                        for (k, v) in new_images {
                            images.insert(k, v);
                        }
                        for preview_ch in preview_chapters.iter_mut() {
                            if preview_ch.file_href == chapter_file_href {
                                preview_ch.blocks = new_blocks.clone();
                            }
                        }
                    }
                    host.state_mut().epub.markdown_state.block_styles = new_styles;
                    for ch in host.state_mut().epub.chapters.iter_mut() {
                        if ch.file_href == chapter_file_href {
                            ch.blocks = new_blocks.clone();
                        }
                    }
                    for p in crate::features::epub::parser::extract_images_from_blocks(&new_blocks)
                    {
                        if !host.state_mut().epub.gallery_image_paths.contains(&p) {
                            host.state_mut().epub.gallery_image_paths.push(p);
                        }
                    }
                }
            }
        }

        let (state, content) = host.split_state_and_content_mut();
        state.epub.active_chapter = idx;

        if let Some(crate::core::PreviewData::Epub { images, .. }) = content {
            crate::features::epub::state::ensure_chapter_images(
                &mut state.epub.markdown_state,
                &state.epub.chapters,
                idx,
                images,
            );
        }

        let content_width = state.epub_content_width();
        let font_size = state.font_size;
        if let Some(active_ch) = state.epub.chapters.get(idx) {
            crate::features::markdown::recompute_markdown_layout(
                &mut state.epub.markdown_state,
                &active_ch.blocks,
                font_size,
                content_width,
                crate::core::config::MarkdownLineBreakMode::Space,
            );
        }
    }
}

pub fn ensure_all_chapters_loaded(host: &mut impl EpubHost) {
    let state = host.state_mut();
    if !state.epub.chapters.iter().any(|c| c.blocks.is_empty()) || state.file_name.is_empty() {
        return;
    }

    let file_name = state.file_name.clone();
    let path = std::path::Path::new(&file_name);
    if let Ok((full_chs, new_imgs, full_styles)) =
        crate::features::epub::parser::load_all_chapters_and_images_from_epub(
            path,
            &state.epub.chapters,
        )
    {
        for (i, ch) in full_chs.into_iter().enumerate() {
            if let Some(target) = state.epub.chapters.get_mut(i)
                && target.blocks.is_empty()
            {
                target.blocks = ch.blocks;
            }
        }

        let (state, content) = host.split_state_and_content_mut();
        if let Some(crate::core::PreviewData::Epub {
            chapters, images, ..
        }) = content
        {
            for (i, ch) in state.epub.chapters.iter().enumerate() {
                if let Some(preview_ch) = chapters.get_mut(i)
                    && preview_ch.blocks.is_empty()
                {
                    preview_ch.blocks = ch.blocks.clone();
                }
            }
            for (k, v) in new_imgs {
                images.entry(k).or_insert(v);
            }
        }

        if state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous {
            for (k, v) in full_styles {
                state.epub.markdown_state.block_styles.entry(k).or_insert(v);
            }
        }

        let mut gallery_paths = Vec::new();
        for ch in &state.epub.chapters {
            for p in crate::features::epub::parser::extract_images_from_blocks(&ch.blocks) {
                if !state.epub.gallery_image_paths.contains(&p) && !gallery_paths.contains(&p) {
                    gallery_paths.push(p);
                }
            }
        }
        state.epub.gallery_image_paths.extend(gallery_paths);
    }
}

pub fn handle_chapter_clicked(host: &mut impl EpubHost, idx: usize) -> Task<Message> {
    handle_chapter_and_anchor_jump(host, idx, None)
}

pub fn handle_chapter_and_anchor_jump(
    host: &mut impl EpubHost,
    idx: usize,
    anchor: Option<&str>,
) -> Task<Message> {
    if idx < host.state_mut().epub.chapters.len() {
        if host.state_mut().config.ui.epub_reading_mode
            == crate::core::config::EpubReadingMode::Continuous
        {
            host.state_mut().epub.active_chapter = idx;
            host.record_read_position();

            let state = host.state();
            let base_block_idx = state
                .epub
                .chapter_target_offsets
                .get(idx)
                .or_else(|| state.epub.chapter_block_offsets.get(idx))
                .copied()
                .unwrap_or(0);

            let target_block_idx = if let Some(anc) = anchor {
                crate::features::epub::parser::find_block_index(
                    &host.state_mut().epub.continuous_blocks,
                    Some(anc),
                    None,
                )
                .unwrap_or(base_block_idx)
            } else {
                base_block_idx
            };

            let target_y = host
                .state_mut()
                .epub
                .markdown_state
                .block_y_offsets
                .get(target_block_idx)
                .copied()
                .unwrap_or(0.0);

            let max_y = crate::core::scroll::max_scroll_y(
                host.state_mut().epub.markdown_state.total_content_height,
                host.state_mut().epub.markdown_state.viewport_height,
            );
            let clamped_y = if max_y > 0.0 {
                target_y.clamp(0.0, max_y)
            } else {
                target_y
            };

            host.state_mut().epub.markdown_state.scroll_y = clamped_y;
            host.state_mut()
                .epub
                .markdown_state
                .scroll_controller
                .stop(clamped_y);
            host.state_mut()
                .epub
                .markdown_state
                .smooth_scroll
                .stop(clamped_y);

            return operation::scroll_to(
                "content_scroll",
                operation::AbsoluteOffset {
                    x: 0.0,
                    y: clamped_y,
                },
            );
        }

        ensure_chapter_loaded(host, idx);
        host.record_read_position();

        let state = host.state();
        let chapter = &state.epub.chapters[idx];
        let target_y = if let Some(anc) = anchor {
            crate::features::epub::parser::find_block_index(&chapter.blocks, Some(anc), None)
                .and_then(|b_idx| {
                    state
                        .epub
                        .markdown_state
                        .block_y_offsets
                        .get(b_idx)
                        .copied()
                })
                .unwrap_or(0.0)
        } else if let Some(block_idx) = crate::features::epub::parser::find_block_index(
            &chapter.blocks,
            chapter.anchor.as_deref(),
            Some(&chapter.title),
        ) {
            state
                .epub
                .markdown_state
                .block_y_offsets
                .get(block_idx)
                .copied()
                .unwrap_or(0.0)
        } else {
            0.0
        };

        let max_y = crate::core::scroll::max_scroll_y(
            state.epub.markdown_state.total_content_height,
            state.epub.markdown_state.viewport_height,
        );
        let clamped_y = if max_y > 0.0 {
            target_y.clamp(0.0, max_y)
        } else {
            target_y
        };

        let mut all_image_paths = Vec::new();
        for block in &chapter.blocks {
            crate::features::markdown::parser::collect_image_paths(block, &mut all_image_paths);
        }
        all_image_paths.sort();
        all_image_paths.dedup();

        let state = host.state_mut();
        state
            .epub
            .markdown_state
            .svg_generation_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        state.epub.markdown_state.cached_svg_handles.clear();
        state.epub.markdown_state.diagram_source_blocks.clear();
        state.epub.markdown_state.scroll_y = clamped_y;
        state.epub.markdown_state.scroll_controller.stop(clamped_y);
        state.epub.markdown_state.smooth_scroll.stop(clamped_y);

        let scroll_task = operation::scroll_to(
            "content_scroll",
            operation::AbsoluteOffset {
                x: 0.0,
                y: clamped_y,
            },
        );

        let mut tasks = vec![scroll_task];
        let current_gen = state
            .epub
            .markdown_state
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed);
        let gen_arc = state.epub.markdown_state.generation_id.clone();
        let svg_gen_arc = state.epub.markdown_state.svg_generation_id.clone();
        let app_theme = state.app_theme;
        if let Some(ch) = state.epub.chapters.get(idx) {
            crate::features::markdown::view::components::image::refresh_svg_handles(
                &mut state.epub.markdown_state,
                &ch.blocks,
            );
            tasks.extend(
                crate::features::markdown::view::components::image::spawn_svg_render_tasks(
                    &ch.blocks,
                    svg_gen_arc,
                    app_theme,
                ),
            );
        }
        for path_str in all_image_paths {
            if crate::core::net::is_remote_url(&path_str) {
                tasks.push(crate::features::markdown::spawn_image_load_task(
                    path_str,
                    None,
                    gen_arc.clone(),
                    current_gen,
                ));
            }
        }

        return Task::batch(tasks);
    }
    Task::none()
}

pub fn handle_chapter_toggle_collapse(host: &mut impl EpubHost, idx: usize) -> Task<Message> {
    if host.state_mut().epub.collapsed_chapters.contains(&idx) {
        host.state_mut().epub.collapsed_chapters.remove(&idx);
    } else {
        host.state_mut().epub.collapsed_chapters.insert(idx);
    }
    crate::features::epub::view::sidebar::rebuild_chapter_y_offsets(&mut host.state_mut().epub);
    Task::none()
}

pub fn handle_reading_mode_changed(
    host: &mut impl EpubHost,
    mode: crate::core::config::EpubReadingMode,
) -> Task<Message> {
    if host.state_mut().config.ui.epub_reading_mode == mode {
        return Task::none();
    }

    let old_mode = host.state_mut().config.ui.epub_reading_mode;
    host.state_mut().config.ui.epub_reading_mode = mode;
    host.state_mut().config.ui.epub_reading_mode = mode;

    let state = host.state_mut();
    let file_name = state.file_name.clone();
    if !file_name.is_empty()
        && let Some(pos) = state.read_positions.get(&file_name)
    {
        state.read_positions.insert(
            file_name,
            crate::core::ReadPosition {
                reading_mode: Some(mode),
                ..pos
            },
        );
        host.state_mut().read_positions_dirty = true;
    }

    let anchor = match old_mode {
        crate::core::config::EpubReadingMode::Continuous => {
            capture_continuous_anchor(&host.state_mut().epub)
        }
        crate::core::config::EpubReadingMode::SingleChapter => {
            capture_single_chapter_anchor(&host.state_mut().epub)
        }
    };

    let (title_clone, author_clone, chapters_clone) = {
        let Some(crate::core::PreviewData::Epub {
            title,
            author,
            chapters,
            ..
        }) = host.current_content()
        else {
            return Task::none();
        };

        let chapters_clone = if host
            .state()
            .epub
            .chapters
            .iter()
            .any(|c| !c.blocks.is_empty())
        {
            host.state().epub.chapters.clone()
        } else {
            chapters.clone()
        };
        (title.clone(), author.clone(), chapters_clone)
    };

    // Reset scroll_y so populate_state does not reuse mismatched coordinates from previous mode
    let (state, content) = host.split_state_and_content_mut();
    state.epub.markdown_state.scroll_y = 0.0;

    if let Some(crate::core::PreviewData::Epub { images, .. }) = content {
        crate::features::epub::state::populate_state(
            state,
            &title_clone,
            &author_clone,
            &chapters_clone,
            anchor.chapter_idx,
            images,
        );
    }

    if mode == crate::core::config::EpubReadingMode::SingleChapter
        && host
            .state_mut()
            .epub
            .chapters
            .get(anchor.chapter_idx)
            .is_some_and(|c| c.blocks.is_empty())
    {
        ensure_chapter_loaded(host, anchor.chapter_idx);
    }

    let target_y = match mode {
        crate::core::config::EpubReadingMode::Continuous => {
            resolve_continuous_anchor_scroll_y(&host.state_mut().epub, &anchor)
        }
        crate::core::config::EpubReadingMode::SingleChapter => {
            resolve_single_chapter_anchor_scroll_y(&host.state_mut().epub, &anchor)
        }
    };

    host.state_mut().epub.active_chapter = anchor.chapter_idx;
    host.state_mut().epub.scroll_y = target_y;
    host.state_mut().epub.markdown_state.scroll_y = target_y;
    host.state_mut()
        .epub
        .markdown_state
        .scroll_controller
        .stop(target_y);
    host.state_mut()
        .epub
        .markdown_state
        .smooth_scroll
        .stop(target_y);

    if let Some(crate::core::PreviewData::Epub { active_chapter, .. }) =
        host.split_state_and_content_mut().1
    {
        *active_chapter = anchor.chapter_idx;
    }

    host.record_read_position();

    let mut tasks = vec![operation::scroll_to(
        "content_scroll",
        operation::AbsoluteOffset {
            x: 0.0,
            y: target_y,
        },
    )];
    let state = host.state_mut();
    state
        .epub
        .markdown_state
        .svg_generation_id
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    state.epub.markdown_state.diagram_source_blocks.clear();
    let app_theme = state.app_theme;
    let svg_gen_arc = state.epub.markdown_state.svg_generation_id.clone();
    let active_blocks = match mode {
        crate::core::config::EpubReadingMode::Continuous => state.epub.continuous_blocks.as_slice(),
        crate::core::config::EpubReadingMode::SingleChapter => state
            .epub
            .chapters
            .get(state.epub.active_chapter)
            .map(|c| c.blocks.as_slice())
            .unwrap_or(&[]),
    };
    crate::features::markdown::view::components::image::refresh_svg_handles(
        &mut state.epub.markdown_state,
        active_blocks,
    );
    tasks.extend(
        crate::features::markdown::view::components::image::spawn_svg_render_tasks(
            active_blocks,
            svg_gen_arc,
            app_theme,
        ),
    );
    Task::batch(tasks)
}

pub fn handle_search_query_changed(host: &mut impl EpubHost, query: String) -> Task<Message> {
    host.state_mut().epub.search.query = query.clone();
    host.state_mut().epub.search.active_match_index = 0;
    host.state_mut().epub.markdown_state.search_query = query.clone();
    host.state_mut().epub.markdown_state.search_match_index = 0;

    if query.trim().is_empty() {
        host.state_mut().epub.search.matches.clear();
        host.state_mut().epub.markdown_state.search_match_count = 0;
        host.state_mut()
            .epub
            .markdown_state
            .search_match_blocks
            .clear();
        host.state_mut().epub.markdown_state.search_info.clear();
        return Task::none();
    }

    ensure_all_chapters_loaded(host);

    let matches = super::search::search_epub_chapters(&host.state_mut().epub.chapters, &query);
    let total = matches.len();

    // Map match blocks for current view highlighting
    let mut match_blocks = Vec::new();
    let is_continuous = host.state_mut().config.ui.epub_reading_mode
        == crate::core::config::EpubReadingMode::Continuous;
    for m in &matches {
        if is_continuous {
            let state = host.state();
            let (start, header_count) = continuous_chapter_start_and_header(
                &state.epub.chapters,
                m.chapter_index,
                &state.epub.chapter_block_offsets,
            );
            match_blocks.push(start + header_count + m.block_index);
        } else if m.chapter_index == host.state_mut().epub.active_chapter {
            match_blocks.push(m.block_index);
        }
    }

    host.state_mut().epub.search.matches = matches;
    host.state_mut().epub.markdown_state.search_match_count = total;
    host.state_mut().epub.markdown_state.search_match_blocks = match_blocks;
    host.state_mut().epub.markdown_state.search_info = if total > 0 {
        format!("1/{total}")
    } else {
        String::new()
    };

    Task::none()
}

pub fn handle_search_next(host: &mut impl EpubHost) -> Task<Message> {
    let total = host.state_mut().epub.search.total_matches();
    if total == 0 {
        return Task::none();
    }
    let next_idx = (host.state_mut().epub.search.active_match_index + 1) % total;
    jump_to_search_match(host, next_idx)
}

pub fn handle_search_prev(host: &mut impl EpubHost) -> Task<Message> {
    let total = host.state_mut().epub.search.total_matches();
    if total == 0 {
        return Task::none();
    }
    let prev_idx = if host.state_mut().epub.search.active_match_index == 0 {
        total - 1
    } else {
        host.state_mut().epub.search.active_match_index - 1
    };
    jump_to_search_match(host, prev_idx)
}

pub fn handle_search_clear(host: &mut impl EpubHost) -> Task<Message> {
    host.state_mut().epub.search.clear();
    host.state_mut().epub.markdown_state.search_query.clear();
    host.state_mut().epub.markdown_state.search_match_count = 0;
    host.state_mut().epub.markdown_state.search_match_index = 0;
    host.state_mut()
        .epub
        .markdown_state
        .search_match_blocks
        .clear();
    host.state_mut().epub.markdown_state.search_info.clear();
    Task::none()
}

pub fn handle_search_result_clicked(host: &mut impl EpubHost, match_idx: usize) -> Task<Message> {
    jump_to_search_match(host, match_idx)
}

fn jump_to_search_match(host: &mut impl EpubHost, match_idx: usize) -> Task<Message> {
    let Some(m) = host.state_mut().epub.search.matches.get(match_idx).cloned() else {
        return Task::none();
    };

    host.state_mut().epub.search.active_match_index = match_idx;
    host.state_mut().epub.markdown_state.search_match_index = match_idx;
    host.state_mut().epub.markdown_state.search_info = format!(
        "{}/{}",
        match_idx + 1,
        host.state_mut().epub.search.total_matches()
    );

    if host.state().config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous
    {
        let state = host.state();
        let (ch_start, header_count) = continuous_chapter_start_and_header(
            &state.epub.chapters,
            m.chapter_index,
            &state.epub.chapter_block_offsets,
        );
        let target_block = ch_start + header_count + m.block_index;
        let raw_block_y = host
            .state_mut()
            .epub
            .markdown_state
            .block_y_offsets
            .get(target_block)
            .copied()
            .unwrap_or(0.0);

        let vh = host.state_mut().epub.markdown_state.viewport_height;
        let offset_padding = if vh > 0.0 {
            (vh * 0.25).max(40.0)
        } else {
            40.0
        };
        let target_y = (raw_block_y - offset_padding).max(0.0);

        let max_y = crate::core::scroll::max_scroll_y(
            host.state_mut().epub.markdown_state.total_content_height,
            vh,
        );
        let clamped_y = if max_y > 0.0 {
            target_y.clamp(0.0, max_y)
        } else {
            target_y
        };

        host.state_mut().epub.active_chapter = m.chapter_index;
        let current_y = host.state_mut().epub.markdown_state.scroll_y;
        host.state_mut().epub.markdown_state.scroll_y = clamped_y;
        host.state_mut()
            .epub
            .markdown_state
            .scroll_controller
            .stop(clamped_y);
        host.state_mut()
            .epub
            .markdown_state
            .smooth_scroll
            .start_navigation(current_y, clamped_y, max_y);

        // Pre-synchronize virtual window to clamped_y so target_block is immediately in DOM
        let md = &mut host.state_mut().epub.markdown_state;
        crate::features::markdown::view::window::sync_window(
            &mut md.virtual_window,
            &md.block_y_offsets,
            clamped_y,
            vh,
            crate::features::epub::view::content::VIRTUAL_THRESHOLD,
        );

        operation::scroll_to(
            "content_scroll",
            operation::AbsoluteOffset {
                x: 0.0,
                y: clamped_y,
            },
        )
    } else {
        if m.chapter_index != host.state_mut().epub.active_chapter {
            ensure_chapter_loaded(host, m.chapter_index);
            host.state_mut().epub.active_chapter = m.chapter_index;
        }
        let raw_block_y = host
            .state_mut()
            .epub
            .markdown_state
            .block_y_offsets
            .get(m.block_index)
            .copied()
            .unwrap_or(0.0);

        let vh = host.state_mut().epub.markdown_state.viewport_height;
        let offset_padding = if vh > 0.0 {
            (vh * 0.25).max(40.0)
        } else {
            40.0
        };
        let target_y = (raw_block_y - offset_padding).max(0.0);

        let max_y = crate::core::scroll::max_scroll_y(
            host.state_mut().epub.markdown_state.total_content_height,
            vh,
        );
        let clamped_y = if max_y > 0.0 {
            target_y.clamp(0.0, max_y)
        } else {
            target_y
        };

        let current_y = host.state_mut().epub.markdown_state.scroll_y;
        host.state_mut().epub.markdown_state.scroll_y = clamped_y;
        host.state_mut()
            .epub
            .markdown_state
            .scroll_controller
            .stop(clamped_y);
        host.state_mut()
            .epub
            .markdown_state
            .smooth_scroll
            .start_navigation(current_y, clamped_y, max_y);

        let md = &mut host.state_mut().epub.markdown_state;
        crate::features::markdown::view::window::sync_window(
            &mut md.virtual_window,
            &md.block_y_offsets,
            clamped_y,
            vh,
            crate::features::epub::view::content::VIRTUAL_THRESHOLD,
        );

        operation::scroll_to(
            "content_scroll",
            operation::AbsoluteOffset {
                x: 0.0,
                y: clamped_y,
            },
        )
    }
}

pub use super::lightbox_ops::*;

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
