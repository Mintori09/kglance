use crate::features::image::ImageState;

pub use kglance_core::shared_types::LightboxItem;

#[derive(Debug, Clone)]
pub struct LightboxState {
    pub items: Vec<LightboxItem>,
    pub current_index: usize,
    pub image_state: ImageState,
}
