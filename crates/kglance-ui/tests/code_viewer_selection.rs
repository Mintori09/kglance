use kglance_ui::code_viewer::selection::{CODE_PADDING_LEFT, CODE_PADDING_TOP, hit_test_position};
use kglance_ui::code_viewer::{CodeDocumentSource, SelectionRange, TextPosition};

struct MockDoc {
    lines: Vec<String>,
}

impl MockDoc {
    fn new(text: &str) -> Self {
        Self {
            lines: text.lines().map(ToString::to_string).collect(),
        }
    }
}

impl CodeDocumentSource for MockDoc {
    fn total_lines(&self) -> usize {
        self.lines.len()
    }

    fn max_digits(&self) -> usize {
        self.lines.len().to_string().len().max(1)
    }

    fn get_line(&self, line_idx: usize) -> &str {
        self.lines.get(line_idx).map(String::as_str).unwrap_or("")
    }

    fn extract_range(
        &self,
        start_line: usize,
        start_col: usize,
        end_line: usize,
        end_col: usize,
    ) -> String {
        if start_line == end_line {
            let line = self.get_line(start_line);
            return line
                .chars()
                .skip(start_col)
                .take(end_col.saturating_sub(start_col))
                .collect();
        }
        String::new()
    }
}

#[test]
fn test_hit_test_basic_and_unicode() {
    let doc = MockDoc::new("hello world\n日本語abc\n\tindented");
    let pos0 = hit_test_position(
        &doc,
        None,
        false,
        14.0,
        iced::Point::new(100.0, CODE_PADDING_TOP + 2.0),
    );
    assert_eq!(pos0.line, 0);

    let pos_jp = hit_test_position(
        &doc,
        None,
        false,
        14.0,
        iced::Point::new(100.0, CODE_PADDING_TOP + 25.0),
    );
    assert_eq!(pos_jp.line, 1);

    let range = SelectionRange::new(TextPosition::new(2, 5), TextPosition::new(0, 1));
    let (start, end) = range.normalized();
    assert_eq!(start, TextPosition::new(0, 1));
    assert_eq!(end, TextPosition::new(2, 5));
}

#[test]
fn test_hit_test_cjk_double_width() {
    let doc = MockDoc::new("日本語abc");
    let font_size = 14.0;
    let char_w = font_size * 0.60;
    let gutter_w = ((doc.max_digits() as f32) * char_w + 28.0).max(44.0);
    let base_x = gutter_w + CODE_PADDING_LEFT;
    let y = CODE_PADDING_TOP + 2.0;

    let pos0 = hit_test_position(
        &doc,
        None,
        false,
        font_size,
        iced::Point::new(base_x + char_w * 0.5, y),
    );
    assert_eq!(pos0, TextPosition::new(0, 0));

    let pos1 = hit_test_position(
        &doc,
        None,
        false,
        font_size,
        iced::Point::new(base_x + char_w * 1.2, y),
    );
    assert_eq!(pos1, TextPosition::new(0, 1));

    let pos3 = hit_test_position(
        &doc,
        None,
        false,
        font_size,
        iced::Point::new(base_x + char_w * 6.2, y),
    );
    assert_eq!(pos3, TextPosition::new(0, 3));
}

#[test]
fn test_selection_line_col_range() {
    let range = SelectionRange::new(TextPosition::new(0, 2), TextPosition::new(2, 5));
    assert_eq!(range.line_col_range(0, 10), Some((2, 10)));
    assert_eq!(range.line_col_range(1, 8), Some((0, 8)));
    assert_eq!(range.line_col_range(2, 10), Some((0, 5)));
    assert_eq!(range.line_col_range(3, 10), None);
}
