use kglance_markdown::parser::{Block, flatten_inlines, is_standalone_anchor_block};

use super::ncx::decode_url_component;

pub fn find_block_index(
    blocks: &[Block],
    anchor: Option<&str>,
    title: Option<&str>,
) -> Option<usize> {
    if let Some(anc) = anchor
        && !anc.is_empty()
    {
        let anc_trimmed = anc.trim_start_matches('#');
        let anc_decoded = decode_url_component(anc_trimmed);

        for (i, block) in blocks.iter().enumerate() {
            if block_contains_anchor(block, anc_trimmed)
                || (!anc_decoded.is_empty() && block_contains_anchor(block, &anc_decoded))
            {
                if is_standalone_anchor_block(block) && i + 1 < blocks.len() {
                    return Some(i + 1);
                }
                return Some(i);
            }
        }
    }

    if let Some(t) = title
        && !t.is_empty()
    {
        let t_norm = normalize_for_matching(t);
        if !t_norm.is_empty() {
            let mut substring_match = None;

            // Combined Heading pass: Check exact match first, record first substring match
            for (i, block) in blocks.iter().enumerate() {
                if let Block::Heading { content, .. } = block {
                    let h_text = normalize_for_matching(&flatten_inlines(content));
                    if h_text == t_norm {
                        return Some(i);
                    }
                    if substring_match.is_none()
                        && !h_text.is_empty()
                        && (h_text.contains(&t_norm) || t_norm.contains(&h_text))
                    {
                        substring_match = Some(i);
                    }
                }
            }

            if let Some(idx) = substring_match {
                return Some(idx);
            }

            // Pass 2: Fallback to non-heading blocks (e.g. bold paragraph pseudo-headings)
            for (i, block) in blocks.iter().enumerate() {
                if let Block::Paragraph(content) = block {
                    let p_text = normalize_for_matching(&flatten_inlines(content));
                    if p_text == t_norm || p_text.starts_with(&t_norm) {
                        return Some(i);
                    }
                }
            }
        }
    }

    None
}

pub(crate) fn normalize_for_matching(text: &str) -> String {
    let stripped = kglance_markdown::parser::strip_anchor_tags(text);
    let mut result = String::with_capacity(stripped.len());
    let mut words = stripped.split_whitespace();
    if let Some(first) = words.next() {
        for c in first.chars() {
            result.extend(c.to_lowercase());
        }
        for word in words {
            result.push(' ');
            for c in word.chars() {
                result.extend(c.to_lowercase());
            }
        }
    }
    result
}

fn contains_attr_value_case_insensitive(haystack: &str, attr_prefix: &str, value: &str) -> bool {
    let len = haystack.len();
    let val_len = value.len();
    let p_len = attr_prefix.len();
    if len < p_len + val_len + 3 {
        return false;
    }

    let bytes = haystack.as_bytes();
    let prefix_bytes = attr_prefix.as_bytes();
    let mut i = 0;
    while i + p_len + val_len + 3 <= bytes.len() {
        if bytes[i..i + p_len].eq_ignore_ascii_case(prefix_bytes) {
            if i > 0 {
                let prev = bytes[i - 1];
                if !prev.is_ascii_whitespace() && prev != b'<' {
                    i += 1;
                    continue;
                }
            }
            let after = &haystack[i + p_len..];
            if after.starts_with("=\"") || after.starts_with("='") {
                let quote = after.as_bytes()[1];
                let val_part = &after[2..];
                if val_part.len() >= val_len
                    && val_part.as_bytes().get(val_len) == Some(&quote)
                    && val_part[..val_len].eq_ignore_ascii_case(value)
                {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn html_contains_anchor(html: &str, anchor: &str) -> bool {
    contains_attr_value_case_insensitive(html, "id", anchor)
        || contains_attr_value_case_insensitive(html, "xml:id", anchor)
        || contains_attr_value_case_insensitive(html, "name", anchor)
}

fn block_contains_anchor(block: &Block, anchor: &str) -> bool {
    if anchor.is_empty() {
        return false;
    }
    match block {
        Block::Html(h) => html_contains_anchor(h, anchor),
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            let text = flatten_inlines(content);
            html_contains_anchor(&text, anchor)
        }
        Block::Quote(sub) | Block::Alert { content: sub, .. } => {
            sub.iter().any(|b| block_contains_anchor(b, anchor))
        }
        Block::List { items, .. } => items.iter().any(|item| {
            let text = flatten_inlines(&item.content);
            html_contains_anchor(&text, anchor)
                || item
                    .sub_blocks
                    .iter()
                    .any(|b| block_contains_anchor(b, anchor))
        }),
        Block::Table(table) => {
            table.headers.iter().any(|h| {
                let text = flatten_inlines(&h.content);
                html_contains_anchor(&text, anchor)
            }) || table.rows.iter().any(|row| {
                row.iter().any(|cell| {
                    let text = flatten_inlines(&cell.content);
                    html_contains_anchor(&text, anchor)
                })
            })
        }
        Block::Image {
            alt,
            path,
            link_url,
            ..
        } => {
            alt.contains(anchor)
                || path.contains(anchor)
                || link_url.as_deref().is_some_and(|u| u.contains(anchor))
        }
        _ => false,
    }
}

fn block_contains_meaningful_text(block: &Block) -> bool {
    if is_standalone_anchor_block(block) {
        return false;
    }
    match block {
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            let text = flatten_inlines(content);
            let trimmed = text.trim();
            !trimmed.is_empty() && !trimmed.starts_with("<a id=")
        }
        Block::List { items, .. } => items.iter().any(|item| {
            let text = flatten_inlines(&item.content);
            !text.trim().is_empty()
        }),
        Block::Quote(sub) | Block::Alert { content: sub, .. } => {
            sub.iter().any(block_contains_meaningful_text)
        }
        Block::Table(table) => table.rows.iter().any(|row| {
            row.iter().any(|cell| {
                let text = flatten_inlines(&cell.content);
                !text.trim().is_empty()
            })
        }),
        Block::CodeBlock { code, .. } | Block::Svg { code, .. } => !code.trim().is_empty(),
        _ => false,
    }
}

pub fn blocks_contain_meaningful_text(blocks: &[Block]) -> bool {
    let mut total_chars = 0;
    for block in blocks {
        if block_contains_meaningful_text(block) {
            match block {
                Block::Heading { content, .. } | Block::Paragraph(content) => {
                    let text = flatten_inlines(content);
                    total_chars += text.trim().chars().count();
                }
                Block::List { items, .. } => {
                    for item in items {
                        let text = flatten_inlines(&item.content);
                        total_chars += text.trim().chars().count();
                    }
                }
                Block::CodeBlock { code, .. } | Block::Svg { code, .. } => {
                    total_chars += code.trim().chars().count();
                }
                _ => {
                    total_chars += 20;
                }
            }
            if total_chars >= 20 {
                return true;
            }
        }
    }
    false
}
