use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use iced::Task;

use kglance_messages::Message;

pub fn lazy_load_pages(
    file_path: String,
    total_pages: usize,
    visible_page: Arc<AtomicUsize>,
    generation_id: Arc<AtomicUsize>,
    disk_cache: Option<Arc<crate::features::pdf::PdfDiskCache>>,
) -> Task<Message> {
    crate::features::pdf::lazy_handler::lazy_load_pages(
        file_path,
        total_pages,
        visible_page,
        generation_id,
        disk_cache,
        |page_index, page_data, page_text| {
            kglance_messages::PdfMsg::PageReady(
                page_index,
                page_data.data,
                page_data.width,
                page_data.height,
                page_text.map(kglance_core::OpaquePayload::new),
            )
            .into()
        },
        kglance_messages::PdfMsg::PagesLoaded(Vec::new()).into(),
    )
}

pub fn lazy_load_thumbnails(
    file_path: String,
    total_pages: usize,
    visible_thumb_page: Arc<AtomicUsize>,
    generation_id: Arc<AtomicUsize>,
) -> Task<Message> {
    crate::features::pdf::lazy_handler::lazy_load_thumbnails(
        file_path,
        total_pages,
        visible_thumb_page,
        generation_id,
        |page_index, page_data| {
            kglance_messages::PdfMsg::ThumbReady(
                page_index,
                page_data.data,
                page_data.width,
                page_data.height,
            )
            .into()
        },
        kglance_messages::PdfMsg::PagesLoaded(Vec::new()).into(),
    )
}
