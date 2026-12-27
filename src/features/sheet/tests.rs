use crate::app::KglanceApp;
use crate::core::PreviewData;
use crate::features::common::parser::traits::PreviewParser;
use crate::features::common::parser::types::ParsedContent;
use crate::features::sheet::formatting::format_number_with_commas;
use crate::features::sheet::parser::{
    CsvParser, MAX_COLUMN_WIDTH, MIN_COLUMN_WIDTH, column_index_to_letter,
    infer_column_types_and_widths, infer_column_types_and_widths_with_merges, sniff_delimiter,
};
use crate::features::sheet::types::{
    CellCoord, CellRange, ColumnMeta, ColumnType, SheetInfo, SpreadsheetState,
};
use crate::features::sheet::update::{
    compute_prefix_widths, handle_auto_scroll_tick, handle_cell_entered, handle_cell_pressed,
    handle_cell_released, handle_row_header_entered, handle_row_header_pressed,
    handle_sheet_tab_clicked, handle_smooth_scroll_tick, handle_wheel_scrolled, populate_state,
    recompute_display_indices,
};
use crate::features::sheet::view::{
    CELL_TEXT_SIZE, COL_SPACING, ROW_HEIGHT, ROW_NUMBER_COL_WIDTH, ROW_STEP, ROWS_LIST_SPACING,
    compute_csv_column_window, compute_csv_virtual_window, estimate_row_height, view_spreadsheet,
};
use crate::ui::theme::AppTheme;
use std::io::Write;
use std::time::Instant;
use tempfile::NamedTempFile;

fn make_uniform_prefix_heights(total_rows: usize, row_step: f32) -> Vec<f32> {
    let mut prefix = Vec::with_capacity(total_rows + 1);
    let mut acc = 0.0;
    prefix.push(acc);
    for _ in 0..total_rows {
        acc += row_step;
        prefix.push(acc);
    }
    prefix
}

#[test]
fn test_column_index_to_letter() {
    assert_eq!(column_index_to_letter(0), "A");
    assert_eq!(column_index_to_letter(1), "B");
    assert_eq!(column_index_to_letter(25), "Z");
    assert_eq!(column_index_to_letter(26), "AA");
    assert_eq!(column_index_to_letter(27), "AB");
    assert_eq!(column_index_to_letter(51), "AZ");
    assert_eq!(column_index_to_letter(52), "BA");
    assert_eq!(column_index_to_letter(701), "ZZ");
    assert_eq!(column_index_to_letter(702), "AAA");
}

#[test]
fn test_number_formatting_with_commas() {
    assert_eq!(format_number_with_commas("12500.5"), "12,500.5");
    assert_eq!(format_number_with_commas("35600.75"), "35,600.75");
    assert_eq!(format_number_with_commas("450"), "450");
    assert_eq!(format_number_with_commas("1200"), "1,200");
    assert_eq!(format_number_with_commas("1000000"), "1,000,000");
    assert_eq!(format_number_with_commas("-9876543.21"), "-9,876,543.21");
    assert_eq!(format_number_with_commas("KB-001"), "KB-001");
    assert_eq!(format_number_with_commas("hello"), "hello");
    assert_eq!(format_number_with_commas("12.34"), "12.34");
}

#[test]
fn test_compute_csv_virtual_window_empty() {
    let prefix = vec![0.0];
    let win = compute_csv_virtual_window(&prefix, 0.0, 800.0);
    assert_eq!(win.visible_start, 0);
    assert_eq!(win.visible_end, 0);
    assert_eq!(win.top_spacer_height, 0.0);
    assert_eq!(win.bottom_spacer_height, 0.0);
}

#[test]
fn test_compute_csv_virtual_window_small_table() {
    let prefix = make_uniform_prefix_heights(10, ROW_STEP);
    let win = compute_csv_virtual_window(&prefix, 0.0, 600.0);
    assert_eq!(win.visible_start, 0);
    assert_eq!(win.visible_end, 10);
    assert_eq!(win.top_spacer_height, 0.0);
    assert_eq!(win.bottom_spacer_height, 0.0);
}

#[test]
fn test_compute_csv_virtual_window_large_invariance() {
    let total_rows = 5000;
    let prefix = make_uniform_prefix_heights(total_rows, ROW_STEP);
    let expected_total_height = *prefix.last().unwrap();

    for scroll_y in [0.0, 300.0, 1500.0, 15000.0, 140000.0] {
        let win = compute_csv_virtual_window(&prefix, scroll_y, 800.0);
        assert!(win.visible_start <= win.visible_end);
        assert!(win.visible_end <= total_rows);

        let rendered_height = prefix[win.visible_end] - prefix[win.visible_start];
        let sum_height = win.top_spacer_height + rendered_height + win.bottom_spacer_height;

        assert!(
            (sum_height - expected_total_height).abs() < 0.01,
            "Height mismatch at scroll_y {scroll_y}: sum {sum_height} vs expected {expected_total_height}"
        );
    }
}

#[test]
fn test_compute_csv_virtual_window_variable_heights() {
    let mut heights = Vec::new();
    let mut prefix = vec![0.0];
    let mut acc = 0.0;
    for i in 0..1000 {
        let h = if i % 5 == 0 { 120.0 } else { 26.0 };
        heights.push(h);
        acc += h + ROWS_LIST_SPACING;
        prefix.push(acc);
    }
    let total_h = acc;

    for scroll_y in [0.0, 250.0, 1200.0, 8000.0, 25000.0] {
        let win = compute_csv_virtual_window(&prefix, scroll_y, 800.0);
        assert!(win.visible_start <= win.visible_end);
        assert!(win.visible_end <= 1000);

        let rendered_height = prefix[win.visible_end] - prefix[win.visible_start];
        let sum_height = win.top_spacer_height + rendered_height + win.bottom_spacer_height;

        assert!(
            (sum_height - total_h).abs() < 0.01,
            "Variable height mismatch at scroll_y {scroll_y}: sum {sum_height} vs expected {total_h}"
        );
    }
}

#[test]
fn test_estimate_row_height() {
    let columns = vec![
        ColumnMeta {
            name: "Col1".to_string(),
            col_type: ColumnType::Text,
            width: 150.0,
        },
        ColumnMeta {
            name: "Col2".to_string(),
            col_type: ColumnType::Text,
            width: 200.0,
        },
    ];

    let short_row = vec!["Short".to_string(), "123".to_string()];
    let short_h = estimate_row_height(&short_row, &columns, CELL_TEXT_SIZE);
    assert_eq!(short_h, ROW_HEIGHT);

    let long_text = "This is a very long paragraph inside this cell.".to_string();
    let long_row = vec!["Title".to_string(), long_text];
    let long_h = estimate_row_height(&long_row, &columns, CELL_TEXT_SIZE);
    assert!(long_h > ROW_HEIGHT);
}

#[test]
fn test_compute_csv_virtual_window_bottom_boundary() {
    let total_rows = 1000;
    let prefix = make_uniform_prefix_heights(total_rows, ROW_STEP);
    let total_h = *prefix.last().unwrap();
    let vh = 600.0;
    let scroll_y = total_h - vh;

    let win = compute_csv_virtual_window(&prefix, scroll_y, vh);
    assert_eq!(win.visible_end, total_rows);
    assert_eq!(win.bottom_spacer_height, 0.0);
    assert!(win.top_spacer_height > 0.0);
}

#[test]
fn test_sniff_delimiter_variants() {
    let csv_sample = b"name,age,city\nAlice,30,Hanoi\nBob,25,Da Nang\n";
    assert_eq!(sniff_delimiter(csv_sample, Some("csv")), b',');

    let semicolon_sample = b"name;age;city\nAlice;30;Hanoi\nBob;25;Da Nang\n";
    assert_eq!(sniff_delimiter(semicolon_sample, None), b';');

    let tsv_sample = b"name\tage\tcity\nAlice\t30\tHanoi\nBob\t25\tDa Nang\n";
    assert_eq!(sniff_delimiter(tsv_sample, Some("tsv")), b'\t');

    let pipe_sample = b"name|age|city\nAlice|30|Hanoi\nBob|25|Da Nang\n";
    assert_eq!(sniff_delimiter(pipe_sample, None), b'|');
}

#[test]
fn test_infer_column_types() {
    let headers = vec![
        "A".to_string(),
        "B".to_string(),
        "C".to_string(),
        "D".to_string(),
    ];
    let rows = vec![
        vec![
            "Alice".to_string(),
            "25".to_string(),
            "98.5".to_string(),
            "".to_string(),
        ],
        vec![
            "Bob".to_string(),
            "30".to_string(),
            "88.0".to_string(),
            "".to_string(),
        ],
        vec![
            "Charlie".to_string(),
            "45".to_string(),
            "76.25".to_string(),
            "".to_string(),
        ],
    ];

    let cols = infer_column_types_and_widths(&headers, &rows);
    assert_eq!(cols.len(), 4);
    assert_eq!(cols[0].col_type, ColumnType::Text);
    assert_eq!(cols[1].col_type, ColumnType::Integer);
    assert_eq!(cols[2].col_type, ColumnType::Float);
    assert_eq!(cols[3].col_type, ColumnType::Empty);
}

#[test]
fn test_date_column_inference_and_sorting() {
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows = vec![
        vec!["30/11/2025".to_string(), "End of Nov".to_string()],
        vec!["2025-01-12".to_string(), "Jan 12".to_string()],
        vec![
            "06/12/2025 11:07:33".to_string(),
            "Dec 6 Morning".to_string(),
        ],
        vec!["08/12/2025 21:00:27".to_string(), "Dec 8 Night".to_string()],
        vec!["2025-09-13".to_string(), "Sep 13".to_string()],
    ];

    let cols = infer_column_types_and_widths(&headers, &rows);
    assert_eq!(cols[0].col_type, ColumnType::Date);
    assert_eq!(cols[1].col_type, ColumnType::Text);

    let sheet = SheetInfo {
        name: "TestDate".to_string(),
        headers,
        rows,
        columns: cols,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let sorted_asc = recompute_display_indices(&sheet, "", Some(0), Some(true));
    assert_eq!(sorted_asc, vec![1, 4, 0, 2, 3]);

    let sorted_desc = recompute_display_indices(&sheet, "", Some(0), Some(false));
    assert_eq!(sorted_desc, vec![3, 2, 0, 4, 1]);
}

#[test]
fn test_numeric_sorting_and_filtering() {
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows = vec![
        vec!["Alice".to_string(), "2".to_string()],
        vec!["Bob".to_string(), "100".to_string()],
        vec!["Charlie".to_string(), "20".to_string()],
        vec!["Dave".to_string(), "10".to_string()],
    ];
    let columns = vec![
        ColumnMeta {
            name: "A".to_string(),
            col_type: ColumnType::Text,
            width: 100.0,
        },
        ColumnMeta {
            name: "B".to_string(),
            col_type: ColumnType::Integer,
            width: 80.0,
        },
    ];

    let sheet = SheetInfo {
        name: "Sheet1".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let sorted_asc = recompute_display_indices(&sheet, "", Some(1), Some(true));
    assert_eq!(sorted_asc, vec![0, 3, 2, 1]);

    let sorted_desc = recompute_display_indices(&sheet, "", Some(1), Some(false));
    assert_eq!(sorted_desc, vec![1, 2, 3, 0]);

    let filtered = recompute_display_indices(&sheet, "e", None, None);
    assert_eq!(filtered, vec![0, 2, 3]);
}

#[test]
fn test_csv_parser_rfc4180_quotes_and_multiline() {
    let mut temp = NamedTempFile::new().unwrap();
    let csv_data = "name,description,count\n\
                    \"Alice, Jr.\",\"Likes apples, oranges\",10\n\
                    \"Bob \"\"The Builder\"\"\",\"Works with\nmultiline tools\",5\n";
    temp.write_all(csv_data.as_bytes()).unwrap();

    let parser = CsvParser;
    let res = parser.parse(temp.path()).unwrap();

    if let ParsedContent::Spreadsheet { sheets } = res {
        assert_eq!(sheets.len(), 1);
        let sheet = &sheets[0];
        assert_eq!(
            sheet.headers,
            vec![
                "name".to_string(),
                "description".to_string(),
                "count".to_string()
            ]
        );
        assert_eq!(sheet.rows.len(), 2);
        assert_eq!(sheet.rows[0][0], "Alice, Jr.");
        assert_eq!(sheet.rows[0][1], "Likes apples, oranges");
        assert_eq!(sheet.rows[0][2], "10");
        assert_eq!(sheet.rows[1][0], "Bob \"The Builder\"");
        assert_eq!(sheet.rows[1][1], "Works with\nmultiline tools");
        assert_eq!(sheet.rows[1][2], "5");
    } else {
        panic!("Expected ParsedContent::Spreadsheet");
    }
}

#[test]
fn test_csv_parser_without_headers() {
    let mut temp = NamedTempFile::new().unwrap();
    let csv_data = "10,20,30\n\
                    40,50,60\n";
    temp.write_all(csv_data.as_bytes()).unwrap();

    let parser = CsvParser;
    let res = parser.parse(temp.path()).unwrap();

    if let ParsedContent::Spreadsheet { sheets } = res {
        assert_eq!(sheets.len(), 1);
        let sheet = &sheets[0];
        assert_eq!(
            sheet.headers,
            vec!["A".to_string(), "B".to_string(), "C".to_string()]
        );
        assert_eq!(sheet.rows.len(), 2);
        assert_eq!(sheet.rows[0][0], "10");
        assert_eq!(sheet.rows[1][0], "40");
    } else {
        panic!("Expected ParsedContent::Spreadsheet");
    }
}

#[test]
fn test_bottom_sheet_tab_switching() {
    let sheet1 = SheetInfo {
        name: "So Sánh Giá Các Shop".to_string(),
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
        headers: vec!["A".to_string(), "B".to_string()],
        rows: vec![vec!["Row1".to_string(), "100".to_string()]],
        columns: vec![
            ColumnMeta {
                name: "A".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
            ColumnMeta {
                name: "B".to_string(),
                col_type: ColumnType::Integer,
                width: 80.0,
            },
        ],
    };
    let sheet2 = SheetInfo {
        name: "Danh Sách Toàn Bộ Dịch Vụ".to_string(),
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
        headers: vec!["A".to_string(), "B".to_string(), "C".to_string()],
        rows: vec![vec![
            "Service1".to_string(),
            "Active".to_string(),
            "2026".to_string(),
        ]],
        columns: vec![
            ColumnMeta {
                name: "A".to_string(),
                col_type: ColumnType::Text,
                width: 120.0,
            },
            ColumnMeta {
                name: "B".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
            ColumnMeta {
                name: "C".to_string(),
                col_type: ColumnType::Integer,
                width: 80.0,
            },
        ],
    };

    let mut app = KglanceApp::default();
    populate_state(&mut app.state, &[sheet1.clone(), sheet2.clone()], 0);
    assert_eq!(app.state.spreadsheet.active_sheet, 0);
    assert_eq!(app.state.spreadsheet.display_indices.len(), 1);

    // Switch to tab 1
    let _ = handle_sheet_tab_clicked(&mut app, 1);
    assert_eq!(app.state.spreadsheet.active_sheet, 1);
    assert_eq!(app.state.spreadsheet.sheets.len(), 2);
    assert_eq!(app.state.spreadsheet.display_indices.len(), 1);

    // Verify multi-sheet view rendering compiles and produces elements
    {
        let _element_multi = view_spreadsheet(
            &app.state.spreadsheet,
            app.state.font_size,
            AppTheme::Dark,
            None,
        );
    }

    // Verify single-sheet view rendering without tabs
    populate_state(&mut app.state, &[sheet1], 0);
    assert_eq!(app.state.spreadsheet.sheets.len(), 1);
    let _element_single = view_spreadsheet(
        &app.state.spreadsheet,
        app.state.font_size,
        AppTheme::Dark,
        None,
    );
}

#[test]
fn test_spreadsheet_smooth_scroll_and_touchpad_inertia() {
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows: Vec<Vec<String>> = (0..100)
        .map(|i| vec![format!("Row {i}"), format!("Val {i}")])
        .collect();
    let columns = vec![
        ColumnMeta {
            name: "A".to_string(),
            col_type: ColumnType::Text,
            width: 150.0,
        },
        ColumnMeta {
            name: "B".to_string(),
            col_type: ColumnType::Text,
            width: 150.0,
        },
    ];
    let sheet = SheetInfo {
        name: "Sheet1".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let mut app = KglanceApp::default();
    populate_state(&mut app.state, std::slice::from_ref(&sheet), 0);
    app.set_content(PreviewData::Spreadsheet {
        sheets: vec![sheet],
        active_sheet: 0,
    });

    // 1. Discrete mouse wheel scroll (vertical)
    let _ = handle_wheel_scrolled(
        &mut app,
        iced::mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
    );
    assert!(app.state.spreadsheet.smooth_scroll.is_animating());
    assert!(app.is_active_smooth_scrolling());

    // Advance tick
    let now = Instant::now() + std::time::Duration::from_millis(16);
    let _ = handle_smooth_scroll_tick(&mut app, now);
    assert!(app.state.spreadsheet.scroll_y > 0.0);

    // 2. Touchpad motion and fling inertia (vertical)
    let extent = crate::core::scroll::ViewportExtent {
        content_height: app.state.spreadsheet.total_content_height,
        viewport_height: app.state.spreadsheet.viewport_height,
    };
    app.state.spreadsheet.scroll_y = 500.0;
    app.state.spreadsheet.smooth_scroll.stop(500.0);
    app.state.spreadsheet.scroll_controller.stop(500.0);

    let mut t = Instant::now();
    for i in 1..=6 {
        t += std::time::Duration::from_millis(8);
        app.state.spreadsheet.scroll_controller.handle_input(
            crate::core::scroll::ScrollInput::Motion {
                delta_x: 0.0,
                delta_y: (i * 15) as f32,
                time: t,
            },
            extent,
        );
    }
    assert_eq!(
        app.state.spreadsheet.scroll_controller.state(),
        crate::core::scroll::GestureState::Dragging
    );
    assert!(app.is_active_smooth_scrolling());

    // Trigger fling release
    app.state.spreadsheet.scroll_controller.handle_input(
        crate::core::scroll::ScrollInput::End {
            time: t + std::time::Duration::from_millis(5),
        },
        extent,
    );
    assert_eq!(
        app.state.spreadsheet.scroll_controller.state(),
        crate::core::scroll::GestureState::Flinging
    );
    assert!(app.state.spreadsheet.scroll_controller.is_animating());

    // 3. Shift + Wheel scroll (horizontal)
    app.state.spreadsheet.viewport_width = 200.0;
    app.shift_held = true;
    let _ = handle_wheel_scrolled(
        &mut app,
        iced::mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
    );
    assert!(app.state.spreadsheet.smooth_scroll_x.is_animating());
    assert!(app.is_active_smooth_scrolling());
    app.shift_held = false;

    // 4. Native discrete horizontal wheel scroll
    app.state.spreadsheet.smooth_scroll_x.stop(0.0);
    let _ = handle_wheel_scrolled(
        &mut app,
        iced::mouse::ScrollDelta::Lines { x: -1.0, y: 0.0 },
    );
    assert!(app.state.spreadsheet.smooth_scroll_x.is_animating());

    // 5. Horizontal touchpad gesture fling inertia
    let extent_x = crate::core::scroll::ViewportExtent {
        content_height: app.state.spreadsheet.total_content_width,
        viewport_height: app.state.spreadsheet.viewport_width,
    };
    app.state.spreadsheet.scroll_x = 50.0;
    app.state.spreadsheet.smooth_scroll_x.stop(50.0);
    app.state.spreadsheet.scroll_controller_x.stop(50.0);

    let mut tx = Instant::now();
    for i in 1..=6 {
        tx += std::time::Duration::from_millis(8);
        app.state.spreadsheet.scroll_controller_x.handle_input(
            crate::core::scroll::ScrollInput::Motion {
                delta_x: 0.0,
                delta_y: (i * 20) as f32,
                time: tx,
            },
            extent_x,
        );
    }
    assert_eq!(
        app.state.spreadsheet.scroll_controller_x.state(),
        crate::core::scroll::GestureState::Dragging
    );
    assert!(app.is_active_smooth_scrolling());

    app.state.spreadsheet.scroll_controller_x.handle_input(
        crate::core::scroll::ScrollInput::End {
            time: tx + std::time::Duration::from_millis(5),
        },
        extent_x,
    );
    assert_eq!(
        app.state.spreadsheet.scroll_controller_x.state(),
        crate::core::scroll::GestureState::Flinging
    );
    assert!(app.state.spreadsheet.scroll_controller_x.is_animating());

    // 6. Simultaneous 2D animation tick
    let tick_time = tx + std::time::Duration::from_millis(16);
    let _ = handle_smooth_scroll_tick(&mut app, tick_time);
    assert!(app.state.spreadsheet.scroll_x != 50.0 || app.state.spreadsheet.scroll_y != 0.0);
}

#[test]
fn test_sheet_wheel_scroll_interrupts_active_kinetic_scroll() {
    let mut app = crate::app::test_util::test_app(None);
    app.state.spreadsheet.viewport_height = 800.0;
    app.state.spreadsheet.viewport_width = 1000.0;
    app.state.spreadsheet.total_content_height = 6000.0;
    app.state.spreadsheet.total_content_width = 4000.0;
    app.state.spreadsheet.scroll_y = 100.0;
    app.state.spreadsheet.scroll_x = 100.0;

    // 1. Start kinetic fling on both axes
    app.state
        .spreadsheet
        .scroll_controller
        .start_kinetic(100.0, 1500.0, 5200.0);
    app.state
        .spreadsheet
        .scroll_controller_x
        .start_kinetic(100.0, 1200.0, 3000.0);
    assert!(app.state.spreadsheet.scroll_controller.is_animating());
    assert!(app.state.spreadsheet.scroll_controller_x.is_animating());

    // 2. User turns the mouse wheel (Lines)
    let delta = iced::mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 };
    let _ = handle_wheel_scrolled(&mut app, delta);

    // Active kinetic flings must be cancelled
    assert!(!app.state.spreadsheet.scroll_controller.is_animating());
    assert!(!app.state.spreadsheet.scroll_controller_x.is_animating());
    assert!(app.state.spreadsheet.smooth_scroll.is_animating());

    // 3. Frame tick must advance smooth scroll, NOT kinetic fling
    let now = std::time::Instant::now();
    let _ = handle_smooth_scroll_tick(&mut app, now);
    assert!(!app.state.spreadsheet.scroll_controller.is_animating());
    assert!(app.state.spreadsheet.scroll_y > 100.0);
}

#[test]
fn test_spreadsheet_wheel_scrolled_when_smooth_scroll_disabled() {
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows: Vec<Vec<String>> = (0..100)
        .map(|i| vec![format!("Row {i}"), format!("Val {i}")])
        .collect();
    let columns = vec![
        ColumnMeta {
            name: "A".to_string(),
            col_type: ColumnType::Text,
            width: 150.0,
        },
        ColumnMeta {
            name: "B".to_string(),
            col_type: ColumnType::Text,
            width: 150.0,
        },
    ];
    let sheet = SheetInfo {
        name: "Sheet1".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let mut app = KglanceApp::default();
    populate_state(&mut app.state, std::slice::from_ref(&sheet), 0);
    app.set_content(PreviewData::Spreadsheet {
        sheets: vec![sheet],
        active_sheet: 0,
    });
    app.state.spreadsheet.viewport_width = 800.0;
    app.state.spreadsheet.viewport_height = 600.0;
    app.state.spreadsheet.total_content_width = 3000.0;
    app.state.spreadsheet.total_content_height = 5000.0;
    app.state.spreadsheet.scroll_x = 0.0;
    app.state.spreadsheet.scroll_y = 100.0;
    app.state.config.scroll.smooth_scroll_enabled = false;
    app.state.apply_scroll_controllers();

    // Scroll down 1 notch and right 1 notch (step_y = 90.0, step_x = 120.0) -> scroll_y = 190.0, scroll_x = 120.0
    let delta = iced::mouse::ScrollDelta::Lines { x: -1.0, y: -1.0 };
    let _ = handle_wheel_scrolled(&mut app, delta);

    assert_eq!(app.state.spreadsheet.scroll_y, 190.0);
    assert!((app.state.spreadsheet.scroll_x - 120.0).abs() < 1e-4);
    assert!(!app.state.spreadsheet.smooth_scroll.is_animating());
    assert!(!app.state.spreadsheet.smooth_scroll_x.is_animating());
    assert_eq!(app.state.spreadsheet.smooth_scroll.position_y(), 190.0);
    assert!((app.state.spreadsheet.smooth_scroll_x.position_y() - 120.0).abs() < 1e-4);

    // Clamping: Scroll up and left past 0.0 clamps both axes to 0.0
    let delta_up_left_excess = iced::mouse::ScrollDelta::Lines { x: 10.0, y: 10.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_up_left_excess);
    assert_eq!(app.state.spreadsheet.scroll_y, 0.0);
    assert_eq!(app.state.spreadsheet.scroll_x, 0.0);
    assert!(!app.state.spreadsheet.smooth_scroll.is_animating());
    assert!(!app.state.spreadsheet.smooth_scroll_x.is_animating());
    assert_eq!(app.state.spreadsheet.smooth_scroll.position_y(), 0.0);
    assert_eq!(app.state.spreadsheet.smooth_scroll_x.position_y(), 0.0);

    // Shift + Wheel vertical scroll redirects to horizontal scroll
    app.shift_held = true;
    let delta_shift = iced::mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_shift);
    assert_eq!(app.state.spreadsheet.scroll_y, 0.0);
    assert!((app.state.spreadsheet.scroll_x - 120.0).abs() < 1e-4);
    assert!(!app.state.spreadsheet.smooth_scroll.is_animating());
    assert!(!app.state.spreadsheet.smooth_scroll_x.is_animating());
    assert_eq!(app.state.spreadsheet.smooth_scroll.position_y(), 0.0);
    assert!((app.state.spreadsheet.smooth_scroll_x.position_y() - 120.0).abs() < 1e-4);
    app.shift_held = false;
}

#[test]
fn test_compute_csv_column_window_empty() {
    let prefix = vec![0.0];
    let win = compute_csv_column_window(&prefix, 0.0, 1000.0, ROW_NUMBER_COL_WIDTH);
    assert_eq!(win.visible_start, 0);
    assert_eq!(win.visible_end, 0);
    assert_eq!(win.left_spacer_width, 0.0);
    assert_eq!(win.right_spacer_width, 0.0);
}

#[test]
fn test_compute_csv_column_window_invariance() {
    let cols: Vec<ColumnMeta> = (0..50)
        .map(|i| ColumnMeta {
            name: column_index_to_letter(i),
            col_type: ColumnType::Text,
            width: 120.0,
        })
        .collect();
    let prefix = compute_prefix_widths(&cols, CELL_TEXT_SIZE);
    let total_width = *prefix.last().unwrap();

    for scroll_x in [0.0, 50.0, 300.0, 1500.0, 5000.0] {
        let win = compute_csv_column_window(&prefix, scroll_x, 1000.0, ROW_NUMBER_COL_WIDTH);
        assert!(win.visible_start <= win.visible_end);
        assert!(win.visible_end <= 50);

        let rendered_width = prefix[win.visible_end] - prefix[win.visible_start];
        let left_part = if win.visible_start > 0 {
            win.left_spacer_width + COL_SPACING
        } else {
            0.0
        };
        let right_part = if win.visible_end < 50 {
            win.right_spacer_width + COL_SPACING
        } else {
            0.0
        };
        let sum_width = left_part + rendered_width + right_part;
        assert!(
            (sum_width - total_width).abs() < 0.01,
            "Width mismatch at scroll_x {scroll_x}: sum {sum_width} vs expected {total_width}"
        );
    }
}

#[test]
fn test_cell_drag_selection_and_clipboard_text() {
    let mut app = KglanceApp::default();
    let headers = vec!["A".to_string(), "B".to_string(), "C".to_string()];
    let rows = vec![
        vec![
            "Alice".to_string(),
            "30".to_string(),
            "Developer".to_string(),
        ],
        vec!["Bob".to_string(), "25".to_string(), "Designer".to_string()],
        vec![
            "Charlie".to_string(),
            "35".to_string(),
            "Manager".to_string(),
        ],
    ];
    let columns = infer_column_types_and_widths(&headers, &rows);
    let sheet = SheetInfo {
        name: "TestDrag".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };
    populate_state(&mut app.state, &[sheet], 0);

    // 1. Mouse down on row 0, col 1 (Age: 30)
    let _ = handle_cell_pressed(&mut app, 0, 1);
    assert!(app.state.spreadsheet.is_dragging);
    assert_eq!(
        app.state.spreadsheet.selection,
        Some(CellRange {
            start: CellCoord { row: 0, col: 1 },
            end: CellCoord { row: 0, col: 1 },
        })
    );

    // 2. Drag to row 1, col 2 (Role: Designer)
    let _ = handle_cell_entered(&mut app, 1, 2);
    assert_eq!(
        app.state.spreadsheet.selection,
        Some(CellRange {
            start: CellCoord { row: 0, col: 1 },
            end: CellCoord { row: 1, col: 2 },
        })
    );

    // 3. Mouse release
    let _ = handle_cell_released(&mut app);
    assert!(!app.state.spreadsheet.is_dragging);
    assert_eq!(
        app.state.spreadsheet.selection,
        Some(CellRange {
            start: CellCoord { row: 0, col: 1 },
            end: CellCoord { row: 1, col: 2 },
        })
    );

    // 4. Verify TSV clipboard text extraction: 2x2 rectangular block
    let copied = app.state.spreadsheet.selected_text().unwrap();
    assert_eq!(copied, "30\tDeveloper\n25\tDesigner");
}

#[test]
fn test_row_header_drag_selection() {
    let mut app = KglanceApp::default();
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows = vec![
        vec!["A1".to_string(), "B1".to_string()],
        vec!["A2".to_string(), "B2".to_string()],
        vec!["A3".to_string(), "B3".to_string()],
    ];
    let columns = infer_column_types_and_widths(&headers, &rows);
    let sheet = SheetInfo {
        name: "TestRowDrag".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };
    populate_state(&mut app.state, &[sheet], 0);

    // 1. Mouse down on row header 1 (2nd data row)
    let _ = handle_row_header_pressed(&mut app, 1);
    assert!(app.state.spreadsheet.is_dragging_row_headers);
    assert_eq!(
        app.state.spreadsheet.selection,
        Some(CellRange {
            start: CellCoord { row: 1, col: 0 },
            end: CellCoord { row: 1, col: 1 },
        })
    );

    // 2. Drag row header down to row 2
    let _ = handle_row_header_entered(&mut app, 2);
    assert_eq!(
        app.state.spreadsheet.selection,
        Some(CellRange {
            start: CellCoord { row: 1, col: 0 },
            end: CellCoord { row: 2, col: 1 },
        })
    );

    // 3. Release
    let _ = handle_cell_released(&mut app);
    assert!(!app.state.spreadsheet.is_dragging_row_headers);

    let copied = app.state.spreadsheet.selected_text().unwrap();
    assert_eq!(copied, "A2\tB2\nA3\tB3");
}

#[test]
fn test_spreadsheet_drag_auto_scroll() {
    let mut app = KglanceApp::default();
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows: Vec<Vec<String>> = (0..100)
        .map(|i| vec![format!("A{i}"), format!("B{i}")])
        .collect();
    let columns = infer_column_types_and_widths(&headers, &rows);
    let sheet = SheetInfo {
        name: "TestScroll".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };
    populate_state(&mut app.state, &[sheet], 0);

    // Initial state
    app.state.spreadsheet.viewport_height = 200.0;
    app.state.current_window_size.height = 300.0;
    app.state.current_window_size.width = 400.0;

    // 1. Press on cell (row 2, col 0)
    let _ = handle_cell_pressed(&mut app, 2, 0);
    assert!(app.state.spreadsheet.is_dragging);
    assert_eq!(app.state.spreadsheet.scroll_y, 0.0);

    // 2. Simulate mouse moving beyond bottom bound (e.g. y = 350.0 > bottom_bound = 260.0)
    let _ = crate::app::update::misc::handle_mouse_moved(&mut app, 200.0, 350.0);
    assert!(app.state.spreadsheet.auto_scroll_delta_y.is_some());
    let dy = app.state.spreadsheet.auto_scroll_delta_y.unwrap();
    assert!(dy > 0.0); // downwards

    // 3. Tick auto-scroll
    let _ = handle_auto_scroll_tick(&mut app);
    assert!(app.state.spreadsheet.scroll_y > 0.0);

    // 4. Verify selection endpoint expanded downwards due to scrolling
    let sel = app.state.spreadsheet.selection.unwrap();
    assert_eq!(sel.start, CellCoord { row: 2, col: 0 });
    assert!(sel.end.row > 2);

    // 5. Release mouse
    let _ = crate::app::update::misc::handle_mouse_released(&mut app);
    assert!(!app.state.spreadsheet.is_dragging);
    assert!(app.state.spreadsheet.auto_scroll_delta_y.is_none());
}

#[test]
fn test_spreadsheet_font_scaling_and_geometry_rescale() {
    use crate::features::sheet::font::{
        rescale_spreadsheet_font, rescale_spreadsheet_geometry, zoom_spreadsheet_font,
    };
    use crate::features::text::update::{FONT_MAX, FONT_MIN};

    let headers = vec!["Col1".to_string(), "Col2".to_string()];
    let rows = vec![
        vec!["Short".to_string(), "100".to_string()],
        vec![
            "A long multiline text for testing row height calculation across zooming".to_string(),
            "200".to_string(),
        ],
    ];
    let columns = vec![
        ColumnMeta {
            name: "Col1".to_string(),
            col_type: ColumnType::Text,
            width: 150.0,
        },
        ColumnMeta {
            name: "Col2".to_string(),
            col_type: ColumnType::Integer,
            width: 100.0,
        },
    ];
    let sheet = SheetInfo {
        name: "Sheet1".to_string(),
        headers,
        rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let mut app = KglanceApp::default();
    populate_state(&mut app.state, std::slice::from_ref(&sheet), 0);
    app.set_content(PreviewData::Spreadsheet {
        sheets: vec![sheet],
        active_sheet: 0,
    });

    let base_font = app.state.font_size;
    let initial_h0 = app.state.spreadsheet.row_heights[0];
    let initial_total_w = app.state.spreadsheet.total_content_width;
    let initial_total_h = app.state.spreadsheet.total_content_height;

    // Zoom in (+1.0)
    let _ = zoom_spreadsheet_font(&mut app, 1.0);
    assert_eq!(app.state.font_size, base_font + 1.0);
    assert!(app.state.spreadsheet.total_content_width > initial_total_w);
    assert!(app.state.spreadsheet.total_content_height > initial_total_h);

    // Zoom out (-1.0)
    let _ = zoom_spreadsheet_font(&mut app, -1.0);
    assert_eq!(app.state.font_size, base_font);
    assert_eq!(app.state.spreadsheet.row_heights[0], initial_h0);
    assert_eq!(app.state.spreadsheet.total_content_width, initial_total_w);
    assert_eq!(app.state.spreadsheet.total_content_height, initial_total_h);

    // Clamp min and max
    let _ = rescale_spreadsheet_font(&mut app, 2.0);
    assert_eq!(app.state.font_size, FONT_MIN);

    let _ = rescale_spreadsheet_font(&mut app, 100.0);
    assert_eq!(app.state.font_size, FONT_MAX);

    // Scroll ratio preservation during geometry rescale
    app.state.spreadsheet.scroll_y = 100.0;
    app.state.spreadsheet.scroll_x = 50.0;
    rescale_spreadsheet_geometry(&mut app.state.spreadsheet, 14.0, 28.0);
    assert_eq!(app.state.spreadsheet.scroll_y, 200.0);
    assert_eq!(app.state.spreadsheet.scroll_x, 100.0);

    // Settings font size change synchronization
    app.state.font_size = 14.0;
    let _ = app.update(kglance_messages::SettingsMsg::FontSizeChanged(21.0).into());
    assert_eq!(app.state.font_size, 21.0);
    assert_eq!(app.state.spreadsheet.scroll_y, 200.0 * (21.0 / 14.0));
}

#[test]
fn test_rfc4180_and_html_clipboard() {
    let sheet = SheetInfo {
        name: "TestSheet".to_string(),
        headers: vec!["Name".to_string(), "Notes".to_string()],
        rows: vec![
            vec!["Alice".to_string(), "Line1\nLine2".to_string()],
            vec!["Bob\tSmith".to_string(), "Contains \"quotes\"".to_string()],
        ],
        columns: vec![
            ColumnMeta {
                name: "Name".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
            ColumnMeta {
                name: "Notes".to_string(),
                col_type: ColumnType::Text,
                width: 150.0,
            },
        ],
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let indices = vec![0, 1];
    let range = CellRange {
        start: CellCoord { row: 0, col: 0 },
        end: CellCoord { row: 1, col: 1 },
    };

    // Test TSV RFC 4180 escaping
    let tsv = crate::features::sheet::clipboard::build_tsv_text(&sheet, &indices, range).unwrap();
    assert_eq!(
        tsv,
        "Alice\t\"Line1\nLine2\"\n\"Bob\tSmith\"\t\"Contains \"\"quotes\"\"\""
    );

    // Test HTML Table Generation
    let html =
        crate::features::sheet::clipboard::build_html_table(&sheet, &indices, range).unwrap();
    assert!(html.starts_with("<table"));
    assert!(html.contains("<td>Alice</td>"));
    assert!(html.contains("<td>Line1<br>Line2</td>"));
    assert!(html.contains("<td>Contains &quot;quotes&quot;</td>"));
    assert!(html.ends_with("</table>"));
}

#[test]
fn test_selection_stats() {
    let sheet = SheetInfo {
        name: "StatsSheet".to_string(),
        headers: vec![
            "Product".to_string(),
            "Price".to_string(),
            "Qty".to_string(),
        ],
        rows: vec![
            vec!["Apples".to_string(), "10.5".to_string(), "2".to_string()],
            vec!["Oranges".to_string(), "20.0".to_string(), "4".to_string()],
            vec!["Bananas".to_string(), "-".to_string(), "6".to_string()],
        ],
        columns: vec![
            ColumnMeta {
                name: "Product".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
            ColumnMeta {
                name: "Price".to_string(),
                col_type: ColumnType::Float,
                width: 100.0,
            },
            ColumnMeta {
                name: "Qty".to_string(),
                col_type: ColumnType::Integer,
                width: 100.0,
            },
        ],
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let indices = vec![0, 1, 2];

    // Select all Price and Qty columns (rows 0..=2, cols 1..=2)
    let range = CellRange {
        start: CellCoord { row: 0, col: 1 },
        end: CellCoord { row: 2, col: 2 },
    };

    let stats = crate::features::sheet::stats::calculate_selection_stats(&sheet, &indices, range);
    assert_eq!(stats.cell_count, 6);
    assert_eq!(stats.numeric_count, 5); // 10.5, 2, 20.0, 4, 6
    assert!((stats.sum.unwrap() - 42.5).abs() < 1e-4);
    assert!((stats.avg.unwrap() - 8.5).abs() < 1e-4);
    assert_eq!(stats.min, Some(2.0));
    assert_eq!(stats.max, Some(20.0));

    let summary = stats.format_summary().unwrap();
    assert!(summary.contains("Selected: 6 cells"));
    assert!(summary.contains("Sum: 42.5"));
    assert!(summary.contains("Avg: 8.5"));
}

#[test]
fn test_column_resize_and_autofit() {
    let sheet = SheetInfo {
        name: "ResizeSheet".to_string(),
        headers: vec!["Short".to_string(), "LongColumnHeaderWithData".to_string()],
        rows: vec![
            vec![
                "a".to_string(),
                "https://example.com/very/long/url/data".to_string(),
            ],
            vec!["b".to_string(), "short".to_string()],
        ],
        columns: vec![
            ColumnMeta {
                name: "Short".to_string(),
                col_type: ColumnType::Text,
                width: 80.0,
            },
            ColumnMeta {
                name: "LongColumnHeaderWithData".to_string(),
                col_type: ColumnType::Text,
                width: 120.0,
            },
        ],
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let mut state = SpreadsheetState {
        sheets: vec![sheet],
        active_sheet: 0,
        display_indices: vec![0, 1],
        prefix_widths: vec![0.0, 80.0, 200.0],
        ..Default::default()
    };

    let base_font = CELL_TEXT_SIZE;
    // Start resize on column 0 at cursor_x = 80.0
    crate::features::sheet::resize::start_column_resize(&mut state, 0, 80.0, base_font);
    assert!(state.resizing_col.is_some());

    // Drag 50px to the right -> cursor_x = 130.0
    let updated =
        crate::features::sheet::resize::update_column_resize(&mut state, 130.0, base_font);
    assert!(updated);
    assert_eq!(state.sheets[0].columns[0].width, 130.0);

    // End resize
    crate::features::sheet::resize::end_column_resize(&mut state);
    assert!(state.resizing_col.is_none());

    // Auto-fit column 1 (has a 38-char URL)
    let fitted = crate::features::sheet::resize::auto_fit_column(&mut state, 1, base_font);
    assert!(fitted);
    assert!(state.sheets[0].columns[1].width > 300.0);
}

#[test]
fn test_keyboard_grid_navigation() {
    let sheet = SheetInfo {
        name: "NavSheet".to_string(),
        headers: vec!["C0".to_string(), "C1".to_string(), "C2".to_string()],
        rows: vec![
            vec!["0,0".to_string(), "0,1".to_string(), "0,2".to_string()],
            vec!["1,0".to_string(), "1,1".to_string(), "1,2".to_string()],
            vec!["2,0".to_string(), "2,1".to_string(), "2,2".to_string()],
        ],
        columns: vec![
            ColumnMeta {
                name: "C0".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
            ColumnMeta {
                name: "C1".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
            ColumnMeta {
                name: "C2".to_string(),
                col_type: ColumnType::Text,
                width: 100.0,
            },
        ],
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    };

    let mut state = SpreadsheetState {
        sheets: vec![sheet],
        active_sheet: 0,
        display_indices: vec![0, 1, 2],
        prefix_widths: vec![0.0, 100.0, 200.0, 300.0],
        prefix_heights: vec![0.0, 26.0, 52.0, 78.0],
        ..Default::default()
    };

    // Initial navigation: Right from (0, 0)
    let _ = crate::features::sheet::navigation::navigate_grid(
        &mut state,
        crate::features::sheet::navigation::NavDirection::Right,
        false,
    );
    assert_eq!(state.selection.unwrap().start, CellCoord { row: 0, col: 1 });
    assert_eq!(state.selection.unwrap().end, CellCoord { row: 0, col: 1 });

    // Navigate Down -> (1, 1)
    let _ = crate::features::sheet::navigation::navigate_grid(
        &mut state,
        crate::features::sheet::navigation::NavDirection::Down,
        false,
    );
    assert_eq!(state.selection.unwrap().start, CellCoord { row: 1, col: 1 });

    // Shift + Right -> extends to end at col 2
    let _ = crate::features::sheet::navigation::navigate_grid(
        &mut state,
        crate::features::sheet::navigation::NavDirection::Right,
        true,
    );
    assert_eq!(state.selection.unwrap().start, CellCoord { row: 1, col: 1 });
    assert_eq!(state.selection.unwrap().end, CellCoord { row: 1, col: 2 });

    // PageDown moves row by +15 clamped to max_row (2)
    let _ = crate::features::sheet::navigation::navigate_grid(
        &mut state,
        crate::features::sheet::navigation::NavDirection::PageDown,
        false,
    );
    assert_eq!(state.selection.unwrap().start, CellCoord { row: 2, col: 1 });
    assert_eq!(state.selection.unwrap().end, CellCoord { row: 2, col: 1 });

    // PageUp moves row by -15 clamped to 0
    let _ = crate::features::sheet::navigation::navigate_grid(
        &mut state,
        crate::features::sheet::navigation::NavDirection::PageUp,
        false,
    );
    assert_eq!(state.selection.unwrap().start, CellCoord { row: 0, col: 1 });
    assert_eq!(state.selection.unwrap().end, CellCoord { row: 0, col: 1 });

    // Shift + PageDown extends selection
    let _ = crate::features::sheet::navigation::navigate_grid(
        &mut state,
        crate::features::sheet::navigation::NavDirection::PageDown,
        true,
    );
    assert_eq!(state.selection.unwrap().start, CellCoord { row: 0, col: 1 });
    assert_eq!(state.selection.unwrap().end, CellCoord { row: 2, col: 1 });
}

#[test]
fn test_office_headers_not_promoted() {
    let rows = vec![
        vec!["PIGEOX OVERVIEW".to_string()],
        vec!["M1".to_string(), "M2".to_string()],
    ];
    let headers = crate::features::office::parser::excel_column_headers(&rows);
    assert_eq!(headers, vec!["A", "B"]);
    assert_eq!(rows[0][0], "PIGEOX OVERVIEW");
}

#[test]
fn test_column_width_ignores_merged_banner() {
    let headers = vec!["A".to_string(), "B".to_string(), "C".to_string()];
    let rows = vec![
        vec![
            "PIGEOX SYSTEM OVERVIEW DASHBOARD BANNER TITLE".to_string(),
            String::new(),
            String::new(),
        ],
        vec!["M1".to_string(), "OK".to_string(), "1".to_string()],
        vec!["M2".to_string(), "OK".to_string(), "2".to_string()],
    ];
    let merges = vec![crate::features::sheet::types::MergedRange {
        start_row: 0,
        end_row: 0,
        start_col: 0,
        end_col: 2,
    }];
    let cols = infer_column_types_and_widths_with_merges(&headers, &rows, &merges);
    assert_eq!(cols[0].width, MIN_COLUMN_WIDTH);
}

#[test]
fn test_column_width_ignores_right_empty_overflow() {
    let headers = vec!["A".to_string(), "B".to_string(), "C".to_string()];
    let rows = vec![
        vec![
            "This is a very long overflow title text that spans across empty right cells"
                .to_string(),
            String::new(),
            String::new(),
        ],
        vec!["M1".to_string(), "10".to_string(), "20".to_string()],
    ];
    let cols = infer_column_types_and_widths(&headers, &rows);
    assert_eq!(cols[0].width, MIN_COLUMN_WIDTH);
}

#[test]
fn test_column_width_uses_p85_not_max() {
    let headers = vec!["A".to_string()];
    let mut rows: Vec<Vec<String>> = (0..19).map(|_| vec!["M1".to_string()]).collect();
    rows.push(vec!["x".repeat(80)]);
    let cols = infer_column_types_and_widths(&headers, &rows);
    assert_eq!(cols[0].width, MIN_COLUMN_WIDTH);
}

#[test]
fn test_column_width_clamped_to_max() {
    let headers = vec!["A".to_string(), "B".to_string()];
    let rows: Vec<Vec<String>> = (0..10)
        .map(|_| vec!["x".repeat(120), "y".to_string()])
        .collect();
    let cols = infer_column_types_and_widths(&headers, &rows);
    assert_eq!(cols[0].width, MAX_COLUMN_WIDTH);
}

#[test]
fn test_estimate_row_height_wraps_long_unbroken_token() {
    let columns = vec![ColumnMeta {
        name: "H".to_string(),
        col_type: ColumnType::Text,
        width: 260.0,
    }];
    let base64_like = vec![format!(
        "data:image/png;base64,{}",
        "iVBORw0KGgoAAAANSUhEUgAA".repeat(8)
    )];
    let h = estimate_row_height(&base64_like, &columns, CELL_TEXT_SIZE);
    assert!(h > ROW_HEIGHT);
    assert!(h <= 160.0);
}

#[test]
fn test_repro_base64_slash_breaks_exceed_max_visible_lines() {
    use crate::features::sheet::view::{count_wrapped_lines, truncate_to_lines};

    // Base64 data URI with slashes that cause short wrapped lines like "data:image/" and "K/"
    let h2 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQ\
              CAYAAAAf8/9hAAAABGdBTUEAAK/INwWK6QAAABl0RVh0U29mdHdhcmUA\
              QWRvYmUgSW1hZ2VSZWFkeXHJZTwAAAKrSURBVDjLpdPbT9IBAMXx/\
              qR6qNbWUy89WS5rmVtutbZalwcNgyRLLMyuoomaZnROC\
              t5vnRELL0tKBSXUTBT5bZSXQ0123456789abcdefghijklmnopqrstuvwxyz\
              ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789/extra/segment";

    let chars_per_line = 35;
    let max_visible_lines = 9;
    let truncated = truncate_to_lines(h2, chars_per_line, max_visible_lines);

    // Simulate cosmic-text / Iced WordOrGlyph wrapping: when a segment after '/' doesn't fit
    // on the current line, it wraps to a new line (leaving wasted whitespace on the previous line).
    let iced_like_lines: usize = truncated
        .split('\n')
        .map(|line| {
            let mut cur = 0usize;
            let mut lines = 1usize;
            for seg in line.split_inclusive('/') {
                let len = seg.chars().count();
                if cur > 0 && cur + len > chars_per_line {
                    lines += 1;
                    cur = 0;
                }
                if len > chars_per_line {
                    let wrapped = len.div_ceil(chars_per_line);
                    lines += wrapped - 1;
                    let rem = len % chars_per_line;
                    cur = if rem == 0 { chars_per_line } else { rem };
                } else {
                    cur += len;
                }
            }
            lines
        })
        .sum();

    let estimated = count_wrapped_lines(&truncated, chars_per_line);
    assert!(
        iced_like_lines <= max_visible_lines,
        "BUG REPRODUCED: truncated H2 wraps to {iced_like_lines} lines in Iced (> max_visible_lines={max_visible_lines}), \
         while count_wrapped_lines estimated only {estimated}"
    );
}

#[test]
fn test_row_height_uses_merged_span_width() {
    use crate::features::sheet::types::MergedRange;
    use crate::features::sheet::view::RowHeightMetrics;

    let columns = vec![
        ColumnMeta {
            name: "A".to_string(),
            col_type: ColumnType::Text,
            width: 80.0,
        },
        ColumnMeta {
            name: "B".to_string(),
            col_type: ColumnType::Text,
            width: 180.0,
        },
        ColumnMeta {
            name: "C".to_string(),
            col_type: ColumnType::Text,
            width: 180.0,
        },
    ];
    let metrics = RowHeightMetrics::new(&columns, CELL_TEXT_SIZE);
    let banner_row = vec![
        "TỔNG QUAN TIẾN ĐỘ DỰ ÁN PIGEOX".to_string(),
        String::new(),
        String::new(),
    ];
    let merges = vec![MergedRange {
        start_row: 0,
        end_row: 0,
        start_col: 0,
        end_col: 2,
    }];
    let h = metrics.estimate_row_with_merges(0, &banner_row, &merges);
    assert_eq!(h, metrics.min_row_h);
}
