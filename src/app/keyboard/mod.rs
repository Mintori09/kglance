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
use keymap::{KeyChord, KeyPattern, ModifierSet};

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

        let chord = KeyChord::from_iced(&key, modifiers);

        // When trash confirmation modal is active, trap all keyboard input strictly to Enter/Escape
        if self.state.show_trash_confirm_dialog {
            return match chord.map(|c| c.key) {
                Some(KeyPattern::Named(Named::Enter)) => {
                    self.update(crate::app::messages::TrashMsg::ConfirmTrashCurrent.into())
                }
                Some(KeyPattern::Named(Named::Escape)) => {
                    self.update(crate::app::messages::TrashMsg::CancelTrashDialog.into())
                }
                _ => Task::none(),
            };
        }

        if matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Copy)))
            && let Some(task) = self.handle_ctrl_copy()
        {
            return task;
        }

        if self.ctrl_held || modifiers.control() || modifiers.command() {
            if let Some(chord) = chord
                && let Some(task) = self.handle_file_navigation(chord)
            {
                return task;
            }
            if let Some(task) = self.handle_ctrl_shortcuts(&key, modifiers) {
                return task;
            }
            return Task::none();
        }

        if chord == Some(KeyChord::alt(KeyPattern::Char('z')))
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

        if matches!(self.current_content, Some(PreviewData::Spreadsheet { .. }))
            && let Some(task) = self.handle_spreadsheet_key(chord)
        {
            return task;
        }

        if matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Tab))) {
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

        if let Some(chord) = chord
            && let Some(task) = self.handle_typst_shortcut(chord)
        {
            return task;
        }

        if matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Delete)))
            && self
                .state
                .config
                .keybindings
                .trash_file
                .eq_ignore_ascii_case("delete")
        {
            return self.update(crate::app::messages::TrashMsg::RequestTrashCurrent.into());
        }

        if matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Enter))) {
            if matches!(self.current_content, Some(PreviewData::Pdf { .. }))
                && self.state.pdf.search.is_visible
            {
                let msg = if self.shift_held || modifiers.shift() {
                    crate::app::messages::PdfMsg::SearchPrev
                } else {
                    crate::app::messages::PdfMsg::SearchNext
                };
                return self.update(msg.into());
            }
            return self.handle_open_clicked();
        }

        // Search-aware Space/Escape: Space types, Escape closes search
        if self.is_search_active() {
            match chord.map(|c| c.key) {
                Some(KeyPattern::Named(Named::Space)) => return Task::none(),
                Some(KeyPattern::Named(Named::Escape)) => return self.handle_search_close(),
                _ => {}
            }
        }

        if matches!(self.state.view_mode, crate::core::ViewMode::Settings) {
            if matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Escape))) {
                return self
                    .update(crate::app::messages::NavigationMsg::ToggleSettingsClicked.into());
            }
            return Task::none();
        }

        if self.state.lightbox.is_some()
            && let Some(chord) = chord
        {
            let show_info = self
                .state
                .lightbox
                .as_ref()
                .is_some_and(|lb| lb.image_state.show_info);
            if let Some(task) = self.handle_lightbox_chord(
                chord,
                show_info,
                crate::app::messages::LightboxMsg::Close.into(),
                crate::app::messages::LightboxMsg::Next.into(),
                crate::app::messages::LightboxMsg::Prev.into(),
            ) {
                return task;
            }
        }

        if self.state.epub.lightbox.is_some()
            && let Some(chord) = chord
        {
            let show_info = self
                .state
                .epub
                .lightbox
                .as_ref()
                .is_some_and(|lb| lb.image_state.show_info);
            if let Some(task) = self.handle_lightbox_chord(
                chord,
                show_info,
                crate::app::messages::EpubMsg::CloseImageLightbox.into(),
                crate::app::messages::EpubMsg::NextLightboxImage.into(),
                crate::app::messages::EpubMsg::PrevLightboxImage.into(),
            ) {
                return task;
            }
        }

        if self.state.image.show_info
            && matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Escape)))
        {
            return self.update(crate::app::messages::ImageMsg::CloseInfo.into());
        }

        if self.state.selection_menu.is_visible()
            && matches!(chord.map(|c| c.key), Some(KeyPattern::Named(Named::Escape)))
        {
            return self.update(crate::app::messages::SelectionMenuMsg::Dismiss.into());
        }

        if (self.state.markdown.video_lightbox.is_some()
            || self.state.epub.markdown_state.video_lightbox.is_some())
            && let Some(chord) = chord
            && let Some(task) = self.handle_video_lightbox_key(chord)
        {
            return task;
        }

        if let Some(task) = self.handle_close_shortcuts(&key) {
            return task;
        }

        if let Some(task) = self.handle_vim_search_open(&key) {
            return task;
        }

        if let Some(chord) = chord {
            if matches!(self.current_content, Some(PreviewData::Image { .. }))
                && let Some(task) = self.handle_image_key(chord)
            {
                return task;
            }
            if matches!(self.current_content, Some(PreviewData::Model3d { .. }))
                && let Some(task) = self.handle_model3d_key(chord)
            {
                return task;
            }
            if matches!(self.current_content, Some(PreviewData::Audio { .. }))
                && let Some(task) = self.handle_audio_key(chord)
            {
                return task;
            }
            if self.state.media.has_video
                && let Some(task) = self.handle_video_key(chord)
            {
                return task;
            }
        }

        Task::none()
    }

    fn handle_spreadsheet_key(&mut self, chord: Option<KeyChord>) -> Option<Task<Message>> {
        let chord = chord?;
        if chord == KeyChord::alt(KeyPattern::Named(Named::PageDown)) {
            return Some(self.update(crate::app::messages::SpreadsheetMsg::NextSheetTab.into()));
        }
        if chord == KeyChord::alt(KeyPattern::Named(Named::PageUp)) {
            return Some(self.update(crate::app::messages::SpreadsheetMsg::PrevSheetTab.into()));
        }

        if self.ctrl_held
            || chord.modifiers.ctrl
            || chord.modifiers.alt
            || self.state.spreadsheet.search_visible
        {
            return None;
        }

        use crate::features::sheet::navigation::NavDirection;
        let nav_dir = match chord.key {
            KeyPattern::Named(Named::ArrowUp) => NavDirection::Up,
            KeyPattern::Named(Named::ArrowDown) => NavDirection::Down,
            KeyPattern::Named(Named::ArrowLeft) => NavDirection::Left,
            KeyPattern::Named(Named::ArrowRight) => NavDirection::Right,
            KeyPattern::Named(Named::Home) => NavDirection::Home,
            KeyPattern::Named(Named::End) => NavDirection::End,
            KeyPattern::Named(Named::PageUp) => NavDirection::PageUp,
            KeyPattern::Named(Named::PageDown) => NavDirection::PageDown,
            KeyPattern::Named(Named::Tab) => {
                if self.shift_held || chord.modifiers.shift {
                    NavDirection::Left
                } else {
                    NavDirection::Right
                }
            }
            KeyPattern::Named(Named::Enter) => {
                if self.shift_held || chord.modifiers.shift {
                    NavDirection::Up
                } else {
                    NavDirection::Down
                }
            }
            _ => return None,
        };

        if crate::features::sheet::navigation::navigate_grid(
            &mut self.state.spreadsheet,
            nav_dir,
            self.shift_held || chord.modifiers.shift,
        )
        .is_some()
        {
            Some(crate::features::sheet::update::sync_scroll_all(
                self.state.spreadsheet.scroll_x,
                self.state.spreadsheet.scroll_y,
            ))
        } else {
            Some(Task::none())
        }
    }

    fn handle_lightbox_chord(
        &mut self,
        chord: KeyChord,
        show_info: bool,
        close_msg: Message,
        next_msg: Message,
        prev_msg: Message,
    ) -> Option<Task<Message>> {
        if chord.modifiers != ModifierSet::NONE {
            return None;
        }
        let msg: Message = match chord.key {
            KeyPattern::Named(Named::Escape) => {
                if show_info {
                    crate::app::messages::ImageMsg::CloseInfo.into()
                } else {
                    close_msg
                }
            }
            KeyPattern::Named(Named::ArrowRight) | KeyPattern::Char('l') => next_msg,
            KeyPattern::Named(Named::ArrowLeft) | KeyPattern::Char('h') => prev_msg,
            KeyPattern::Char('r') => crate::app::messages::ImageMsg::RotateRight.into(),
            KeyPattern::Char('=' | 'f') => crate::app::messages::ImageMsg::FitToWindow.into(),
            KeyPattern::Char('i') => crate::app::messages::ImageMsg::ToggleInfo.into(),
            _ => return None,
        };
        Some(self.update(msg))
    }

    fn handle_video_lightbox_key(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if chord.modifiers != ModifierSet::NONE {
            return None;
        }
        let msg: Message = match chord.key {
            KeyPattern::Named(Named::Escape) => {
                crate::app::messages::InlineMediaMsg::CloseVideoLightbox.into()
            }
            KeyPattern::Named(Named::Space) | KeyPattern::Char('p') => {
                crate::app::messages::MediaMsg::PlayPauseClicked.into()
            }
            KeyPattern::Named(Named::ArrowLeft) => {
                crate::app::messages::MediaMsg::SeekRelativeClicked(-10.0).into()
            }
            KeyPattern::Named(Named::ArrowRight) => {
                crate::app::messages::MediaMsg::SeekRelativeClicked(10.0).into()
            }
            KeyPattern::Char('m') => crate::app::messages::MediaMsg::ToggleMuteClicked.into(),
            _ => return None,
        };
        Some(self.update(msg))
    }

    fn handle_image_key(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if chord.modifiers.ctrl || chord.modifiers.alt {
            return None;
        }
        let shift = chord.modifiers.shift || self.shift_held;
        let msg = match chord.key {
            KeyPattern::Char('r') if shift => crate::app::messages::ImageMsg::RotateLeft,
            KeyPattern::Char('r') => crate::app::messages::ImageMsg::RotateRight,
            _ if shift => return None,
            KeyPattern::Char('=' | 'f') => crate::app::messages::ImageMsg::FitToWindow,
            KeyPattern::Char('1') => crate::app::messages::ImageMsg::DoubleClick,
            KeyPattern::Char('i') => crate::app::messages::ImageMsg::ToggleInfo,
            KeyPattern::Char('h') => crate::app::messages::ImageMsg::FlipHorizontal,
            KeyPattern::Char('v') => crate::app::messages::ImageMsg::FlipVertical,
            _ => return None,
        };
        Some(self.update(msg.into()))
    }

    fn handle_model3d_key(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if chord.modifiers != ModifierSet::NONE {
            return None;
        }
        let msg = match chord.key {
            KeyPattern::Char('r') => crate::app::messages::Model3dMsg::ResetCamera,
            KeyPattern::Char('s') => crate::app::messages::Model3dMsg::ToggleShading,
            KeyPattern::Char('g') => crate::app::messages::Model3dMsg::ToggleGrid,
            KeyPattern::Named(Named::Space) => crate::app::messages::Model3dMsg::ToggleAutoRotate,
            _ => return None,
        };
        Some(self.update(msg.into()))
    }

    fn handle_audio_key(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if chord.modifiers != ModifierSet::NONE {
            return None;
        }
        let msg = match chord.key {
            KeyPattern::Char('p' | 'k') => crate::app::messages::AudioMsg::PlayPauseClicked,
            KeyPattern::Char('m') => crate::app::messages::AudioMsg::ToggleMuteClicked,
            KeyPattern::Named(Named::ArrowUp) => {
                let next_vol = (self.state.audio.volume + 0.05).min(1.0);
                crate::app::messages::AudioMsg::VolumeChanged(next_vol)
            }
            KeyPattern::Named(Named::ArrowDown) => {
                let next_vol = (self.state.audio.volume - 0.05).max(0.0);
                crate::app::messages::AudioMsg::VolumeChanged(next_vol)
            }
            KeyPattern::Char(c) if c.is_ascii_digit() => {
                let digit = c.to_digit(10)?;
                crate::app::messages::AudioMsg::SeekClicked(digit as f32 / 10.0)
            }
            _ => return None,
        };
        Some(self.update(msg.into()))
    }

    fn handle_video_key(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if chord.modifiers != ModifierSet::NONE {
            return None;
        }
        let msg = match chord.key {
            KeyPattern::Char('p' | 'k') => crate::app::messages::MediaMsg::PlayPauseClicked,
            KeyPattern::Char('j') => crate::app::messages::MediaMsg::SeekRelativeClicked(-10.0),
            KeyPattern::Char('l') => crate::app::messages::MediaMsg::SeekRelativeClicked(10.0),
            KeyPattern::Char('m') => crate::app::messages::MediaMsg::ToggleMuteClicked,
            KeyPattern::Named(Named::ArrowUp) => {
                let next_vol = (self.state.media.volume + 0.05).min(1.0);
                crate::app::messages::MediaMsg::VolumeChanged(next_vol)
            }
            KeyPattern::Named(Named::ArrowDown) => {
                let next_vol = (self.state.media.volume - 0.05).max(0.0);
                crate::app::messages::MediaMsg::VolumeChanged(next_vol)
            }
            KeyPattern::Char('c' | 'v') => crate::app::messages::MediaMsg::CycleSubtitleTrack,
            KeyPattern::Char(c) if c.is_ascii_digit() => {
                let digit = c.to_digit(10)?;
                crate::app::messages::MediaMsg::SeekClicked(digit as f32 / 10.0)
            }
            _ => return None,
        };
        Some(self.update(msg.into()))
    }

    fn handle_typst_shortcut(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if chord.modifiers != ModifierSet::NONE
            || !matches!(self.current_content, Some(PreviewData::Typst { .. }))
        {
            return None;
        }
        match chord.key {
            KeyPattern::Char('s') => {
                Some(self.update(crate::app::messages::TypstMsg::ToggleSource.into()))
            }
            _ => None,
        }
    }

    pub(super) fn handle_file_navigation(&mut self, chord: KeyChord) -> Option<Task<Message>> {
        if !self.ctrl_held && !chord.modifiers.ctrl {
            return None;
        }

        let ctrl_shift = self.shift_held || chord.modifiers.shift;

        let msg = match chord.key {
            KeyPattern::Named(Named::ArrowRight) if ctrl_shift => {
                crate::app::messages::NavigationMsg::NextFileClicked
            }
            KeyPattern::Named(Named::PageDown) if !ctrl_shift => {
                crate::app::messages::NavigationMsg::NextFileClicked
            }
            KeyPattern::Named(Named::ArrowLeft) if ctrl_shift => {
                crate::app::messages::NavigationMsg::PrevFileClicked
            }
            KeyPattern::Named(Named::PageUp) if !ctrl_shift => {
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
