use kglance_core::scroll::ScrollController;
use kglance_core::scroll::SmoothScrollState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnType {
    #[default]
    Text,
    Integer,
    Float,
    Date,
    Empty,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnMeta {
    pub name: String,
    pub col_type: ColumnType,
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergedRange {
    pub start_row: usize,
    pub end_row: usize,
    pub start_col: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone)]
pub struct SheetData {
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub merged_cells: Vec<MergedRange>,
    pub formulas: std::collections::HashMap<(usize, usize), String>,
}

#[derive(Debug, Clone)]
pub struct SheetInfo {
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub columns: Vec<ColumnMeta>,
    pub merged_cells: Vec<MergedRange>,
    pub formulas: std::collections::HashMap<(usize, usize), String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellCoord {
    pub row: usize, // index in display_indices
    pub col: usize, // column index
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRange {
    pub start: CellCoord,
    pub end: CellCoord,
}

impl CellRange {
    pub fn single(coord: CellCoord) -> Self {
        Self {
            start: coord,
            end: coord,
        }
    }

    pub fn row_range(&self) -> (usize, usize) {
        (
            self.start.row.min(self.end.row),
            self.start.row.max(self.end.row),
        )
    }

    pub fn col_range(&self) -> (usize, usize) {
        (
            self.start.col.min(self.end.col),
            self.start.col.max(self.end.col),
        )
    }

    pub fn contains(&self, row: usize, col: usize) -> bool {
        let (min_r, max_r) = self.row_range();
        let (min_c, max_c) = self.col_range();
        row >= min_r && row <= max_r && col >= min_c && col <= max_c
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnResizeState {
    pub col_idx: usize,
    pub start_x: f32,
    pub initial_width: f32,
}

#[derive(Debug, Clone)]
pub struct SpreadsheetState {
    pub sheets: Vec<SheetInfo>,
    pub active_sheet: usize,
    pub display_indices: Vec<usize>,
    pub row_heights: Vec<f32>,
    pub prefix_heights: Vec<f32>,
    pub prefix_widths: Vec<f32>,
    pub selection: Option<CellRange>,
    pub is_dragging: bool,
    pub is_dragging_row_headers: bool,
    pub auto_scroll_delta_y: Option<f32>,
    pub auto_scroll_delta_x: Option<f32>,
    pub drag_last_cursor: iced::Point,
    pub sort_col: Option<usize>,
    pub sort_ascending: Option<bool>,
    pub search_visible: bool,
    pub search_query: String,
    pub search_info: String,
    pub search_matches: Vec<CellCoord>,
    pub search_match_index: usize,
    pub active_cell: Option<CellCoord>,
    pub custom_col_widths: std::collections::HashMap<usize, f32>,
    pub resizing_col: Option<ColumnResizeState>,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub total_content_width: f32,
    pub total_content_height: f32,
    pub scroll_controller: ScrollController,
    pub smooth_scroll: SmoothScrollState,
    pub scroll_controller_x: ScrollController,
    pub smooth_scroll_x: SmoothScrollState,
}

impl SpreadsheetState {
    pub fn selected_text(&self) -> Option<String> {
        let range = self.selection?;
        let sheet = self.sheets.get(self.active_sheet)?;
        crate::clipboard::build_tsv_text(sheet, &self.display_indices, range)
    }

    pub fn selected_html(&self) -> Option<String> {
        let range = self.selection?;
        let sheet = self.sheets.get(self.active_sheet)?;
        crate::clipboard::build_html_table(sheet, &self.display_indices, range)
    }

    pub fn active_cell_info(&self) -> Option<(String, String)> {
        let sheet = self.sheets.get(self.active_sheet)?;
        let coord = self
            .active_cell
            .or_else(|| self.selection.map(|s| s.start))?;
        let orig_idx = *self.display_indices.get(coord.row)?;
        let (resolved_row, resolved_col) = sheet
            .merged_cells
            .iter()
            .find(|m| {
                orig_idx >= m.start_row
                    && orig_idx <= m.end_row
                    && coord.col >= m.start_col
                    && coord.col <= m.end_col
            })
            .map_or((orig_idx, coord.col), |m| (m.start_row, m.start_col));
        let row_data = sheet.rows.get(resolved_row)?;
        let cell_text = sheet
            .formulas
            .get(&(resolved_row, resolved_col))
            .cloned()
            .unwrap_or_else(|| row_data.get(resolved_col).cloned().unwrap_or_default());
        let col_letter = crate::formatting::column_index_to_letter(resolved_col);
        let addr = format!("{col_letter}{}", resolved_row + 1);
        Some((addr, cell_text))
    }

    pub fn selection_stats(&self) -> Option<crate::stats::SelectionStats> {
        let range = self.selection?;
        let sheet = self.sheets.get(self.active_sheet)?;
        Some(crate::stats::calculate_selection_stats(
            sheet,
            &self.display_indices,
            range,
        ))
    }
}

impl Default for SpreadsheetState {
    fn default() -> Self {
        Self {
            sheets: Vec::new(),
            active_sheet: 0,
            display_indices: Vec::new(),
            row_heights: Vec::new(),
            prefix_heights: vec![0.0],
            prefix_widths: vec![0.0],
            selection: None,
            is_dragging: false,
            is_dragging_row_headers: false,
            auto_scroll_delta_y: None,
            auto_scroll_delta_x: None,
            drag_last_cursor: iced::Point::ORIGIN,
            sort_col: None,
            sort_ascending: None,
            search_visible: false,
            search_query: String::new(),
            search_info: String::new(),
            search_matches: Vec::new(),
            search_match_index: 0,
            active_cell: None,
            custom_col_widths: std::collections::HashMap::new(),
            resizing_col: None,
            scroll_x: 0.0,
            scroll_y: 0.0,
            viewport_width: 1000.0,
            viewport_height: 800.0,
            total_content_width: 0.0,
            total_content_height: 0.0,
            scroll_controller: ScrollController::default(),
            smooth_scroll: SmoothScrollState::default(),
            scroll_controller_x: ScrollController::default(),
            smooth_scroll_x: SmoothScrollState::default(),
        }
    }
}
