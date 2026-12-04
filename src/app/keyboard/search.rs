use iced::Task;

use super::Message;
use crate::app::KglanceApp;
use crate::core::{PreviewData, ViewMode};

const SPREADSHEET_SEARCH_INPUT_ID: &str = "ss_search_input";
const GRID_SEARCH_INPUT_ID: &str = "grid_search_input";
const TEXT_SEARCH_INPUT_ID: &str = "txt_search_input";
const MARKDOWN_SEARCH_INPUT_ID: &str = "md_sidebar_search_input";
const JSON_SEARCH_INPUT_ID: &str = "json_search_input";
const SEARCH_TRIGGER: &str = "/";

impl KglanceApp {
    pub(super) fn handle_type_to_search(
        &mut self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<Task<Message>> {
        if self.should_start_type_to_search(key, modifiers) && self.is_grid_view() {
            return Some(self.open_grid_search(key));
        }

        None
    }

    pub(super) fn handle_vim_search_open(
        &mut self,
        key: &iced::keyboard::Key,
    ) -> Option<Task<Message>> {
        if !Self::is_search_trigger(key) {
            return None;
        }

        if self.is_text_search_available() {
            return Some(self.open_text_search());
        }

        if self.is_markdown_search_available() {
            return Some(self.open_markdown_search());
        }

        if self.is_json_search_available() {
            return Some(self.open_json_search());
        }

        if self.is_spreadsheet_search_available() {
            return Some(self.open_spreadsheet_search_without_query());
        }

        if self.is_folder_search_available() {
            return Some(self.open_folder_search());
        }

        if self.is_pdf_search_available() {
            return Some(crate::features::pdf::update::handle_search_open(self));
        }

        if self.is_grid_view() {
            return Some(self.open_grid_search_without_query());
        }

        None
    }

    pub(super) fn handle_close_shortcuts(
        &mut self,
        key: &iced::keyboard::Key,
    ) -> Option<Task<Message>> {
        if Self::is_close_shortcut(key) {
            Some(self.handle_close())
        } else {
            None
        }
    }

    pub(super) fn is_search_active(&self) -> bool {
        if self.is_grid_view() {
            return self.state.grid_search_visible;
        }

        match &self.current_content {
            Some(PreviewData::Text { .. }) => {
                self.state.text.search_visible || self.state.text.goto_line_visible
            }
            Some(PreviewData::Json { .. }) => self.state.json.search_visible,
            Some(PreviewData::Markdown { .. }) => self.state.markdown.search_visible,
            Some(PreviewData::Spreadsheet { .. }) => self.state.spreadsheet.search_visible,
            Some(PreviewData::Folder { .. }) => self.state.folder.search_visible,
            Some(PreviewData::Pdf { .. }) => {
                self.state.pdf.goto_page.is_visible || self.state.pdf.search.is_visible
            }
            _ => false,
        }
    }

    pub(super) fn handle_search_close(&mut self) -> Task<Message> {
        if self.is_grid_search_active() {
            return crate::app::update::grid::handle_grid_search_closed(self);
        }

        match &self.current_content {
            Some(PreviewData::Text { .. }) => {
                let had_search = self.state.text.search_visible;
                let had_goto = self.state.text.goto_line_visible;
                if had_search {
                    self.close_text_search();
                }
                if had_goto {
                    self.state.text.goto_line_visible = false;
                    self.state.text.goto_line_query.clear();
                }
                if had_search || had_goto {
                    let y = self.state.text.scroll_y;
                    return iced::widget::operation::scroll_to(
                        crate::features::text::CONTENT_SCROLL_ID,
                        iced::widget::operation::AbsoluteOffset { x: 0.0, y },
                    );
                }
            }
            Some(PreviewData::Json { .. }) => {
                let had_search = self.state.json.search_visible;
                self.close_json_search_or_editing();
                if had_search {
                    let y = if self.state.config.ui.json_tree_view {
                        self.state.json.scroll_y
                    } else {
                        self.state.json.raw_text.scroll_y
                    };
                    return iced::widget::operation::scroll_to(
                        "content_scroll",
                        iced::widget::operation::AbsoluteOffset { x: 0.0, y },
                    );
                }
            }
            Some(PreviewData::Markdown { .. }) if self.state.markdown.search_visible => {
                self.close_markdown_search();
                let y = self.state.markdown.scroll_y;
                return iced::widget::operation::scroll_to(
                    "content_scroll",
                    iced::widget::operation::AbsoluteOffset { x: 0.0, y },
                );
            }
            Some(PreviewData::Spreadsheet { .. }) if self.state.spreadsheet.search_visible => {
                self.close_spreadsheet_search();
            }
            Some(PreviewData::Folder { .. }) if self.state.folder.search_visible => {
                self.close_folder_search();
            }
            Some(PreviewData::Pdf { .. }) => {
                if self.state.pdf.goto_page.is_visible {
                    self.state.pdf.goto_page.close();
                }
                if self.state.pdf.search.is_visible {
                    return crate::features::pdf::update::handle_search_close(self);
                }
            }
            _ => {}
        }

        Task::none()
    }

    fn should_start_type_to_search(
        &self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> bool {
        matches!(key, iced::keyboard::Key::Character(character)
            if !modifiers.control()
                && !modifiers.alt()
                && character != SEARCH_TRIGGER)
            && (self.is_grid_view() && !self.state.grid_search_visible)
    }

    fn is_search_trigger(key: &iced::keyboard::Key) -> bool {
        matches!(
            key,
            iced::keyboard::Key::Character(character) if character == SEARCH_TRIGGER
        )
    }

    fn is_spreadsheet(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Spreadsheet { .. }))
    }

    fn is_spreadsheet_search_available(&self) -> bool {
        self.is_spreadsheet() && !self.state.spreadsheet.search_visible
    }

    fn is_grid_view(&self) -> bool {
        matches!(&self.state.view_mode, ViewMode::Grid(_))
    }

    fn is_text_search_available(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Text { .. }))
            && !self.state.text.search_visible
    }

    fn is_markdown_search_available(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Markdown { .. }))
            && !self.state.markdown.search_visible
    }

    fn is_json_search_available(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Json { .. }))
            && !self.state.json.search_visible
    }

    fn is_pdf_search_available(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Pdf { .. }))
            && !self.state.pdf.search.is_visible
    }

    fn is_grid_search_active(&self) -> bool {
        self.is_grid_view() && self.state.grid_search_visible
    }

    fn open_grid_search(&mut self, key: &iced::keyboard::Key) -> Task<Message> {
        let iced::keyboard::Key::Character(character) = key else {
            return Task::none();
        };

        self.state.grid_search_visible = true;
        let query_task =
            crate::app::update::grid::handle_grid_search_query_changed(self, character.to_string());
        let focus_task = iced::widget::operation::focus(GRID_SEARCH_INPUT_ID);
        Task::batch([query_task, focus_task])
    }

    fn open_spreadsheet_search_without_query(&mut self) -> Task<Message> {
        self.state.spreadsheet.search_visible = true;
        iced::widget::operation::focus(SPREADSHEET_SEARCH_INPUT_ID)
    }

    fn open_grid_search_without_query(&mut self) -> Task<Message> {
        self.state.grid_search_visible = true;
        iced::widget::operation::focus(GRID_SEARCH_INPUT_ID)
    }

    fn open_text_search(&mut self) -> Task<Message> {
        self.state.text.search_visible = true;
        iced::widget::operation::focus(TEXT_SEARCH_INPUT_ID)
    }

    fn open_markdown_search(&mut self) -> Task<Message> {
        self.state.markdown.toc_visible = true;
        self.state.markdown.sidebar_tab =
            crate::features::markdown::types::MarkdownSidebarTab::Search;
        self.state.markdown.search_visible = true;
        self.state.markdown.search_match_blocks.clear();
        iced::widget::operation::focus(MARKDOWN_SEARCH_INPUT_ID)
    }

    fn open_json_search(&mut self) -> Task<Message> {
        self.state.json.search_visible = true;
        iced::widget::operation::focus(JSON_SEARCH_INPUT_ID)
    }

    fn close_text_search(&mut self) {
        self.state.text.search_visible = false;
        self.state.text.search_query.clear();
    }

    fn close_json_search_or_editing(&mut self) {
        if self.state.json.search_visible {
            self.state.json.search_visible = false;
            self.state.json.search_query.clear();
            self.state.json.search_matches.clear();
            self.state.json.search_match_index = 0;
        }
    }

    fn close_markdown_search(&mut self) {
        self.state.markdown.search_visible = false;
        self.state.markdown.search_query.clear();
        self.state.markdown.search_match_count = 0;
        self.state.markdown.search_match_index = 0;
        self.state.markdown.search_match_blocks.clear();
        self.state.markdown.search_info.clear();
    }

    fn close_spreadsheet_search(&mut self) {
        self.state.spreadsheet.search_visible = false;
        self.state.spreadsheet.search_query.clear();
    }

    fn is_folder_search_available(&self) -> bool {
        matches!(self.current_content, Some(PreviewData::Folder { .. }))
    }

    fn open_folder_search(&mut self) -> Task<Message> {
        self.state.folder.search_visible = true;
        iced::widget::operation::focus("folder_search_input")
    }

    fn close_folder_search(&mut self) {
        self.state.folder.search_visible = false;
        self.state.folder.search_query.clear();
    }

    fn is_close_shortcut(key: &iced::keyboard::Key) -> bool {
        match key {
            iced::keyboard::Key::Named(
                iced::keyboard::key::Named::Escape | iced::keyboard::key::Named::Space,
            ) => true,
            iced::keyboard::Key::Character(character) => character == " ",
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::test_util::test_app;

    #[test]
    fn test_type_to_search_in_grid_resets_scroll_and_loads_thumbnails() {
        let mut app = test_app(None);
        app.state.window_width = 800.0;
        app.state.window_height = 600.0;
        app.state.grid_scroll_y = 250.0;
        app.state.view_mode = crate::core::ViewMode::Grid(vec![
            crate::core::GridThumbnail {
                path: "/tmp/alpha.png".to_string(),
                name: "alpha.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
            crate::core::GridThumbnail {
                path: "/tmp/beta.png".to_string(),
                name: "beta.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
        ]);

        let key = iced::keyboard::Key::Character("b".into());
        let _ = app.handle_type_to_search(&key, iced::keyboard::Modifiers::empty());

        assert!(app.state.grid_search_visible);
        assert_eq!(app.state.grid_search_query, "b");
        assert_eq!(app.state.grid_scroll_y, 0.0);
        match &app.state.view_mode {
            crate::core::ViewMode::Grid(thumbs) => {
                assert!(!thumbs[0].is_loading);
                assert!(thumbs[1].is_loading);
            }
            other => panic!("Expected Grid view mode, got {other:?}"),
        }
    }

    #[test]
    fn test_escape_closes_grid_search_resets_scroll_and_loads_thumbnails() {
        let mut app = test_app(None);
        app.state.window_width = 800.0;
        app.state.window_height = 600.0;
        app.state.grid_search_visible = true;
        app.state.grid_search_query = "beta".to_string();
        app.state.grid_scroll_y = 120.0;
        app.state.view_mode = crate::core::ViewMode::Grid(vec![
            crate::core::GridThumbnail {
                path: "/tmp/alpha.png".to_string(),
                name: "alpha.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
            crate::core::GridThumbnail {
                path: "/tmp/beta.png".to_string(),
                name: "beta.png".to_string(),
                thumbnail_handle: None,
                is_loading: false,
            },
        ]);

        let _ = app.handle_search_close();

        assert!(!app.state.grid_search_visible);
        assert!(app.state.grid_search_query.is_empty());
        assert_eq!(app.state.grid_scroll_y, 0.0);
        match &app.state.view_mode {
            crate::core::ViewMode::Grid(thumbs) => {
                assert!(thumbs[0].is_loading);
                assert!(thumbs[1].is_loading);
            }
            other => panic!("Expected Grid view mode, got {other:?}"),
        }
    }
}
