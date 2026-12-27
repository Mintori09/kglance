use std::path::Path;

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;
use crate::features::sheet::types::{ColumnMeta, ColumnType, MergedRange, SheetData};

const SAMPLE_SIZE_BYTES: usize = 8192;
const MAX_PREVIEW_ROWS: usize = 100_000;
pub const MIN_COLUMN_WIDTH: f32 = 60.0;
pub const MAX_COLUMN_WIDTH: f32 = 260.0;

/// Converts a 0-indexed column number to standard spreadsheet column letter(s) (0 -> "A", 25 -> "Z", 26 -> "AA", etc.).
pub use kglance_sheet::formatting::column_index_to_letter;

pub struct CsvParser;

impl PreviewParser for CsvParser {
    fn supported_extensions(&self) -> &[&str] {
        &["csv", "tsv", "tab"]
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let mmap = crate::core::MmapFile::open(path)
            .map_err(|e| ParseError::ParseFailed(e.to_string()))?;

        let sample_len = mmap.len().min(SAMPLE_SIZE_BYTES);
        let sample_buf = &mmap[..sample_len];

        let ext_hint = path.extension().and_then(|s| s.to_str());
        let delimiter = sniff_delimiter(sample_buf, ext_hint);

        let mut csv_reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(false)
            .flexible(true)
            .trim(csv::Trim::None)
            .from_reader(mmap.as_bytes());

        let est_rows = (mmap.len() / 64).clamp(16, MAX_PREVIEW_ROWS);
        let mut rows: Vec<Vec<String>> = Vec::with_capacity(est_rows);
        let mut record = csv::StringRecord::new();
        let mut expected_cols = 0usize;

        while rows.len() < MAX_PREVIEW_ROWS {
            match csv_reader.read_record(&mut record) {
                Ok(true) => {
                    let cap = record.len().max(expected_cols);
                    if expected_cols == 0 {
                        expected_cols = cap;
                    }
                    let mut row = Vec::with_capacity(cap);
                    for s in record.iter() {
                        row.push(s.trim().to_string());
                    }
                    rows.push(row);
                }
                Ok(false) => break,
                Err(_) => {
                    // Tolerant parsing: skip corrupted lines rather than aborting preview
                    continue;
                }
            }
        }

        let (headers, rows) = extract_headers_and_data(rows);

        let sheet_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Sheet1")
            .to_string();

        Ok(ParsedContent::Spreadsheet {
            sheets: vec![SheetData {
                name: sheet_name,
                headers,
                rows,
                merged_cells: Vec::new(),
                formulas: std::collections::HashMap::new(),
            }],
        })
    }
}

/// Sniffs whether the first row of a dataset is likely a header row.
pub fn sniff_has_headers(rows: &[Vec<String>]) -> bool {
    if rows.len() < 2 {
        return false;
    }

    let header_candidate = &rows[0];
    if header_candidate.is_empty() {
        return false;
    }

    let has_non_empty = header_candidate.iter().any(|c| !c.trim().is_empty());
    if !has_non_empty {
        return false;
    }

    // If any cell in row 0 is pure number, it's very unlikely to be a header
    let has_number_in_candidate = header_candidate
        .iter()
        .any(|c| !c.trim().is_empty() && c.trim().parse::<f64>().is_ok());

    if has_number_in_candidate {
        return false;
    }

    // Check if subsequent sample rows have numbers or dates where the candidate had text
    let sample = &rows[1..rows.len().min(10)];
    let mut data_has_numbers = false;

    for row in sample {
        for (col_idx, cell) in row.iter().enumerate() {
            let trimmed = cell.trim();
            if !trimmed.is_empty()
                && trimmed.parse::<f64>().is_ok()
                && header_candidate
                    .get(col_idx)
                    .is_some_and(|candidate| !candidate.trim().is_empty())
            {
                data_has_numbers = true;
                break;
            }
        }
        if data_has_numbers {
            break;
        }
    }

    if data_has_numbers {
        return true;
    }

    // Check if row 0 has unique non-empty string labels with reasonable length
    let unique_labels: std::collections::HashSet<&str> = header_candidate
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let non_empty_count = header_candidate
        .iter()
        .filter(|s| !s.trim().is_empty())
        .count();
    let all_short = header_candidate.iter().all(|s| s.chars().count() <= 60);

    non_empty_count >= 1 && unique_labels.len() == non_empty_count && all_short
}

/// Extracts header row and data rows from raw parsed records if a header row is present.
pub fn extract_headers_and_data(mut rows: Vec<Vec<String>>) -> (Vec<String>, Vec<Vec<String>>) {
    if rows.is_empty() {
        return (Vec::new(), Vec::new());
    }

    if sniff_has_headers(&rows) {
        let first_row = rows.remove(0);
        let max_cols = rows
            .iter()
            .map(|r| r.len())
            .max()
            .unwrap_or(first_row.len())
            .max(first_row.len());
        let mut headers = Vec::with_capacity(max_cols);
        for c in 0..max_cols {
            if let Some(h) = first_row.get(c).filter(|s| !s.trim().is_empty()) {
                headers.push(h.trim().to_string());
            } else {
                headers.push(column_index_to_letter(c));
            }
        }
        (headers, rows)
    } else {
        let max_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let headers: Vec<String> = (0..max_cols).map(column_index_to_letter).collect();
        (headers, rows)
    }
}

/// Sniffs the most likely delimiter from a raw byte sample.
pub fn sniff_delimiter(sample: &[u8], extension_hint: Option<&str>) -> u8 {
    if sample.is_empty() {
        return b',';
    }

    let candidates = *b",;\t|";
    let hint_delim = match extension_hint {
        Some("tsv" | "tab") => Some(b'\t'),
        Some("csv") => Some(b','),
        _ => None,
    };

    let mut best_delim = hint_delim.unwrap_or(b',');
    let mut best_score = -1.0f32;
    let mut record = csv::StringRecord::new();
    let mut row_counts = [0usize; 40];

    for delim in candidates {
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(delim)
            .has_headers(false)
            .flexible(true)
            .from_reader(sample);

        let mut num_rows = 0usize;
        let mut max_fields = 0usize;
        while num_rows < 40 {
            match rdr.read_record(&mut record) {
                Ok(true) => {
                    let len = record.len();
                    row_counts[num_rows] = len;
                    if len > max_fields {
                        max_fields = len;
                    }
                    num_rows += 1;
                }
                Ok(false) => break,
                Err(_) => continue,
            }
        }

        if num_rows == 0 || max_fields <= 1 {
            continue;
        }

        // Find mode of field counts across <= 40 rows without HashMap allocation
        let counts = &row_counts[..num_rows];
        let mut mode_count = 0usize;
        let mut mode_freq = 0usize;
        for (i, &cnt) in counts.iter().enumerate() {
            if cnt <= 1 {
                continue;
            }
            let freq = counts[i..].iter().filter(|&&c| c == cnt).count();
            if freq > mode_freq {
                mode_freq = freq;
                mode_count = cnt;
            }
        }

        if mode_count <= 1 {
            continue;
        }

        let consistency = mode_freq as f32 / num_rows as f32;
        let mut score = consistency * 100.0 + (mode_count as f32).min(20.0) * 8.0;

        if Some(delim) == hint_delim {
            score += 15.0;
        }

        if score > best_score {
            best_score = score;
            best_delim = delim;
        }
    }

    best_delim
}

/// Infers column types and computes proportional pixel widths from headers and sample rows.
pub fn infer_column_types_and_widths(headers: &[String], rows: &[Vec<String>]) -> Vec<ColumnMeta> {
    infer_column_types_and_widths_with_merges(headers, rows, &[])
}

/// Infers column types and computes Smart Column Sizing widths (P85, skipping merged origins and right-empty overflow cells).
pub fn infer_column_types_and_widths_with_merges(
    headers: &[String],
    rows: &[Vec<String>],
    merged_cells: &[MergedRange],
) -> Vec<ColumnMeta> {
    let col_count = headers.len().max(rows.first().map_or(0, Vec::len));
    let sample_rows = &rows[..rows.len().min(200)];

    let mut columns = Vec::with_capacity(col_count);

    for col_idx in 0..col_count {
        let name = headers
            .get(col_idx)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| column_index_to_letter(col_idx));

        let mut is_integer = true;
        let mut is_float = true;
        let mut is_date = true;
        let mut has_non_empty = false;
        let header_char_len = name.chars().count();
        let mut valid_char_lens: Vec<usize> = Vec::with_capacity(sample_rows.len());

        for (row_idx, row) in sample_rows.iter().enumerate() {
            if let Some(cell) = row.get(col_idx) {
                let trimmed = cell.trim();
                let char_len = if trimmed.is_ascii() {
                    trimmed.len()
                } else {
                    trimmed.chars().count()
                };

                if !trimmed.is_empty() {
                    has_non_empty = true;
                    if is_integer && trimmed.parse::<i64>().is_err() {
                        is_integer = false;
                    }
                    if is_float && trimmed.parse::<f64>().is_err() {
                        is_float = false;
                    }
                    if is_date && try_parse_date_or_datetime(trimmed).is_none() {
                        is_date = false;
                    }

                    let is_merged_origin = merged_cells.iter().any(|m| {
                        m.start_row == row_idx && m.start_col == col_idx && m.end_col > m.start_col
                    });
                    let is_right_empty_overflow = char_len > 20
                        && row
                            .get(col_idx + 1..)
                            .is_some_and(|right| right.iter().all(|c| c.trim().is_empty()));

                    if !is_merged_origin && !is_right_empty_overflow {
                        valid_char_lens.push(char_len);
                    }
                }
            }
        }

        let col_type = if !has_non_empty {
            ColumnType::Empty
        } else if is_integer {
            ColumnType::Integer
        } else if is_float {
            ColumnType::Float
        } else if is_date {
            ColumnType::Date
        } else {
            ColumnType::Text
        };

        let p85_data_char_len = if valid_char_lens.is_empty() {
            0
        } else {
            valid_char_lens.sort_unstable();
            let idx = ((valid_char_lens.len() - 1) as f32 * 0.85).round() as usize;
            valid_char_lens[idx]
        };

        // Header contributes up to 30 chars, data uses P85 of valid cells
        let effective_char_len = header_char_len.min(30).max(p85_data_char_len);
        let estimated_width =
            ((effective_char_len as f32 * 8.0) + 24.0).clamp(MIN_COLUMN_WIDTH, MAX_COLUMN_WIDTH);

        columns.push(ColumnMeta {
            name,
            col_type,
            width: estimated_width,
        });
    }

    columns
}

/// Parses a date or datetime string into a normalized sortable timestamp (seconds from epoch approximation).
/// Supports ISO (YYYY-MM-DD), DMY (DD/MM/YYYY or DD-MM-YYYY), and optional time components (HH:MM:SS).
pub fn try_parse_date_or_datetime(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 8 || !s.is_ascii() {
        return None;
    }

    // Split date and optional time component
    let mut parts = s.split(|c: char| c.is_whitespace() || c == 'T');
    let date_part = parts.next()?;
    let time_part = parts.next();

    let (year, month, day) = parse_date_components(date_part)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(1000..=9999).contains(&year) {
        return None;
    }

    let (hour, min, sec) = if let Some(tp) = time_part {
        parse_time_components(tp)?
    } else {
        (0, 0, 0)
    };

    if hour > 23 || min > 59 || sec > 59 {
        return None;
    }

    // Days since epoch approximation (enough for exact ordering)
    let y = year as i64;
    let m = month as i64;
    let d = day as i64;

    // Approximate cumulative days
    let days = y * 365 + (y / 4) - (y / 100) + (y / 400) + (m * 30) + d;
    let seconds = days * 86400 + (hour as i64 * 3600) + (min as i64 * 60) + (sec as i64);
    Some(seconds)
}

fn parse_date_components(date_str: &str) -> Option<(u32, u32, u32)> {
    if date_str.contains('-') {
        let mut segs = date_str.split('-');
        let first = segs.next()?;
        let second = segs.next()?;
        let third = segs.next()?;
        if segs.next().is_some() {
            return None;
        }

        // YYYY-MM-DD
        if first.len() == 4 {
            let y = first.parse().ok()?;
            let m = second.parse().ok()?;
            let d = third.parse().ok()?;
            Some((y, m, d))
        } else if third.len() == 4 {
            // DD-MM-YYYY
            let d = first.parse().ok()?;
            let m = second.parse().ok()?;
            let y = third.parse().ok()?;
            Some((y, m, d))
        } else {
            None
        }
    } else if date_str.contains('/') {
        let mut segs = date_str.split('/');
        let first = segs.next()?;
        let second = segs.next()?;
        let third = segs.next()?;
        if segs.next().is_some() {
            return None;
        }

        if third.len() == 4 {
            // DD/MM/YYYY
            let d = first.parse().ok()?;
            let m = second.parse().ok()?;
            let y = third.parse().ok()?;
            Some((y, m, d))
        } else if first.len() == 4 {
            // YYYY/MM/DD
            let y = first.parse().ok()?;
            let m = second.parse().ok()?;
            let d = third.parse().ok()?;
            Some((y, m, d))
        } else {
            None
        }
    } else {
        None
    }
}

fn parse_time_components(time_str: &str) -> Option<(u32, u32, u32)> {
    let mut parts = time_str.split(':');
    let h = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let s = if let Some(sec_str) = parts.next() {
        // Strip any millisecond/subsecond fraction
        let sec_cleaned = sec_str.split('.').next().unwrap_or(sec_str);
        sec_cleaned.parse().ok()?
    } else {
        0
    };
    Some((h, m, s))
}
