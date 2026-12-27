use crate::selection::PdfPageText;
use iced::Rectangle;

pub const SEARCH_INPUT_ID: &str = "pdf_search_input";

/// Bounding rectangle for a match in PDF points [x0, y0, x1, y1]
#[derive(Debug, Clone, PartialEq)]
pub struct PdfSearchMatch {
    pub page_index: usize,
    pub line_index: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub rect: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfSearchState {
    pub is_visible: bool,
    pub query: String,
    pub info: String,
    pub matches: Vec<PdfSearchMatch>,
    pub active_match_index: usize,
}

impl PdfSearchState {
    pub fn open(&mut self) {
        self.is_visible = true;
    }

    pub fn close(&mut self) {
        self.is_visible = false;
        self.query.clear();
        self.info.clear();
        self.matches.clear();
        self.active_match_index = 0;
    }

    pub fn total_matches(&self) -> usize {
        self.matches.len()
    }

    pub fn current_match(&self) -> Option<&PdfSearchMatch> {
        if self.matches.is_empty() {
            None
        } else {
            self.matches.get(self.active_match_index)
        }
    }

    pub fn next_match(&mut self) -> Option<&PdfSearchMatch> {
        if self.matches.is_empty() {
            return None;
        }
        self.active_match_index = (self.active_match_index + 1) % self.matches.len();
        self.update_info();
        self.matches.get(self.active_match_index)
    }

    pub fn prev_match(&mut self) -> Option<&PdfSearchMatch> {
        if self.matches.is_empty() {
            return None;
        }
        if self.active_match_index == 0 {
            self.active_match_index = self.matches.len() - 1;
        } else {
            self.active_match_index -= 1;
        }
        self.update_info();
        self.matches.get(self.active_match_index)
    }

    pub fn update_info(&mut self) {
        self.info = if self.query.trim().is_empty() {
            String::new()
        } else if self.matches.is_empty() {
            "No matches".to_string()
        } else {
            format!("{}/{}", self.active_match_index + 1, self.matches.len())
        };
    }
}

/// Matches `query` (case-insensitive) against all lines in `page_text`.
pub fn find_matches_in_page(page_text: &PdfPageText, query: &str) -> Vec<PdfSearchMatch> {
    let query_trimmed = query.trim();
    if query_trimmed.is_empty() {
        return Vec::new();
    }

    let mut results = Vec::new();

    if query_trimmed.is_ascii() {
        let query_bytes = query_trimmed.as_bytes();
        let q_len = query_bytes.len();
        let first_lower = query_bytes[0].to_ascii_lowercase();
        let first_upper = query_bytes[0].to_ascii_uppercase();

        let mut line_lower_buf = String::new();

        for (line_idx, line) in page_text.lines.iter().enumerate() {
            if line.text.is_empty() || line.chars.is_empty() {
                continue;
            }

            if line.text.is_ascii() {
                let text_bytes = line.text.as_bytes();
                if text_bytes.len() < q_len {
                    continue;
                }
                let mut pos = 0;
                let max_start = text_bytes.len() - q_len;
                while pos <= max_start {
                    let b = text_bytes[pos];
                    if (b == first_lower || b == first_upper)
                        && text_bytes[pos..pos + q_len].eq_ignore_ascii_case(query_bytes)
                    {
                        let char_start_idx = pos;
                        let bounded_end = (pos + q_len).min(line.chars.len());
                        if char_start_idx < bounded_end {
                            push_match_rect(
                                &mut results,
                                page_text.page_index,
                                line_idx,
                                char_start_idx,
                                bounded_end,
                                &line.chars[char_start_idx..bounded_end],
                            );
                        }
                    }
                    pos += 1;
                }
            } else {
                line_lower_buf.clear();
                for ch in line.text.chars() {
                    for lc in ch.to_lowercase() {
                        line_lower_buf.push(lc);
                    }
                }
                let query_lower = query_trimmed.to_ascii_lowercase();
                find_matches_unicode_line(
                    &mut results,
                    page_text.page_index,
                    line_idx,
                    line,
                    &line_lower_buf,
                    &query_lower,
                );
            }
        }
        return results;
    }

    let query_lower = query_trimmed.to_lowercase();
    let mut line_lower_buf = String::new();

    for (line_idx, line) in page_text.lines.iter().enumerate() {
        if line.text.is_empty() || line.chars.is_empty() {
            continue;
        }
        line_lower_buf.clear();
        for ch in line.text.chars() {
            for lc in ch.to_lowercase() {
                line_lower_buf.push(lc);
            }
        }
        find_matches_unicode_line(
            &mut results,
            page_text.page_index,
            line_idx,
            line,
            &line_lower_buf,
            &query_lower,
        );
    }

    results
}

fn push_match_rect(
    results: &mut Vec<PdfSearchMatch>,
    page_index: usize,
    line_index: usize,
    char_start: usize,
    char_end: usize,
    slice: &[crate::selection::PdfChar],
) {
    if slice.is_empty() {
        return;
    }
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;

    for ch in slice {
        let [cx0, cy0, cx1, cy1] = ch.rect;
        min_x = min_x.min(cx0.min(cx1));
        max_x = max_x.max(cx0.max(cx1));
        min_y = min_y.min(cy0.min(cy1));
        max_y = max_y.max(cy0.max(cy1));
    }

    results.push(PdfSearchMatch {
        page_index,
        line_index,
        char_start,
        char_end,
        rect: [min_x, min_y, max_x, max_y],
    });
}

fn find_matches_unicode_line(
    results: &mut Vec<PdfSearchMatch>,
    page_index: usize,
    line_idx: usize,
    line: &crate::selection::PdfLine,
    line_text_lower: &str,
    query_lower: &str,
) {
    let mut start_byte = 0;
    let advance = query_lower.chars().next().map_or(1, char::len_utf8);

    while let Some(found_byte) = line_text_lower[start_byte..].find(query_lower) {
        let actual_match_byte_start = start_byte + found_byte;
        let actual_match_byte_end = actual_match_byte_start + query_lower.len();

        let mut char_start_idx = 0;
        let mut char_end_idx = 0;

        for (c_idx, (b_idx, ch)) in line.text.char_indices().enumerate() {
            if b_idx <= actual_match_byte_start {
                char_start_idx = c_idx;
            }
            let current_byte = b_idx + ch.len_utf8();
            if current_byte <= actual_match_byte_end {
                char_end_idx = c_idx + 1;
            }
        }

        if char_start_idx < char_end_idx && char_start_idx < line.chars.len() {
            let bounded_end = char_end_idx.min(line.chars.len());
            push_match_rect(
                results,
                page_index,
                line_idx,
                char_start_idx,
                bounded_end,
                &line.chars[char_start_idx..bounded_end],
            );
        }

        start_byte = actual_match_byte_start + advance;
        if start_byte >= line_text_lower.len() {
            break;
        }
    }
}

/// Converts PDF point rect into screen Rectangle with given scale and offsets
pub fn match_to_screen_rect(
    match_rect: &[f32; 4],
    scale: f32,
    offset_x: f32,
    offset_y: f32,
) -> Rectangle {
    let [x0, y0, x1, y1] = *match_rect;
    let min_x = x0.min(x1);
    let max_x = x0.max(x1);
    let min_y = y0.min(y1);
    let max_y = y0.max(y1);

    let screen_x = offset_x + min_x * scale;
    let screen_y = offset_y + min_y * scale;
    let screen_w = ((max_x - min_x) * scale).max(2.0);
    let screen_h = ((max_y - min_y) * scale).max(2.0);

    Rectangle {
        x: screen_x,
        y: screen_y,
        width: screen_w,
        height: screen_h,
    }
}
