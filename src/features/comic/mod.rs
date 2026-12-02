pub mod loader;
pub mod metadata;
pub mod parser;
pub mod sort;
pub mod types;
pub mod update;
pub mod view;

pub use parser::ComicParser;
pub use types::{ComicFitMode, ComicMetadata, ComicPageInfo, ComicReadingMode, ComicState};
pub use view::view_comic;

use crate::core::types::KglanceState;

pub fn populate_state(
    state: &mut KglanceState,
    file_path: String,
    pages: Vec<ComicPageInfo>,
    metadata: ComicMetadata,
    first_page_data: Vec<u8>,
) {
    let first_page_dims = if !first_page_data.is_empty() {
        loader::probe_image_dimensions(&first_page_data)
    } else {
        None
    };
    let first_page_handle = if !first_page_data.is_empty() {
        Some(iced::widget::image::Handle::from_bytes(first_page_data))
    } else {
        None
    };

    let page_count = pages.len();
    state.comic = ComicState::new(file_path, pages, metadata, first_page_handle);
    state.comic.reading_mode = state.comic_reading_mode;
    if state.current_window_size.width > 1.0 {
        state.comic.viewport_width = state.current_window_size.width;
    }
    if state.current_window_size.height > 1.0 {
        state.comic.viewport_height = state.current_window_size.height;
    }
    if let Some(dims) = first_page_dims {
        state.comic.page_dimensions.insert(0, dims);
    }
    state.file_type_text = format!("Comic Book ({page_count} pages)");
}
