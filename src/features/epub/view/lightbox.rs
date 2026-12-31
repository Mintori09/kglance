use iced::Element;

use crate::core::types::EpubState;
use kglance_messages::Message;

pub fn render_lightbox<'a>(
    state: &'a EpubState,
    font_family: Option<&str>,
) -> Element<'a, Message> {
    kglance_epub::view::lightbox::render_lightbox(
        state,
        font_family,
        crate::features::image::view::render_lightbox_image,
    )
}
