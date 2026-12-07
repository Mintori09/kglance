pub use kglance_media::video as handler;
pub mod parser;
pub mod subtitles;
pub mod types;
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
