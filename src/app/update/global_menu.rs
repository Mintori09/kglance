use crate::app::KglanceApp;
use crate::app::messages::{GlobalMenuMsg, Message, NavigationMsg, SettingsMsg};
use iced::Task;

fn self_is_audio(app: &KglanceApp) -> bool {
    matches!(
        app.current_content,
        Some(crate::core::PreviewData::Audio { .. })
    )
}

pub fn handle_global_menu_msg(app: &mut KglanceApp, msg: GlobalMenuMsg) -> Task<Message> {
    match msg {
        GlobalMenuMsg::ActionTriggered(action) => handle_action_triggered(app, &action),
        GlobalMenuMsg::WindowAttached => {
            app.invalidate_global_menu_sync_cache();
            Task::none()
        }
    }
}

fn handle_action_triggered(app: &mut KglanceApp, action: &str) -> Task<Message> {
    crate::log_info!("Global Menu action triggered: {action}");

    match action {
        // File actions
        "file.open" => app.handle_open_clicked(),
        "file.reveal_folder" | "file.open_dolphin" => {
            let path = app.state.file_name.clone();
            if !path.is_empty() {
                std::thread::spawn(move || {
                    let _ = crate::core::utils::reveal_in_file_manager(std::path::Path::new(&path));
                });
            }
            Task::none()
        }
        "file.close" => app.handle_close(),

        // Edit actions
        "edit.copy" | "edit.copy_selection" => app
            .handle_ctrl_copy()
            .unwrap_or_else(|| app.handle_copy_path()),
        "edit.select_all" => app.handle_ctrl_a().unwrap_or_else(Task::none),
        "edit.find" => app.handle_ctrl_f().unwrap_or_else(Task::none),

        // View actions
        "settings.open" => app.update(NavigationMsg::ToggleSettingsClicked.into()),
        "toggle.word_wrap" => {
            app.update(SettingsMsg::WordWrapChanged(!app.state.config.ui.word_wrap).into())
        }
        "toggle.smooth_scroll" => app.update(
            SettingsMsg::SmoothScrollChanged(!app.state.config.scroll.smooth_scroll_enabled).into(),
        ),
        "toggle.selection_menu" => app.update(
            SettingsMsg::SelectionMenuToggled(!app.state.config.selection_menu.enabled).into(),
        ),
        "toggle.remember_size" => app.update(
            SettingsMsg::RememberWindowSizeChanged(!app.state.config.ui.remember_window_size)
                .into(),
        ),

        // EPUB actions
        "epub.prev_chapter" => app.scroll_page(-0.85),
        "epub.next_chapter" => app.scroll_page(0.85),
        "epub.toggle_toc" => app.update(crate::app::messages::EpubMsg::SidebarToggled.into()),
        "epub.toggle_override_font" => app.update(
            SettingsMsg::EpubOverrideBookFontToggled(!app.state.config.ui.epub_override_book_font)
                .into(),
        ),
        "epub.reading_mode.continuous" => app.update(
            SettingsMsg::EpubReadingModeChanged(crate::core::config::EpubReadingMode::Continuous)
                .into(),
        ),
        "epub.reading_mode.single" => app.update(
            SettingsMsg::EpubReadingModeChanged(
                crate::core::config::EpubReadingMode::SingleChapter,
            )
            .into(),
        ),
        "epub.ruby_mode.stacked" => app.update(
            SettingsMsg::RubyDisplayModeChanged(crate::core::config::RubyDisplayMode::Stacked)
                .into(),
        ),
        "epub.ruby_mode.tooltip" => app.update(
            SettingsMsg::RubyDisplayModeChanged(crate::core::config::RubyDisplayMode::Tooltip)
                .into(),
        ),
        "epub.ruby_mode.parentheses" => app.update(
            SettingsMsg::RubyDisplayModeChanged(crate::core::config::RubyDisplayMode::Parentheses)
                .into(),
        ),
        "epub.ruby_mode.hidden" => app.update(
            SettingsMsg::RubyDisplayModeChanged(crate::core::config::RubyDisplayMode::Hidden)
                .into(),
        ),

        // JSON actions
        "json.toggle_mode" => app.update(crate::app::messages::JsonMsg::ToggleMode.into()),
        "json.toggle_format" => app.update(crate::app::messages::JsonMsg::ToggleFormat.into()),
        "json.expand_all" => app.update(crate::app::messages::JsonMsg::ExpandAll.into()),
        "json.collapse_all" => app.update(crate::app::messages::JsonMsg::CollapseAll.into()),

        // Markdown actions
        "markdown.toggle_toc" => app.update(crate::app::messages::MarkdownMsg::TocToggled.into()),
        "markdown.toggle_mermaid_cli" => {
            app.update(SettingsMsg::PreferMermaidCliChanged(!app.state.prefer_mermaid_cli).into())
        }

        // Text actions
        "text.toggle_outline" => app.update(crate::app::messages::TextMsg::ToggleOutline.into()),
        "text.goto_line" => app.update(crate::app::messages::TextMsg::GotoLineToggle.into()),

        // PDF actions
        "pdf.prev_page" => app.scroll_page(-0.85),
        "pdf.next_page" => app.scroll_page(0.85),
        "pdf.toggle_toc" => app.update(crate::app::messages::PdfMsg::SidebarToggled.into()),
        "pdf.goto_page" => app.update(crate::app::messages::PdfMsg::GotoPageOpen.into()),

        // Typst actions
        "typst.toggle_source" => app.update(crate::app::messages::TypstMsg::ToggleSource.into()),
        "typst.prev_page" => app.scroll_page(-0.85),
        "typst.next_page" => app.scroll_page(0.85),
        "typst.toggle_toc" => app.update(crate::app::messages::PdfMsg::SidebarToggled.into()),

        // Spreadsheet actions
        "sheet.prev_sheet" => app.update(crate::app::messages::SpreadsheetMsg::PrevSheetTab.into()),
        "sheet.next_sheet" => app.update(crate::app::messages::SpreadsheetMsg::NextSheetTab.into()),
        "sheet.select_all" => {
            app.update(crate::app::messages::SpreadsheetMsg::SelectAllCells.into())
        }
        "sheet.copy_selection" => {
            app.update(crate::app::messages::SpreadsheetMsg::CopySelection.into())
        }

        // Image actions
        "image.rotate_cw" => app.update(crate::app::messages::ImageMsg::RotateRight.into()),
        "image.rotate_ccw" => app.update(crate::app::messages::ImageMsg::RotateLeft.into()),
        "image.flip_h" => app.update(crate::app::messages::ImageMsg::FlipHorizontal.into()),
        "image.flip_v" => app.update(crate::app::messages::ImageMsg::FlipVertical.into()),
        "image.fit" => app.update(crate::app::messages::ImageMsg::FitToWindow.into()),
        "image.actual_size" => app.update(crate::app::messages::ImageMsg::DoubleClick.into()),
        "image.toggle_info" => app.update(crate::app::messages::ImageMsg::ToggleInfo.into()),

        // Media & Audio actions
        "media.toggle_pause" => {
            if self_is_audio(app) {
                app.update(crate::app::messages::AudioMsg::PlayPauseClicked.into())
            } else {
                app.update(crate::app::messages::MediaMsg::PlayPauseClicked.into())
            }
        }
        "media.toggle_mute" => {
            if self_is_audio(app) {
                crate::features::audio::update::handle_toggle_mute(app)
            } else {
                Task::none()
            }
        }
        "media.cycle_subtitles" => {
            app.update(crate::app::messages::MediaMsg::CycleSubtitleTrack.into())
        }
        "media.toggle_subtitles" => {
            app.update(crate::app::messages::MediaMsg::ToggleSubtitles.into())
        }
        "media.seek_forward" => {
            if self_is_audio(app) {
                app.update(crate::app::messages::AudioMsg::SeekRelativeClicked(5.0).into())
            } else {
                app.update(crate::app::messages::MediaMsg::SeekRelativeClicked(5.0).into())
            }
        }
        "media.seek_back" => {
            if self_is_audio(app) {
                app.update(crate::app::messages::AudioMsg::SeekRelativeClicked(-5.0).into())
            } else {
                app.update(crate::app::messages::MediaMsg::SeekRelativeClicked(-5.0).into())
            }
        }

        // Generic Zoom actions
        "zoom.in" => app.handle_zoom_or_font(1.0).unwrap_or_else(Task::none),
        "zoom.out" => app.handle_zoom_or_font(-1.0).unwrap_or_else(Task::none),
        "zoom.reset" => app.handle_zoom_reset().unwrap_or_else(Task::none),

        // Theme actions
        action if action.starts_with("theme.set.") => {
            let theme_setting = action["theme.set.".len()..].to_string();
            app.update(SettingsMsg::ThemeChanged(theme_setting).into())
        }

        _ => {
            crate::log_debug!("Unhandled global menu action: {action}");
            Task::none()
        }
    }
}

#[cfg(test)]
#[path = "global_menu_tests.rs"]
mod tests;
