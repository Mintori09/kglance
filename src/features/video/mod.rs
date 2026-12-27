pub use kglance_media::video as handler;
pub mod parser;
pub use kglance_media_view::video::{subtitles, types};
pub mod update;
pub mod view;

pub use handler::*;
pub use parser::*;
pub use subtitles::*;
pub use types::*;
pub use update::*;
pub use view::view_media;

#[cfg(test)]
#[path = "video_tests.rs"]
mod tests;
