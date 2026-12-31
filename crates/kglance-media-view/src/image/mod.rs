pub mod animation;
pub mod camera;
pub mod state;
pub mod types;

pub use animation::{AnimatedGif, AnimatedGifFrame, decode_animated_gif, is_gif};
pub use camera::Camera;
pub use state::{Angle, ImageLoadState};
pub use types::{ImageFormat, ImageMetadata, ImageRef, ImageState};
