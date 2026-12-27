pub use kglance_markdown::parser::*;
mod mdz;

#[cfg(test)]
mod syntax_doc_tests;
#[cfg(test)]
mod tests;

use std::path::Path;

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;

pub struct MarkdownParser;

impl MarkdownParser {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MarkdownParser {
    fn default() -> Self {
        Self::new()
    }
}

pub const EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mdwn", "mkd", "mkdn", "mdz"];

impl PreviewParser for MarkdownParser {
    fn supported_extensions(&self) -> &[&str] {
        EXTENSIONS
    }

    fn is_supported(&self, path: &Path) -> bool {
        path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            self.supported_extensions()
                .iter()
                .any(|ext| e.eq_ignore_ascii_case(ext))
        })
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let is_mdz = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("mdz"));
        if is_mdz {
            return mdz::parse_mdz(path);
        }

        let parent = path.parent().unwrap_or(Path::new("."));
        let mmap = crate::core::MmapFile::open(path)
            .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        let raw = mmap
            .as_str()
            .map_err(|e| ParseError::ParseFailed(format!("Invalid UTF-8: {e}")))?
            .to_string();

        let (blocks, images) = handle::parse_markdown(&raw, parent);

        Ok(ParsedContent::Markdown {
            content: raw,
            images,
            blocks,
        })
    }
}
