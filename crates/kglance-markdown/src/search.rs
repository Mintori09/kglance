use crate::parser::Block;
pub use kglance_feature_common::search::create_search_snippet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatchItem {
    pub block_index: usize,
    pub snippet: String,
    pub match_char_offset: usize,
}

pub const MAX_SEARCH_RESULTS: usize = 200;

/// Extracts a clean searchable plain-text representation from a Block.
pub fn block_to_searchable_text(block: &Block) -> String {
    match block {
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            crate::parser::flatten_inlines_visual(content)
        }
        Block::CodeBlock { code, .. } | Block::Math(code) | Block::Svg { code, .. } => code.clone(),
        Block::Quote(inner) => inner
            .iter()
            .map(block_to_searchable_text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        Block::List { items, .. } => items
            .iter()
            .flat_map(|item| {
                let own = crate::parser::flatten_inlines_visual(&item.content);
                let sub = item
                    .sub_blocks
                    .iter()
                    .map(block_to_searchable_text)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                [own, sub]
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        Block::Table(tbl) => tbl
            .rows
            .iter()
            .flatten()
            .map(|cell| crate::parser::flatten_inlines_visual(&cell.content))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        Block::StyledHtml { text, style } => {
            if style.display == kglance_feature_common::parser::css::Display::None
                || style.is_hidden
            {
                String::new()
            } else {
                text.clone()
            }
        }
        Block::Frontmatter(..)
        | Block::Mermaid { .. }
        | Block::Image { .. }
        | Block::Audio { .. }
        | Block::Video { .. }
        | Block::InlineFlow { .. }
        | Block::Alert { .. }
        | Block::FootnoteDefinition { .. }
        | Block::HorizontalRule
        | Block::Html(..) => String::new(),
    }
}

/// Searches blocks case-insensitively and returns up to `MAX_SEARCH_RESULTS` snippets.
pub fn search_blocks(blocks: &[Block], query: &str) -> Vec<SearchMatchItem> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }

    let mut matches = Vec::new();

    for (b_idx, block) in blocks.iter().enumerate() {
        let text = block_to_searchable_text(block);
        if text.is_empty() {
            continue;
        }

        let text_lower = text.to_lowercase();
        let mut search_from = 0;

        while let Some(found_idx) = text_lower[search_from..].find(&q) {
            let abs_match_byte = search_from + found_idx;
            let (snippet, relative_offset) = create_search_snippet(&text, abs_match_byte, q.len());

            matches.push(SearchMatchItem {
                block_index: b_idx,
                snippet,
                match_char_offset: relative_offset,
            });

            if matches.len() >= MAX_SEARCH_RESULTS {
                return matches;
            }

            search_from = abs_match_byte + q.len();
            if search_from >= text_lower.len() {
                break;
            }
        }
    }

    matches
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{Block, Inline};

    #[test]
    fn test_search_blocks_case_insensitive_and_types() {
        let blocks = vec![
            Block::Heading {
                level: 1,
                content: vec![Inline::Text("Introduction to Rust".into())],
                align_center: false,
            },
            Block::Paragraph(vec![Inline::Text(
                "Rust is a systems programming language focused on safety.".into(),
            )]),
            Block::CodeBlock {
                lang: Some("rust".into()),
                title: None,
                code: "fn main() { println!(\"Hello rust\"); }".into(),
            },
        ];

        let results = search_blocks(&blocks, "rust");
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].block_index, 0);
        assert_eq!(results[1].block_index, 1);
        assert_eq!(results[2].block_index, 2);

        let empty_results = search_blocks(&blocks, "   ");
        assert!(empty_results.is_empty());

        let none_results = search_blocks(&blocks, "nonexistent_query_string");
        assert!(none_results.is_empty());
    }

    #[test]
    fn test_search_includes_visible_styled_html_and_skips_hidden() {
        use kglance_feature_common::parser::css::{ComputedStyle, Display};

        let blocks = vec![
            Block::StyledHtml {
                text: "Visible CSS callout keyword".into(),
                style: Box::new(ComputedStyle::default()),
            },
            Block::StyledHtml {
                text: "Hidden CSS keyword".into(),
                style: Box::new(ComputedStyle {
                    display: Display::None,
                    ..Default::default()
                }),
            },
        ];

        let results = search_blocks(&blocks, "keyword");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].block_index, 0);
        assert!(results[0].snippet.contains("Visible CSS callout keyword"));
    }
}
