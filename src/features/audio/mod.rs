pub mod parser;
pub use kglance_media::audio as player;
pub use kglance_media_view::audio::types;
pub mod update;
pub mod view;

pub use parser::AudioParser;
pub use player::AudioPlayer;
pub use types::AudioState;
pub use view::view_audio;
