pub use kglance_text::{
    anchor, display_map, document, highlight, indexer, outline, policy, syntax, types,
};
pub mod parser;
pub mod state;
pub mod update;
pub mod view;

pub use kglance_text::{
    anchor::*, display_map::*, document::*, highlight::*, indexer::*, outline::*, policy::*,
    syntax::*, types::*,
};
pub use parser::*;
pub use state::*;
pub use update::*;

pub use view::view_text;
