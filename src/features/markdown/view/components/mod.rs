pub(crate) mod alert;
pub(crate) mod code;
pub(crate) mod footnote;
pub use kglance_markdown::view::components::{
    frontmatter, heading, hr, html, inline, inline_spans, modern, style,
};
pub(crate) mod image;
pub(crate) mod list;
pub(crate) mod math;
pub(crate) mod media;
pub(crate) mod mermaid;
pub(crate) mod paragraph;
pub(crate) mod quote;
pub(crate) mod svg;
pub(crate) mod table;

pub(crate) use alert::render_alert;
pub(crate) use code::render_code_block;
pub(crate) use footnote::render_footnote_definition;
pub(crate) use frontmatter::render_frontmatter;
pub(crate) use heading::render_heading;
pub(crate) use hr::render_horizontal_rule;
pub(crate) use html::{render_html, render_styled_html};
pub(crate) use image::{render_inline_flow, render_inline_image};
pub(crate) use inline::render_inlines_aligned;
pub(crate) use list::render_list;
pub(crate) use math::{prewarm_math_formulas, render_math_block};
pub(crate) use media::{render_audio_card, render_video_card};
pub(crate) use mermaid::render_mermaid;
pub(crate) use paragraph::render_paragraph;
pub(crate) use quote::render_quote;
pub(crate) use style::STYLE;
pub(crate) use svg::render_svg;
pub(crate) use table::{estimate_table_total_width, render_table, table_scroll_id};
