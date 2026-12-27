use crate::app::KglanceApp;
use crate::app::messages::{CustomActionEditorMsg, Message, SettingsMsg};
use crate::core::config::ConfigManager;
use crate::core::selection_action::{CustomAction, CustomActionEditorState};
use iced::Task;

pub fn handle_settings_message(app: &mut KglanceApp, msg: SettingsMsg) -> Task<Message> {
    match msg {
        SettingsMsg::TabChanged(tab) => {
            app.state.settings_tab = tab;
            Task::none()
        }
        SettingsMsg::ThemeChanged(t) => {
            let task = crate::app::update::misc::set_theme_setting(app, t);
            app.commit_config_change("theme changed");
            task
        }
        SettingsMsg::AutoLightThemeChanged(theme) => {
            app.state.theme_light = theme;
            let task = crate::app::update::misc::apply_resolved_theme(app);
            app.commit_config_change("auto light theme changed");
            task
        }
        SettingsMsg::AutoDarkThemeChanged(theme) => {
            app.state.theme_dark = theme;
            let task = crate::app::update::misc::apply_resolved_theme(app);
            app.commit_config_change("auto dark theme changed");
            task
        }
        SettingsMsg::FontSizeChanged(s) => {
            let old_size = app.state.font_size;
            app.state.font_size = s;
            let win_w = app.state.current_window_size.width;
            let theme = app.state.app_theme;
            let word_wrap = app.state.config.ui.word_wrap;

            app.state.for_each_text_state_mut(|st| {
                crate::features::text::rescale_text_geometry(
                    st, old_size, s, word_wrap, win_w, theme,
                );
            });
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                app.current_content.as_deref()
            {
                let content_width = app.state.markdown_content_width();
                crate::features::markdown::rescale_and_update_markdown_layout(
                    &mut app.state.markdown,
                    blocks,
                    old_size,
                    s,
                    content_width,
                );
            } else if matches!(app.content(), Some(crate::core::PreviewData::Epub { .. })) {
                let content_width = app.state.epub_content_width();
                let blocks = if app.state.config.ui.epub_reading_mode
                    == crate::core::config::EpubReadingMode::Continuous
                {
                    app.state.epub.continuous_blocks.as_slice()
                } else {
                    let active_chapter = app.state.epub.active_chapter;
                    app.state
                        .epub
                        .chapters
                        .get(active_chapter)
                        .map_or([].as_slice(), |c| c.blocks.as_slice())
                };
                if !blocks.is_empty() {
                    crate::features::markdown::rescale_and_update_markdown_layout(
                        &mut app.state.epub.markdown_state,
                        blocks,
                        old_size,
                        s,
                        content_width,
                    );
                }
            } else if matches!(
                app.content(),
                Some(crate::core::PreviewData::Spreadsheet { .. })
            ) {
                crate::features::sheet::update::rescale_spreadsheet_geometry(
                    &mut app.state.spreadsheet,
                    old_size,
                    s,
                );
            }

            app.commit_config_change("font size changed");
            Task::none()
        }
        SettingsMsg::FontFamilySelected(f) => {
            app.state.config.ui.font_family = Some(f.clone());
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                app.current_content.as_deref()
            {
                let content_width = app.state.markdown_content_width();
                let s = app.state.font_size;
                crate::features::markdown::rescale_and_update_markdown_layout(
                    &mut app.state.markdown,
                    blocks,
                    s,
                    s,
                    content_width,
                );
            } else if app.state.config.ui.epub_font_family.is_none()
                && matches!(app.content(), Some(crate::core::PreviewData::Epub { .. }))
            {
                let content_width = app.state.epub_content_width();
                let blocks = if app.state.config.ui.epub_reading_mode
                    == crate::core::config::EpubReadingMode::Continuous
                {
                    app.state.epub.continuous_blocks.as_slice()
                } else {
                    let active_chapter = app.state.epub.active_chapter;
                    app.state
                        .epub
                        .chapters
                        .get(active_chapter)
                        .map_or([].as_slice(), |c| c.blocks.as_slice())
                };
                if !blocks.is_empty() {
                    let s = app.state.font_size;
                    crate::features::markdown::rescale_and_update_markdown_layout(
                        &mut app.state.epub.markdown_state,
                        blocks,
                        s,
                        s,
                        content_width,
                    );
                }
            }
            app.commit_config_change("font size changed");
            Task::none()
        }
        SettingsMsg::FontFamilyMonoSelected(f) => {
            app.state.config.ui.font_family_mono = Some(f.clone());
            let old_size = app.state.font_size;
            let s = app.state.font_size;
            let win_w = app.state.current_window_size.width;
            let theme = app.state.app_theme;
            let word_wrap = app.state.config.ui.word_wrap;

            app.state.for_each_text_state_mut(|st| {
                crate::features::text::rescale_text_geometry(
                    st, old_size, s, word_wrap, win_w, theme,
                );
            });
            app.commit_config_change("font size changed");
            Task::none()
        }
        SettingsMsg::EpubFontFamilySelected(f) => {
            app.state.config.ui.epub_font_family = Some(f.clone());
            if matches!(app.content(), Some(crate::core::PreviewData::Epub { .. })) {
                let content_width = app.state.epub_content_width();
                let blocks = if app.state.config.ui.epub_reading_mode
                    == crate::core::config::EpubReadingMode::Continuous
                {
                    app.state.epub.continuous_blocks.as_slice()
                } else {
                    let active_chapter = app.state.epub.active_chapter;
                    app.state
                        .epub
                        .chapters
                        .get(active_chapter)
                        .map_or([].as_slice(), |c| c.blocks.as_slice())
                };
                if !blocks.is_empty() {
                    let s = app.state.font_size;
                    crate::features::markdown::rescale_and_update_markdown_layout(
                        &mut app.state.epub.markdown_state,
                        blocks,
                        s,
                        s,
                        content_width,
                    );
                }
            }
            app.commit_config_change("font size changed");
            Task::none()
        }
        SettingsMsg::SystemFontsLoaded => {
            let fonts = crate::ui::views::setting_page::get_system_fonts();
            if !fonts.is_empty() {
                app.state.font_combos.populate(fonts);
            }
            Task::none()
        }
        SettingsMsg::EpubOverrideBookFontToggled(enabled) => {
            app.state.config.ui.epub_override_book_font = enabled;
            if matches!(app.content(), Some(crate::core::PreviewData::Epub { .. })) {
                let content_width = app.state.epub_content_width();
                let blocks = if app.state.config.ui.epub_reading_mode
                    == crate::core::config::EpubReadingMode::Continuous
                {
                    app.state.epub.continuous_blocks.as_slice()
                } else {
                    let active_chapter = app.state.epub.active_chapter;
                    app.state
                        .epub
                        .chapters
                        .get(active_chapter)
                        .map_or([].as_slice(), |c| c.blocks.as_slice())
                };
                if !blocks.is_empty() {
                    let s = app.state.font_size;
                    crate::features::markdown::rescale_and_update_markdown_layout(
                        &mut app.state.epub.markdown_state,
                        blocks,
                        s,
                        s,
                        content_width,
                    );
                }
            }
            app.commit_config_change("font family reset");
            Task::none()
        }
        SettingsMsg::MaxTextWidthChanged(w) => {
            if let Some(val) = w {
                if let Some(task) =
                    crate::features::markdown::update::rescale_markdown_page_width(app, val)
                {
                    return task;
                }
            } else {
                app.state.config.ui.max_text_width = None;
                app.commit_config_change("settings updated");
            }
            Task::none()
        }
        SettingsMsg::DefaultWidthChanged(w) => {
            let clamped_w = w.max(app.state.window_min_size.width as u32);
            app.state.window_default_size.width = clamped_w as f32;
            app.commit_config_change("default width changed");
            Task::none()
        }
        SettingsMsg::DefaultHeightChanged(h) => {
            let clamped_h = h.max(app.state.window_min_size.height as u32);
            app.state.window_default_size.height = clamped_h as f32;
            app.commit_config_change("default height changed");
            Task::none()
        }
        SettingsMsg::MinWidthChanged(w) => {
            let min_w = w as f32;
            app.state.window_min_size.width = min_w;
            if app.state.window_default_size.width < min_w {
                app.state.window_default_size.width = min_w;
            }
            app.commit_config_change("min width changed");
            Task::none()
        }
        SettingsMsg::MinHeightChanged(h) => {
            let min_h = h as f32;
            app.state.window_min_size.height = min_h;
            if app.state.window_default_size.height < min_h {
                app.state.window_default_size.height = min_h;
            }
            app.commit_config_change("min height changed");
            Task::none()
        }
        SettingsMsg::UseCurrentWindowSize => {
            let w = app.state.current_window_size.width as u32;
            let h = app.state.current_window_size.height as u32;
            let min_w = app.state.window_min_size.width as u32;
            let min_h = app.state.window_min_size.height as u32;
            if w >= min_w && h >= min_h {
                app.state.window_default_size = iced::Size::new(w as f32, h as f32);
                app.commit_config_change("use current window size");
            }
            Task::none()
        }
        SettingsMsg::SetWindowPreset { width, height } => {
            app.state.window_default_size = iced::Size::new(
                (width as f32).max(app.state.window_min_size.width),
                (height as f32).max(app.state.window_min_size.height),
            );
            app.commit_config_change("set window preset");
            Task::none()
        }
        SettingsMsg::WordWrapChanged(enabled) => {
            app.state.config.ui.word_wrap = enabled;
            let wrap_mode = if enabled {
                crate::features::text::WrapMode::Word
            } else {
                crate::features::text::WrapMode::None
            };
            let win_w = if app.state.current_window_size.width > 0.0 {
                app.state.current_window_size.width
            } else if app.state.window_width > 0.0 {
                app.state.window_width
            } else {
                1024.0
            };
            let sidebar_w = if app.state.text.outline_visible && app.state.text.sidebar_width > 0.0
            {
                app.state.text.sidebar_width
            } else {
                0.0
            };
            let available_w = (win_w - sidebar_w).max(200.0);

            app.state.text.display_map.update_geometry(
                &app.state.text.document,
                available_w,
                app.state.font_size,
                wrap_mode,
            );
            let theme = app.state.app_theme;
            let text_scroll_y = app.state.text.scroll_y;
            app.state.text.total_content_height = app.state.text.display_map.total_content_height();
            crate::features::text::update_tokens_for_viewport(
                &mut app.state.text,
                text_scroll_y,
                theme,
            );

            app.state.json.raw_text.display_map.update_geometry(
                &app.state.json.raw_text.document,
                win_w,
                app.state.font_size,
                wrap_mode,
            );
            app.state.json.raw_text.total_content_height =
                app.state.json.raw_text.display_map.total_content_height();
            let json_scroll_y = app.state.json.raw_text.scroll_y;
            crate::features::text::update_tokens_for_viewport(
                &mut app.state.json.raw_text,
                json_scroll_y,
                theme,
            );

            app.state.typst.source_text.display_map.update_geometry(
                &app.state.typst.source_text.document,
                win_w,
                app.state.font_size,
                wrap_mode,
            );
            app.state.typst.source_text.total_content_height = app
                .state
                .typst
                .source_text
                .display_map
                .total_content_height();
            let typst_scroll_y = app.state.typst.source_text.scroll_y;
            crate::features::text::update_tokens_for_viewport(
                &mut app.state.typst.source_text,
                typst_scroll_y,
                theme,
            );

            app.commit_config_change("word wrap changed");
            Task::none()
        }
        SettingsMsg::JsonTreeViewChanged(enabled) => {
            app.state.config.ui.json_tree_view = enabled;
            app.commit_config_change("json tree view changed");
            Task::none()
        }
        SettingsMsg::CustomTitleBarChanged(enabled) => {
            if app.state.config.ui.custom_title_bar == enabled {
                return Task::none();
            }
            app.state.config.ui.custom_title_bar = enabled;
            app.commit_config_change("custom title bar changed");
            let tasks: Vec<Task<Message>> = [app.window_id, app.settings_window_id]
                .into_iter()
                .flatten()
                .map(iced::window::toggle_decorations)
                .collect();
            if tasks.is_empty() {
                Task::none()
            } else {
                Task::batch(tasks)
            }
        }
        SettingsMsg::RememberWindowSizeChanged(enabled) => {
            app.state.config.ui.remember_window_size = enabled;
            if enabled
                && app.state.current_window_size.width > 0.0
                && app.state.current_window_size.height > 0.0
            {
                app.state.remembered_window_size = Some(iced::Size::new(
                    app.state
                        .current_window_size
                        .width
                        .max(app.state.window_min_size.width),
                    app.state
                        .current_window_size
                        .height
                        .max(app.state.window_min_size.height),
                ));
                app.state.window_size_dirty = true;
                app.flush_window_size();
            }
            app.commit_config_change("remember window size changed");
            Task::none()
        }
        SettingsMsg::EpubReadingModeChanged(mode) => {
            let task = crate::features::epub::update::handle_reading_mode_changed(app, mode);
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
            app.commit_config_change("epub reading mode changed");
            task
        }
        SettingsMsg::ComicReadingModeChanged(mode) => {
            let task = if matches!(app.content(), Some(crate::core::PreviewData::Comic { .. })) {
                crate::features::comic::update::handle_reading_mode_changed(app, mode)
            } else {
                app.state.config.ui.comic_reading_mode = mode;
                Task::none()
            };
            app.commit_config_change("comic reading mode changed");
            task
        }
        SettingsMsg::RubyDisplayModeChanged(mode) => {
            app.state.config.ui.ruby_display_mode = mode;
            app.commit_config_change("ruby display mode changed");
            Task::none()
        }
        SettingsMsg::MarkdownLineBreakModeChanged(mode) => {
            app.state.config.ui.markdown_line_break_mode = mode;
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                app.current_content.as_deref()
            {
                let content_width = app.state.markdown_content_width();
                crate::features::markdown::recompute_markdown_layout(
                    &mut app.state.markdown,
                    blocks,
                    app.state.font_size,
                    content_width,
                    mode,
                );
                crate::features::markdown::invalidate_markdown_geometry(&mut app.state.markdown);
            }
            app.commit_config_change("markdown line break mode changed");
            Task::none()
        }
        SettingsMsg::MermaidRendererChanged(renderer) => {
            app.state.config.ui.mermaid_renderer = renderer;
            app.state.prefer_mermaid_cli =
                renderer == crate::core::config::MermaidRenderer::MermaidCli;
            app.commit_config_change("mermaid renderer changed");
            Task::none()
        }
        SettingsMsg::PreferMermaidCliChanged(enabled) => {
            app.state.prefer_mermaid_cli = enabled;
            app.state.config.ui.mermaid_renderer = if enabled {
                crate::core::config::MermaidRenderer::MermaidCli
            } else {
                crate::core::config::MermaidRenderer::Mmdr
            };
            app.commit_config_change("prefer mermaid cli changed");
            Task::none()
        }
        SettingsMsg::MaxMemoryMbChanged(mb) => {
            app.state.config.cache.max_memory_mb = mb;
            app.state
                .cache
                .set_max_bytes(mb.saturating_mul(1024 * 1024));
            app.commit_config_change("max memory mb changed");
            Task::none()
        }
        SettingsMsg::MaxDiskCacheMbChanged(mb) => {
            app.state.config.cache.max_disk_cache_mb = mb;
            app.commit_config_change("max disk cache mb changed");
            Task::none()
        }
        SettingsMsg::SmoothScrollChanged(enabled) => {
            app.state.config.scroll.smooth_scroll_enabled = enabled;
            app.state.apply_scroll_controllers();
            app.commit_config_change("smooth scroll changed");
            Task::none()
        }
        SettingsMsg::ScrollFrictionChanged(friction) => {
            app.state.config.scroll.friction = friction;
            app.state.apply_scroll_controllers();
            app.commit_config_change("scroll friction changed");
            Task::none()
        }
        SettingsMsg::ScrollSpringStiffnessChanged(stiffness) => {
            app.state.config.scroll.spring_stiffness = stiffness;
            app.state.apply_scroll_controllers();
            app.commit_config_change("scroll spring stiffness changed");
            Task::none()
        }
        SettingsMsg::SelectionMenuToggled(enabled) => {
            app.state.config.selection_menu.enabled = enabled;
            app.commit_config_change("selection menu toggled");
            Task::none()
        }
        SettingsMsg::CustomAction(action_msg) => {
            match action_msg {
                CustomActionEditorMsg::OpenAdd => {
                    app.state.action_editor = Some(CustomActionEditorState {
                        editing_index: None,
                        name: String::new(),
                        command: String::new(),
                        popup: true,
                        toast: false,
                        stream: false,
                    });
                }
                CustomActionEditorMsg::OpenEdit(idx) => {
                    if let Some(action) = app.state.config.selection_menu.custom_actions.get(idx) {
                        app.state.action_editor = Some(CustomActionEditorState {
                            editing_index: Some(idx),
                            name: action.name.clone(),
                            command: action.command.clone(),
                            popup: action.popup,
                            toast: action.toast,
                            stream: action.stream,
                        });
                    }
                }
                CustomActionEditorMsg::Cancel => {
                    app.state.action_editor = None;
                }
                CustomActionEditorMsg::NameChanged(name) => {
                    if let Some(editor) = &mut app.state.action_editor {
                        editor.name = name;
                    }
                }
                CustomActionEditorMsg::CommandChanged(command) => {
                    if let Some(editor) = &mut app.state.action_editor {
                        editor.command = command;
                    }
                }
                CustomActionEditorMsg::PopupToggled(popup) => {
                    if let Some(editor) = &mut app.state.action_editor {
                        editor.popup = popup;
                    }
                }
                CustomActionEditorMsg::ToastToggled(toast) => {
                    if let Some(editor) = &mut app.state.action_editor {
                        editor.toast = toast;
                    }
                }
                CustomActionEditorMsg::StreamToggled(stream) => {
                    if let Some(editor) = &mut app.state.action_editor {
                        editor.stream = stream;
                    }
                }
                CustomActionEditorMsg::Save => {
                    if let Some(editor) = app.state.action_editor.take() {
                        let name = editor.name.trim().to_string();
                        let command = editor.command.trim().to_string();
                        if !name.is_empty() && !command.is_empty() {
                            let action = CustomAction {
                                name,
                                command,
                                enabled: true,
                                popup: editor.popup,
                                toast: editor.toast,
                                stream: editor.stream,
                            };
                            if let Some(idx) = editor.editing_index {
                                if idx < app.state.config.selection_menu.custom_actions.len() {
                                    app.state.config.selection_menu.custom_actions[idx] = action;
                                }
                            } else {
                                app.state.config.selection_menu.custom_actions.push(action);
                            }
                            app.state.action_editor = None;
                            app.commit_config_change("settings updated");
                        }
                    }
                }
                CustomActionEditorMsg::Delete(idx) => {
                    if idx < app.state.config.selection_menu.custom_actions.len() {
                        app.state.config.selection_menu.custom_actions.remove(idx);
                        if app
                            .state
                            .action_editor
                            .as_ref()
                            .is_some_and(|editor| editor.editing_index == Some(idx))
                        {
                            app.state.action_editor = None;
                        }
                        app.commit_config_change("settings updated");
                    }
                }
                CustomActionEditorMsg::ToggleEnabled { index, enabled } => {
                    if let Some(action) = app
                        .state
                        .config
                        .selection_menu
                        .custom_actions
                        .get_mut(index)
                    {
                        action.enabled = enabled;
                        app.commit_config_change("settings updated");
                    }
                }
            }
            Task::none()
        }
        SettingsMsg::TrashEnabledChanged(enabled) => {
            app.state.config.trash.enabled = enabled;
            app.commit_config_change("settings updated");
            Task::none()
        }
        SettingsMsg::TrashConfirmOnDeleteChanged(confirm) => {
            app.state.config.trash.confirm_on_delete = confirm;
            app.commit_config_change("settings updated");
            Task::none()
        }
        SettingsMsg::TrashUndoTimeoutChanged(timeout) => {
            app.state.config.trash.undo_timeout_seconds = timeout;
            app.commit_config_change("settings updated");
            Task::none()
        }
        SettingsMsg::KeybindingTrashFileChanged(shortcut) => {
            app.state.config.keybindings.trash_file = shortcut;
            app.commit_config_change("settings updated");
            Task::none()
        }
        SettingsMsg::KeybindingUndoTrashChanged(shortcut) => {
            app.state.config.keybindings.undo_trash = shortcut;
            app.commit_config_change("settings updated");
            Task::none()
        }
        SettingsMsg::ResetToDefaults => {
            let default_config = crate::core::config::AppConfig::default();
            app.state.config.selection_menu = default_config.selection_menu.clone();
            app.state.config.trash = default_config.trash.clone();
            app.state.config.keybindings = default_config.keybindings.clone();
            let old_size = app.state.font_size;
            app.state.font_size = default_config.ui.font_size;
            app.state.config.ui.font_size = default_config.ui.font_size;
            app.state.config.ui.font_family = default_config.ui.font_family.clone();
            app.state.config.ui.font_family_mono = default_config.ui.font_family_mono.clone();
            app.state.config.ui.epub_font_family = default_config.ui.epub_font_family.clone();
            app.state.font_combos.reset();
            app.state.config.ui.epub_override_book_font = default_config.ui.epub_override_book_font;
            let epub_task = if matches!(app.content(), Some(crate::core::PreviewData::Epub { .. }))
            {
                crate::features::epub::update::handle_reading_mode_changed(
                    app,
                    default_config.ui.epub_reading_mode,
                )
            } else {
                app.state.config.ui.epub_reading_mode = default_config.ui.epub_reading_mode;
                if !app.state.file_name.is_empty()
                    && let Some(pos) = app.state.read_positions.get(&app.state.file_name)
                {
                    app.state.read_positions.insert(
                        app.state.file_name.clone(),
                        crate::core::ReadPosition {
                            reading_mode: Some(default_config.ui.epub_reading_mode),
                            ..pos
                        },
                    );
                    app.state.read_positions_dirty = true;
                }
                Task::none()
            };
            app.state.config.ui.ruby_display_mode = default_config.ui.ruby_display_mode;
            app.state.config.ui.markdown_line_break_mode =
                default_config.ui.markdown_line_break_mode;
            let comic_task =
                if matches!(app.content(), Some(crate::core::PreviewData::Comic { .. })) {
                    crate::features::comic::update::handle_reading_mode_changed(
                        app,
                        default_config.ui.comic_reading_mode,
                    )
                } else {
                    app.state.config.ui.comic_reading_mode = default_config.ui.comic_reading_mode;
                    Task::none()
                };
            app.state.config.ui.max_text_width = default_config.ui.max_text_width;
            app.state.window_default_size = iced::Size::new(
                default_config.ui.default_width as f32,
                default_config.ui.default_height as f32,
            );
            app.state.window_min_size = iced::Size::new(
                default_config.ui.min_width as f32,
                default_config.ui.min_height as f32,
            );
            app.state.config.ui.mermaid_renderer = default_config.ui.mermaid_renderer;
            app.state.prefer_mermaid_cli = default_config.ui.mermaid_renderer
                == crate::core::config::MermaidRenderer::MermaidCli;
            app.state.config.ui.word_wrap = default_config.ui.word_wrap;
            app.state.config.ui.json_tree_view = default_config.ui.json_tree_view;
            app.state.config.ui.remember_window_size = default_config.ui.remember_window_size;
            let custom_title_bar_changed =
                app.state.config.ui.custom_title_bar != default_config.ui.custom_title_bar;
            app.state.config.ui.custom_title_bar = default_config.ui.custom_title_bar;
            app.state.config.cache = default_config.cache.clone();
            app.state.apply_scroll_config(&default_config.scroll);
            app.state.cache.set_max_bytes(
                default_config
                    .cache
                    .max_memory_mb
                    .saturating_mul(1024 * 1024),
            );

            app.state.config.ui.theme = default_config.ui.theme.clone();
            app.state.theme_light = ConfigManager::resolve_theme(&default_config.ui.theme_light);
            app.state.theme_dark = ConfigManager::resolve_theme(&default_config.ui.theme_dark);
            app.state.app_theme = app.state.resolve_app_theme();

            let win_w = if app.state.current_window_size.width > 0.0 {
                app.state.current_window_size.width
            } else if app.state.window_width > 0.0 {
                app.state.window_width
            } else {
                1024.0
            };
            let theme = app.state.app_theme;
            let word_wrap = app.state.config.ui.word_wrap;
            let target_size = default_config.ui.font_size;
            app.state.for_each_text_state_mut(|st| {
                crate::features::text::rescale_text_geometry(
                    st,
                    old_size,
                    target_size,
                    word_wrap,
                    win_w,
                    theme,
                );
            });
            crate::features::sheet::update::rescale_spreadsheet_geometry(
                &mut app.state.spreadsheet,
                old_size,
                default_config.ui.font_size,
            );
            if let Some(crate::core::PreviewData::Markdown { blocks, .. }) =
                app.current_content.as_deref()
            {
                let content_width = app.state.markdown_content_width();
                crate::features::markdown::recompute_markdown_layout(
                    &mut app.state.markdown,
                    blocks,
                    app.state.font_size,
                    content_width,
                    default_config.ui.markdown_line_break_mode,
                );
                crate::features::markdown::invalidate_markdown_geometry(&mut app.state.markdown);
            }

            let _ = app.save_config(&default_config);
            app.sync_global_menu_context();
            app.sync_global_menu_view_states();
            let decoration_task = if custom_title_bar_changed {
                let tasks: Vec<Task<Message>> = [app.window_id, app.settings_window_id]
                    .into_iter()
                    .flatten()
                    .map(iced::window::toggle_decorations)
                    .collect();
                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            } else {
                Task::none()
            };
            Task::batch([epub_task, comic_task, decoration_task])
        }
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
