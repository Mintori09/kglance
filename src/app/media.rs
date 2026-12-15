use iced::Task;

use super::Message;
use crate::core::{PreviewData, ViewMode};

impl super::KglanceApp {
    pub fn handle_scroll_delta(&mut self, x: f32, y: f32) -> Task<Message> {
        let win_w = self.state.current_window_size.width;
        let win_h = self.state.current_window_size.height;
        if self.state.selection_menu.is_cursor_inside(
            self.state.last_cursor_position,
            win_w,
            win_h,
            &self.state.config.selection_menu.custom_actions,
        ) {
            return Task::none();
        }
        if !self.state.selection_menu.is_busy() {
            self.state.selection_menu.hide();
        }
        let is_mod = self.ctrl_held;
        let scroll_val = if y.abs() > f32::EPSILON {
            y
        } else if x.abs() > f32::EPSILON {
            x
        } else {
            return Task::none();
        };

        if is_mod
            && self.shift_held
            && matches!(
                self.current_content,
                Some(
                    PreviewData::Markdown { .. }
                        | PreviewData::Epub { .. }
                        | PreviewData::Notebook { .. }
                )
            )
        {
            let step = scroll_val / 80.0 * crate::features::markdown::update::PAGE_WIDTH_STEP;
            return crate::features::markdown::update::zoom_markdown_page_width(self, step)
                .unwrap_or_else(Task::none);
        }

        if is_mod && matches!(self.state.view_mode, ViewMode::Grid(_)) {
            let factor = if scroll_val > 0.0 { 0.1 } else { -0.1 };
            self.state.grid_scale = (self.state.grid_scale + factor).clamp(0.3, 3.0);
            self.recalc_grid_cols();
            Task::none()
        } else if is_mod && matches!(self.current_content, Some(PreviewData::Image { .. })) {
            let factor = if scroll_val > 0.0 { 1.15 } else { 1.0 / 1.15 };
            self.state.image.camera.zoom = (self.state.image.camera.zoom * factor).clamp(0.1, 10.0);
            Task::none()
        } else if is_mod
            && (matches!(self.current_content, Some(PreviewData::Pdf { .. }))
                || (matches!(self.current_content, Some(PreviewData::Typst { .. }))
                    && !self.state.typst.show_source))
        {
            let delta = if scroll_val > 0.0 { 50.0 } else { -50.0 };
            let old_desired = self.state.pdf.desired_width;
            let next_desired = (old_desired + delta).clamp(300.0, 2400.0);
            crate::features::pdf::update::rescale_pdf_page_width(self, next_desired)
                .unwrap_or_else(Task::none)
        } else if is_mod {
            let delta = if scroll_val > 0.0 { 1.0 } else { -1.0 };
            let target_font_size = self.state.font_size + delta;
            match self.current_content {
                Some(
                    PreviewData::Markdown { .. }
                    | PreviewData::Epub { .. }
                    | PreviewData::Notebook { .. },
                ) => {
                    crate::features::markdown::update::rescale_markdown_font(self, target_font_size)
                        .unwrap_or_else(Task::none)
                }
                Some(PreviewData::Text { .. }) => {
                    crate::features::text::update::rescale_text_font(self, target_font_size)
                        .unwrap_or_else(Task::none)
                }
                Some(PreviewData::Json { .. }) => {
                    crate::features::json::update::rescale_json_font(self, target_font_size)
                        .unwrap_or_else(Task::none)
                }
                Some(PreviewData::Typst { .. }) if self.state.typst.show_source => {
                    crate::features::text::update::rescale_typst_font(self, target_font_size)
                        .unwrap_or_else(Task::none)
                }
                Some(PreviewData::Spreadsheet { .. }) => {
                    crate::features::sheet::update::rescale_spreadsheet_font(self, target_font_size)
                        .unwrap_or_else(Task::none)
                }
                Some(PreviewData::Comic { .. }) => {
                    crate::features::comic::update::zoom_comic(self, delta)
                        .unwrap_or_else(Task::none)
                }
                _ => Task::none(),
            }
        } else {
            Task::none()
        }
    }
}
