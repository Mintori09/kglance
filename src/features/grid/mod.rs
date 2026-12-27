pub mod calculate;
pub mod card;
pub mod constants;
pub mod layout;
pub mod thumbnails;

pub use thumbnails::get_freedesktop_thumbnail_path;

use crate::core::types::GridThumbnail;
use crate::features::grid::constants::CARD_GRID_SPACING;
use crate::features::grid::layout::render_grid_layout;
use crate::features::grid::thumbnails::filter_thumbnails;
use kglance_messages::Message;

use crate::ui::components::search_bar::{SearchKind, search_bar};

use iced::widget::column;
use iced::{Element, Length};

pub fn view_grid<'a>(
    thumbnails: &'a [GridThumbnail],
    active_index: usize,
    scale: f32,
    scroll_y: f32,
    viewport_height: f32,
    search_visible: bool,
    search_query: &'a str,
) -> Element<'a, Message> {
    let filtered_thumbnails = filter_thumbnails(thumbnails, search_query);
    let grid_layout = render_grid_layout(
        filtered_thumbnails,
        active_index,
        scale,
        scroll_y,
        viewport_height,
    );

    if search_visible {
        column![
            search_bar(SearchKind::Grid, search_query, None),
            grid_layout,
        ]
        .spacing(CARD_GRID_SPACING)
        .height(Length::Fill)
        .into()
    } else {
        grid_layout
    }
}
