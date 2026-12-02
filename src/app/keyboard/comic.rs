use iced::Task;
use iced::keyboard::Key;
use iced::keyboard::key::Named;

use super::Message;
use crate::app::KglanceApp;
use crate::app::messages::ComicMsg;
use crate::core::PreviewData;
use crate::features::comic::types::ReadingDirection;

impl KglanceApp {
    pub(super) fn handle_comic_navigation(
        &mut self,
        key: &Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<Task<Message>> {
        if !matches!(self.current_content, Some(PreviewData::Comic { .. })) {
            return None;
        }

        if modifiers.control() || self.ctrl_held {
            return None;
        }

        let is_manga = self.state.comic.reading_direction == ReadingDirection::RightToLeft;

        match key {
            Key::Named(Named::ArrowRight) => {
                if is_manga {
                    Some(self.update(ComicMsg::PrevPage.into()))
                } else {
                    Some(self.update(ComicMsg::NextPage.into()))
                }
            }
            Key::Named(Named::ArrowLeft) => {
                if is_manga {
                    Some(self.update(ComicMsg::NextPage.into()))
                } else {
                    Some(self.update(ComicMsg::PrevPage.into()))
                }
            }
            Key::Named(Named::Space) => {
                if modifiers.shift() || self.shift_held {
                    Some(self.update(ComicMsg::PrevPage.into()))
                } else {
                    Some(self.update(ComicMsg::NextPage.into()))
                }
            }
            Key::Named(Named::PageDown) => Some(self.update(ComicMsg::JumpPages(5).into())),
            Key::Named(Named::PageUp) => Some(self.update(ComicMsg::JumpPages(-5).into())),
            Key::Named(Named::Home) => Some(self.update(ComicMsg::GotoPage(0).into())),
            Key::Named(Named::End) => {
                let last = self.state.comic.total_pages.saturating_sub(1);
                Some(self.update(ComicMsg::GotoPage(last).into()))
            }
            Key::Character(c) => match c.to_ascii_lowercase().as_str() {
                "d" | "l" => {
                    if is_manga {
                        Some(self.update(ComicMsg::PrevPage.into()))
                    } else {
                        Some(self.update(ComicMsg::NextPage.into()))
                    }
                }
                "a" | "h" => {
                    if is_manga {
                        Some(self.update(ComicMsg::NextPage.into()))
                    } else {
                        Some(self.update(ComicMsg::PrevPage.into()))
                    }
                }
                "m" => Some(self.update(ComicMsg::ToggleDirection.into())),
                "f" => Some(self.update(ComicMsg::ToggleFitMode.into())),
                _ => None,
            },
            _ => None,
        }
    }
}
