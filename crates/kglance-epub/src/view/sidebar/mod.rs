mod chapters;
mod gallery;
mod header;
mod search;

use iced::widget::{column, container};
use iced::{Border, Element, Length};
use kglance_messages::Message;
use kglance_theme::AppTheme;
use kglance_ui::sidebar::SIDEBAR_BORDER_WIDTH as BORDER_WIDTH;

use crate::types::EpubState;

pub use chapters::{
    CHAPTER_ROW_HEIGHT, CHAPTER_SCROLL_CENTER_OFFSET, calculate_chapter_target_scroll_y,
    estimate_chapter_entry_height, rebuild_chapter_y_offsets,
};

pub fn render_chapter_sidebar<'a>(
    state: &'a EpubState,
    theme: AppTheme,
    font_family: Option<&str>,
) -> Element<'a, Message> {
    let main_font = kglance_theme::font::get_main_font(font_family);
    let main_font_bold = kglance_theme::font::get_main_font_bold(font_family);
    let palette = theme.palette().base;
    let sidebar_header =
        header::build_sidebar_header(state, palette.text, main_font, main_font_bold);
    let search_bar = search::build_sidebar_search_bar(state, main_font, theme);

    let body_list = if !state.search.is_empty() {
        search::build_sidebar_search_results(state, theme, main_font, main_font_bold)
    } else {
        match state.sidebar_tab {
            crate::types::EpubSidebarTab::Toc => {
                chapters::build_sidebar_chapter_list(state, theme, main_font)
            }
            crate::types::EpubSidebarTab::Gallery => {
                gallery::build_sidebar_gallery(state, theme, main_font)
            }
        }
    };

    iced::widget::opaque(
        container(
            column![sidebar_header, search_bar, body_list]
                .width(state.sidebar_width)
                .height(Length::Fill),
        )
        .width(state.sidebar_width)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(palette.bg.into()),
            border: Border {
                width: BORDER_WIDTH,
                color: palette.border,
                radius: 0.0.into(),
            },
            ..Default::default()
        }),
    )
}
