use crate::app::KglanceApp;
use crate::app::messages::Message;
use crate::features::markdown::view::components::image::{
    handle_markdown_image_loaded, handle_mermaid_rendered, handle_svg_rendered,
    handle_toggle_diagram_source,
};
use iced::Task;

pub mod file;
pub mod file_tree;
pub mod global_menu;
pub mod grid;
pub mod inline_media;
pub mod misc;
pub mod navigation;
pub mod selection_menu;
pub mod settings;
pub mod trash;

fn get_active_lightbox_image_state(
    app: &mut KglanceApp,
) -> Option<&mut crate::features::image::ImageState> {
    if let Some(lb) = &mut app.state.lightbox {
        Some(&mut lb.image_state)
    } else if let Some(lb) = &mut app.state.epub.lightbox {
        Some(&mut lb.image_state)
    } else {
        None
    }
}

fn handle_start_drag_out(app: &KglanceApp) -> Task<Message> {
    let Some(window_id) = app.window_id else {
        return Task::none();
    };
    if app.state.show_trash_confirm_dialog {
        return Task::none();
    }

    if let Some(lb) = &app.state.lightbox {
        let Some(item) = lb.items.get(lb.current_index) else {
            return Task::none();
        };
        let path = std::path::Path::new(&item.id);
        let icon = crate::core::dnd::build_drag_icon_from_image_state(&lb.image_state);
        let fallback_png = if !path.exists() && item.in_memory_bytes.is_none() {
            crate::core::dnd::encode_image_state_to_png(&lb.image_state)
        } else {
            None
        };
        let bytes = item.in_memory_bytes.as_deref().or(fallback_png.as_deref());
        let name_hint = item.title.as_deref().unwrap_or(&item.id);
        let ext_hint = path.extension().and_then(|e| e.to_str());
        return crate::core::dnd::start_lightbox_drag(
            window_id,
            Some(path),
            bytes,
            name_hint,
            ext_hint,
            icon,
        );
    }

    if let Some(lb) = &app.state.epub.lightbox {
        let icon = crate::core::dnd::build_drag_icon_from_image_state(&lb.image_state);
        let Some(png_bytes) = crate::core::dnd::encode_image_state_to_png(&lb.image_state) else {
            return Task::none();
        };
        let active = std::path::Path::new(&lb.active_path);
        let name_hint = active
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&lb.active_path);
        return crate::core::dnd::start_lightbox_drag(
            window_id,
            None,
            Some(&png_bytes),
            name_hint,
            None,
            icon,
        );
    }

    if let Some(vlb) = app.state.markdown.video_lightbox.as_ref().or(app
        .state
        .epub
        .markdown_state
        .video_lightbox
        .as_ref())
    {
        let path = std::path::Path::new(&vlb.src);
        let ext_hint = path.extension().and_then(|e| e.to_str());
        return crate::core::dnd::start_lightbox_drag(
            window_id,
            Some(path),
            None,
            &vlb.title,
            ext_hint,
            None,
        );
    }

    if app.state.file_name.is_empty()
        || !matches!(app.state.view_mode, crate::core::ViewMode::Detail)
    {
        return Task::none();
    }
    let path = std::path::Path::new(&app.state.file_name);
    crate::core::dnd::start_file_drag(window_id, path, &app.state, app.content())
}

pub fn update(app: &mut KglanceApp, message: Message) -> Task<Message> {
    let task = update_message(app, message);
    let measure_task = crate::features::markdown::measure::flush_pending_block_measurements(app);
    sync_virtual_windows(app);
    if app.first_frame_rendered {
        app.sync_global_menu();
    }
    Task::batch([task, measure_task])
}

/// Refreshes the stored virtual windows after any state change so the views
/// render a stable block range.
fn sync_virtual_windows(app: &mut KglanceApp) {
    for state in [&mut app.state.markdown, &mut app.state.epub.markdown_state] {
        crate::features::markdown::view::window::sync_window(
            &mut state.virtual_window,
            &state.block_y_offsets,
            state.scroll_y,
            state.viewport_height,
            crate::features::markdown::view::VIRTUAL_THRESHOLD,
        );
    }

    if let Some(crate::core::PreviewData::Epub { images, .. }) = app.current_content.as_deref()
        && app.state.config.ui.epub_reading_mode == crate::core::config::EpubReadingMode::Continuous
    {
        let window = app.state.epub.markdown_state.virtual_window.clone();
        if window.end > window.start && window.end <= app.state.epub.continuous_blocks.len() {
            crate::features::epub::state::ensure_blocks_images(
                &mut app.state.epub.markdown_state,
                &app.state.epub.continuous_blocks[window],
                images,
            );
        }
    }
}

fn update_message(app: &mut KglanceApp, message: Message) -> Task<Message> {
    match message {
        Message::None => Task::none(),
        Message::InlineMedia(msg) => inline_media::handle_inline_media(app, msg),
        Message::Action(msg) => match msg {
            crate::app::messages::ActionMsg::OpenClicked => app.handle_open_clicked(),
            crate::app::messages::ActionMsg::WindowDrag(target) => {
                let id = match target {
                    crate::app::messages::WindowTarget::Preview => app.window_id,
                    crate::app::messages::WindowTarget::Settings => app.settings_window_id,
                };
                if let Some(id) = id {
                    let now = std::time::Instant::now();
                    if let Some((prev_target, prev_time)) = app.last_titlebar_click
                        && prev_target == target
                        && now.duration_since(prev_time) <= std::time::Duration::from_millis(300)
                    {
                        app.last_titlebar_click = None;
                        return iced::window::toggle_maximize(id);
                    }
                    app.last_titlebar_click = Some((target, now));
                    iced::window::drag(id)
                } else {
                    Task::none()
                }
            }
            crate::app::messages::ActionMsg::WindowMinimize(target) => {
                let id = match target {
                    crate::app::messages::WindowTarget::Preview => app.window_id,
                    crate::app::messages::WindowTarget::Settings => app.settings_window_id,
                };
                if let Some(id) = id {
                    iced::window::minimize(id, true)
                } else {
                    Task::none()
                }
            }
            crate::app::messages::ActionMsg::WindowToggleMaximize(target) => {
                let id = match target {
                    crate::app::messages::WindowTarget::Preview => app.window_id,
                    crate::app::messages::WindowTarget::Settings => app.settings_window_id,
                };
                if let Some(id) = id {
                    iced::window::toggle_maximize(id)
                } else {
                    Task::none()
                }
            }
            crate::app::messages::ActionMsg::WindowClose(target) => match target {
                crate::app::messages::WindowTarget::Preview => app.handle_close(),
                crate::app::messages::WindowTarget::Settings => app.close_settings_window(),
            },
            crate::app::messages::ActionMsg::CopyPathClicked => app.handle_copy_path(),
            crate::app::messages::ActionMsg::BackClicked => Task::none(),
            crate::app::messages::ActionMsg::CloseRequested => app.handle_close(),
            crate::app::messages::ActionMsg::CopyText(text) => misc::handle_copy_text(app, text),
            crate::app::messages::ActionMsg::ShowInFolder => app.handle_show_in_folder(),
            crate::app::messages::ActionMsg::StartDragOut => handle_start_drag_out(app),
        },
        Message::System(msg) => match msg {
            crate::app::messages::SystemMsg::WindowResized(window_id, width, height) => {
                if app.settings_window_id == Some(window_id) {
                    Task::none()
                } else {
                    misc::update_current_window_size(app, width, height)
                }
            }
            crate::app::messages::SystemMsg::ThemeToggled => misc::handle_theme_toggled(app),
            crate::app::messages::SystemMsg::DaemonOpenWindow { path } => {
                app.handle_daemon_open_window(path)
            }
            crate::app::messages::SystemMsg::DaemonOpenWithPlaylist {
                path,
                content,
                playlist,
            } => match content.downcast_arc::<crate::core::PreviewData>() {
                Ok(arc) => {
                    file::handle_daemon_open_with_playlist(app, path, (*arc).clone(), playlist)
                }
                Err(_) => iced::Task::none(),
            },
            crate::app::messages::SystemMsg::DaemonUpdateWindow { path, content } => {
                match content.downcast_arc::<crate::core::PreviewData>() {
                    Ok(arc) => file::handle_daemon_update_window(app, path, (*arc).clone()),
                    Err(_) => iced::Task::none(),
                }
            }
            crate::app::messages::SystemMsg::DaemonUpdateWithPlaylist {
                path,
                content,
                playlist,
            } => match content.downcast_arc::<crate::core::PreviewData>() {
                Ok(arc) => {
                    file::handle_daemon_update_with_playlist(app, path, (*arc).clone(), playlist)
                }
                Err(_) => iced::Task::none(),
            },
            crate::app::messages::SystemMsg::DaemonOpenLoading { path, playlist } => {
                file::handle_daemon_open_loading(app, path, playlist)
            }
            crate::app::messages::SystemMsg::DaemonUpdateLoading { path, playlist } => {
                file::handle_daemon_update_loading(app, path, playlist)
            }
            crate::app::messages::SystemMsg::FileLoaded {
                path,
                content,
                generation_id,
            } => match content.downcast_arc::<crate::core::PreviewData>() {
                Ok(arc) => file::handle_file_loaded_msg(app, path, arc, generation_id),
                Err(_) => iced::Task::none(),
            },
            crate::app::messages::SystemMsg::WindowEvent(id, event) => {
                app.handle_window_event(id, event)
            }
            crate::app::messages::SystemMsg::KeyPressed(window_id, key, modifiers) => {
                if app.settings_window_id == Some(window_id) {
                    let is_escape = matches!(
                        key,
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
                    );
                    let is_ctrl_comma = (modifiers.control() || modifiers.command())
                        && matches!(
                            key,
                            iced::keyboard::Key::Character(ref c) if c.as_str() == ","
                        );
                    if is_escape || is_ctrl_comma {
                        app.close_settings_window()
                    } else {
                        Task::none()
                    }
                } else {
                    app.handle_key_pressed(key, modifiers)
                }
            }
            crate::app::messages::SystemMsg::KeyReleased(window_id, key, modifiers) => {
                if app.settings_window_id == Some(window_id) {
                    Task::none()
                } else {
                    app.handle_key_released(key, modifiers)
                }
            }
            crate::app::messages::SystemMsg::ToastDismissed(id) => {
                misc::handle_toast_dismissed(app, id)
            }
            crate::app::messages::SystemMsg::OpenLink(url) => misc::handle_open_link(app, url),
            crate::app::messages::SystemMsg::FilePreviewError(path) => {
                file::handle_file_preview_error(app, path)
            }
            crate::app::messages::SystemMsg::ActiveFileModified(path) => {
                file::handle_active_file_modified(app, path)
            }
            crate::app::messages::SystemMsg::ActiveFileDeleted(path) => {
                file::handle_active_file_deleted(app, path)
            }
            crate::app::messages::SystemMsg::DirectoryChanged(dir) => {
                file::handle_directory_changed(app, dir)
            }
            crate::app::messages::SystemMsg::WindowSizeSaveDue(generation) => {
                if generation == app.state.window_size_save_gen {
                    app.flush_window_size();
                }
                iced::Task::none()
            }
            crate::app::messages::SystemMsg::SystemColorScheme(dark) => {
                app.state.system_dark = dark;
                if app.state.is_auto_theme() {
                    crate::app::update::misc::apply_resolved_theme(app)
                } else {
                    iced::Task::none()
                }
            }
            crate::app::messages::SystemMsg::ReadPositionsTick => {
                if app.state.read_positions_dirty {
                    let _ = app.save_read_positions();
                    app.state.read_positions_dirty = false;
                }
                iced::Task::none()
            }
            crate::app::messages::SystemMsg::SpinnerTick => {
                if app.state.is_loading {
                    app.state.spinner_angle = (app.state.spinner_angle + 6.0) % 360.0;
                }
                iced::Task::none()
            }
            crate::app::messages::SystemMsg::FrameRendered(_at) => {
                if let Some(start_time) = app.bench_start_time
                    && app.state.content_ready
                    && app.current_content.is_some()
                {
                    let elapsed = start_time.elapsed();
                    app.bench_start_time = None;
                    let ms = elapsed.as_secs_f64() * 1000.0;
                    let tier = match ms {
                        t if t < 100.0 => "\x1b[32m🟢 [FAST] (< 100ms)\x1b[0m",
                        t if t <= 300.0 => "\x1b[33m🟡 [ACCEPTABLE] (100-300ms)\x1b[0m",
                        _ => "\x1b[31m🔴 [SLOW] (> 300ms)\x1b[0m",
                    };

                    if let Some(ref tx) = app.perf_tx {
                        let _ = tx.try_send(crate::dbus::PreviewDisplayedEvent {
                            file_path: app.state.file_name.clone(),
                            render_time_ms: ms.round() as u64,
                        });
                    }

                    if app.is_bench_mode {
                        println!("\n[BENCHMARK] Target: {}", app.state.file_name);
                        println!("  Status:              {}", tier);
                        println!("  Time-to-First-Frame: {:.2} ms\n", ms);
                        std::process::exit(0);
                    }
                }
                if !app.first_frame_rendered {
                    app.first_frame_rendered = true;
                    return app.maybe_attach_global_menu();
                }
                iced::Task::none()
            }
        },
        Message::Navigation(msg) => match msg {
            crate::app::messages::NavigationMsg::TriggerDelayedPreload => {
                if app.current_content.is_none() {
                    iced::Task::none()
                } else {
                    app.trigger_preload()
                }
            }
            crate::app::messages::NavigationMsg::PrevFileClicked => {
                navigation::handle_prev_file(app)
            }
            crate::app::messages::NavigationMsg::NextFileClicked => {
                navigation::handle_next_file(app)
            }
            crate::app::messages::NavigationMsg::HistoryBack => Task::none(),
            crate::app::messages::NavigationMsg::HistoryForward => Task::none(),
            crate::app::messages::NavigationMsg::SiblingFilesLoaded(files) => {
                navigation::handle_sibling_files_loaded(app, files)
            }
            crate::app::messages::NavigationMsg::DirectorySyncCompleted {
                dir,
                files,
                generation_id,
            } => file::handle_directory_sync_completed(app, &dir, files, generation_id),
            crate::app::messages::NavigationMsg::ToggleViewMode => {
                grid::handle_toggle_view_mode(app)
            }
            crate::app::messages::NavigationMsg::FileClickedInGrid(idx) => {
                navigation::handle_file_clicked_in_grid(app, idx)
            }
            crate::app::messages::NavigationMsg::GridThumbnailLoaded { path, handle } => {
                grid::handle_grid_thumbnail_loaded(app, &path, handle)
            }
            crate::app::messages::NavigationMsg::PreloadCompleted {
                path,
                content,
                decoded_cache,
            } => match content.downcast_arc::<crate::core::PreviewData>() {
                Ok(arc) => {
                    let cache = decoded_cache.and_then(|c| {
                        c.downcast_arc::<crate::core::CachedContent>()
                            .ok()
                            .map(|a| (*a).clone())
                    });
                    file::handle_preload_completed(app, path, arc, cache)
                }
                Err(_) => iced::Task::none(),
            },
            crate::app::messages::NavigationMsg::ToggleSettingsClicked => {
                navigation::handle_toggle_settings(app)
            }
            crate::app::messages::NavigationMsg::FileClicked(idx) => {
                navigation::handle_file_clicked(app, idx)
            }
            crate::app::messages::NavigationMsg::OpenPath(path) => {
                navigation::load_file_task(app, path, |err_path| {
                    crate::app::messages::SystemMsg::FilePreviewError(err_path).into()
                })
            }
            crate::app::messages::NavigationMsg::FolderScrolled(vp) => {
                if app.ctrl_held {
                    return Task::none();
                }
                app.state.folder.scroll_y = vp.absolute_offset().y;
                let vh = vp.bounds().height;
                if vh > 0.0 {
                    app.state.folder.viewport_height = vh;
                }
                Task::none()
            }
        },
        Message::Image(msg) => match msg {
            crate::app::messages::ImageMsg::Zoom { factor, cursor } => {
                let win = app.state.current_window_size;
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    let canvas_height = (win.height - 40.0).max(1.0);
                    let viewport = iced::Size::new(win.width, canvas_height);
                    crate::features::image::ViewerController::prepare_camera_for_zoom(
                        &mut image_state.camera,
                        image_state.display_width,
                        image_state.display_height,
                        viewport,
                    );
                    crate::features::image::ViewerController::zoom(
                        &mut image_state.camera,
                        factor,
                        cursor,
                        viewport,
                        iced::Size::new(
                            image_state.display_width as f32,
                            image_state.display_height as f32,
                        ),
                    );
                    Task::none()
                } else {
                    crate::features::image::update::handle_zoom(app, factor, cursor)
                }
            }
            crate::app::messages::ImageMsg::PanDelta(dx, dy) => {
                let win = app.state.current_window_size;
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    let canvas_height = (win.height - 40.0).max(1.0);
                    let viewport = iced::Size::new(win.width, canvas_height);
                    crate::features::image::ViewerController::prepare_camera_for_zoom(
                        &mut image_state.camera,
                        image_state.display_width,
                        image_state.display_height,
                        viewport,
                    );
                    crate::features::image::ViewerController::pan(&mut image_state.camera, dx, dy);
                    Task::none()
                } else {
                    crate::features::image::update::handle_pan(app, dx, dy)
                }
            }
            crate::app::messages::ImageMsg::FitToWindow => {
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    crate::features::image::ViewerController::reset(&mut image_state.camera);
                    Task::none()
                } else {
                    crate::features::image::update::handle_fit_to_window(app)
                }
            }
            crate::app::messages::ImageMsg::DoubleClick => {
                let win = app.state.current_window_size;
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    let viewport = iced::Size::new(win.width, (win.height - 40.0).max(1.0));
                    let img_size = iced::Size::new(
                        image_state.display_width as f32,
                        image_state.display_height as f32,
                    );
                    crate::features::image::ViewerController::double_click_zoom(
                        &mut image_state.camera,
                        viewport,
                        img_size,
                    );
                    Task::none()
                } else {
                    crate::features::image::update::handle_double_click(app)
                }
            }
            crate::app::messages::ImageMsg::RotateRight => {
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    crate::features::image::ViewerController::rotate_right(&mut image_state.camera);
                    Task::none()
                } else {
                    crate::features::image::update::handle_rotate_right(app)
                }
            }
            crate::app::messages::ImageMsg::RotateLeft => {
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    crate::features::image::ViewerController::rotate_left(&mut image_state.camera);
                    Task::none()
                } else {
                    crate::features::image::update::handle_rotate_left(app)
                }
            }
            crate::app::messages::ImageMsg::FlipHorizontal => {
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    crate::features::image::ViewerController::flip_horizontal(
                        &mut image_state.camera,
                    );
                    Task::none()
                } else {
                    crate::features::image::update::handle_flip_horizontal(app)
                }
            }
            crate::app::messages::ImageMsg::FlipVertical => {
                if let Some(image_state) = get_active_lightbox_image_state(app) {
                    crate::features::image::ViewerController::flip_vertical(
                        &mut image_state.camera,
                    );
                    Task::none()
                } else {
                    crate::features::image::update::handle_flip_vertical(app)
                }
            }
            crate::app::messages::ImageMsg::Decoded {
                load_id,
                handle,
                cached_preview,
                width,
                height,
            } => crate::features::image::update::handle_decoded(
                app,
                load_id,
                handle,
                cached_preview,
                width,
                height,
            ),
            crate::app::messages::ImageMsg::ToggleInfo => {
                crate::features::image::update::handle_toggle_info(app)
            }
            crate::app::messages::ImageMsg::CloseInfo => {
                crate::features::image::update::handle_close_info(app)
            }
            crate::app::messages::ImageMsg::AnimationTick => {
                crate::features::image::update::handle_image_animation_tick(app)
            }
        },

        Message::Text(msg) => match msg {
            crate::app::messages::TextMsg::SelectionChanged(selection) => {
                crate::features::text::update::handle_selection_changed(app, selection)
            }
            crate::app::messages::TextMsg::SelectionDragStarted(pos) => {
                crate::features::text::update::handle_selection_drag_started(app, pos)
            }
            crate::app::messages::TextMsg::SelectionDragEnded => {
                crate::features::text::update::handle_selection_drag_ended(app)
            }
            crate::app::messages::TextMsg::AutoScroll(delta, cursor) => {
                crate::features::text::update::handle_auto_scroll(app, delta, cursor)
            }
            crate::app::messages::TextMsg::AutoScrollTick => {
                crate::features::text::update::handle_auto_scroll_tick(app)
            }
            crate::app::messages::TextMsg::TokensReady(result) => {
                match result.downcast_arc::<crate::features::text::IndexResult>() {
                    Ok(arc) => {
                        crate::features::text::update::handle_tokens_ready(app, (*arc).clone())
                    }
                    Err(_) => Task::none(),
                }
            }
            crate::app::messages::TextMsg::SearchQueryChanged(query) => {
                crate::features::text::update::handle_search_query_changed(app, query)
            }
            crate::app::messages::TextMsg::SearchNext => {
                crate::features::text::update::handle_search_next(app)
            }
            crate::app::messages::TextMsg::SearchPrev => {
                crate::features::text::update::handle_search_prev(app)
            }
            crate::app::messages::TextMsg::SearchClosed => {
                crate::features::text::update::handle_search_closed(app)
            }
            crate::app::messages::TextMsg::WrapToggled => {
                crate::features::text::update::handle_wrap_toggled(app)
            }
            crate::app::messages::TextMsg::Scrolled(viewport) => {
                crate::features::text::update::handle_text_scrolled(app, viewport)
            }
            crate::app::messages::TextMsg::WheelScrolled(delta) => {
                crate::features::text::update::handle_wheel_scrolled(app, delta)
            }
            crate::app::messages::TextMsg::ToggleOutline => {
                crate::features::text::update::handle_toggle_outline(app)
            }
            crate::app::messages::TextMsg::SymbolClicked(line) => {
                crate::features::text::update::handle_symbol_clicked(app, line)
            }
            crate::app::messages::TextMsg::GotoLineToggle => {
                crate::features::text::update::handle_goto_line_toggle(app)
            }
            crate::app::messages::TextMsg::GotoLineQueryChanged(query) => {
                crate::features::text::update::handle_goto_line_query_changed(app, query)
            }
            crate::app::messages::TextMsg::GotoLineSubmitted => {
                crate::features::text::update::handle_goto_line_submitted(app)
            }
            crate::app::messages::TextMsg::GotoLineClosed => {
                crate::features::text::update::handle_goto_line_closed(app)
            }
        },
        Message::Audio(msg) => match msg {
            crate::app::messages::AudioMsg::PlayPauseClicked => {
                crate::features::audio::update::handle_play_pause(app)
            }
            crate::app::messages::AudioMsg::SeekClicked(pct) => {
                crate::features::audio::update::handle_seek(app, pct)
            }
            crate::app::messages::AudioMsg::SeekRelativeClicked(secs) => {
                crate::features::audio::update::handle_seek_relative(app, secs)
            }
            crate::app::messages::AudioMsg::VolumeChanged(vol) => {
                crate::features::audio::update::handle_volume_change(app, vol)
            }
            crate::app::messages::AudioMsg::ToggleMuteClicked => {
                crate::features::audio::update::handle_toggle_mute(app)
            }
            crate::app::messages::AudioMsg::Tick => {
                let task = crate::features::audio::update::handle_tick(app);
                inline_media::sync_inline_audio_tick(app);
                task
            }
            crate::app::messages::AudioMsg::EndOfStream => {
                crate::features::audio::update::handle_end_of_stream(app)
            }
        },
        Message::Media(msg) => match msg {
            crate::app::messages::MediaMsg::PlayPauseClicked => {
                crate::features::video::update::handle_play_pause(app)
            }
            crate::app::messages::MediaMsg::SeekClicked(pct) => {
                crate::features::video::update::handle_seek(app, pct)
            }
            crate::app::messages::MediaMsg::SeekRelativeClicked(secs) => {
                crate::features::video::update::handle_seek_relative(app, secs)
            }
            crate::app::messages::MediaMsg::VolumeChanged(vol) => {
                crate::features::video::update::handle_volume_change(app, vol)
            }
            crate::app::messages::MediaMsg::ToggleMuteClicked => {
                crate::features::video::update::handle_toggle_mute(app)
            }
            crate::app::messages::MediaMsg::VideoNewFrame => {
                crate::features::video::update::handle_video_new_frame(app)
            }
            crate::app::messages::MediaMsg::VideoEndOfStream => {
                crate::features::video::update::handle_video_end_of_stream(app)
            }
            crate::app::messages::MediaMsg::MouseEnter => {
                crate::features::video::update::handle_media_mouse_enter(app)
            }
            crate::app::messages::MediaMsg::MouseLeave => {
                crate::features::video::update::handle_media_mouse_leave(app)
            }
            crate::app::messages::MediaMsg::VideoThumbnailLoaded { data } => {
                crate::features::image::update::handle_video_thumbnail_loaded(app, data)
            }
            crate::app::messages::MediaMsg::ToggleSubtitles => {
                crate::features::video::update::handle_toggle_subtitles(app)
            }
            crate::app::messages::MediaMsg::CycleSubtitleTrack => {
                crate::features::video::update::handle_cycle_subtitle_track(app)
            }
            crate::app::messages::MediaMsg::SubtitlesLoaded { tracks } => {
                crate::features::video::update::handle_subtitles_loaded(app, tracks)
            }
        },
        Message::Pdf(msg) => match msg {
            crate::app::messages::PdfMsg::Scrolled(vp) => {
                crate::features::pdf::update::handle_scrolled(app, vp)
            }
            crate::app::messages::PdfMsg::SidebarScrolled(vp) => {
                crate::features::pdf::update::handle_sidebar_scrolled(app, vp)
            }
            crate::app::messages::PdfMsg::PagesLoaded(_) => {
                crate::features::pdf::update::handle_pages_loaded(app)
            }
            crate::app::messages::PdfMsg::PageReady(idx, d, w, h, pt) => {
                let pt = pt.and_then(|p| {
                    p.downcast_arc::<crate::features::pdf::PdfPageText>()
                        .ok()
                        .map(|a| (*a).clone())
                });
                crate::features::pdf::update::handle_page_ready(app, idx, d, w, h, pt)
            }
            crate::app::messages::PdfMsg::ThumbReady(idx, d, w, h) => {
                crate::features::pdf::update::handle_thumb_ready(app, idx, d, w, h)
            }
            crate::app::messages::PdfMsg::SidebarToggled => {
                crate::features::pdf::update::handle_sidebar_toggled(app)
            }
            crate::app::messages::PdfMsg::SetSidebarMode(m) => {
                crate::features::pdf::update::handle_set_sidebar_mode(app, m)
            }
            crate::app::messages::PdfMsg::ThumbnailClicked(idx) => {
                crate::features::pdf::update::handle_thumbnail_clicked(app, idx)
            }
            crate::app::messages::PdfMsg::TocItemClicked(idx) => {
                crate::features::pdf::update::handle_toc_item_clicked(app, idx)
            }
            crate::app::messages::PdfMsg::ToggleOutlineNode { page, title } => {
                crate::features::pdf::update::handle_toggle_outline_node(app, page, title)
            }
            crate::app::messages::PdfMsg::SidebarResized(w) => {
                crate::features::pdf::update::handle_sidebar_resized(app, w)
            }
            crate::app::messages::PdfMsg::WheelScrolled(delta) => {
                crate::features::pdf::update::handle_wheel_scrolled(app, delta)
            }
            crate::app::messages::PdfMsg::SelectionDragStart(pos) => {
                crate::features::pdf::update::handle_selection_drag_start(app, pos)
            }
            crate::app::messages::PdfMsg::SelectionDragUpdate(pos) => {
                crate::features::pdf::update::handle_selection_drag_update(app, pos)
            }
            crate::app::messages::PdfMsg::SelectionDragEnd => {
                crate::features::pdf::update::handle_selection_drag_end(app)
            }
            crate::app::messages::PdfMsg::SelectionClear => {
                crate::features::pdf::update::handle_selection_clear(app)
            }
            crate::app::messages::PdfMsg::AutoScrollTick => {
                crate::features::pdf::update::handle_auto_scroll_tick(app)
            }
            crate::app::messages::PdfMsg::GotoPageOpen => {
                crate::features::pdf::update::handle_goto_page_open(app)
            }
            crate::app::messages::PdfMsg::GotoPageClose => {
                crate::features::pdf::update::handle_goto_page_close(app)
            }
            crate::app::messages::PdfMsg::GotoPageInputChanged(input) => {
                crate::features::pdf::update::handle_goto_page_input_changed(app, input)
            }
            crate::app::messages::PdfMsg::GotoPageSubmit => {
                crate::features::pdf::update::handle_goto_page_submit(app)
            }
            crate::app::messages::PdfMsg::SearchOpen => {
                crate::features::pdf::update::handle_search_open(app)
            }
            crate::app::messages::PdfMsg::SearchClose => {
                crate::features::pdf::update::handle_search_close(app)
            }
            crate::app::messages::PdfMsg::SearchQueryChanged(q) => {
                crate::features::pdf::update::handle_search_query_changed(app, q)
            }
            crate::app::messages::PdfMsg::SearchNext => {
                crate::features::pdf::update::handle_search_next(app)
            }
            crate::app::messages::PdfMsg::SearchPrev => {
                crate::features::pdf::update::handle_search_prev(app)
            }
        },
        Message::Typst(msg) => match msg {
            crate::app::messages::TypstMsg::Scrolled(vp) => {
                crate::features::typst::update::handle_scrolled(app, vp)
            }
            crate::app::messages::TypstMsg::PagesLoaded => {
                crate::features::typst::update::handle_pages_loaded(app)
            }
            crate::app::messages::TypstMsg::PageReady(idx, d, w, h, pt) => {
                let pt = pt.and_then(|p| {
                    p.downcast_arc::<crate::features::pdf::PdfPageText>()
                        .ok()
                        .map(|a| (*a).clone())
                });
                crate::features::typst::update::handle_page_ready(app, idx, d, w, h, pt)
            }
            crate::app::messages::TypstMsg::CompileError => {
                crate::features::typst::update::handle_compile_error(app)
            }
            crate::app::messages::TypstMsg::ToggleSource => {
                crate::features::typst::update::handle_toggle_source(app)
            }
            crate::app::messages::TypstMsg::SelectionChanged(sel) => {
                app.state.typst.source_text.selection = sel;
                iced::Task::none()
            }
            crate::app::messages::TypstMsg::SourceScrolled(vp) => {
                crate::features::typst::update::handle_source_scrolled(app, vp)
            }
            crate::app::messages::TypstMsg::SourceWheelScrolled(delta) => {
                crate::features::typst::update::handle_source_wheel_scrolled(app, delta)
            }
        },
        Message::Spreadsheet(msg) => match msg {
            crate::app::messages::SpreadsheetMsg::SheetTabClicked(idx) => {
                crate::features::sheet::update::handle_sheet_tab_clicked(app, idx)
            }
            crate::app::messages::SpreadsheetMsg::ColumnClicked(col) => {
                crate::features::sheet::update::handle_column_clicked(app, col)
            }
            crate::app::messages::SpreadsheetMsg::ColumnHeaderPressed(col) => {
                crate::features::sheet::update::handle_column_header_pressed(app, col)
            }
            crate::app::messages::SpreadsheetMsg::ColumnHeaderEntered(col) => {
                crate::features::sheet::update::handle_column_header_entered(app, col)
            }
            crate::app::messages::SpreadsheetMsg::ColumnResizeStarted { col, cursor_x } => {
                crate::features::sheet::update::handle_column_resize_started(app, col, cursor_x)
            }
            crate::app::messages::SpreadsheetMsg::ColumnAutoFit(col) => {
                crate::features::sheet::update::handle_column_auto_fit(app, col)
            }
            crate::app::messages::SpreadsheetMsg::CellPressed { row, col } => {
                crate::features::sheet::update::handle_cell_pressed(app, row, col)
            }
            crate::app::messages::SpreadsheetMsg::CellEntered { row, col } => {
                crate::features::sheet::update::handle_cell_entered(app, row, col)
            }
            crate::app::messages::SpreadsheetMsg::CellReleased => {
                crate::features::sheet::update::handle_cell_released(app)
            }
            crate::app::messages::SpreadsheetMsg::SelectAllCells => {
                crate::features::sheet::update::handle_select_all_cells(app)
            }
            crate::app::messages::SpreadsheetMsg::RowHeaderPressed(row) => {
                crate::features::sheet::update::handle_row_header_pressed(app, row)
            }
            crate::app::messages::SpreadsheetMsg::RowHeaderEntered(row) => {
                crate::features::sheet::update::handle_row_header_entered(app, row)
            }
            crate::app::messages::SpreadsheetMsg::AutoScrollTick => {
                crate::features::sheet::update::handle_auto_scroll_tick(app)
            }
            crate::app::messages::SpreadsheetMsg::CopySelection => {
                crate::features::sheet::update::handle_copy_selection(app)
            }
            crate::app::messages::SpreadsheetMsg::SearchQueryChanged(q) => {
                crate::features::sheet::update::handle_search_query_changed(app, q)
            }
            crate::app::messages::SpreadsheetMsg::SearchNext => {
                crate::features::sheet::update::handle_search_next(app)
            }
            crate::app::messages::SpreadsheetMsg::SearchPrev => {
                crate::features::sheet::update::handle_search_prev(app)
            }
            crate::app::messages::SpreadsheetMsg::SearchClosed => {
                crate::features::sheet::update::handle_search_closed(app)
            }
            crate::app::messages::SpreadsheetMsg::NextSheetTab => {
                crate::features::sheet::update::handle_next_sheet_tab(app)
            }
            crate::app::messages::SpreadsheetMsg::PrevSheetTab => {
                crate::features::sheet::update::handle_prev_sheet_tab(app)
            }
            crate::app::messages::SpreadsheetMsg::Scrolled(vp) => {
                crate::features::sheet::update::handle_spreadsheet_scrolled(app, vp)
            }
            crate::app::messages::SpreadsheetMsg::WheelScrolled(delta) => {
                crate::features::sheet::update::handle_wheel_scrolled(app, delta)
            }
        },
        Message::Grid(msg) => match msg {
            crate::app::messages::GridMsg::SearchQueryChanged(q) => {
                grid::handle_grid_search_query_changed(app, q)
            }
            crate::app::messages::GridMsg::SearchClosed => grid::handle_grid_search_closed(app),
            crate::app::messages::GridMsg::Scrolled(viewport) => {
                grid::handle_grid_scrolled(app, viewport)
            }
        },
        Message::Folder(msg) => match msg {
            crate::app::messages::FolderMsg::SearchQueryChanged(q) => {
                let needs_scan = !q.trim().is_empty()
                    && !app.state.folder.descendants_loaded
                    && !app.state.folder.search_scan_in_progress
                    && !app.state.folder.folder_path.is_empty();
                app.state.folder.search_query = q;
                app.state.folder.selected_index = None;
                if needs_scan {
                    let folder_path = app.state.folder.folder_path.clone();
                    app.state.folder.search_scan_in_progress = true;
                    return Task::perform(
                        async move {
                            let path_for_scan = folder_path.clone();
                            let rows = tokio::task::spawn_blocking(move || {
                                crate::features::folder::tree::read_folder_tree_recursive(
                                    &path_for_scan,
                                )
                                .unwrap_or_default()
                            })
                            .await
                            .unwrap_or_default();
                            (folder_path, rows)
                        },
                        |(folder_path, rows)| {
                            crate::app::messages::FolderMsg::SearchTreeLoaded {
                                folder_path,
                                rows: kglance_core::OpaquePayload::new(rows),
                            }
                            .into()
                        },
                    );
                }
                Task::none()
            }
            crate::app::messages::FolderMsg::SearchTreeLoaded { folder_path, rows } => {
                if app.state.folder.folder_path == folder_path
                    && let Ok(arc) = rows.downcast_arc::<Vec<crate::core::FolderRowState>>()
                {
                    let mut rows = (*arc).clone();
                    if app.state.folder.sort_state.active {
                        crate::core::sort_folder_rows(&mut rows, &app.state.folder.sort_state);
                    }
                    app.state.folder.rows = rows;
                    app.state.folder.descendants_loaded = true;
                    app.state.folder.search_scan_in_progress = false;
                }
                Task::none()
            }
            crate::app::messages::FolderMsg::SearchClosed => {
                app.state.folder.search_visible = false;
                app.state.folder.search_query.clear();
                Task::none()
            }
            crate::app::messages::FolderMsg::ToggleExpand(path) => {
                if app.state.folder.expanded_paths.contains(&path) {
                    app.state.folder.expanded_paths.remove(&path);
                } else {
                    app.state.folder.expanded_paths.insert(path);
                }
                Task::none()
            }
        },
        Message::Markdown(msg) => match msg {
            crate::app::messages::MarkdownMsg::TocToggled => {
                crate::features::markdown::update::handle_toc_toggled(app)
            }
            crate::app::messages::MarkdownMsg::TocHeadingClicked(idx) => {
                crate::features::markdown::update::handle_toc_heading_clicked(app, idx)
            }
            crate::app::messages::MarkdownMsg::TocToggleCollapse(idx) => {
                crate::features::markdown::update::handle_toc_toggle_collapse(app, idx)
            }
            crate::app::messages::MarkdownMsg::Scrolled {
                y,
                viewport_height,
                content_height,
            } => crate::features::markdown::update::handle_markdown_scrolled(
                app,
                y,
                viewport_height,
                content_height,
            ),
            crate::app::messages::MarkdownMsg::SearchToggle => {
                crate::features::markdown::update::handle_search_toggle(app)
            }
            crate::app::messages::MarkdownMsg::SearchQueryChanged(q) => {
                crate::features::markdown::update::handle_search_query_changed(app, q)
            }
            crate::app::messages::MarkdownMsg::SearchNext => {
                crate::features::markdown::update::handle_search_next(app)
            }
            crate::app::messages::MarkdownMsg::SearchPrev => {
                crate::features::markdown::update::handle_search_prev(app)
            }
            crate::app::messages::MarkdownMsg::SearchClosed => {
                crate::features::markdown::update::handle_search_closed(app)
            }
            crate::app::messages::MarkdownMsg::SearchResultClicked(idx) => {
                crate::features::markdown::update::handle_search_result_clicked(app, idx)
            }
            crate::app::messages::MarkdownMsg::SidebarTabChanged(tab) => {
                crate::features::markdown::update::handle_sidebar_tab_changed(app, tab)
            }
            crate::app::messages::MarkdownMsg::SidebarResized(w) => {
                misc::handle_markdown_sidebar_resized(app, w)
            }
            crate::app::messages::MarkdownMsg::MermaidBlockRendered {
                generation_id,
                index,
                png_bytes,
            } => handle_mermaid_rendered(
                &mut app.state,
                app.current_content.as_mut().map(std::sync::Arc::make_mut),
                generation_id,
                index,
                png_bytes,
            ),
            crate::app::messages::MarkdownMsg::SvgBlockRendered {
                generation_id,
                index,
                png_bytes,
            } => handle_svg_rendered(
                &mut app.state,
                app.current_content.as_mut().map(std::sync::Arc::make_mut),
                generation_id,
                index,
                png_bytes,
            ),
            crate::app::messages::MarkdownMsg::ToggleDiagramSource { index } => {
                handle_toggle_diagram_source(&mut app.state, app.current_content.as_deref(), index)
            }
            crate::app::messages::MarkdownMsg::ImageLoaded {
                generation_id,
                path,
                payload,
            } => {
                let payload = payload.and_then(|p| {
                    p.downcast_arc::<crate::features::image::DecodedImagePayload>()
                        .ok()
                        .map(|a| (*a).clone())
                });
                handle_markdown_image_loaded(
                    &mut app.state,
                    app.current_content.as_deref(),
                    generation_id,
                    path,
                    payload,
                )
            }
            crate::app::messages::MarkdownMsg::SelectionChanged(s) => {
                crate::features::markdown::update::handle_selection_changed(app, s)
            }
            crate::app::messages::MarkdownMsg::SelectionDragStart { block, offset } => {
                crate::features::markdown::update::handle_selection_drag_start(app, block, offset)
            }
            crate::app::messages::MarkdownMsg::SelectionDragUpdate { block, offset } => {
                crate::features::markdown::update::handle_selection_drag_update(app, block, offset)
            }
            crate::app::messages::MarkdownMsg::SelectionDragEnd => {
                crate::features::markdown::update::handle_selection_drag_end(app)
            }
            crate::app::messages::MarkdownMsg::SelectionClear => {
                crate::features::markdown::update::handle_selection_clear(app)
            }
            crate::app::messages::MarkdownMsg::AutoScrollTick => {
                crate::features::markdown::update::handle_auto_scroll_tick(app)
            }
            crate::app::messages::MarkdownMsg::SmoothWheelScrolled(delta) => {
                crate::features::markdown::update::handle_smooth_wheel_scrolled(app, delta)
            }
            crate::app::messages::MarkdownMsg::BlockMeasured {
                block_index,
                height,
            } => {
                crate::features::markdown::measure::handle_block_measured(app, block_index, height)
            }
            crate::app::messages::MarkdownMsg::TableScrolled { block_index, x } => {
                crate::features::markdown::update::handle_table_scrolled(app, block_index, x)
            }
            crate::app::messages::MarkdownMsg::TouchpadGestureEnded(event_time) => {
                crate::features::markdown::update::handle_touchpad_gesture_ended(app, event_time)
            }
            crate::app::messages::MarkdownMsg::OpenImageLightbox(id) => {
                if matches!(
                    app.content(),
                    Some(crate::core::PreviewData::Notebook { .. })
                ) {
                    crate::features::notebook::lightbox::handle_open_notebook_image_lightbox(
                        app, &id,
                    )
                } else if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                    app.content()
                    && let Some((items, initial_index)) =
                        crate::features::markdown::lightbox::prepare_markdown_image_lightbox(
                            blocks,
                            &app.state.markdown.cached_image_handles,
                            &id,
                        )
                {
                    crate::features::lightbox::ops::handle_open_lightbox(app, items, initial_index)
                } else {
                    Task::none()
                }
            }
            crate::app::messages::MarkdownMsg::AnimationTick => {
                let is_epub = matches!(app.content(), Some(crate::core::PreviewData::Epub { .. }));
                crate::features::markdown::view::components::image::handle_markdown_animation_tick(
                    &mut app.state,
                    is_epub,
                )
            }
        },
        Message::Epub(msg) => match msg {
            crate::app::messages::EpubMsg::SidebarToggled => {
                crate::features::epub::update::handle_sidebar_toggled(app)
            }
            crate::app::messages::EpubMsg::ChapterClicked(idx) => {
                inline_media::stop_inline_audio(app);
                crate::features::epub::update::handle_chapter_clicked(app, idx)
            }
            crate::app::messages::EpubMsg::ChapterToggleCollapse(idx) => {
                crate::features::epub::update::handle_chapter_toggle_collapse(app, idx)
            }
            crate::app::messages::EpubMsg::SidebarResized(w) => {
                misc::handle_epub_sidebar_resized(app, w)
            }
            crate::app::messages::EpubMsg::SearchQueryChanged(q) => {
                crate::features::epub::update::handle_search_query_changed(app, q)
            }
            crate::app::messages::EpubMsg::SearchNext => {
                crate::features::epub::update::handle_search_next(app)
            }
            crate::app::messages::EpubMsg::SearchPrev => {
                crate::features::epub::update::handle_search_prev(app)
            }
            crate::app::messages::EpubMsg::SearchClear => {
                crate::features::epub::update::handle_search_clear(app)
            }
            crate::app::messages::EpubMsg::SearchResultClicked(idx) => {
                crate::features::epub::update::handle_search_result_clicked(app, idx)
            }
            crate::app::messages::EpubMsg::OpenImageLightbox(path) => {
                crate::features::epub::update::handle_open_image_lightbox(app, path)
            }
            crate::app::messages::EpubMsg::CloseImageLightbox => {
                crate::features::epub::update::handle_close_image_lightbox(app)
            }
            crate::app::messages::EpubMsg::NextLightboxImage => {
                crate::features::epub::update::handle_next_lightbox_image(app)
            }
            crate::app::messages::EpubMsg::PrevLightboxImage => {
                crate::features::epub::update::handle_prev_lightbox_image(app)
            }
            crate::app::messages::EpubMsg::SidebarTabChanged(tab) => {
                crate::features::epub::update::handle_sidebar_tab_changed(app, tab)
            }
        },
        Message::Lightbox(msg) => match msg {
            crate::app::messages::LightboxMsg::Open {
                items,
                initial_index,
            } => crate::features::lightbox::ops::handle_open_lightbox(app, items, initial_index),
            crate::app::messages::LightboxMsg::Close => {
                crate::features::lightbox::ops::handle_close_lightbox(app)
            }
            crate::app::messages::LightboxMsg::Next => {
                crate::features::lightbox::ops::handle_next_lightbox(app)
            }
            crate::app::messages::LightboxMsg::Prev => {
                crate::features::lightbox::ops::handle_prev_lightbox(app)
            }
        },
        Message::Json(msg) => match msg {
            crate::app::messages::JsonMsg::ToggleMode => {
                crate::features::json::update::handle_toggle_mode(app)
            }
            crate::app::messages::JsonMsg::ToggleNode(idx) => {
                crate::features::json::update::handle_toggle_node(app, idx)
            }
            crate::app::messages::JsonMsg::Scrolled(vp) => {
                crate::features::json::update::handle_scrolled(app, vp)
            }
            crate::app::messages::JsonMsg::WheelScrolled(delta) => {
                crate::features::json::update::handle_wheel_scrolled(app, delta)
            }
            crate::app::messages::JsonMsg::RawScrolled(vp) => {
                crate::features::json::update::handle_raw_scrolled(app, vp)
            }
            crate::app::messages::JsonMsg::RawWheelScrolled(delta) => {
                crate::features::json::update::handle_raw_wheel_scrolled(app, delta)
            }
            crate::app::messages::JsonMsg::RawSelectionChanged(sel) => {
                crate::features::json::update::handle_raw_selection_changed(app, sel)
            }
            crate::app::messages::JsonMsg::SearchToggle => {
                crate::features::json::update::handle_search_toggle(app)
            }
            crate::app::messages::JsonMsg::SearchQueryChanged(q) => {
                crate::features::json::update::handle_search_query_changed(app, q)
            }
            crate::app::messages::JsonMsg::SearchNext => {
                crate::features::json::update::handle_search_next(app)
            }
            crate::app::messages::JsonMsg::SearchPrev => {
                crate::features::json::update::handle_search_prev(app)
            }
            crate::app::messages::JsonMsg::SearchClosed => {
                crate::features::json::update::handle_search_closed(app)
            }
            crate::app::messages::JsonMsg::ExpandAll => {
                crate::features::json::update::handle_expand_all(app)
            }
            crate::app::messages::JsonMsg::CollapseAll => {
                crate::features::json::update::handle_collapse_all(app)
            }
            crate::app::messages::JsonMsg::CopyPath(idx) => {
                crate::features::json::update::handle_copy_path(app, idx)
            }
            crate::app::messages::JsonMsg::CopyValue(idx) => {
                crate::features::json::update::handle_copy_value(app, idx)
            }
            crate::app::messages::JsonMsg::CopyKey(idx) => {
                crate::features::json::update::handle_copy_key(app, idx)
            }
            crate::app::messages::JsonMsg::CopySubtree(idx) => {
                crate::features::json::update::handle_copy_subtree(app, idx)
            }
            crate::app::messages::JsonMsg::NodeClicked(idx) => {
                crate::features::json::update::handle_node_clicked(app, idx)
            }
            crate::app::messages::JsonMsg::BreadcrumbClicked(idx) => {
                crate::features::json::update::handle_breadcrumb_clicked(app, idx)
            }
            crate::app::messages::JsonMsg::ToggleFormat => {
                crate::features::json::update::handle_toggle_format(app)
            }
        },
        Message::Notebook(msg) => match msg {
            crate::app::messages::NotebookMsg::OpenImageLightbox(id) => {
                crate::features::notebook::lightbox::handle_open_notebook_image_lightbox(app, &id)
            }
        },
        Message::Comic(msg) => crate::features::comic::update::handle_comic_message(app, msg),
        Message::Model3d(msg) => crate::features::model3d::update::handle_model3d_message(app, msg),
        Message::Settings(msg) => settings::handle_settings_message(app, msg),

        Message::FileTree(msg) => file_tree::handle_file_tree_msg(app, msg),
        Message::SelectionMenu(msg) => selection_menu::handle_selection_menu_msg(app, msg),
        Message::Trash(msg) => trash::handle_trash_msg(app, msg),

        // Global Layout / Input Events
        Message::SmoothScrollTick(now) => match app.content() {
            Some(
                crate::core::PreviewData::Markdown { .. }
                | crate::core::PreviewData::Epub { .. }
                | crate::core::PreviewData::Notebook { .. },
            ) => crate::features::markdown::update::handle_smooth_scroll_tick(app, now),
            Some(crate::core::PreviewData::Pdf { .. }) => {
                crate::features::pdf::update::handle_smooth_scroll_tick(app, now)
            }
            Some(crate::core::PreviewData::Typst { .. }) => {
                if app.state.typst.show_source || app.state.typst.error.is_some() {
                    let theme = app.state.app_theme;
                    let (task, finished) =
                        crate::features::text::update::advance_text_state_smooth_scroll(
                            &mut app.state.typst.source_text,
                            theme,
                            "typst_source_scroll",
                            now,
                        );
                    if finished {
                        app.record_read_position();
                    }
                    task
                } else {
                    crate::features::pdf::update::handle_smooth_scroll_tick(app, now)
                }
            }
            Some(crate::core::PreviewData::Text { .. }) => {
                crate::features::text::update::handle_smooth_scroll_tick(app, now)
            }
            Some(crate::core::PreviewData::Json { .. }) => {
                if !app.state.config.ui.json_tree_view {
                    let theme = app.state.app_theme;
                    let (task, finished) =
                        crate::features::text::update::advance_text_state_smooth_scroll(
                            &mut app.state.json.raw_text,
                            theme,
                            "json_raw_scroll",
                            now,
                        );
                    if finished {
                        app.record_read_position();
                    }
                    task
                } else {
                    crate::features::json::update::handle_smooth_scroll_tick(app, now)
                }
            }
            Some(crate::core::PreviewData::Spreadsheet { .. }) => {
                crate::features::sheet::update::handle_smooth_scroll_tick(app, now)
            }
            _ => Task::none(),
        },
        Message::CtrlHeldChanged(held) => app.handle_ctrl_changed(held),
        Message::ShiftHeldChanged(held) => app.handle_shift_changed(held),
        Message::ModifiersUpdated(window_id, modifiers) => {
            if app.settings_window_id == Some(window_id) {
                Task::none()
            } else {
                app.handle_modifiers_changed(modifiers)
            }
        }
        Message::ScrollDelta { window_id, x, y } => {
            if app.settings_window_id == Some(window_id) {
                Task::none()
            } else {
                app.handle_scroll_delta(x, y)
            }
        }
        Message::SortByFieldClicked(field) => navigation::handle_sort_by_field(app, field),
        Message::SidebarDragStarted => misc::handle_sidebar_drag_started(app),
        Message::SidebarDragEnded => misc::handle_sidebar_drag_ended(app),
        Message::MouseMoved(window_id, x, y) => {
            if app.settings_window_id == Some(window_id) {
                Task::none()
            } else {
                misc::handle_mouse_moved(app, x, y)
            }
        }
        Message::MousePressed(window_id, x, y) => {
            if app.settings_window_id == Some(window_id) {
                Task::none()
            } else {
                misc::handle_mouse_pressed(app, x, y)
            }
        }
        Message::MouseReleased(window_id) => {
            if app.settings_window_id == Some(window_id) {
                Task::none()
            } else {
                misc::handle_mouse_released(app)
            }
        }
        Message::GlobalMenu(msg) => global_menu::handle_global_menu_msg(app, msg),
    }
}
