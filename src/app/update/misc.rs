use crate::app::KglanceApp;
use crate::app::messages::Message;
use crate::core::PreviewData;
use crate::features::markdown::update as markdown;
use iced::Task;
use iced::widget::operation;
use url::Url;

pub fn handle_copy_text(app: &mut KglanceApp, text: String) -> Task<Message> {
    let toast = app.show_toast("Copied!");
    Task::batch(vec![
        crate::core::clipboard::copy_to_clipboard(text, None),
        toast,
    ])
}

pub fn handle_open_link(app: &mut KglanceApp, url: String) -> Task<Message> {
    if matches!(app.content(), Some(PreviewData::Epub { .. })) {
        let (file_part, anchor_part) = crate::features::epub::anchor::parse_link_target(&url);
        if let Some(target_file) = file_part {
            if let Some(ch_idx) = crate::features::epub::anchor::find_chapter_index_by_file(
                &app.state.epub.chapters,
                target_file,
            ) {
                return crate::features::epub::update::handle_chapter_and_anchor_jump(
                    app,
                    ch_idx,
                    anchor_part,
                );
            }
        } else if let Some(anchor) = anchor_part {
            return handle_anchor_jump(app, anchor);
        }
    }

    if let Some(anchor) = url.strip_prefix('#') {
        return handle_anchor_jump(app, anchor);
    }

    if !is_allowed_link(&url) {
        return Task::none();
    }

    if let Err(e) = std::process::Command::new("xdg-open").arg(&url).spawn() {
        crate::log_error!("Failed to open link '{url}': {e}");
        return Task::none();
    }

    app.show_toast(format!("Opening {url}"))
}

fn handle_anchor_jump(app: &mut KglanceApp, anchor: &str) -> Task<Message> {
    if anchor.is_empty() {
        return Task::none();
    }

    if matches!(app.content(), Some(PreviewData::Epub { .. })) {
        let active_chapter = app.state.epub.active_chapter;
        let target_block_idx = if app.state.config.ui.epub_reading_mode
            == crate::core::config::EpubReadingMode::Continuous
        {
            crate::features::epub::parser::find_block_index(
                &app.state.epub.continuous_blocks,
                Some(anchor),
                None,
            )
        } else if let Some(ch) = app.state.epub.chapters.get(active_chapter) {
            crate::features::epub::parser::find_block_index(&ch.blocks, Some(anchor), None)
        } else {
            None
        };

        if let Some(block_idx) = target_block_idx {
            let state = &mut app.state.epub.markdown_state;
            let target_y = state.block_y_offsets.get(block_idx).copied().unwrap_or(0.0);

            let max_y = crate::core::scroll::max_scroll_y(
                state.total_content_height,
                state.viewport_height,
            );
            state.scroll_controller.stop(state.scroll_y);
            state
                .smooth_scroll
                .start_navigation(state.scroll_y, target_y, max_y);

            if !state.smooth_scroll.is_animating {
                let new_y = state.smooth_scroll.position_y();
                state.scroll_y = new_y;
                app.record_read_position();
                return operation::scroll_to(
                    "content_scroll",
                    operation::AbsoluteOffset { x: 0.0, y: new_y },
                );
            }
            return Task::none();
        }
    } else if matches!(app.content(), Some(PreviewData::Markdown { .. })) {
        let block_idx = if let Some(PreviewData::Markdown { blocks, .. }) = app.content() {
            crate::features::epub::parser::find_block_index(blocks, Some(anchor), None)
        } else {
            None
        };

        if let Some(block_idx) = block_idx {
            let state = &mut app.state.markdown;
            let target_y = state
                .block_y_offsets
                .get(block_idx)
                .map(|&block_y| {
                    if block_idx == 0 {
                        0.0
                    } else {
                        crate::parsers::markdown::layout_constants::CONTENT_PADDING + block_y
                    }
                })
                .unwrap_or(0.0);

            let max_y = crate::core::scroll::max_scroll_y(
                state.total_content_height,
                state.viewport_height,
            );
            state.scroll_controller.stop(state.scroll_y);
            state
                .smooth_scroll
                .start_navigation(state.scroll_y, target_y, max_y);

            if !state.smooth_scroll.is_animating {
                let new_y = state.smooth_scroll.position_y();
                state.scroll_y = new_y;
                app.record_read_position();
                return operation::scroll_to(
                    "content_scroll",
                    operation::AbsoluteOffset { x: 0.0, y: new_y },
                );
            }
            return Task::none();
        }
    }

    Task::none()
}

fn is_allowed_link(link: &str) -> bool {
    match Url::parse(link) {
        Ok(url) => match url.scheme() {
            "http" | "https" | "mailto" => true,
            "file" => {
                if let Ok(path) = url.to_file_path() {
                    path.is_file()
                } else {
                    false
                }
            }
            _ => false,
        },
        Err(_) => {
            let path = std::path::Path::new(link);
            path.is_absolute() && path.is_file()
        }
    }
}

/// Re-resolves the active theme from the theme setting and system colour
/// scheme, then refreshes cached syntax colours, Mermaid diagrams, and the global menu.
pub fn apply_resolved_theme(app: &mut KglanceApp) -> Task<Message> {
    let theme = app.state.resolve_app_theme();
    let old_theme = app.state.app_theme;
    let mut mermaid_tasks = Vec::new();

    if theme != old_theme {
        app.state.app_theme = theme;
        app.state.for_each_text_state_mut(|st| {
            let scroll = st.scroll_y;
            st.syntax_cache.clear();
            st.cached_tokens.clear();
            crate::features::text::update_tokens_for_viewport(st, scroll, theme);
        });

        if theme.is_dark() != old_theme.is_dark() {
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                app.current_content.as_mut().map(std::sync::Arc::make_mut)
            {
                for block in blocks.iter_mut() {
                    if let crate::parsers::markdown::Block::Mermaid { rendered, .. } = block {
                        *rendered = None;
                    }
                }
            }
            app.state.markdown.cached_mermaid_handles.clear();
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) = app.content() {
                mermaid_tasks = app.spawn_mermaid_render_tasks(blocks);
            }
        }

        // SVG blocks render onto the theme's card background color, so re-render on any theme change.
        if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
            app.current_content.as_mut().map(std::sync::Arc::make_mut)
        {
            for block in blocks.iter_mut() {
                if let crate::parsers::markdown::Block::Svg { rendered, .. } = block {
                    *rendered = None;
                }
            }
        }
        app.state
            .markdown
            .svg_generation_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        app.state.markdown.cached_svg_handles.clear();
        if let Some(crate::core::PreviewData::Markdown { blocks, .. }) = app.content() {
            mermaid_tasks.extend(app.spawn_svg_render_tasks(
                blocks,
                std::sync::Arc::clone(&app.state.markdown.svg_generation_id),
            ));
        }

        if matches!(app.content(), Some(crate::core::PreviewData::Epub { .. })) {
            for ch in &mut app.state.epub.chapters {
                for block in &mut ch.blocks {
                    if let crate::parsers::markdown::Block::Svg { rendered, .. } = block {
                        *rendered = None;
                    }
                }
            }
            for block in &mut app.state.epub.continuous_blocks {
                if let crate::parsers::markdown::Block::Svg { rendered, .. } = block {
                    *rendered = None;
                }
            }
            app.state
                .epub
                .markdown_state
                .svg_generation_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            app.state.epub.markdown_state.cached_svg_handles.clear();
            let blocks = app
                .state
                .epub
                .active_blocks(app.state.config.ui.epub_reading_mode);
            mermaid_tasks.extend(app.spawn_svg_render_tasks(
                blocks,
                std::sync::Arc::clone(&app.state.epub.markdown_state.svg_generation_id),
            ));
        }
    }

    app.sync_global_menu();
    Task::batch(mermaid_tasks)
}

/// Sets the theme setting and applies it. Switching into `"auto"` reads the
/// system scheme right away so the window does not wait for the portal.
pub fn set_theme_setting(app: &mut KglanceApp, setting: String) -> Task<Message> {
    if crate::core::config::is_auto_theme(&setting) && !app.state.is_auto_theme() {
        app.state.system_dark =
            crate::core::system_theme::detect_dark().unwrap_or(app.state.app_theme.is_dark());
    }
    app.state.config.ui.theme = Some(setting);
    apply_resolved_theme(app)
}

pub fn handle_theme_toggled(app: &mut KglanceApp) -> Task<Message> {
    let new_theme = if app.state.app_theme.is_dark() {
        crate::ui::theme::color::AppTheme::Light
    } else {
        crate::ui::theme::color::AppTheme::Dark
    };
    let theme_task = set_theme_setting(app, new_theme.name().to_string());
    app.commit_config_change("theme toggled");

    Task::batch([
        theme_task,
        app.show_toast(format!("Theme: {}", new_theme.display_name())),
    ])
}

pub fn handle_toast_dismissed(app: &mut KglanceApp, id: u64) -> Task<Message> {
    app.state.toasts.retain(|t| t.id != id);
    if app.state.playlist.is_empty() && app.state.toasts.is_empty() {
        return app.handle_close();
    }
    Task::none()
}

pub fn handle_markdown_sidebar_resized(app: &mut KglanceApp, width: f32) -> Task<Message> {
    use kglance_ui::sidebar::{DEFAULT_MAX_SIDEBAR_WIDTH, DEFAULT_MIN_SIDEBAR_WIDTH};

    let new_w = width.clamp(DEFAULT_MIN_SIDEBAR_WIDTH, DEFAULT_MAX_SIDEBAR_WIDTH);
    if (app.state.markdown.sidebar_width - new_w).abs() > 1.0 {
        app.state.markdown.sidebar_width = new_w;
        if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
            app.current_content.as_deref()
        {
            let content_width = app.state.markdown_content_width();
            crate::features::markdown::recompute_markdown_layout(
                &mut app.state.markdown,
                blocks,
                app.state.font_size,
                content_width,
                app.state.config.ui.markdown_line_break_mode,
            );
        }
    }
    Task::none()
}

pub fn handle_epub_sidebar_resized(app: &mut KglanceApp, width: f32) -> Task<Message> {
    use crate::features::epub::anchor::{
        capture_continuous_anchor, capture_single_chapter_anchor,
        resolve_continuous_anchor_scroll_y, resolve_single_chapter_anchor_scroll_y,
    };
    use kglance_ui::sidebar::{DEFAULT_MAX_SIDEBAR_WIDTH, DEFAULT_MIN_SIDEBAR_WIDTH};

    let new_w = width.clamp(DEFAULT_MIN_SIDEBAR_WIDTH, DEFAULT_MAX_SIDEBAR_WIDTH);
    if (app.state.epub.sidebar_width - new_w).abs() > 1.0 {
        app.state.epub.sidebar_width = new_w;
        crate::features::epub::view::sidebar::rebuild_chapter_y_offsets(&mut app.state.epub);

        let is_continuous = app.state.config.ui.epub_reading_mode
            == crate::core::config::EpubReadingMode::Continuous;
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
                crate::core::config::MarkdownLineBreakMode::Space,
            );
        } else {
            let active_chapter = app.state.epub.active_chapter;
            if let Some(chapter) = app.state.epub.chapters.get(active_chapter) {
                crate::features::markdown::recompute_markdown_layout(
                    &mut app.state.epub.markdown_state,
                    &chapter.blocks,
                    app.state.font_size,
                    content_width,
                    crate::core::config::MarkdownLineBreakMode::Space,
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

        return operation::scroll_to(
            "content_scroll",
            operation::AbsoluteOffset { x: 0.0, y: new_y },
        );
    }
    Task::none()
}

pub fn handle_sidebar_drag_started(app: &mut KglanceApp) -> Task<Message> {
    use kglance_ui::sidebar::start_sidebar_drag;

    for (resizing, start_x, start_w, width) in [
        (
            &mut app.state.markdown.sidebar_resizing,
            &mut app.state.markdown.sidebar_drag_start_x,
            &mut app.state.markdown.sidebar_drag_start_width,
            app.state.markdown.sidebar_width,
        ),
        (
            &mut app.state.epub.sidebar_resizing,
            &mut app.state.epub.sidebar_drag_start_x,
            &mut app.state.epub.sidebar_drag_start_width,
            app.state.epub.sidebar_width,
        ),
        (
            &mut app.state.text.sidebar_resizing,
            &mut app.state.text.sidebar_drag_start_x,
            &mut app.state.text.sidebar_drag_start_width,
            app.state.text.sidebar_width,
        ),
        (
            &mut app.state.pdf.sidebar_resizing,
            &mut app.state.pdf.sidebar_drag_start_x,
            &mut app.state.pdf.sidebar_drag_start_width,
            app.state.pdf.sidebar_width,
        ),
        (
            &mut app.state.file_tree.sidebar_resizing,
            &mut app.state.file_tree.sidebar_drag_start_x,
            &mut app.state.file_tree.sidebar_drag_start_width,
            app.state.file_tree.sidebar_width,
        ),
    ] {
        start_sidebar_drag(resizing, start_x, start_w, width);
    }
    Task::none()
}

pub fn handle_sidebar_drag_ended(app: &mut KglanceApp) -> Task<Message> {
    use kglance_ui::sidebar::end_sidebar_drag;

    for resizing in [
        &mut app.state.markdown.sidebar_resizing,
        &mut app.state.epub.sidebar_resizing,
        &mut app.state.text.sidebar_resizing,
        &mut app.state.pdf.sidebar_resizing,
        &mut app.state.file_tree.sidebar_resizing,
    ] {
        end_sidebar_drag(resizing);
    }

    let win_w = app.state.current_window_size.width;
    let pdf = &mut app.state.pdf;
    let desired_w = pdf.desired_width;
    crate::features::pdf::geometry::recalculate_pdf_thumbnail_offsets(pdf);
    let sidebar_w = if pdf.sidebar_visible {
        pdf.sidebar_width + 1.0
    } else {
        0.0
    };
    let max_w = (win_w - sidebar_w - 40.0).clamp(300.0, 2400.0);
    let target_display_w = desired_w.min(max_w);
    crate::features::pdf::view::recalculate_pdf_offsets_for_width(pdf, target_display_w);
    Task::none()
}

pub fn handle_mouse_pressed(app: &mut KglanceApp, x: f32, y: f32) -> Task<Message> {
    let selection_started = {
        let s = markdown::active_markdown_state_mut(app);
        std::mem::take(&mut s.selection_started_in_press)
    };

    if !selection_started {
        if app.state.selection_menu.is_visible() {
            // The global subscription fires MousePressed with x=0,y=0 (no position in event).
            // Resolve the actual click point from the last known cursor position.
            let click_pt = if x > 0.0 || y > 0.0 {
                Some(iced::Point::new(x, y))
            } else {
                // last_cursor_position is None only before the first CursorMoved, which means
                // we have no reliable position to check bounds against — don't hide.
                app.state.last_cursor_position
            };

            let win_w = app.state.current_window_size.width;
            let win_h = app.state.current_window_size.height;
            let is_inside = app.state.selection_menu.is_cursor_inside(
                click_pt,
                win_w,
                win_h,
                &app.state.config.selection_menu.custom_actions,
            );

            if is_inside {
                // User clicked inside the selection menu toolbar or popup card.
                // Preserve the menu and active document selection.
                return Task::none();
            }

            if !app.state.selection_menu.is_busy() {
                app.state.selection_menu.hide();
            }
        }

        let s = markdown::active_markdown_state_mut(app);
        s.selection_range = None;
        s.selected_text = None;
    }

    app.stop_active_scroll_animations();
    app.state.pdf.auto_scroll_delta = None;
    let is_sidebar_resizing =
        app.state.markdown.sidebar_resizing || app.state.epub.sidebar_resizing;
    let s = markdown::active_markdown_state_mut(app);
    s.is_mouse_held = !is_sidebar_resizing;
    s.auto_scroll_delta = None;
    s.smooth_scroll.is_animating = false;
    s.smooth_scroll.velocity = 0.0;
    Task::none()
}

pub fn handle_mouse_released(app: &mut KglanceApp) -> Task<Message> {
    let _ = handle_sidebar_drag_ended(app);
    app.state.text.is_dragging_selection = false;
    app.state.text.auto_scroll_delta = None;
    app.state.text.drag_start = None;
    app.state.spreadsheet.is_dragging = false;
    app.state.spreadsheet.is_dragging_row_headers = false;
    app.state.spreadsheet.auto_scroll_delta_y = None;
    app.state.spreadsheet.auto_scroll_delta_x = None;
    crate::features::sheet::resize::end_column_resize(&mut app.state.spreadsheet);
    app.state.pdf.is_selecting = false;
    app.state.pdf.auto_scroll_delta = None;
    crate::features::pdf::selection::handle_selection_drag_end(&mut app.state.pdf);
    let s = markdown::active_markdown_state_mut(app);
    s.is_mouse_held = false;
    s.is_dragging_selection = false;
    let result_drag_task = if let crate::core::SelectionMenuState::Result { is_dragging, .. } =
        &app.state.selection_menu
    {
        if *is_dragging {
            crate::app::update::selection_menu::handle_selection_menu_msg(
                app,
                crate::app::messages::SelectionMenuMsg::ResultDragEnd,
            )
        } else {
            Task::none()
        }
    } else {
        Task::none()
    };
    if let crate::core::SelectionMenuState::Result {
        auto_scroll_delta, ..
    } = &mut app.state.selection_menu
    {
        *auto_scroll_delta = None;
    }
    let md_task = markdown::handle_selection_drag_end(app);
    Task::batch([result_drag_task, md_task])
}

pub fn handle_mouse_moved(app: &mut KglanceApp, x: f32, y: f32) -> Task<Message> {
    app.state.last_cursor_position = Some(iced::Point::new(x, y));

    if matches!(
        app.state.selection_menu,
        crate::core::SelectionMenuState::Result {
            is_dragging: true,
            ..
        }
    ) {
        let win_w = app.state.current_window_size.width;
        let win_h = app.state.current_window_size.height;
        let result_bounds = app.state.selection_menu.result_scroll_bounds(win_w, win_h);

        if let crate::core::SelectionMenuState::Result {
            auto_scroll_delta, ..
        } = &mut app.state.selection_menu
        {
            if let Some(bounds) = result_bounds {
                let overflow = if y < bounds.y {
                    y - bounds.y
                } else if y > bounds.y + bounds.height {
                    y - (bounds.y + bounds.height)
                } else {
                    0.0
                };

                if overflow != 0.0 {
                    let direction = overflow.signum();
                    let speed = (overflow.abs() * 0.8).clamp(5.0, 40.0) * direction;
                    *auto_scroll_delta = Some(speed);
                } else {
                    *auto_scroll_delta = None;
                }
            } else {
                *auto_scroll_delta = None;
            }
        }
        return Task::none();
    }

    use kglance_ui::sidebar::{
        DEFAULT_MAX_SIDEBAR_WIDTH, DEFAULT_MIN_SIDEBAR_WIDTH, PDF_MAX_SIDEBAR_WIDTH,
        PDF_MIN_SIDEBAR_WIDTH, apply_sidebar_drag,
    };

    markdown::active_markdown_state_mut(app).drag_last_y = y;
    app.state.pdf.drag_last_x = x;
    app.state.pdf.drag_last_y = y;

    if app.state.pdf.is_selecting {
        const HEADER_HEIGHT: f32 = 40.0;
        const FOOTER_HEIGHT: f32 = 30.0;
        const MIN_CONTENT_HEIGHT: f32 = 100.0;

        let win_height = app.state.current_window_size.height;
        let top_bound = HEADER_HEIGHT;
        let bottom_bound = (win_height - FOOTER_HEIGHT).max(top_bound + MIN_CONTENT_HEIGHT);

        let overflow = if y < top_bound {
            y - top_bound
        } else if y > bottom_bound {
            y - bottom_bound
        } else {
            0.0
        };

        if overflow != 0.0 {
            let direction = overflow.signum();
            let speed = (overflow.abs() * 0.8).clamp(5.0, 40.0) * direction;
            app.state.pdf.auto_scroll_delta = Some(speed);
        } else {
            app.state.pdf.auto_scroll_delta = None;
        }

        let rel_y = (y - top_bound).max(0.0);
        let content_y = app.state.pdf.scroll_y + rel_y;
        let win_w = app.state.current_window_size.width;
        if let Some(pos) = crate::features::pdf::selection::hit_test_pdf_position(
            &app.state.pdf,
            win_w,
            x,
            content_y,
        ) {
            crate::features::pdf::selection::handle_selection_drag_update(&mut app.state.pdf, pos);
        }
    }

    if app.state.text.is_dragging_selection {
        const HEADER_HEIGHT: f32 = 40.0;
        const FOOTER_HEIGHT: f32 = 30.0;
        const MIN_CONTENT_HEIGHT: f32 = 100.0;

        let win_height = app.state.current_window_size.height;
        let top_bound = HEADER_HEIGHT;
        let bottom_bound = (win_height - FOOTER_HEIGHT).max(top_bound + MIN_CONTENT_HEIGHT);

        let overflow = if y < top_bound {
            y - top_bound
        } else if y > bottom_bound {
            y - bottom_bound
        } else {
            0.0
        };

        let sidebar_w = if app.state.text.outline_visible {
            app.state.text.sidebar_width + 4.0
        } else {
            0.0
        };
        app.state.text.drag_last_cursor = iced::Point::new((x - sidebar_w).max(0.0), y - top_bound);
        if overflow != 0.0 {
            let direction = overflow.signum();
            let speed = (overflow.abs() * 0.8).clamp(5.0, 40.0) * direction;
            app.state.text.auto_scroll_delta = Some(speed);
        } else {
            app.state.text.auto_scroll_delta = None;
        }
    }

    if markdown::active_markdown_state(app).is_dragging_selection {
        const HEADER_HEIGHT: f32 = 40.0;
        const FOOTER_HEIGHT: f32 = 30.0;
        const MIN_CONTENT_HEIGHT: f32 = 100.0;

        let win_height = app.state.current_window_size.height;
        let top_bound = HEADER_HEIGHT;
        let bottom_bound = (win_height - FOOTER_HEIGHT).max(top_bound + MIN_CONTENT_HEIGHT);

        let overflow = if y < top_bound {
            y - top_bound
        } else if y > bottom_bound {
            y - bottom_bound
        } else {
            0.0
        };

        let s = markdown::active_markdown_state_mut(app);
        if overflow != 0.0 {
            let direction = overflow.signum();
            let speed = (overflow.abs() * 0.8).clamp(5.0, 40.0) * direction;
            s.auto_scroll_delta = Some(speed);
        } else {
            s.auto_scroll_delta = None;
        }
    }

    if app.state.spreadsheet.is_dragging || app.state.spreadsheet.is_dragging_row_headers {
        const HEADER_HEIGHT: f32 = 40.0;
        const FOOTER_HEIGHT: f32 = 40.0;
        const LEFT_MARGIN: f32 = 10.0;
        const RIGHT_MARGIN: f32 = 10.0;
        const MIN_CONTENT_HEIGHT: f32 = 100.0;

        let win_width = app.state.current_window_size.width;
        let win_height = app.state.current_window_size.height;
        let top_bound = HEADER_HEIGHT;
        let bottom_bound = (win_height - FOOTER_HEIGHT).max(top_bound + MIN_CONTENT_HEIGHT);
        let left_bound = LEFT_MARGIN;
        let right_bound = (win_width - RIGHT_MARGIN).max(left_bound + 100.0);

        let overflow_y = if y < top_bound {
            y - top_bound
        } else if y > bottom_bound {
            y - bottom_bound
        } else {
            0.0
        };

        let overflow_x = if x < left_bound {
            x - left_bound
        } else if x > right_bound {
            x - right_bound
        } else {
            0.0
        };

        let s = &mut app.state.spreadsheet;
        s.drag_last_cursor = iced::Point::new(
            (x - left_bound).clamp(0.0, s.viewport_width),
            (y - top_bound).clamp(0.0, s.viewport_height),
        );

        if overflow_y != 0.0 {
            let direction = overflow_y.signum();
            let speed = (overflow_y.abs() * 0.8).clamp(5.0, 40.0) * direction;
            s.auto_scroll_delta_y = Some(speed);
        } else {
            s.auto_scroll_delta_y = None;
        }

        if overflow_x != 0.0 {
            let direction = overflow_x.signum();
            let speed = (overflow_x.abs() * 0.8).clamp(5.0, 40.0) * direction;
            s.auto_scroll_delta_x = Some(speed);
        } else {
            s.auto_scroll_delta_x = None;
        }
    }

    if app.state.spreadsheet.resizing_col.is_some() {
        crate::features::sheet::resize::update_column_resize(
            &mut app.state.spreadsheet,
            x,
            app.state.font_size,
        );
    }

    for (resizing, start_x, start_w, width, min, max) in [
        (
            app.state.markdown.sidebar_resizing,
            &mut app.state.markdown.sidebar_drag_start_x,
            &mut app.state.markdown.sidebar_drag_start_width,
            &mut app.state.markdown.sidebar_width,
            DEFAULT_MIN_SIDEBAR_WIDTH,
            DEFAULT_MAX_SIDEBAR_WIDTH,
        ),
        (
            app.state.epub.sidebar_resizing,
            &mut app.state.epub.sidebar_drag_start_x,
            &mut app.state.epub.sidebar_drag_start_width,
            &mut app.state.epub.sidebar_width,
            DEFAULT_MIN_SIDEBAR_WIDTH,
            DEFAULT_MAX_SIDEBAR_WIDTH,
        ),
        (
            app.state.text.sidebar_resizing,
            &mut app.state.text.sidebar_drag_start_x,
            &mut app.state.text.sidebar_drag_start_width,
            &mut app.state.text.sidebar_width,
            DEFAULT_MIN_SIDEBAR_WIDTH,
            DEFAULT_MAX_SIDEBAR_WIDTH,
        ),
        (
            app.state.file_tree.sidebar_resizing,
            &mut app.state.file_tree.sidebar_drag_start_x,
            &mut app.state.file_tree.sidebar_drag_start_width,
            &mut app.state.file_tree.sidebar_width,
            DEFAULT_MIN_SIDEBAR_WIDTH,
            DEFAULT_MAX_SIDEBAR_WIDTH,
        ),
    ] {
        if resizing {
            apply_sidebar_drag(start_x, start_w, width, x, min, max);
        }
    }

    let win_w = app.state.current_window_size.width;
    let pdf = &mut app.state.pdf;
    if pdf.sidebar_resizing {
        let old_width = pdf.sidebar_width;
        let desired_w = pdf.desired_width;
        apply_sidebar_drag(
            &mut pdf.sidebar_drag_start_x,
            &mut pdf.sidebar_drag_start_width,
            &mut pdf.sidebar_width,
            x,
            PDF_MIN_SIDEBAR_WIDTH,
            PDF_MAX_SIDEBAR_WIDTH,
        );
        if (pdf.sidebar_width - old_width).abs() > 0.5 {
            crate::features::pdf::geometry::recalculate_pdf_thumbnail_offsets(pdf);
            let sidebar_w = if pdf.sidebar_visible {
                pdf.sidebar_width + 1.0
            } else {
                0.0
            };
            let max_w = (win_w - sidebar_w - 40.0).clamp(300.0, 2400.0);
            let target_display_w = desired_w.min(max_w);
            if (pdf.display_width - target_display_w).abs() > 1.0 {
                crate::features::pdf::view::recalculate_pdf_offsets_for_width(
                    pdf,
                    target_display_w,
                );
            }
        }
    }
    Task::none()
}

/// Delay after the last resize event before the size is written to disk.
const WINDOW_SIZE_SAVE_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

fn schedule_window_size_save(generation: u64) -> Task<Message> {
    Task::perform(
        async { tokio::time::sleep(WINDOW_SIZE_SAVE_DELAY).await },
        move |()| crate::app::messages::SystemMsg::WindowSizeSaveDue(generation).into(),
    )
}

pub fn update_current_window_size(app: &mut KglanceApp, width: f32, height: f32) -> Task<Message> {
    let mut toast_task = Task::none();
    let mut save_task = Task::none();
    if width > 0.0 && height > 0.0 {
        let old_w = app.state.window_width;
        let old_h = app.state.window_height;
        app.state.current_window_size.width = width;
        app.state.current_window_size.height = height;
        app.state.window_width = width;
        app.state.window_height = height;
        app.recalc_grid_cols();
        app.state.markdown.viewport_height = height;
        app.state.epub.markdown_state.viewport_height = height;
        if matches!(app.content(), Some(crate::core::PreviewData::Comic { .. })) {
            crate::features::comic::update::sync_viewport_from_window(app);
        }

        let is_programmatic = app.pending_programmatic_resize.is_some_and(|target| {
            (target.width - width).abs() <= 2.0 && (target.height - height).abs() <= 2.0
        });
        if is_programmatic {
            app.pending_programmatic_resize = None;
        }
        let is_unsupported = matches!(
            app.content(),
            Some(crate::core::PreviewData::Unsupported(_))
        );

        if old_w > 0.0
            && old_h > 0.0
            && ((old_w - width).abs() > 1.0 || (old_h - height).abs() > 1.0)
            && !is_programmatic
            && !is_unsupported
        {
            if app.state.config.ui.remember_window_size {
                app.state.remembered_window_size = Some(iced::Size::new(
                    width.max(app.state.window_min_size.width),
                    height.max(app.state.window_min_size.height),
                ));
                app.state.window_size_dirty = true;
                app.state.window_size_save_gen += 1;
                save_task = schedule_window_size_save(app.state.window_size_save_gen);
            }

            app.state.toasts.retain(|t| !t.message.starts_with("Size:"));
            toast_task = app.show_toast(format!(
                "Size: {} × {}",
                width.round() as u32,
                height.round() as u32
            ));
        }

        if ((old_w - width).abs() > 1.0 || (old_h - height).abs() > 1.0)
            && matches!(app.state.view_mode, crate::core::ViewMode::Grid(_))
        {
            let grid_task = crate::app::update::grid::load_visible_grid_thumbnails(app);
            toast_task = Task::batch([toast_task, grid_task]);
        }

        if (old_w - width).abs() > 1.0 {
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                app.current_content.as_deref()
            {
                let content_width = app.state.markdown_content_width();
                crate::features::markdown::recompute_markdown_layout(
                    &mut app.state.markdown,
                    blocks,
                    app.state.font_size,
                    content_width,
                    app.state.config.ui.markdown_line_break_mode,
                );
            } else if matches!(app.content(), Some(crate::core::PreviewData::Epub { .. })) {
                let content_width = app.state.epub_content_width();
                let old_y = app.state.epub.markdown_state.scroll_y;
                if app.state.config.ui.epub_reading_mode
                    == crate::core::config::EpubReadingMode::Continuous
                {
                    crate::features::markdown::recompute_markdown_layout(
                        &mut app.state.epub.markdown_state,
                        &app.state.epub.continuous_blocks,
                        app.state.font_size,
                        content_width,
                        crate::core::config::MarkdownLineBreakMode::Space,
                    );
                } else {
                    let active_chapter = app.state.epub.active_chapter;
                    if let Some(chapter) = app.state.epub.chapters.get(active_chapter) {
                        crate::features::markdown::recompute_markdown_layout(
                            &mut app.state.epub.markdown_state,
                            &chapter.blocks,
                            app.state.font_size,
                            content_width,
                            crate::core::config::MarkdownLineBreakMode::Space,
                        );
                    }
                }
                app.state.epub.markdown_state.scroll_y = old_y;
            } else if matches!(app.content(), Some(crate::core::PreviewData::Text { .. })) {
                app.state.text.viewport_height = height;
                let wrap_mode = if app.state.config.ui.word_wrap {
                    crate::features::text::WrapMode::Word
                } else {
                    crate::features::text::WrapMode::None
                };
                app.state.text.display_map.update_geometry(
                    &app.state.text.document,
                    width,
                    app.state.font_size,
                    wrap_mode,
                );
                app.state.text.total_content_height =
                    app.state.text.display_map.total_content_height();
                let theme = app.state.app_theme;
                let scroll_y = app.state.text.scroll_y;
                crate::features::text::update_tokens_for_viewport(
                    &mut app.state.text,
                    scroll_y,
                    theme,
                );
            } else if matches!(app.content(), Some(crate::core::PreviewData::Json { .. })) {
                app.state.json.raw_text.viewport_height = height;
                let wrap_mode = if app.state.config.ui.word_wrap {
                    crate::features::text::WrapMode::Word
                } else {
                    crate::features::text::WrapMode::None
                };
                app.state.json.raw_text.display_map.update_geometry(
                    &app.state.json.raw_text.document,
                    width,
                    app.state.font_size,
                    wrap_mode,
                );
                app.state.json.raw_text.total_content_height =
                    app.state.json.raw_text.display_map.total_content_height();
                let theme = app.state.app_theme;
                let scroll_y = app.state.json.raw_text.scroll_y;
                crate::features::text::update_tokens_for_viewport(
                    &mut app.state.json.raw_text,
                    scroll_y,
                    theme,
                );
            } else if matches!(app.content(), Some(crate::core::PreviewData::Typst { .. })) {
                app.state.typst.source_text.viewport_height = height;
                let wrap_mode = if app.state.config.ui.word_wrap {
                    crate::features::text::WrapMode::Word
                } else {
                    crate::features::text::WrapMode::None
                };
                app.state.typst.source_text.display_map.update_geometry(
                    &app.state.typst.source_text.document,
                    width,
                    app.state.font_size,
                    wrap_mode,
                );
                app.state.typst.source_text.total_content_height = app
                    .state
                    .typst
                    .source_text
                    .display_map
                    .total_content_height();
                let theme = app.state.app_theme;
                let scroll_y = app.state.typst.source_text.scroll_y;
                crate::features::text::update_tokens_for_viewport(
                    &mut app.state.typst.source_text,
                    scroll_y,
                    theme,
                );
            }
        }
    }

    let pdf = &mut app.state.pdf;
    let desired_w = pdf.desired_width;
    let sidebar_w = if pdf.sidebar_visible {
        pdf.sidebar_width + 1.0
    } else {
        0.0
    };
    let max_w = (width - sidebar_w - 40.0).clamp(300.0, 2400.0);
    let target_display_w = desired_w.min(max_w);
    if (pdf.display_width - target_display_w).abs() > 1.0 {
        crate::features::pdf::view::recalculate_pdf_offsets_for_width(pdf, target_display_w);
    }

    Task::batch([toast_task, save_task])
}

#[cfg(test)]
#[path = "misc_tests.rs"]
mod tests;
