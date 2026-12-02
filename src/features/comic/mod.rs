pub mod loader;
pub mod metadata;
pub mod parser;
pub mod sort;
pub mod types;
pub mod update;
pub mod view;

pub use parser::ComicParser;
pub use types::{ComicFitMode, ComicMetadata, ComicPageInfo, ComicState, ReadingDirection};
pub use view::view_comic;

use crate::core::types::KglanceState;

pub fn populate_state(
    state: &mut KglanceState,
    file_path: String,
    pages: Vec<ComicPageInfo>,
    metadata: ComicMetadata,
    first_page_data: Vec<u8>,
) {
    let first_page_handle = if !first_page_data.is_empty() {
        Some(iced::widget::image::Handle::from_bytes(first_page_data))
    } else {
        None
    };

    let page_count = pages.len();
    state.comic = ComicState::new(file_path, pages, metadata, first_page_handle);
    state.file_type_text = format!("Comic Book ({page_count} pages)");
}
