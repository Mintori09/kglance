use iced::Task;
use iced::keyboard::Key;
use iced::keyboard::key::Named;

use super::Message;
use crate::app::KglanceApp;
use crate::app::messages::ComicMsg;
use crate::core::{PreviewData, ViewMode};
use crate::features::comic::types::ComicReadingMode;

impl KglanceApp {
    pub(super) fn handle_comic_navigation(
        &mut self,
        key: &Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<Task<Message>> {
        if !matches!(self.state.view_mode, ViewMode::Detail)
            || !matches!(self.current_content, Some(PreviewData::Comic { .. }))
        {
            return None;
        }

        if modifiers.control() || self.ctrl_held {
            return None;
        }

        let is_continuous = self.state.config.ui.comic_reading_mode == ComicReadingMode::Continuous;

        match key {
            Key::Character(c) if c.eq_ignore_ascii_case("c") => {
                Some(self.update(ComicMsg::ToggleReadingMode.into()))
            }
            Key::Character(c) if c.eq_ignore_ascii_case("f") => {
                Some(self.update(ComicMsg::ToggleFitMode.into()))
            }
            Key::Named(Named::ArrowRight) => Some(self.update(ComicMsg::NextPage.into())),
            Key::Named(Named::ArrowLeft) => Some(self.update(ComicMsg::PrevPage.into())),
            Key::Named(Named::PageDown) if !is_continuous => {
                Some(self.update(ComicMsg::JumpPages(5).into()))
            }
            Key::Named(Named::PageUp) if !is_continuous => {
                Some(self.update(ComicMsg::JumpPages(-5).into()))
            }
            Key::Named(Named::Home) if !is_continuous => {
                Some(self.update(ComicMsg::GotoPage(0).into()))
            }
            Key::Named(Named::End) if !is_continuous => {
                let last = self.state.comic.total_pages.saturating_sub(1);
                Some(self.update(ComicMsg::GotoPage(last).into()))
            }
            Key::Character(c) => match c.to_ascii_lowercase().as_str() {
                "d" if !is_continuous => Some(self.update(ComicMsg::NextPage.into())),
                "l" => Some(self.update(ComicMsg::NextPage.into())),
                "a" | "h" => Some(self.update(ComicMsg::PrevPage.into())),
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::comic::types::{ComicMetadata, ComicPageInfo, ComicState};

    #[test]
    fn test_d_key_falls_through_in_continuous_mode() {
        let mut app = crate::app::test_util::test_app(None);
        let pages = vec![
            ComicPageInfo {
                entry_name: "1.jpg".to_string(),
                page_index: 0,
            },
            ComicPageInfo {
                entry_name: "2.jpg".to_string(),
                page_index: 1,
            },
        ];
        app.state.comic = ComicState::new(
            "test.cbz".to_string(),
            pages.clone(),
            ComicMetadata::default(),
            None,
        );
        app.current_content = Some(PreviewData::Comic {
            metadata: ComicMetadata::default(),
            pages,
            first_page_data: Vec::new(),
            first_page_name: "1.jpg".to_string(),
        });
        app.state.view_mode = ViewMode::Detail;

        // SinglePage: 'd' navigates
        app.state.config.ui.comic_reading_mode = ComicReadingMode::SinglePage;
        assert!(
            app.handle_comic_navigation(
                &Key::Character("d".into()),
                iced::keyboard::Modifiers::empty()
            )
            .is_some()
        );

        // Continuous: 'd' returns None so handle_scroll_shortcuts scrolls half-page down
        app.state.config.ui.comic_reading_mode = ComicReadingMode::Continuous;
        assert!(
            app.handle_comic_navigation(
                &Key::Character("d".into()),
                iced::keyboard::Modifiers::empty()
            )
            .is_none()
        );
    }
}
