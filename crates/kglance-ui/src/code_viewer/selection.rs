pub use kglance_core::code_selection::*;
pub const CODE_PADDING_TOP: f32 = 10.0;
pub const CODE_PADDING_BOTTOM: f32 = 10.0;
pub const CODE_PADDING_LEFT: f32 = 16.0;

/// Computes the TextPosition for a point relative to the content bounds.
pub fn hit_test_position(
    doc: &dyn crate::code_viewer::source::CodeDocumentSource,
    display_map: Option<&dyn crate::code_viewer::source::DisplayMapSource>,
    wrap: bool,
    font_size: f32,
    rel_pos: iced::Point,
) -> TextPosition {
    let line_h = display_map
        .map(|d| d.line_height())
        .unwrap_or(font_size * 1.50);
    let gutter_w = if let Some(d) = display_map {
        d.gutter_width()
    } else {
        let digits = doc.max_digits();
        let char_w = font_size * 0.60;
        ((digits as f32) * char_w + 28.0).max(44.0)
    };
    let char_w = display_map
        .map(|d| d.char_width())
        .unwrap_or(font_size * 0.60);

    let effective_y = (rel_pos.y - CODE_PADDING_TOP).max(0.0);
    let vrow = (effective_y / line_h).floor() as usize;
    let (line_idx, sub_row_idx) = if let Some(d) = display_map {
        d.visual_row_to_line(vrow)
    } else {
        (vrow.min(doc.total_lines().saturating_sub(1)), 0)
    };

    let x_in_code = (rel_pos.x - gutter_w - CODE_PADDING_LEFT).max(0.0);
    let line_text = doc.get_line(line_idx);
    let max_cols = display_map
        .map(|d| d.max_cols_per_row())
        .unwrap_or(usize::MAX);

    let sub_slices = if wrap {
        crate::code_viewer::source::wrap_line_to_slices(line_text, max_cols)
    } else {
        vec![crate::code_viewer::source::VisualSubSlice {
            start_byte: 0,
            end_byte: line_text.len(),
            start_col: 0,
            end_col: line_text.chars().count(),
        }]
    };

    let sub_slice = sub_slices.get(sub_row_idx).copied().unwrap_or(
        crate::code_viewer::source::VisualSubSlice {
            start_byte: 0,
            end_byte: line_text.len(),
            start_col: 0,
            end_col: line_text.chars().count(),
        },
    );

    let sub_str = if sub_slice.end_byte <= line_text.len() {
        &line_text[sub_slice.start_byte..sub_slice.end_byte]
    } else {
        ""
    };

    let mut accumulated_w = 0.0;
    let mut relative_char_idx = 0;
    for ch in sub_str.chars() {
        let cw = crate::code_viewer::source::char_display_width(ch) as f32 * char_w;
        // Snap to nearest boundary: if clicked past half this character, advance
        if x_in_code < accumulated_w + (cw * 0.5) {
            break;
        }
        accumulated_w += cw;
        relative_char_idx += 1;
    }

    let col_idx = (sub_slice.start_col + relative_char_idx).min(sub_slice.end_col);

    TextPosition::new(line_idx, col_idx)
}
