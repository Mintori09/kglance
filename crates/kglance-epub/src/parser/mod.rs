pub use kglance_feature_common::parser::epub_css as css;
pub use kglance_feature_common::parser::html;
mod anchor_match;
mod archive;
mod chapters;
mod epub_parser;
pub mod image;
mod loader;
pub mod math;
pub mod ncx;
pub mod opf;
mod stylesheets;
mod types;

pub use anchor_match::{blocks_contain_meaningful_text, find_block_index};
pub use epub_parser::{EXTENSIONS, EpubParser};
pub use image::{
    extract_filename, extract_images_from_blocks, extract_selective_images, is_image_extension,
    is_potential_cover_image,
};
pub use loader::{
    load_all_chapters_and_images_from_epub, load_chapter_content_and_images_cached,
    load_chapter_content_and_images_from_epub, load_chapter_from_epub,
    load_images_for_blocks_from_epub, parse_chapter_content,
};
pub use math::{extract_latex_from_svg, process_chapter_math_in_html, replace_math_images_in_html};
pub use stylesheets::{extract_blocks_styles, load_all_stylesheets};
pub use types::{
    EpubParseError, LoadedAllChaptersContent, LoadedChapterContent, ParsedEpub, ParsedEpubChapter,
};

#[cfg(test)]
pub(crate) use anchor_match::normalize_for_matching;
#[cfg(test)]
pub(crate) use archive::{read_archive_entry_string, read_container_opf_path};

#[cfg(test)]
mod tests_css_lists;
#[cfg(test)]
mod tests_epub_anchors;
#[cfg(test)]
mod tests_epub_basic;
#[cfg(test)]
mod tests_epub_loading;
#[cfg(test)]
mod tests_html_basic;
#[cfg(test)]
mod tests_markup_advanced;
#[cfg(test)]
mod tests_parser_misc;
#[cfg(test)]
mod tests_real_world_ignored;
#[cfg(test)]
mod tests_styles;
#[cfg(test)]
mod tests_styles_spans;
#[cfg(test)]
mod tests_support;
