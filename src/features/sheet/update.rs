use crate::core::PreviewData;

pub trait SheetHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn current_content(&self) -> Option<&PreviewData>;
    fn ctrl_held(&self) -> bool;
    fn shift_held(&self) -> bool;
    fn commit_config_change(&mut self, context: &str);
    fn show_toast(&mut self, message: impl Into<String>) -> Task<Message>;
}
use crate::core::types::KglanceState;
use crate::features::sheet::parser::try_parse_date_or_datetime;
use crate::features::sheet::types::{ColumnMeta, ColumnType, SheetInfo};
use crate::features::sheet::view::{COL_SPACING, ROWS_LIST_SPACING, RowHeightMetrics};
use iced::Task;
use kglance_messages::Message;

pub use crate::features::sheet::font::{
    header_height, min_row_height, rescale_spreadsheet_font, rescale_spreadsheet_geometry,
    row_number_col_width, scale_col_width, zoom_spreadsheet_font,
};

pub const CONTENT_SCROLL_ID: &str = "content_scroll";
pub const HEADER_SCROLL_ID: &str = "header_scroll";
pub const ROW_SCROLL_ID: &str = "row_scroll";

pub fn sync_scroll_all(x: f32, y: f32) -> Task<Message> {
    Task::batch(vec![
        iced::widget::operation::scroll_to(
            CONTENT_SCROLL_ID,
            iced::widget::operation::AbsoluteOffset { x, y },
        ),
        iced::widget::operation::scroll_to(
            HEADER_SCROLL_ID,
            iced::widget::operation::AbsoluteOffset { x, y: 0.0 },
        ),
        iced::widget::operation::scroll_to(
            ROW_SCROLL_ID,
            iced::widget::operation::AbsoluteOffset { x: 0.0, y },
        ),
    ])
}

pub fn compute_prefix_widths(columns: &[ColumnMeta], font_size: f32) -> Vec<f32> {
    let mut prefix = Vec::with_capacity(columns.len() + 1);
    prefix.push(0.0);
    let mut acc = 0.0;
    for col in columns {
        acc += scale_col_width(col.width, font_size) + COL_SPACING;
        prefix.push(acc);
    }
    prefix
}

pub fn compute_total_content_width(sheet: &SheetInfo, font_size: f32) -> f32 {
    let mut total = row_number_col_width(font_size) + COL_SPACING;
    for col in &sheet.columns {
        total += scale_col_width(col.width, font_size) + COL_SPACING;
    }
    total
}

pub fn populate_state(state: &mut KglanceState, sheets: &[SheetInfo], active_sheet: usize) {
    state.spreadsheet.sheets = sheets.to_vec();
    state.spreadsheet.active_sheet = active_sheet;
    state.spreadsheet.sort_col = None;
    state.spreadsheet.sort_ascending = None;
    state.spreadsheet.selection = None;
    state.spreadsheet.active_cell = None;
    state.spreadsheet.is_dragging = false;
    state.spreadsheet.is_dragging_row_headers = false;
    state.spreadsheet.auto_scroll_delta_y = None;
    state.spreadsheet.auto_scroll_delta_x = None;
    state.spreadsheet.drag_last_cursor = iced::Point::ORIGIN;
    state.spreadsheet.search_query.clear();
    state.spreadsheet.search_visible = false;
    state.spreadsheet.scroll_x = 0.0;
    state.spreadsheet.scroll_y = 0.0;
    state.spreadsheet.smooth_scroll.stop(0.0);
    state.spreadsheet.scroll_controller.stop(0.0);
    state.spreadsheet.smooth_scroll_x.stop(0.0);
    state.spreadsheet.scroll_controller_x.stop(0.0);

    let font_size = state.font_size;
    if let Some(sheet) = state.spreadsheet.sheets.get(active_sheet) {
        let indices = recompute_display_indices(sheet, "", None, None);
        let (row_heights, prefix_heights, total_h) =
            compute_height_structures(sheet, &indices, font_size);
        let prefix_widths = compute_prefix_widths(&sheet.columns, font_size);
        state.spreadsheet.display_indices = indices;
        state.spreadsheet.row_heights = row_heights;
        state.spreadsheet.prefix_heights = prefix_heights;
        state.spreadsheet.prefix_widths = prefix_widths;
        state.spreadsheet.total_content_height =
            total_h + header_height(font_size) + ROWS_LIST_SPACING;
        state.spreadsheet.total_content_width = compute_total_content_width(sheet, font_size);
    } else {
        state.spreadsheet.display_indices.clear();
        state.spreadsheet.row_heights.clear();
        state.spreadsheet.prefix_heights = vec![0.0];
        state.spreadsheet.prefix_widths = vec![0.0];
        state.spreadsheet.total_content_height = 0.0;
        state.spreadsheet.total_content_width = 0.0;
    }

    state
        .spreadsheet
        .scroll_controller
        .apply_config(&state.config.scroll);
    state
        .spreadsheet
        .scroll_controller_x
        .apply_config(&state.config.scroll);
    state
        .spreadsheet
        .smooth_scroll
        .apply_config(&state.config.scroll);
    state
        .spreadsheet
        .smooth_scroll_x
        .apply_config(&state.config.scroll);

    state.file_type_text = "Spreadsheet".to_string();
}

pub fn compute_height_structures(
    sheet: &SheetInfo,
    display_indices: &[usize],
    font_size: f32,
) -> (Vec<f32>, Vec<f32>, f32) {
    let mut row_heights = Vec::with_capacity(display_indices.len());
    let mut prefix_heights = Vec::with_capacity(display_indices.len() + 1);
    prefix_heights.push(0.0);

    let metrics = RowHeightMetrics::new(&sheet.columns, font_size);
    let min_h = metrics.min_row_h;
    let mut acc = 0.0;
    for &orig_idx in display_indices {
        let h = if let Some(row_data) = sheet.rows.get(orig_idx) {
            metrics.estimate_row_with_merges(orig_idx, row_data, &sheet.merged_cells)
        } else {
            min_h
        };
        row_heights.push(h);
        acc += h + ROWS_LIST_SPACING;
        prefix_heights.push(acc);
    }

    (row_heights, prefix_heights, acc)
}

pub fn recompute_display_indices(
    sheet: &SheetInfo,
    search_query: &str,
    sort_col: Option<usize>,
    sort_ascending: Option<bool>,
) -> Vec<usize> {
    let trimmed_query = search_query.trim();
    let mut indices: Vec<usize> = if trimmed_query.is_empty() {
        (0..sheet.rows.len()).collect()
    } else {
        let query_lower = trimmed_query.to_lowercase();
        if query_lower.is_ascii() {
            let q_bytes = query_lower.as_bytes();
            let first_lower = q_bytes[0];
            let first_upper = first_lower.to_ascii_uppercase();
            (0..sheet.rows.len())
                .filter(|&idx| {
                    sheet.rows.get(idx).is_some_and(|row| {
                        row.iter().any(|cell| {
                            contains_ascii_case_insensitive(
                                cell.as_bytes(),
                                q_bytes,
                                first_lower,
                                first_upper,
                            )
                        })
                    })
                })
                .collect()
        } else {
            let mut buf = String::new();
            (0..sheet.rows.len())
                .filter(|&idx| {
                    sheet.rows.get(idx).is_some_and(|row| {
                        row.iter().any(|cell| {
                            buf.clear();
                            for ch in cell.chars() {
                                for lc in ch.to_lowercase() {
                                    buf.push(lc);
                                }
                            }
                            buf.contains(&query_lower)
                        })
                    })
                })
                .collect()
        }
    };

    if let (Some(col), Some(ascending)) = (sort_col, sort_ascending) {
        let col_type = sheet
            .columns
            .get(col)
            .map(|c| c.col_type)
            .unwrap_or(ColumnType::Text);

        sort_display_indices(sheet, &mut indices, col, col_type, ascending);
    }

    indices
}

#[inline]
fn contains_ascii_case_insensitive(
    haystack: &[u8],
    needle_lower: &[u8],
    first_lower: u8,
    first_upper: u8,
) -> bool {
    let n_len = needle_lower.len();
    if haystack.len() < n_len {
        return false;
    }
    let mut pos = 0;
    let limit = haystack.len() - n_len;
    while pos <= limit {
        let Some(rel) = memchr::memchr2(first_lower, first_upper, &haystack[pos..=limit]) else {
            return false;
        };
        let start = pos + rel;
        if haystack[start..start + n_len].eq_ignore_ascii_case(needle_lower) {
            return true;
        }
        pos = start + 1;
    }
    false
}

fn sort_display_indices(
    sheet: &SheetInfo,
    indices: &mut Vec<usize>,
    col: usize,
    col_type: ColumnType,
    ascending: bool,
) {
    let mut non_empty_count = 0usize;
    let mut empty_indices = Vec::new();
    for i in 0..indices.len() {
        let idx = indices[i];
        let val = sheet
            .rows
            .get(idx)
            .and_then(|r| r.get(col))
            .map(|s| s.trim())
            .unwrap_or("");
        if val.is_empty() {
            empty_indices.push(idx);
        } else {
            indices[non_empty_count] = idx;
            non_empty_count += 1;
        }
    }
    indices.truncate(non_empty_count);

    let cell_trimmed = |idx: usize| -> &str {
        sheet
            .rows
            .get(idx)
            .and_then(|r| r.get(col))
            .map(|s| s.trim())
            .unwrap_or("")
    };

    match col_type {
        ColumnType::Integer | ColumnType::Date => {
            let mut keyed: Vec<(usize, Option<i64>)> = indices
                .iter()
                .map(|&idx| {
                    let s = cell_trimmed(idx);
                    let key = match col_type {
                        ColumnType::Integer => s.parse::<i64>().ok(),
                        ColumnType::Date => try_parse_date_or_datetime(s),
                        ColumnType::Float | ColumnType::Text | ColumnType::Empty => None,
                    };
                    (idx, key)
                })
                .collect();
            keyed.sort_by(|&(idx_a, ka), &(idx_b, kb)| {
                let ord = match (ka, kb) {
                    (Some(a), Some(b)) => a.cmp(&b),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => cell_trimmed(idx_a).cmp(cell_trimmed(idx_b)),
                };
                if ascending { ord } else { ord.reverse() }
            });
            indices.clear();
            indices.extend(keyed.into_iter().map(|(idx, _)| idx));
        }
        ColumnType::Float | ColumnType::Text | ColumnType::Empty => {
            let mut keyed: Vec<(usize, Option<f64>)> = indices
                .iter()
                .map(|&idx| (idx, cell_trimmed(idx).parse::<f64>().ok()))
                .collect();
            keyed.sort_by(|&(idx_a, ka), &(idx_b, kb)| {
                let ord = match (ka, kb) {
                    (Some(a), Some(b)) => a.total_cmp(&b),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => cell_trimmed(idx_a).cmp(cell_trimmed(idx_b)),
                };
                if ascending { ord } else { ord.reverse() }
            });
            indices.clear();
            indices.extend(keyed.into_iter().map(|(idx, _)| idx));
        }
    }

    indices.extend(empty_indices);
}

pub fn handle_sheet_tab_clicked(host: &mut impl SheetHost, index: usize) -> Task<Message> {
    if index < host.state_mut().spreadsheet.sheets.len() {
        host.state_mut().spreadsheet.active_sheet = index;
        host.state_mut().spreadsheet.sort_col = None;
        host.state_mut().spreadsheet.sort_ascending = None;
        host.state_mut().spreadsheet.selection = None;
        host.state_mut().spreadsheet.active_cell = None;
        host.state_mut().spreadsheet.scroll_x = 0.0;
        host.state_mut().spreadsheet.scroll_y = 0.0;
        host.state_mut().spreadsheet.smooth_scroll.stop(0.0);
        host.state_mut().spreadsheet.scroll_controller.stop(0.0);
        host.state_mut().spreadsheet.smooth_scroll_x.stop(0.0);
        host.state_mut().spreadsheet.scroll_controller_x.stop(0.0);

        let state = host.state_mut();
        let font_size = state.font_size;
        if let Some(sheet) = state.spreadsheet.sheets.get(index) {
            let indices =
                recompute_display_indices(sheet, &state.spreadsheet.search_query, None, None);
            let (row_heights, prefix_heights, total_h) =
                compute_height_structures(sheet, &indices, font_size);
            let prefix_widths = compute_prefix_widths(&sheet.columns, font_size);
            let total_w = compute_total_content_width(sheet, font_size);
            state.spreadsheet.display_indices = indices;
            state.spreadsheet.row_heights = row_heights;
            state.spreadsheet.prefix_heights = prefix_heights;
            state.spreadsheet.prefix_widths = prefix_widths;
            state.spreadsheet.total_content_height =
                total_h + header_height(font_size) + ROWS_LIST_SPACING;
            state.spreadsheet.total_content_width = total_w;
        }
    }
    Task::none()
}

pub fn handle_cell_pressed(host: &mut impl SheetHost, row: usize, col: usize) -> Task<Message> {
    let target = crate::features::sheet::CellCoord { row, col };
    let is_shift = host.shift_held();
    let sheet_state = &mut host.state_mut().spreadsheet;
    sheet_state.is_dragging = true;
    sheet_state.is_dragging_row_headers = false;

    if is_shift {
        if let Some(existing) = sheet_state.selection {
            sheet_state.selection = Some(crate::features::sheet::CellRange {
                start: existing.start,
                end: target,
            });
        } else {
            sheet_state.selection = Some(crate::features::sheet::CellRange::single(target));
        }
    } else {
        sheet_state.selection = Some(crate::features::sheet::CellRange::single(target));
    }
    Task::none()
}

pub fn handle_cell_entered(host: &mut impl SheetHost, row: usize, col: usize) -> Task<Message> {
    let sheet_state = &mut host.state_mut().spreadsheet;
    if sheet_state.is_dragging
        && let Some(ref mut selection) = sheet_state.selection
    {
        selection.end = crate::features::sheet::CellCoord { row, col };
    }
    Task::none()
}

pub fn handle_cell_released(host: &mut impl SheetHost) -> Task<Message> {
    let sheet_state = &mut host.state_mut().spreadsheet;
    sheet_state.is_dragging = false;
    sheet_state.is_dragging_row_headers = false;
    sheet_state.auto_scroll_delta_y = None;
    sheet_state.auto_scroll_delta_x = None;
    Task::none()
}

pub fn handle_select_all_cells(host: &mut impl SheetHost) -> Task<Message> {
    let sheet_state = &mut host.state_mut().spreadsheet;
    let total_rows = sheet_state.display_indices.len();
    let col_count = sheet_state
        .sheets
        .get(sheet_state.active_sheet)
        .map_or(0, |s| s.columns.len());

    if total_rows > 0 && col_count > 0 {
        let max_row = total_rows - 1;
        let max_col = col_count - 1;
        sheet_state.selection = Some(crate::features::sheet::CellRange {
            start: crate::features::sheet::CellCoord { row: 0, col: 0 },
            end: crate::features::sheet::CellCoord {
                row: max_row,
                col: max_col,
            },
        });
        sheet_state.active_cell = Some(crate::features::sheet::CellCoord { row: 0, col: 0 });
    }
    Task::none()
}

pub fn handle_row_header_pressed(host: &mut impl SheetHost, row: usize) -> Task<Message> {
    let is_shift = host.shift_held();
    let sheet_state = &mut host.state_mut().spreadsheet;
    let col_count = sheet_state
        .sheets
        .get(sheet_state.active_sheet)
        .map_or(0, |s| s.columns.len());

    if col_count > 0 {
        let max_col = col_count.saturating_sub(1);
        sheet_state.is_dragging = false;
        sheet_state.is_dragging_row_headers = true;
        if is_shift {
            if let Some(existing) = sheet_state.selection {
                sheet_state.selection = Some(crate::features::sheet::CellRange {
                    start: crate::features::sheet::CellCoord {
                        row: existing.start.row,
                        col: 0,
                    },
                    end: crate::features::sheet::CellCoord { row, col: max_col },
                });
            } else {
                sheet_state.selection = Some(crate::features::sheet::CellRange {
                    start: crate::features::sheet::CellCoord { row, col: 0 },
                    end: crate::features::sheet::CellCoord { row, col: max_col },
                });
            }
        } else {
            sheet_state.selection = Some(crate::features::sheet::CellRange {
                start: crate::features::sheet::CellCoord { row, col: 0 },
                end: crate::features::sheet::CellCoord { row, col: max_col },
            });
        }
    }
    Task::none()
}

pub fn handle_row_header_entered(host: &mut impl SheetHost, row: usize) -> Task<Message> {
    let sheet_state = &mut host.state_mut().spreadsheet;
    if sheet_state.is_dragging_row_headers {
        let col_count = sheet_state
            .sheets
            .get(sheet_state.active_sheet)
            .map_or(0, |s| s.columns.len());
        if col_count > 0 {
            let max_col = col_count.saturating_sub(1);
            if let Some(ref mut selection) = sheet_state.selection {
                selection.end = crate::features::sheet::CellCoord { row, col: max_col };
            }
        }
    }
    Task::none()
}

pub fn handle_copy_selection(host: &mut impl SheetHost) -> Task<Message> {
    if let Some(text) = host
        .state_mut()
        .spreadsheet
        .selected_text()
        .filter(|t| !t.is_empty())
    {
        let html = host.state_mut().spreadsheet.selected_html();
        let toast = host.show_toast("Copied selected!");
        return Task::batch(vec![
            crate::core::clipboard::copy_to_clipboard(text, html),
            toast,
        ]);
    }
    Task::none()
}

pub fn handle_column_header_pressed(host: &mut impl SheetHost, col: usize) -> Task<Message> {
    let is_shift = host.shift_held();
    let sheet_state = &mut host.state_mut().spreadsheet;
    let total_rows = sheet_state.display_indices.len();
    if total_rows > 0 {
        let max_row = total_rows.saturating_sub(1);
        sheet_state.is_dragging = false;
        sheet_state.is_dragging_row_headers = false;
        if is_shift {
            if let Some(existing) = sheet_state.selection {
                sheet_state.selection = Some(crate::features::sheet::CellRange {
                    start: crate::features::sheet::CellCoord {
                        row: 0,
                        col: existing.start.col,
                    },
                    end: crate::features::sheet::CellCoord { row: max_row, col },
                });
            } else {
                sheet_state.selection = Some(crate::features::sheet::CellRange {
                    start: crate::features::sheet::CellCoord { row: 0, col },
                    end: crate::features::sheet::CellCoord { row: max_row, col },
                });
            }
        } else {
            sheet_state.selection = Some(crate::features::sheet::CellRange {
                start: crate::features::sheet::CellCoord { row: 0, col },
                end: crate::features::sheet::CellCoord { row: max_row, col },
            });
            sheet_state.active_cell = Some(crate::features::sheet::CellCoord { row: 0, col });
        }
    }
    Task::none()
}

pub fn handle_column_header_entered(host: &mut impl SheetHost, col: usize) -> Task<Message> {
    let sheet_state = &mut host.state_mut().spreadsheet;
    if sheet_state.is_dragging {
        let total_rows = sheet_state.display_indices.len();
        if total_rows > 0 {
            let max_row = total_rows.saturating_sub(1);
            if let Some(ref mut selection) = sheet_state.selection {
                selection.end = crate::features::sheet::CellCoord { row: max_row, col };
            }
        }
    }
    Task::none()
}

pub fn handle_column_resize_started(
    host: &mut impl SheetHost,
    col: usize,
    cursor_x: f32,
) -> Task<Message> {
    let state = host.state_mut();
    let font_size = state.font_size;
    crate::features::sheet::resize::start_column_resize(
        &mut state.spreadsheet,
        col,
        cursor_x,
        font_size,
    );
    Task::none()
}

pub fn handle_column_auto_fit(host: &mut impl SheetHost, col: usize) -> Task<Message> {
    let state = host.state_mut();
    let font_size = state.font_size;
    if crate::features::sheet::resize::auto_fit_column(&mut state.spreadsheet, col, font_size) {
        let scroll_x = host.state_mut().spreadsheet.scroll_x;
        let scroll_y = host.state_mut().spreadsheet.scroll_y;
        iced::widget::operation::scroll_to(
            CONTENT_SCROLL_ID,
            iced::widget::operation::AbsoluteOffset {
                x: scroll_x,
                y: scroll_y,
            },
        )
    } else {
        Task::none()
    }
}

pub fn handle_next_sheet_tab(host: &mut impl SheetHost) -> Task<Message> {
    let total = host.state_mut().spreadsheet.sheets.len();
    if total > 1 {
        let next = (host.state_mut().spreadsheet.active_sheet + 1) % total;
        handle_sheet_tab_clicked(host, next)
    } else {
        Task::none()
    }
}

pub fn handle_prev_sheet_tab(host: &mut impl SheetHost) -> Task<Message> {
    let total = host.state_mut().spreadsheet.sheets.len();
    if total > 1 {
        let prev = if host.state_mut().spreadsheet.active_sheet == 0 {
            total - 1
        } else {
            host.state_mut().spreadsheet.active_sheet - 1
        };
        handle_sheet_tab_clicked(host, prev)
    } else {
        Task::none()
    }
}

pub fn handle_column_clicked(host: &mut impl SheetHost, col: usize) -> Task<Message> {
    let sort = &mut host.state_mut().spreadsheet;
    if sort.sort_col == Some(col) {
        sort.sort_ascending = match sort.sort_ascending {
            None => Some(true),
            Some(true) => Some(false),
            Some(false) => None,
        };
        if sort.sort_ascending.is_none() {
            sort.sort_col = None;
        }
    } else {
        sort.sort_col = Some(col);
        sort.sort_ascending = Some(true);
    }

    let active_idx = sort.active_sheet;
    let font_size = host.state().font_size;
    let sort = &mut host.state_mut().spreadsheet;
    let query = sort.search_query.clone();
    let sort_col = sort.sort_col;
    let sort_ascending = sort.sort_ascending;

    if let Some(sheet) = sort.sheets.get(active_idx) {
        let indices = recompute_display_indices(sheet, &query, sort_col, sort_ascending);
        let (row_heights, prefix_heights, total_h) =
            compute_height_structures(sheet, &indices, font_size);
        sort.display_indices = indices;
        sort.row_heights = row_heights;
        sort.prefix_heights = prefix_heights;
        sort.total_content_height = total_h + header_height(font_size) + ROWS_LIST_SPACING;
        sort.total_content_width = compute_total_content_width(sheet, font_size);
    }

    Task::none()
}

pub fn handle_search_query_changed(host: &mut impl SheetHost, query: String) -> Task<Message> {
    let font_size = host.state_mut().font_size;
    let sort = &mut host.state_mut().spreadsheet;
    sort.search_query = query.clone();
    sort.scroll_y = 0.0;
    sort.smooth_scroll.stop(0.0);
    sort.scroll_controller.stop(0.0);

    let active_idx = sort.active_sheet;
    let sort_col = sort.sort_col;
    let sort_ascending = sort.sort_ascending;

    if let Some(sheet) = sort.sheets.get(active_idx) {
        let indices = recompute_display_indices(sheet, &query, sort_col, sort_ascending);
        let (row_heights, prefix_heights, total_h) =
            compute_height_structures(sheet, &indices, font_size);
        sort.display_indices = indices;
        sort.row_heights = row_heights;
        sort.prefix_heights = prefix_heights;
        sort.total_content_height = total_h + header_height(font_size) + ROWS_LIST_SPACING;
        sort.total_content_width = compute_total_content_width(sheet, font_size);

        // Find matching cells
        let mut matches = Vec::new();
        let query_lower = query.trim().to_lowercase();
        if !query_lower.is_empty() {
            for (disp_row, &orig_row) in sort.display_indices.iter().enumerate() {
                if let Some(row_data) = sheet.rows.get(orig_row) {
                    for (c, cell) in row_data.iter().enumerate() {
                        if cell.to_lowercase().contains(&query_lower) {
                            matches.push(crate::features::sheet::CellCoord {
                                row: disp_row,
                                col: c,
                            });
                        }
                    }
                }
            }
        }
        sort.search_matches = matches;
        sort.search_match_index = 0;

        if !sort.search_matches.is_empty() {
            sort.search_info = format!(
                "{} of {} matches",
                sort.search_match_index + 1,
                sort.search_matches.len()
            );
        } else if !query.trim().is_empty() {
            sort.search_info = "No matches".to_string();
        } else {
            sort.search_info.clear();
        }

        if let Some(&first_match) = sort.search_matches.first() {
            sort.selection = Some(crate::features::sheet::CellRange::single(first_match));
            sort.active_cell = Some(first_match);
            if let Some(offset) =
                crate::features::sheet::navigation::compute_scroll_into_view(sort, first_match)
            {
                return iced::widget::operation::scroll_to(CONTENT_SCROLL_ID, offset);
            }
        }
    }

    Task::none()
}

pub fn handle_search_next(host: &mut impl SheetHost) -> Task<Message> {
    let sort = &mut host.state_mut().spreadsheet;
    if sort.search_matches.is_empty() {
        return Task::none();
    }
    sort.search_match_index = (sort.search_match_index + 1) % sort.search_matches.len();
    sort.search_info = format!(
        "{} of {} matches",
        sort.search_match_index + 1,
        sort.search_matches.len()
    );
    let target = sort.search_matches[sort.search_match_index];
    sort.selection = Some(crate::features::sheet::CellRange::single(target));
    sort.active_cell = Some(target);
    if crate::features::sheet::navigation::compute_scroll_into_view(sort, target).is_some() {
        sync_scroll_all(sort.scroll_x, sort.scroll_y)
    } else {
        Task::none()
    }
}

pub fn handle_search_prev(host: &mut impl SheetHost) -> Task<Message> {
    let sort = &mut host.state_mut().spreadsheet;
    if sort.search_matches.is_empty() {
        return Task::none();
    }
    if sort.search_match_index == 0 {
        sort.search_match_index = sort.search_matches.len() - 1;
    } else {
        sort.search_match_index -= 1;
    }
    sort.search_info = format!(
        "{} of {} matches",
        sort.search_match_index + 1,
        sort.search_matches.len()
    );
    let target = sort.search_matches[sort.search_match_index];
    sort.selection = Some(crate::features::sheet::CellRange::single(target));
    sort.active_cell = Some(target);
    if crate::features::sheet::navigation::compute_scroll_into_view(sort, target).is_some() {
        sync_scroll_all(sort.scroll_x, sort.scroll_y)
    } else {
        Task::none()
    }
}

pub fn handle_search_closed(host: &mut impl SheetHost) -> Task<Message> {
    let font_size = host.state_mut().font_size;
    let sort = &mut host.state_mut().spreadsheet;
    sort.search_visible = false;
    sort.search_query.clear();
    sort.search_info.clear();
    sort.search_matches.clear();
    sort.search_match_index = 0;
    sort.scroll_y = 0.0;
    sort.smooth_scroll.stop(0.0);
    sort.scroll_controller.stop(0.0);

    let active_idx = sort.active_sheet;
    let sort_col = sort.sort_col;
    let sort_ascending = sort.sort_ascending;

    if let Some(sheet) = sort.sheets.get(active_idx) {
        let indices = recompute_display_indices(sheet, "", sort_col, sort_ascending);
        let (row_heights, prefix_heights, total_h) =
            compute_height_structures(sheet, &indices, font_size);
        sort.display_indices = indices;
        sort.row_heights = row_heights;
        sort.prefix_heights = prefix_heights;
        sort.total_content_height = total_h + header_height(font_size) + ROWS_LIST_SPACING;
        sort.total_content_width = compute_total_content_width(sheet, font_size);
    }

    Task::none()
}

pub fn handle_spreadsheet_scrolled(
    host: &mut impl SheetHost,
    viewport: iced::widget::scrollable::Viewport,
) -> Task<Message> {
    if host.ctrl_held() {
        return Task::none();
    }
    let x = viewport.absolute_offset().x;
    let y = viewport.absolute_offset().y;
    let vw = viewport.bounds().width;
    let vh = viewport.bounds().height;
    let total_w = viewport.content_bounds().width;
    let total_h = viewport.content_bounds().height;

    let state = &mut host.state_mut().spreadsheet;
    let delta_vh = (state.viewport_height - vh).abs();
    if vw > 0.0 {
        state.viewport_width = vw;
    }
    if vh > 0.0 {
        state.viewport_height = vh;
    }
    if total_w > 0.0 && state.total_content_width <= 0.0 {
        state.total_content_width = total_w;
    }
    if total_h > 0.0 && state.total_content_height <= 0.0 {
        state.total_content_height = total_h;
    }

    let is_interrupted_y = state.scroll_controller.check_interruption(y);
    let is_interrupted_x = state.scroll_controller_x.check_interruption(x);

    let is_animating_y = !is_interrupted_y
        && (state.smooth_scroll.is_animating()
            || state.scroll_controller.is_animating()
            || state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging);

    let is_animating_x = !is_interrupted_x
        && (state.smooth_scroll_x.is_animating()
            || state.scroll_controller_x.is_animating()
            || state.scroll_controller_x.state() == crate::core::scroll::GestureState::Dragging);

    if is_animating_y || is_animating_x {
        return Task::none();
    }

    let delta_x = (state.scroll_x - x).abs();
    let delta_y = (state.scroll_y - y).abs();
    if delta_x < 4.0 && delta_y < 4.0 && delta_vh < 1.0 {
        return Task::none();
    }

    state.smooth_scroll.stop(y);
    state.scroll_controller.stop(y);
    state.scroll_y = y;

    state.smooth_scroll_x.stop(x);
    state.scroll_controller_x.stop(x);
    state.scroll_x = x;

    Task::batch(vec![
        iced::widget::operation::scroll_to(
            HEADER_SCROLL_ID,
            iced::widget::operation::AbsoluteOffset { x, y: 0.0 },
        ),
        iced::widget::operation::scroll_to(
            ROW_SCROLL_ID,
            iced::widget::operation::AbsoluteOffset { x: 0.0, y },
        ),
    ])
}

pub fn handle_wheel_scrolled(
    host: &mut impl SheetHost,
    delta: iced::mouse::ScrollDelta,
) -> Task<Message> {
    if host.ctrl_held() {
        return Task::none();
    }
    let shift_held = host.shift_held();
    let state = &mut host.state_mut().spreadsheet;
    if state.viewport_height <= 0.0 {
        return Task::none();
    }
    let vw = state.viewport_width;
    let vh = state.viewport_height;
    let extent_y = crate::core::scroll::ViewportExtent {
        content_height: state.total_content_height,
        viewport_height: vh,
    };
    let extent_x = crate::core::scroll::ViewportExtent {
        content_height: state.total_content_width,
        viewport_height: vw,
    };
    let max_y = extent_y.max_scroll_y();
    let max_x = extent_x.max_scroll_y();

    match delta {
        iced::mouse::ScrollDelta::Lines { x, y } => {
            let shift_held = host.shift_held();
            let state = &mut host.state_mut().spreadsheet;
            let prev_y = state.scroll_y;
            let prev_x = state.scroll_x;
            state.scroll_controller.stop(prev_y);
            state.scroll_controller_x.stop(prev_x);
            if shift_held {
                // Shift + Wheel vertical scroll -> Redirect to horizontal scroll
                let delta_h = if y.abs() > f32::EPSILON { y } else { x };
                if delta_h.abs() > f32::EPSILON {
                    let col_width = (vw * 0.15).clamp(80.0, 250.0);
                    let step = -delta_h * col_width;
                    state.smooth_scroll_x.start_interactive(prev_x, step, max_x);
                }
            } else {
                if y.abs() > f32::EPSILON {
                    let line_height = (vh * crate::core::scroll::WHEEL_SCROLL_VIEWPORT_FRACTION)
                        .clamp(50.0, 240.0);
                    let step = -y * line_height;
                    state.smooth_scroll.start_interactive(prev_y, step, max_y);
                }
                if x.abs() > f32::EPSILON {
                    let col_width = (vw * 0.15).clamp(80.0, 250.0);
                    let step = -x * col_width;
                    state.smooth_scroll_x.start_interactive(prev_x, step, max_x);
                }
            }
            if !state.smooth_scroll.is_animating() && !state.smooth_scroll_x.is_animating() {
                let new_y = state.smooth_scroll.position_y();
                let new_x = state.smooth_scroll_x.position_y();
                if (new_y - prev_y).abs() > f32::EPSILON || (new_x - prev_x).abs() > f32::EPSILON {
                    state.scroll_y = new_y;
                    state.scroll_x = new_x;
                    return sync_scroll_all(new_x, new_y);
                }
            }
            Task::none()
        }
        iced::mouse::ScrollDelta::Pixels { x, y } => {
            let now = std::time::Instant::now();
            let (dx, dy) = if shift_held && x.abs() <= f32::EPSILON && y.abs() > f32::EPSILON {
                // Shift + vertical pixel scroll -> redirect to horizontal
                (y, 0.0)
            } else {
                (x, y)
            };

            let scaled_delta_y = -dy * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER;
            let scaled_delta_x = -dx * crate::core::scroll::TOUCHPAD_SCROLL_MULTIPLIER;

            if scaled_delta_y.abs() <= f32::EPSILON && scaled_delta_x.abs() <= f32::EPSILON {
                state.scroll_controller.handle_input(
                    crate::core::scroll::ScrollInput::End { time: now },
                    extent_y,
                );
                state.scroll_controller_x.handle_input(
                    crate::core::scroll::ScrollInput::End { time: now },
                    extent_x,
                );
            } else {
                if scaled_delta_y.abs() > f32::EPSILON {
                    state.scroll_controller.set_position_y(state.scroll_y);
                    state.scroll_controller.handle_input(
                        crate::core::scroll::ScrollInput::Motion {
                            delta_x: scaled_delta_x,
                            delta_y: scaled_delta_y,
                            time: now,
                        },
                        extent_y,
                    );
                    let new_y = state.scroll_controller.position_y();
                    state.scroll_y = new_y;
                    state.smooth_scroll.stop(new_y);
                }

                if scaled_delta_x.abs() > f32::EPSILON {
                    state.scroll_controller_x.set_position_y(state.scroll_x);
                    state.scroll_controller_x.handle_input(
                        crate::core::scroll::ScrollInput::Motion {
                            delta_x: 0.0,
                            delta_y: scaled_delta_x,
                            time: now,
                        },
                        extent_x,
                    );
                    let new_x = state.scroll_controller_x.position_y();
                    state.scroll_x = new_x;
                    state.smooth_scroll_x.stop(new_x);
                }
            }

            sync_scroll_all(state.scroll_x, state.scroll_y)
        }
    }
}

pub fn handle_smooth_scroll_tick(
    host: &mut impl SheetHost,
    now: std::time::Instant,
) -> Task<Message> {
    let state = &mut host.state_mut().spreadsheet;
    let extent_y = crate::core::scroll::ViewportExtent {
        content_height: state.total_content_height,
        viewport_height: state.viewport_height,
    };
    let extent_x = crate::core::scroll::ViewportExtent {
        content_height: state.total_content_width,
        viewport_height: state.viewport_width,
    };
    let max_y = extent_y.max_scroll_y();
    let max_x = extent_x.max_scroll_y();

    let mut changed = false;

    // 1. Vertical axis: Check ScrollController (touchpad kinetic fling & inertia)
    if (state.scroll_controller.is_animating()
        || state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging)
        && let Some(next_y) = state.scroll_controller.update(now, extent_y)
    {
        state.scroll_y = next_y;
        state.smooth_scroll.stop(next_y);
        changed = true;
    } else if let Some(next_y) = state.smooth_scroll.tick(state.scroll_y, now, max_y) {
        // 2. Vertical axis: Check SmoothScroller (smooth mouse wheel lines)
        state.scroll_y = next_y;
        state.scroll_controller.set_position_y(next_y);
        changed = true;
    }

    // 3. Horizontal axis: Check ScrollController (touchpad kinetic fling & inertia)
    if (state.scroll_controller_x.is_animating()
        || state.scroll_controller_x.state() == crate::core::scroll::GestureState::Dragging)
        && let Some(next_x) = state.scroll_controller_x.update(now, extent_x)
    {
        state.scroll_x = next_x;
        state.smooth_scroll_x.stop(next_x);
        changed = true;
    } else if let Some(next_x) = state.smooth_scroll_x.tick(state.scroll_x, now, max_x) {
        // 4. Horizontal axis: Check SmoothScroller (smooth shift+wheel lines)
        state.scroll_x = next_x;
        state.scroll_controller_x.set_position_y(next_x);
        changed = true;
    }

    if changed {
        sync_scroll_all(state.scroll_x, state.scroll_y)
    } else {
        Task::none()
    }
}

pub fn handle_auto_scroll_tick(host: &mut impl SheetHost) -> Task<Message> {
    let state = &mut host.state_mut().spreadsheet;
    if !state.is_dragging && !state.is_dragging_row_headers {
        state.auto_scroll_delta_y = None;
        state.auto_scroll_delta_x = None;
        return Task::none();
    }

    let mut changed = false;

    // 1. Vertical auto-scroll
    if let Some(dy) = state.auto_scroll_delta_y {
        let extent_y = crate::core::scroll::ViewportExtent {
            content_height: state.total_content_height,
            viewport_height: state.viewport_height,
        };
        let max_y = extent_y.max_scroll_y();
        let next_y = (state.scroll_y + dy).clamp(0.0, max_y);
        if (next_y - state.scroll_y).abs() > f32::EPSILON {
            state.scroll_y = next_y;
            state.smooth_scroll.stop(next_y);
            state.scroll_controller.stop(next_y);
            changed = true;
        }
    }

    // 2. Horizontal auto-scroll
    if let Some(dx) = state.auto_scroll_delta_x {
        let extent_x = crate::core::scroll::ViewportExtent {
            content_height: state.total_content_width,
            viewport_height: state.viewport_width,
        };
        let max_x = extent_x.max_scroll_y();
        let next_x = (state.scroll_x + dx).clamp(0.0, max_x);
        if (next_x - state.scroll_x).abs() > f32::EPSILON {
            state.scroll_x = next_x;
            state.smooth_scroll_x.stop(next_x);
            state.scroll_controller_x.stop(next_x);
            changed = true;
        }
    }

    // 3. Update selection endpoint based on current scroll position and cursor
    if let Some(ref mut selection) = state.selection {
        let target_y = (state.scroll_y + state.drag_last_cursor.y).max(0.0);
        let row_idx = state
            .prefix_heights
            .partition_point(|&h| h <= target_y)
            .saturating_sub(1)
            .min(state.display_indices.len().saturating_sub(1));

        if state.is_dragging_row_headers {
            let max_col = state
                .sheets
                .get(state.active_sheet)
                .map_or(0, |s| s.columns.len().saturating_sub(1));
            selection.end = crate::features::sheet::CellCoord {
                row: row_idx,
                col: max_col,
            };
        } else if state.is_dragging {
            let target_x = (state.scroll_x + state.drag_last_cursor.x).max(0.0);
            let col_count = state
                .sheets
                .get(state.active_sheet)
                .map_or(0, |s| s.columns.len());
            let max_col = col_count.saturating_sub(1);
            let col_idx = state
                .prefix_widths
                .partition_point(|&w| w <= target_x)
                .saturating_sub(1)
                .min(max_col);

            selection.end = crate::features::sheet::CellCoord {
                row: row_idx,
                col: col_idx,
            };
        }
    }

    if changed {
        sync_scroll_all(state.scroll_x, state.scroll_y)
    } else {
        Task::none()
    }
}
