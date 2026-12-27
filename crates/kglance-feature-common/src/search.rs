pub fn create_search_snippet(text: &str, match_start: usize, match_len: usize) -> (String, usize) {
    const CONTEXT_CHARS: usize = 36;

    let char_indices: Vec<(usize, char)> = text.char_indices().collect();
    if char_indices.is_empty() {
        return (String::new(), 0);
    }

    let match_start = match_start.min(text.len());
    let match_end = (match_start + match_len).min(text.len());
    let match_char_len = text[match_start..match_end].chars().count();

    let match_char_idx = char_indices
        .iter()
        .position(|&(byte_offset, _)| byte_offset >= match_start)
        .unwrap_or(char_indices.len());

    let start_char_idx = match_char_idx.saturating_sub(CONTEXT_CHARS);
    let end_char_idx = (match_char_idx + match_char_len + CONTEXT_CHARS).min(char_indices.len());

    let prefix_ellipsis = if start_char_idx > 0 { "..." } else { "" };
    let suffix_ellipsis = if end_char_idx < char_indices.len() {
        "..."
    } else {
        ""
    };

    let start_byte = char_indices[start_char_idx].0;
    let end_byte = if end_char_idx < char_indices.len() {
        char_indices[end_char_idx].0
    } else {
        text.len()
    };

    let raw_slice = &text[start_byte..end_byte];
    let cleaned: String = raw_slice.split_whitespace().collect::<Vec<_>>().join(" ");

    let snippet = format!("{prefix_ellipsis}{cleaned}{suffix_ellipsis}");

    let trimmed_match = text[match_start..match_end].trim();
    let relative_offset = match cleaned.find(trimmed_match) {
        Some(byte_pos) => prefix_ellipsis.chars().count() + cleaned[..byte_pos].chars().count(),
        None => prefix_ellipsis.chars().count(),
    };

    (snippet, relative_offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_marks_prefix_and_suffix_for_middle_match() {
        let text = "Before keyword something something here is the crucial keyword that we want to match and see context after.";
        let start = text.find("crucial keyword").unwrap();
        let (snippet, _) = create_search_snippet(text, start, "crucial keyword".len());
        assert!(snippet.contains("crucial keyword"));
        assert!(snippet.starts_with("..."));
        assert!(snippet.ends_with("..."));
    }

    #[test]
    fn snippet_has_no_ellipsis_when_whole_text_fits() {
        let text = "short text";
        let start = text.find("text").unwrap();
        let (snippet, offset) = create_search_snippet(text, start, "text".len());
        assert_eq!(snippet, "short text");
        assert_eq!(offset, "short ".chars().count());
    }

    #[test]
    fn empty_text_returns_empty() {
        assert_eq!(create_search_snippet("", 0, 0), (String::new(), 0));
    }

    #[test]
    fn out_of_bounds_match_is_clamped() {
        assert_eq!(create_search_snippet("abc", 999, 5), ("abc".to_string(), 0));
    }

    #[test]
    fn snippet_char_offset_lands_on_unicode_match() {
        let prefix = "à".repeat(60);
        let text = format!("{prefix} từ khóa đích phía sau");
        let start = text.find("từ khóa").unwrap();
        let (snippet, offset) = create_search_snippet(&text, start, "từ khóa".len());

        assert!(snippet.starts_with("..."));
        let tail: String = snippet.chars().skip(offset).collect();
        assert!(
            tail.starts_with("từ khóa"),
            "offset {offset} landed on {tail:?}"
        );
    }

    #[test]
    fn match_at_start_has_no_prefix_ellipsis() {
        let text = "keyword then a lot of trailing context to force truncation on the right side.";
        let (snippet, offset) = create_search_snippet(text, 0, "keyword".len());
        assert!(snippet.starts_with("keyword"));
        assert!(snippet.ends_with("..."));
        assert_eq!(offset, 0);
    }

    #[test]
    fn match_at_end_has_no_suffix_ellipsis() {
        let text = "a lot of leading context to force truncation on the left side before keyword";
        let start = text.find("keyword").unwrap();
        let (snippet, offset) = create_search_snippet(text, start, "keyword".len());
        assert!(snippet.starts_with("..."));
        assert!(snippet.ends_with("keyword"));
        let extracted: String = snippet
            .chars()
            .skip(offset)
            .take("keyword".chars().count())
            .collect();
        assert_eq!(extracted, "keyword");
    }
}
