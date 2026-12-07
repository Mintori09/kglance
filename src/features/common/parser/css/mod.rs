pub mod cascade;
pub mod parse;
pub mod selector;
pub mod style;

#[cfg(test)]
mod tests;

pub use cascade::resolve_style;
pub use parse::{ParsedDeclaration, ParsedStylesheet, parse_inline_style, parse_stylesheet};
pub use selector::{ElementNode, ParsedSelector, Specificity};
pub use style::{
    BorderStyle, BoxSpacing, ComputedStyle, Display, TextAlign, TextTransform, VerticalAlign,
};
