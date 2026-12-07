pub mod types;
use std::path::Path;

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;

pub struct JsonParser;

impl JsonParser {
    pub fn parse_content(content: &str, ext: &str) -> (Vec<types::JsonNode>, String, bool) {
        kglance_parsers::json::JsonParser::parse_content(content, ext)
    }

    pub fn assign_parent_indices(nodes: &mut [types::JsonNode]) {
        kglance_parsers::json::JsonParser::assign_parent_indices(nodes);
    }

    pub fn extract_subtree_json(nodes: &[types::JsonNode], index: usize) -> Option<String> {
        kglance_parsers::json::JsonParser::extract_subtree_json(nodes, index)
    }

    pub fn flatten_json(
        value: &serde_json::Value,
        key: Option<String>,
        depth: usize,
    ) -> Vec<types::JsonNode> {
        kglance_parsers::json::JsonParser::flatten_json(value, key, depth)
    }
}

const SUPPORTED_EXTENSIONS: &[&str] = &["json", "jsonc", "jsonl", "ndjson"];

impl PreviewParser for JsonParser {
    fn supported_extensions(&self) -> &[&str] {
        SUPPORTED_EXTENSIONS
    }

    fn is_supported(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                SUPPORTED_EXTENSIONS
                    .iter()
                    .any(|&ext| extension.eq_ignore_ascii_case(ext))
            })
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let mmap = crate::core::MmapFile::open(path)
            .map_err(|err| ParseError::ParseFailed(err.to_string()))?;

        let content = mmap
            .as_str()
            .map_err(|e| ParseError::ParseFailed(format!("Invalid UTF-8: {e}")))?
            .to_string();

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let (mut nodes, pretty, has_parse_error) =
            kglance_parsers::json::JsonParser::parse_content(&content, &ext);
        kglance_parsers::json::JsonParser::assign_parent_indices(&mut nodes);

        Ok(ParsedContent::Json {
            content,
            pretty,
            nodes,
            has_parse_error,
        })
    }
}
