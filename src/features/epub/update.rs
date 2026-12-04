use crate::app::KglanceApp;
use crate::app::messages::Message;
use iced::Task;
use iced::widget::operation;

use super::anchor::*;

pub fn handle_sidebar_toggled(app: &mut KglanceApp) -> Task<Message> {
    app.state.epub.sidebar_visible = !app.state.epub.sidebar_visible;
    if app.state.epub.sidebar_visible {
        crate::app::update::file_tree::close_file_tree(app);
    }

    let is_continuous =
        app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous;
    let anchor = if is_continuous {
        capture_continuous_anchor(&app.state.epub)
    } else {
        capture_single_chapter_anchor(&app.state.epub)
    };

    let content_width = app.state.epub_content_width();

    if is_continuous {
        crate::features::markdown::recompute_markdown_layout(
            &mut app.state.epub.markdown_state,
            &app.state.epub.continuous_blocks,
            app.state.font_size,
            content_width,
        );
    } else {
        let idx = app.state.epub.active_chapter;
        if let Some(active_ch) = app.state.epub.chapters.get(idx) {
            crate::features::markdown::recompute_markdown_layout(
                &mut app.state.epub.markdown_state,
                &active_ch.blocks,
                app.state.font_size,
                content_width,
            );
        }
    }

    let new_y = if is_continuous {
        resolve_continuous_anchor_scroll_y(&app.state.epub, &anchor)
    } else {
        resolve_single_chapter_anchor_scroll_y(&app.state.epub, &anchor)
    };

    app.state.epub.scroll_y = new_y;
    app.state.epub.markdown_state.scroll_y = new_y;
    app.state.epub.markdown_state.scroll_controller.stop(new_y);
    app.state.epub.markdown_state.smooth_scroll.stop(new_y);
    app.record_read_position();

    operation::scroll_to(
        "content_scroll",
        operation::AbsoluteOffset { x: 0.0, y: new_y },
    )
}

pub fn ensure_chapter_loaded(app: &mut KglanceApp, idx: usize) {
    if app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous {
        return;
    }
    if idx < app.state.epub.chapters.len() {
        if app.state.epub.chapters[idx].blocks.is_empty() {
            let path_str = app.state.file_name.clone();
            let chapter_file_href = app.state.epub.chapters[idx].file_href.clone();
            let chapter_anchor = app.state.epub.chapters[idx].anchor.clone();

            let existing_blocks = app
                .state
                .epub
                .chapters
                .iter()
                .find(|ch| ch.file_href == chapter_file_href && !ch.blocks.is_empty())
                .map(|ch| ch.blocks.clone());

            if let Some(blocks) = existing_blocks {
                if let Some(crate::core::PreviewData::Epub {
                    chapters: preview_chapters,
                    ..
                }) = &mut app.current_content
                {
                    for preview_ch in preview_chapters.iter_mut() {
                        if preview_ch.file_href == chapter_file_href {
                            preview_ch.blocks = blocks.clone();
                        }
                    }
                }
                for ch in app.state.epub.chapters.iter_mut() {
                    if ch.file_href == chapter_file_href {
                        ch.blocks = blocks.clone();
                    }
                }
            } else if !path_str.is_empty() {
                let path = std::path::Path::new(&path_str);
                let cached_css = if !app.state.epub.cached_stylesheets.is_empty() {
                    Some(&app.state.epub.cached_stylesheets)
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
                        app.state.epub.cached_stylesheets = css;
                    }
                    if let Some(crate::core::PreviewData::Epub {
                        images,
                        chapters: preview_chapters,
                        ..
                    }) = &mut app.current_content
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
                    app.state.epub.markdown_state.block_styles = new_styles;
                    for ch in app.state.epub.chapters.iter_mut() {
                        if ch.file_href == chapter_file_href {
                            ch.blocks = new_blocks.clone();
                        }
                    }
                    for p in crate::features::epub::parser::extract_images_from_blocks(&new_blocks)
                    {
                        if !app.state.epub.gallery_image_paths.contains(&p) {
                            app.state.epub.gallery_image_paths.push(p);
                        }
                    }
                }
            }
        }

        app.state.epub.active_chapter = idx;

        if let Some(crate::core::PreviewData::Epub { images, .. }) = &app.current_content {
            crate::features::epub::state::ensure_chapter_images(
                &mut app.state.epub.markdown_state,
                &app.state.epub.chapters,
                idx,
                images,
            );
        }

        if let Some(active_ch) = app.state.epub.chapters.get(idx) {
            let content_width = app.state.epub_content_width();
            crate::features::markdown::recompute_markdown_layout(
                &mut app.state.epub.markdown_state,
                &active_ch.blocks,
                app.state.font_size,
                content_width,
            );
        }
    }
}

pub fn ensure_all_chapters_loaded(app: &mut KglanceApp) {
    if !app.state.epub.chapters.iter().any(|c| c.blocks.is_empty())
        || app.state.file_name.is_empty()
    {
        return;
    }

    let path = std::path::Path::new(&app.state.file_name);
    if let Ok((full_chs, new_imgs, full_styles)) =
        crate::features::epub::parser::load_all_chapters_and_images_from_epub(
            path,
            &app.state.epub.chapters,
        )
    {
        for (i, ch) in full_chs.into_iter().enumerate() {
            if let Some(target) = app.state.epub.chapters.get_mut(i)
                && target.blocks.is_empty()
            {
                target.blocks = ch.blocks;
            }
        }

        if let Some(crate::core::PreviewData::Epub {
            chapters, images, ..
        }) = &mut app.current_content
        {
            for (i, ch) in app.state.epub.chapters.iter().enumerate() {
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

        if app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous
        {
            for (k, v) in full_styles {
                app.state
                    .epub
                    .markdown_state
                    .block_styles
                    .entry(k)
                    .or_insert(v);
            }
        }

        for ch in &app.state.epub.chapters {
            for p in crate::features::epub::parser::extract_images_from_blocks(&ch.blocks) {
                if !app.state.epub.gallery_image_paths.contains(&p) {
                    app.state.epub.gallery_image_paths.push(p);
                }
            }
        }
    }
}

pub fn handle_chapter_clicked(app: &mut KglanceApp, idx: usize) -> Task<Message> {
    handle_chapter_and_anchor_jump(app, idx, None)
}

pub fn handle_chapter_and_anchor_jump(
    app: &mut KglanceApp,
    idx: usize,
    anchor: Option<&str>,
) -> Task<Message> {
    if idx < app.state.epub.chapters.len() {
        if app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous
        {
            app.state.epub.active_chapter = idx;
            app.record_read_position();

            let base_block_idx = app
                .state
                .epub
                .chapter_target_offsets
                .get(idx)
                .or_else(|| app.state.epub.chapter_block_offsets.get(idx))
                .copied()
                .unwrap_or(0);

            let target_block_idx = if let Some(anc) = anchor {
                crate::features::epub::parser::find_block_index(
                    &app.state.epub.continuous_blocks,
                    Some(anc),
                    None,
                )
                .unwrap_or(base_block_idx)
            } else {
                base_block_idx
            };

            let target_y = app
                .state
                .epub
                .markdown_state
                .block_y_offsets
                .get(target_block_idx)
                .copied()
                .unwrap_or(0.0);

            let max_y = crate::core::scroll::max_scroll_y(
                app.state.epub.markdown_state.total_content_height,
                app.state.epub.markdown_state.viewport_height,
            );
            let clamped_y = if max_y > 0.0 {
                target_y.clamp(0.0, max_y)
            } else {
                target_y
            };

            app.state.epub.markdown_state.scroll_y = clamped_y;
            app.state
                .epub
                .markdown_state
                .scroll_controller
                .stop(clamped_y);
            app.state.epub.markdown_state.smooth_scroll.stop(clamped_y);

            return operation::scroll_to(
                "content_scroll",
                operation::AbsoluteOffset {
                    x: 0.0,
                    y: clamped_y,
                },
            );
        }

        ensure_chapter_loaded(app, idx);
        app.record_read_position();

        let chapter = &app.state.epub.chapters[idx];
        let target_y = if let Some(anc) = anchor {
            crate::features::epub::parser::find_block_index(&chapter.blocks, Some(anc), None)
                .and_then(|b_idx| {
                    app.state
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
            app.state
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
            app.state.epub.markdown_state.total_content_height,
            app.state.epub.markdown_state.viewport_height,
        );
        let clamped_y = if max_y > 0.0 {
            target_y.clamp(0.0, max_y)
        } else {
            target_y
        };

        app.state.epub.markdown_state.scroll_y = clamped_y;
        app.state
            .epub
            .markdown_state
            .scroll_controller
            .stop(clamped_y);
        app.state.epub.markdown_state.smooth_scroll.stop(clamped_y);

        let scroll_task = operation::scroll_to(
            "content_scroll",
            operation::AbsoluteOffset {
                x: 0.0,
                y: clamped_y,
            },
        );

        let mut tasks = vec![scroll_task];
        let current_gen = app
            .state
            .epub
            .markdown_state
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed);
        let mut all_image_paths = Vec::new();
        for block in &chapter.blocks {
            crate::features::markdown::parser::collect_image_paths(block, &mut all_image_paths);
        }
        all_image_paths.sort();
        all_image_paths.dedup();

        let gen_arc = app.state.epub.markdown_state.generation_id.clone();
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

pub fn handle_chapter_toggle_collapse(app: &mut KglanceApp, idx: usize) -> Task<Message> {
    if app.state.epub.collapsed_chapters.contains(&idx) {
        app.state.epub.collapsed_chapters.remove(&idx);
    } else {
        app.state.epub.collapsed_chapters.insert(idx);
    }
    crate::features::epub::view::sidebar::rebuild_chapter_y_offsets(&mut app.state.epub);
    Task::none()
}

pub fn handle_reading_mode_changed(
    app: &mut KglanceApp,
    mode: crate::core::config::EpubReadingMode,
) -> Task<Message> {
    if app.state.config.ui.epub_reading_mode == mode {
        return Task::none();
    }

    let old_mode = app.state.config.ui.epub_reading_mode;
    app.state.config.ui.epub_reading_mode = mode;
    app.state.config.ui.epub_reading_mode = mode;

    if !app.state.file_name.is_empty()
        && let Some(pos) = app.state.read_positions.get(&app.state.file_name)
    {
        app.state.read_positions.insert(
            app.state.file_name.clone(),
            crate::core::ReadPosition {
                reading_mode: Some(mode),
                ..pos
            },
        );
        app.state.read_positions_dirty = true;
    }

    let anchor = match old_mode {
        crate::core::config::EpubReadingMode::Continuous => {
            capture_continuous_anchor(&app.state.epub)
        }
        crate::core::config::EpubReadingMode::SingleChapter => {
            capture_single_chapter_anchor(&app.state.epub)
        }
    };

    let (title_clone, author_clone, chapters_clone) = {
        let Some(crate::core::PreviewData::Epub {
            title,
            author,
            chapters,
            ..
        }) = &app.current_content
        else {
            return Task::none();
        };

        let chapters_clone = if app.state.epub.chapters.iter().any(|c| !c.blocks.is_empty()) {
            app.state.epub.chapters.clone()
        } else {
            chapters.clone()
        };
        (title.clone(), author.clone(), chapters_clone)
    };

    // Reset scroll_y so populate_state does not reuse mismatched coordinates from previous mode
    app.state.epub.markdown_state.scroll_y = 0.0;

    if let Some(crate::core::PreviewData::Epub { images, .. }) = &app.current_content {
        crate::features::epub::state::populate_state(
            &mut app.state,
            &title_clone,
            &author_clone,
            &chapters_clone,
            anchor.chapter_idx,
            images,
        );
    }

    if mode == crate::core::config::EpubReadingMode::SingleChapter
        && app
            .state
            .epub
            .chapters
            .get(anchor.chapter_idx)
            .is_some_and(|c| c.blocks.is_empty())
    {
        ensure_chapter_loaded(app, anchor.chapter_idx);
    }

    let target_y = match mode {
        crate::core::config::EpubReadingMode::Continuous => {
            resolve_continuous_anchor_scroll_y(&app.state.epub, &anchor)
        }
        crate::core::config::EpubReadingMode::SingleChapter => {
            resolve_single_chapter_anchor_scroll_y(&app.state.epub, &anchor)
        }
    };

    app.state.epub.active_chapter = anchor.chapter_idx;
    app.state.epub.scroll_y = target_y;
    app.state.epub.markdown_state.scroll_y = target_y;
    app.state
        .epub
        .markdown_state
        .scroll_controller
        .stop(target_y);
    app.state.epub.markdown_state.smooth_scroll.stop(target_y);

    if let Some(crate::core::PreviewData::Epub { active_chapter, .. }) = &mut app.current_content {
        *active_chapter = anchor.chapter_idx;
    }

    app.record_read_position();

    operation::scroll_to(
        "content_scroll",
        operation::AbsoluteOffset {
            x: 0.0,
            y: target_y,
        },
    )
}

pub fn handle_search_query_changed(app: &mut KglanceApp, query: String) -> Task<Message> {
    app.state.epub.search.query = query.clone();
    app.state.epub.search.active_match_index = 0;
    app.state.epub.markdown_state.search_query = query.clone();
    app.state.epub.markdown_state.search_match_index = 0;

    if query.trim().is_empty() {
        app.state.epub.search.matches.clear();
        app.state.epub.markdown_state.search_match_count = 0;
        app.state.epub.markdown_state.search_match_blocks.clear();
        app.state.epub.markdown_state.search_info.clear();
        return Task::none();
    }

    ensure_all_chapters_loaded(app);

    let matches = super::search::search_epub_chapters(&app.state.epub.chapters, &query);
    let total = matches.len();

    // Map match blocks for current view highlighting
    let mut match_blocks = Vec::new();
    let is_continuous =
        app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous;
    for m in &matches {
        if is_continuous {
            let (start, header_count) = continuous_chapter_start_and_header(
                &app.state.epub.chapters,
                m.chapter_index,
                &app.state.epub.chapter_block_offsets,
            );
            match_blocks.push(start + header_count + m.block_index);
        } else if m.chapter_index == app.state.epub.active_chapter {
            match_blocks.push(m.block_index);
        }
    }

    app.state.epub.search.matches = matches;
    app.state.epub.markdown_state.search_match_count = total;
    app.state.epub.markdown_state.search_match_blocks = match_blocks;
    app.state.epub.markdown_state.search_info = if total > 0 {
        format!("1/{total}")
    } else {
        String::new()
    };

    Task::none()
}

pub fn handle_search_next(app: &mut KglanceApp) -> Task<Message> {
    let total = app.state.epub.search.total_matches();
    if total == 0 {
        return Task::none();
    }
    let next_idx = (app.state.epub.search.active_match_index + 1) % total;
    jump_to_search_match(app, next_idx)
}

pub fn handle_search_prev(app: &mut KglanceApp) -> Task<Message> {
    let total = app.state.epub.search.total_matches();
    if total == 0 {
        return Task::none();
    }
    let prev_idx = if app.state.epub.search.active_match_index == 0 {
        total - 1
    } else {
        app.state.epub.search.active_match_index - 1
    };
    jump_to_search_match(app, prev_idx)
}

pub fn handle_search_clear(app: &mut KglanceApp) -> Task<Message> {
    app.state.epub.search.clear();
    app.state.epub.markdown_state.search_query.clear();
    app.state.epub.markdown_state.search_match_count = 0;
    app.state.epub.markdown_state.search_match_index = 0;
    app.state.epub.markdown_state.search_match_blocks.clear();
    app.state.epub.markdown_state.search_info.clear();
    Task::none()
}

pub fn handle_search_result_clicked(app: &mut KglanceApp, match_idx: usize) -> Task<Message> {
    jump_to_search_match(app, match_idx)
}

fn jump_to_search_match(app: &mut KglanceApp, match_idx: usize) -> Task<Message> {
    let Some(m) = app.state.epub.search.matches.get(match_idx).cloned() else {
        return Task::none();
    };

    app.state.epub.search.active_match_index = match_idx;
    app.state.epub.markdown_state.search_match_index = match_idx;
    app.state.epub.markdown_state.search_info = format!(
        "{}/{}",
        match_idx + 1,
        app.state.epub.search.total_matches()
    );

    if app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous {
        let (ch_start, header_count) = continuous_chapter_start_and_header(
            &app.state.epub.chapters,
            m.chapter_index,
            &app.state.epub.chapter_block_offsets,
        );
        let target_block = ch_start + header_count + m.block_index;
        let raw_block_y = app
            .state
            .epub
            .markdown_state
            .block_y_offsets
            .get(target_block)
            .copied()
            .unwrap_or(0.0);

        let vh = app.state.epub.markdown_state.viewport_height;
        let offset_padding = if vh > 0.0 {
            (vh * 0.25).max(40.0)
        } else {
            40.0
        };
        let target_y = (raw_block_y - offset_padding).max(0.0);

        let max_y = crate::core::scroll::max_scroll_y(
            app.state.epub.markdown_state.total_content_height,
            vh,
        );
        let clamped_y = if max_y > 0.0 {
            target_y.clamp(0.0, max_y)
        } else {
            target_y
        };

        app.state.epub.active_chapter = m.chapter_index;
        let current_y = app.state.epub.markdown_state.scroll_y;
        app.state.epub.markdown_state.scroll_y = clamped_y;
        app.state
            .epub
            .markdown_state
            .scroll_controller
            .stop(clamped_y);
        app.state
            .epub
            .markdown_state
            .smooth_scroll
            .start_navigation(current_y, clamped_y, max_y);

        // Pre-synchronize virtual window to clamped_y so target_block is immediately in DOM
        crate::features::markdown::view::window::sync_window(
            &mut app.state.epub.markdown_state.virtual_window,
            &app.state.epub.markdown_state.block_y_offsets,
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
        if m.chapter_index != app.state.epub.active_chapter {
            ensure_chapter_loaded(app, m.chapter_index);
            app.state.epub.active_chapter = m.chapter_index;
        }
        let raw_block_y = app
            .state
            .epub
            .markdown_state
            .block_y_offsets
            .get(m.block_index)
            .copied()
            .unwrap_or(0.0);

        let vh = app.state.epub.markdown_state.viewport_height;
        let offset_padding = if vh > 0.0 {
            (vh * 0.25).max(40.0)
        } else {
            40.0
        };
        let target_y = (raw_block_y - offset_padding).max(0.0);

        let max_y = crate::core::scroll::max_scroll_y(
            app.state.epub.markdown_state.total_content_height,
            vh,
        );
        let clamped_y = if max_y > 0.0 {
            target_y.clamp(0.0, max_y)
        } else {
            target_y
        };

        let current_y = app.state.epub.markdown_state.scroll_y;
        app.state.epub.markdown_state.scroll_y = clamped_y;
        app.state
            .epub
            .markdown_state
            .scroll_controller
            .stop(clamped_y);
        app.state
            .epub
            .markdown_state
            .smooth_scroll
            .start_navigation(current_y, clamped_y, max_y);

        crate::features::markdown::view::window::sync_window(
            &mut app.state.epub.markdown_state.virtual_window,
            &app.state.epub.markdown_state.block_y_offsets,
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
