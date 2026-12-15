use iced::{Color, Font};
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone, PartialEq)]
pub struct HighlightedSpan {
    /// Starting byte index in the line.
    pub start_byte: usize,
    /// Ending byte index in the line.
    pub end_byte: usize,
    /// Color from theme.
    pub color: Color,
    /// Font style.
    pub font: Font,
}

pub trait CodeDocumentSource {
    fn total_lines(&self) -> usize;
    fn max_digits(&self) -> usize;
    fn get_line(&self, line_idx: usize) -> &str;
    fn extract_range(
        &self,
        start_line: usize,
        start_col: usize,
        end_line: usize,
        end_col: usize,
    ) -> String;
}

pub trait DisplayMapSource {
    fn line_height(&self) -> f32;
    fn gutter_width(&self) -> f32;
    fn char_width(&self) -> f32;
    fn total_visual_rows(&self) -> usize;
    fn visual_row_to_line(&self, vrow: usize) -> (usize, usize);
    fn line_to_visual_row(&self, line_idx: usize) -> usize;
    fn max_cols_per_row(&self) -> usize;
}

#[inline]
pub fn char_display_width(c: char) -> usize {
    if c == '\t' { 4 } else { c.width().unwrap_or(0) }
}

pub fn str_display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualSubSlice {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_col: usize,
    pub end_col: usize,
}

pub fn wrap_line_to_slices(line: &str, max_cols: usize) -> Vec<VisualSubSlice> {
    let char_count = line.chars().count();
    let display_cols = str_display_width(line);
    if line.is_empty() || max_cols == 0 || display_cols <= max_cols {
        return vec![VisualSubSlice {
            start_byte: 0,
            end_byte: line.len(),
            start_col: 0,
            end_col: char_count,
        }];
    }

    let mut slices = Vec::new();
    let mut cur_slice_start_byte = 0;
    let mut cur_slice_start_col = 0;
    let mut cur_slice_width = 0;
    let mut cur_byte = 0;
    let mut cur_col = 0;

    let mut chars = line.char_indices().peekable();
    while let Some(&(start_b, ch)) = chars.peek() {
        let is_space = ch.is_whitespace();
        let mut token_char_count = 0;
        let mut token_width = 0;
        let mut token_end_byte = start_b;

        while let Some(&(b, c)) = chars.peek() {
            if c.is_whitespace() == is_space {
                token_char_count += 1;
                token_width += char_display_width(c);
                token_end_byte = b + c.len_utf8();
                chars.next();
            } else {
                break;
            }
        }

        let token_byte_len = token_end_byte - start_b;

        if is_space && !slices.is_empty() && cur_slice_width == 0 {
            cur_byte += token_byte_len;
            cur_col += token_char_count;
            cur_slice_start_byte = cur_byte;
            cur_slice_start_col = cur_col;
            continue;
        }

        if cur_slice_width + token_width <= max_cols {
            cur_slice_width += token_width;
            cur_byte += token_byte_len;
            cur_col += token_char_count;
        } else {
            if cur_slice_width > 0 {
                slices.push(VisualSubSlice {
                    start_byte: cur_slice_start_byte,
                    end_byte: cur_byte,
                    start_col: cur_slice_start_col,
                    end_col: cur_col,
                });
                cur_slice_start_byte = cur_byte;
                cur_slice_start_col = cur_col;
                cur_slice_width = 0;
            }

            if token_width > max_cols {
                let token_str = &line[start_b..token_end_byte];
                let mut token_chars = token_str.char_indices().peekable();
                let mut sub_start_b = 0;
                let mut sub_start_w = 0;
                let mut sub_start_c = 0;
                let mut sub_w = 0;
                let mut sub_c = 0;

                while let Some(&(b, c)) = token_chars.peek() {
                    let cw = char_display_width(c);
                    sub_c += 1;
                    sub_w += cw;
                    let next_b = b + c.len_utf8();
                    token_chars.next();

                    if sub_w - sub_start_w >= max_cols || token_chars.peek().is_none() {
                        let chunk_b = next_b - sub_start_b;
                        let chunk_c = sub_c - sub_start_c;
                        let chunk_w = sub_w - sub_start_w;

                        if token_chars.peek().is_none() && chunk_w < max_cols {
                            cur_slice_start_byte = cur_byte;
                            cur_slice_start_col = cur_col;
                            cur_byte += chunk_b;
                            cur_col += chunk_c;
                            cur_slice_width = chunk_w;
                        } else {
                            slices.push(VisualSubSlice {
                                start_byte: cur_byte,
                                end_byte: cur_byte + chunk_b,
                                start_col: cur_col,
                                end_col: cur_col + chunk_c,
                            });
                            cur_byte += chunk_b;
                            cur_col += chunk_c;
                            cur_slice_start_byte = cur_byte;
                            cur_slice_start_col = cur_col;
                            cur_slice_width = 0;
                        }
                        sub_start_b = next_b;
                        sub_start_c = sub_c;
                        sub_start_w = sub_w;
                    }
                }
            } else {
                cur_slice_width = token_width;
                cur_byte += token_byte_len;
                cur_col += token_char_count;
            }
        }
    }

    if cur_byte > cur_slice_start_byte || slices.is_empty() {
        slices.push(VisualSubSlice {
            start_byte: cur_slice_start_byte,
            end_byte: cur_byte,
            start_col: cur_slice_start_col,
            end_col: cur_col,
        });
    }

    slices
}
