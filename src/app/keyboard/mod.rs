pub(super) mod comic;
pub(super) mod ctrl;
pub(super) mod folder;
pub(super) mod grid;
pub(super) mod keymap;
pub(super) mod scroll;
pub(super) mod search;

use iced::Task;
use iced::keyboard::key::Named;

use super::Message;
use crate::core::PreviewData;

impl super::KglanceApp {
    pub(super) fn is_epub_content(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Epub { .. }))
            || self.state.file_name.to_lowercase().ends_with(".epub")
            || self.state.file_type_text.contains("EPUB")
    }

    pub(super) fn has_resizable_page_width(&self) -> bool {
        matches!(
            self.current_content,
            Some(
                PreviewData::Markdown { .. }
                    | PreviewData::Epub { .. }
                    | PreviewData::Notebook { .. }
            )
        ) || self.is_epub_content()
    }

    pub fn handle_key_released(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        let mut hold = keymap::HoldState {
            ctrl: self.ctrl_held,
            shift: self.shift_held,
            ..Default::default()
        };
        hold.on_key_released(&key, modifiers);
        self.ctrl_held = hold.ctrl;
        self.shift_held = hold.shift;
        Task::none()
    }

    pub fn handle_key_pressed(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        let mut hold = keymap::HoldState {
            ctrl: self.ctrl_held,
            shift: self.shift_held,
            ..Default::default()
        };
        hold.on_key_pressed(&key, modifiers);
        self.ctrl_held = hold.ctrl;
        self.shift_held = hold.shift;

        let _chord = keymap::KeyChord::from_iced(&key, modifiers);

        // When trash confirmation modal is active, trap all keyboard input strictly to Enter/Escape
        if self.state.show_trash_confirm_dialog {
            match key {
                iced::keyboard::Key::Named(Named::Enter) => {
                    return self.update(crate::app::messages::TrashMsg::ConfirmTrashCurrent.into());
                }
                iced::keyboard::Key::Named(Named::Escape) => {
                    return self.update(crate::app::messages::TrashMsg::CancelTrashDialog.into());
                }
                _ => return Task::none(),
            }
        }

        if matches!(key, iced::keyboard::Key::Named(Named::Copy))
            && let Some(task) = self.handle_ctrl_copy()
        {
            return task;
        }

        if self.ctrl_held || modifiers.control() || modifiers.command() {
            if let Some(task) = self.handle_file_navigation(&key) {
                return task;
            }
            if let Some(task) = self.handle_ctrl_shortcuts(&key, modifiers) {
                return task;
            }
            return Task::none();
        }

        if modifiers.alt()
            && matches!(&key, iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("z"))
            && let Some(task) = crate::features::text::update::handle_toggle_word_wrap(self)
        {
            return task;
        }

        if let Some(task) = self.handle_folder_navigation(&key) {
            return task;
        }

        if let Some(task) = self.handle_font_shortcuts(&key, modifiers) {
            return task;
        }

        if matches!(self.current_content, Some(PreviewData::Spreadsheet { .. })) {
            if modifiers.alt() {
                match key {
                    iced::keyboard::Key::Named(Named::PageDown) => {
                        return self
                            .update(crate::app::messages::SpreadsheetMsg::NextSheetTab.into());
                    }
                    iced::keyboard::Key::Named(Named::PageUp) => {
                        return self
                            .update(crate::app::messages::SpreadsheetMsg::PrevSheetTab.into());
                    }
                    _ => {}
                }
            }

            if !self.ctrl_held
                && !modifiers.control()
                && !modifiers.command()
                && !self.state.spreadsheet.search_visible
            {
                let nav_dir = match &key {
                    iced::keyboard::Key::Named(Named::ArrowUp) => {
                        Some(crate::features::sheet::navigation::NavDirection::Up)
                    }
                    iced::keyboard::Key::Named(Named::ArrowDown) => {
                        Some(crate::features::sheet::navigation::NavDirection::Down)
                    }
                    iced::keyboard::Key::Named(Named::ArrowLeft) => {
                        Some(crate::features::sheet::navigation::NavDirection::Left)
                    }
                    iced::keyboard::Key::Named(Named::ArrowRight) => {
                        Some(crate::features::sheet::navigation::NavDirection::Right)
                    }
                    iced::keyboard::Key::Named(Named::Home) => {
                        Some(crate::features::sheet::navigation::NavDirection::Home)
                    }
                    iced::keyboard::Key::Named(Named::End) => {
                        Some(crate::features::sheet::navigation::NavDirection::End)
                    }
                    iced::keyboard::Key::Named(Named::PageUp) => {
                        Some(crate::features::sheet::navigation::NavDirection::PageUp)
                    }
                    iced::keyboard::Key::Named(Named::PageDown) => {
                        Some(crate::features::sheet::navigation::NavDirection::PageDown)
                    }
                    iced::keyboard::Key::Named(Named::Tab) => {
                        if self.shift_held {
                            Some(crate::features::sheet::navigation::NavDirection::Left)
                        } else {
                            Some(crate::features::sheet::navigation::NavDirection::Right)
                        }
                    }
                    iced::keyboard::Key::Named(Named::Enter) => {
                        if self.shift_held {
                            Some(crate::features::sheet::navigation::NavDirection::Up)
                        } else {
                            Some(crate::features::sheet::navigation::NavDirection::Down)
                        }
                    }
                    _ => None,
                };

                if let Some(dir) = nav_dir {
                    if crate::features::sheet::navigation::navigate_grid(
                        &mut self.state.spreadsheet,
                        dir,
                        self.shift_held,
                    )
                    .is_some()
                    {
                        return crate::features::sheet::update::sync_scroll_all(
                            self.state.spreadsheet.scroll_x,
                            self.state.spreadsheet.scroll_y,
                        );
                    }
                    return Task::none();
                }
            }
        }

        if matches!(key, iced::keyboard::Key::Named(Named::Tab)) {
            self.stop_active_scroll_animations();
            return self.update(crate::app::messages::NavigationMsg::ToggleViewMode.into());
        }

        if let Some(task) = self.handle_type_to_search(&key, modifiers) {
            return task;
        }

        if let Some(task) = self.handle_view_mode_navigation(&key) {
            return task;
        }

        if let Some(task) = self.handle_json_tree_navigation(&key, modifiers) {
            return task;
        }

        if let Some(task) = self.handle_comic_navigation(&key, modifiers) {
            return task;
        }

        if let Some(task) = self.handle_scroll_shortcuts(&key, modifiers) {
            return task;
        }

        if let Some(task) = self.handle_typst_shortcut(&key) {
            return task;
        }

        if matches!(key, iced::keyboard::Key::Named(Named::Delete)) {
            let matches_shortcut = self
                .state
                .config
                .keybindings
                .trash_file
                .eq_ignore_ascii_case("delete");
            if matches_shortcut {
                return self.update(crate::app::messages::TrashMsg::RequestTrashCurrent.into());
            }
        }

        if matches!(key, iced::keyboard::Key::Named(Named::Enter)) {
            if matches!(self.current_content, Some(PreviewData::Pdf { .. }))
                && self.state.pdf.search.is_visible
            {
                if self.shift_held || modifiers.shift() {
                    return self.update(crate::app::messages::PdfMsg::SearchPrev.into());
                } else {
                    return self.update(crate::app::messages::PdfMsg::SearchNext.into());
                }
            }
            return self.handle_open_clicked();
        }

        // Search-aware Space/Escape: Space types, Escape closes search
        if self.is_search_active() {
            match &key {
                iced::keyboard::Key::Named(Named::Space) => return Task::none(),
                iced::keyboard::Key::Character(c) if c == " " => return Task::none(),
                iced::keyboard::Key::Named(Named::Escape) => {
                    return self.handle_search_close();
                }
                _ => {}
            }
        }

        if matches!(self.state.view_mode, crate::core::ViewMode::Settings) {
            if matches!(key, iced::keyboard::Key::Named(Named::Escape)) {
                return self
                    .update(crate::app::messages::NavigationMsg::ToggleSettingsClicked.into());
            }
            return Task::none();
        }

        if self.state.lightbox.is_some() {
            match &key {
                iced::keyboard::Key::Named(Named::Escape) => {
                    if self
                        .state
                        .lightbox
                        .as_ref()
                        .is_some_and(|lb| lb.image_state.show_info)
                    {
                        return self.update(crate::app::messages::ImageMsg::CloseInfo.into());
                    }
                    return self.update(crate::app::messages::LightboxMsg::Close.into());
                }
                iced::keyboard::Key::Named(Named::ArrowRight) => {
                    return self.update(crate::app::messages::LightboxMsg::Next.into());
                }
                iced::keyboard::Key::Named(Named::ArrowLeft) => {
                    return self.update(crate::app::messages::LightboxMsg::Prev.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("l") => {
                    return self.update(crate::app::messages::LightboxMsg::Next.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("h") => {
                    return self.update(crate::app::messages::LightboxMsg::Prev.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("r") => {
                    return self.update(crate::app::messages::ImageMsg::RotateRight.into());
                }
                iced::keyboard::Key::Character(c) if c == "=" || c.eq_ignore_ascii_case("f") => {
                    return self.update(crate::app::messages::ImageMsg::FitToWindow.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("i") => {
                    return self.update(crate::app::messages::ImageMsg::ToggleInfo.into());
                }
                _ => {}
            }
        }

        if self.state.epub.lightbox.is_some() {
            match &key {
                iced::keyboard::Key::Named(Named::Escape) => {
                    if self
                        .state
                        .epub
                        .lightbox
                        .as_ref()
                        .is_some_and(|lb| lb.image_state.show_info)
                    {
                        return self.update(crate::app::messages::ImageMsg::CloseInfo.into());
                    }
                    return self.update(crate::app::messages::EpubMsg::CloseImageLightbox.into());
                }
                iced::keyboard::Key::Named(Named::ArrowRight) => {
                    return self.update(crate::app::messages::EpubMsg::NextLightboxImage.into());
                }
                iced::keyboard::Key::Named(Named::ArrowLeft) => {
                    return self.update(crate::app::messages::EpubMsg::PrevLightboxImage.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("l") => {
                    return self.update(crate::app::messages::EpubMsg::NextLightboxImage.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("h") => {
                    return self.update(crate::app::messages::EpubMsg::PrevLightboxImage.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("r") => {
                    return self.update(crate::app::messages::ImageMsg::RotateRight.into());
                }
                iced::keyboard::Key::Character(c) if c == "=" || c.eq_ignore_ascii_case("f") => {
                    return self.update(crate::app::messages::ImageMsg::FitToWindow.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("i") => {
                    return self.update(crate::app::messages::ImageMsg::ToggleInfo.into());
                }
                _ => {}
            }
        }

        if self.state.image.show_info && matches!(key, iced::keyboard::Key::Named(Named::Escape)) {
            return self.update(crate::app::messages::ImageMsg::CloseInfo.into());
        }

        if self.state.selection_menu.is_visible()
            && matches!(key, iced::keyboard::Key::Named(Named::Escape))
        {
            return self.update(crate::app::messages::SelectionMenuMsg::Dismiss.into());
        }

        if self.state.markdown.video_lightbox.is_some()
            || self.state.epub.markdown_state.video_lightbox.is_some()
        {
            match &key {
                iced::keyboard::Key::Named(Named::Escape) => {
                    return self
                        .update(crate::app::messages::InlineMediaMsg::CloseVideoLightbox.into());
                }
                iced::keyboard::Key::Named(Named::Space) => {
                    return self.update(crate::app::messages::MediaMsg::PlayPauseClicked.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("p") => {
                    return self.update(crate::app::messages::MediaMsg::PlayPauseClicked.into());
                }
                iced::keyboard::Key::Named(Named::ArrowLeft) => {
                    return self
                        .update(crate::app::messages::MediaMsg::SeekRelativeClicked(-10.0).into());
                }
                iced::keyboard::Key::Named(Named::ArrowRight) => {
                    return self
                        .update(crate::app::messages::MediaMsg::SeekRelativeClicked(10.0).into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("m") => {
                    return self.update(crate::app::messages::MediaMsg::ToggleMuteClicked.into());
                }
                _ => {}
            }
        }

        if let Some(task) = self.handle_close_shortcuts(&key) {
            return task;
        }

        if let Some(task) = self.handle_vim_search_open(&key) {
            return task;
        }

        if matches!(self.current_content, Some(PreviewData::Image { .. })) {
            match &key {
                iced::keyboard::Key::Character(c) if c == "=" || c.eq_ignore_ascii_case("f") => {
                    return self.update(crate::app::messages::ImageMsg::FitToWindow.into());
                }
                iced::keyboard::Key::Character(c) if c == "1" => {
                    return self.update(crate::app::messages::ImageMsg::DoubleClick.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("i") => {
                    return self.update(crate::app::messages::ImageMsg::ToggleInfo.into());
                }
                iced::keyboard::Key::Character(c)
                    if c == "r" && !self.shift_held && !modifiers.shift() =>
                {
                    return self.update(crate::app::messages::ImageMsg::RotateRight.into());
                }
                iced::keyboard::Key::Character(c)
                    if c == "R" || (c == "r" && (self.shift_held || modifiers.shift())) =>
                {
                    return self.update(crate::app::messages::ImageMsg::RotateLeft.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("h") => {
                    return self.update(crate::app::messages::ImageMsg::FlipHorizontal.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("v") => {
                    return self.update(crate::app::messages::ImageMsg::FlipVertical.into());
                }
                _ => {}
            }
        }

        if matches!(self.current_content, Some(PreviewData::Model3d { .. })) {
            match &key {
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("r") => {
                    return self.update(crate::app::messages::Model3dMsg::ResetCamera.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("s") => {
                    return self.update(crate::app::messages::Model3dMsg::ToggleShading.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("g") => {
                    return self.update(crate::app::messages::Model3dMsg::ToggleGrid.into());
                }
                iced::keyboard::Key::Named(Named::Space) => {
                    return self.update(crate::app::messages::Model3dMsg::ToggleAutoRotate.into());
                }
                _ => {}
            }
        }

        if matches!(self.current_content, Some(PreviewData::Audio { .. })) {
            match &key {
                iced::keyboard::Key::Character(c)
                    if c.eq_ignore_ascii_case("p") || c.eq_ignore_ascii_case("k") =>
                {
                    return self.update(crate::app::messages::AudioMsg::PlayPauseClicked.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("m") => {
                    return self.update(crate::app::messages::AudioMsg::ToggleMuteClicked.into());
                }
                iced::keyboard::Key::Named(Named::ArrowUp) => {
                    let next_vol = (self.state.audio.volume + 0.05).min(1.0);
                    return self
                        .update(crate::app::messages::AudioMsg::VolumeChanged(next_vol).into());
                }
                iced::keyboard::Key::Named(Named::ArrowDown) => {
                    let next_vol = (self.state.audio.volume - 0.05).max(0.0);
                    return self
                        .update(crate::app::messages::AudioMsg::VolumeChanged(next_vol).into());
                }
                iced::keyboard::Key::Character(c)
                    if c.len() == 1 && c.chars().all(|ch| ch.is_ascii_digit()) =>
                {
                    if let Some(digit) = c.chars().next().and_then(|ch| ch.to_digit(10)) {
                        let ratio = digit as f32 / 10.0;
                        return self
                            .update(crate::app::messages::AudioMsg::SeekClicked(ratio).into());
                    }
                }
                _ => {}
            }
        }

        if self.state.media.has_video {
            match &key {
                iced::keyboard::Key::Character(c)
                    if c.eq_ignore_ascii_case("p") || c.eq_ignore_ascii_case("k") =>
                {
                    return self.update(crate::app::messages::MediaMsg::PlayPauseClicked.into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("j") => {
                    return self
                        .update(crate::app::messages::MediaMsg::SeekRelativeClicked(-10.0).into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("l") => {
                    return self
                        .update(crate::app::messages::MediaMsg::SeekRelativeClicked(10.0).into());
                }
                iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("m") => {
                    return self.update(crate::app::messages::MediaMsg::ToggleMuteClicked.into());
                }
                iced::keyboard::Key::Named(Named::ArrowUp) => {
                    let next_vol = (self.state.media.volume + 0.05).min(1.0);
                    return self
                        .update(crate::app::messages::MediaMsg::VolumeChanged(next_vol).into());
                }
                iced::keyboard::Key::Named(Named::ArrowDown) => {
                    let next_vol = (self.state.media.volume - 0.05).max(0.0);
                    return self
                        .update(crate::app::messages::MediaMsg::VolumeChanged(next_vol).into());
                }
                iced::keyboard::Key::Character(c)
                    if c.eq_ignore_ascii_case("c") || c.eq_ignore_ascii_case("v") =>
                {
                    return self.update(crate::app::messages::MediaMsg::CycleSubtitleTrack.into());
                }
                iced::keyboard::Key::Character(c)
                    if c.len() == 1 && c.chars().all(|ch| ch.is_ascii_digit()) =>
                {
                    if let Some(digit) = c.chars().next().and_then(|ch| ch.to_digit(10)) {
                        let ratio = digit as f32 / 10.0;
                        return self
                            .update(crate::app::messages::MediaMsg::SeekClicked(ratio).into());
                    }
                }
                _ => {}
            }
        }

        Task::none()
    }

    fn handle_typst_shortcut(&mut self, key: &iced::keyboard::Key) -> Option<Task<Message>> {
        if self.ctrl_held || !matches!(self.current_content, Some(PreviewData::Typst { .. })) {
            return None;
        }
        match key {
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("s") => {
                Some(self.update(crate::app::messages::TypstMsg::ToggleSource.into()))
            }
            _ => None,
        }
    }

    pub(super) fn handle_file_navigation(
        &mut self,
        key: &iced::keyboard::Key,
    ) -> Option<Task<Message>> {
        if !self.ctrl_held {
            return None;
        }

        use iced::keyboard::key::Named;
        let ctrl_shift = self.shift_held;

        let msg = match key {
            iced::keyboard::Key::Named(Named::ArrowRight) if ctrl_shift => {
                crate::app::messages::NavigationMsg::NextFileClicked
            }
            iced::keyboard::Key::Named(Named::PageDown) if !ctrl_shift => {
                crate::app::messages::NavigationMsg::NextFileClicked
            }
            iced::keyboard::Key::Named(Named::ArrowLeft) if ctrl_shift => {
                crate::app::messages::NavigationMsg::PrevFileClicked
            }
            iced::keyboard::Key::Named(Named::PageUp) if !ctrl_shift => {
                crate::app::messages::NavigationMsg::PrevFileClicked
            }
            _ => return None,
        };

        self.stop_active_scroll_animations();
        Some(self.update(msg.into()))
    }

    pub(super) fn handle_view_mode_navigation(
        &mut self,
        key: &iced::keyboard::Key,
    ) -> Option<Task<Message>> {
        if self.ctrl_held {
            return None;
        }
        match &self.state.view_mode {
            crate::core::ViewMode::Detail => match key {
                iced::keyboard::Key::Named(Named::ArrowRight) => {
                    if self.state.media.has_video {
                        self.stop_active_scroll_animations();
                        Some(crate::features::video::update::handle_seek_relative(
                            self, 5.0,
                        ))
                    } else if matches!(self.current_content, Some(PreviewData::Audio { .. })) {
                        self.stop_active_scroll_animations();
                        Some(crate::features::audio::update::handle_seek_relative(
                            self, 5.0,
                        ))
                    } else if self.is_epub_content() {
                        self.stop_active_scroll_animations();
                        if !self.state.epub.chapters.is_empty() {
                            let next_ch = (self.state.epub.active_chapter + 1)
                                .min(self.state.epub.chapters.len() - 1);
                            Some(self.update(
                                crate::app::messages::EpubMsg::ChapterClicked(next_ch).into(),
                            ))
                        } else {
                            Some(Task::none())
                        }
                    } else {
                        None
                    }
                }
                iced::keyboard::Key::Named(Named::ArrowLeft) => {
                    if self.state.media.has_video {
                        self.stop_active_scroll_animations();
                        Some(crate::features::video::update::handle_seek_relative(
                            self, -5.0,
                        ))
                    } else if matches!(self.current_content, Some(PreviewData::Audio { .. })) {
                        self.stop_active_scroll_animations();
                        Some(crate::features::audio::update::handle_seek_relative(
                            self, -5.0,
                        ))
                    } else if self.is_epub_content() {
                        self.stop_active_scroll_animations();
                        if !self.state.epub.chapters.is_empty() {
                            let prev_ch = self.state.epub.active_chapter.saturating_sub(1);
                            Some(self.update(
                                crate::app::messages::EpubMsg::ChapterClicked(prev_ch).into(),
                            ))
                        } else {
                            Some(Task::none())
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            },
            crate::core::ViewMode::Grid(_) => self.handle_grid_navigation(key),
            crate::core::ViewMode::Settings => None,
        }
    }

    pub fn handle_ctrl_changed(&mut self, held: bool) -> Task<Message> {
        self.ctrl_held = held;
        Task::none()
    }

    pub fn handle_shift_changed(&mut self, held: bool) -> Task<Message> {
        self.shift_held = held;
        Task::none()
    }

    pub fn handle_modifiers_changed(
        &mut self,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        self.ctrl_held = modifiers.control();
        self.shift_held = modifiers.shift();
        Task::none()
    }
}
