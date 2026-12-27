use std::fmt::Write as FmtWrite;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};

use kglance::features::common::parser::traits::PreviewParser;
use kglance::features::common::parser::types::ParsedContent;
use kglance::features::sheet::clipboard::{build_html_table, build_tsv_text};
use kglance::features::sheet::formatting::format_number_with_commas;
use kglance::features::sheet::parser::{CsvParser, infer_column_types_and_widths};
use kglance::features::sheet::stats::calculate_selection_stats;
use kglance::features::sheet::types::{CellCoord, CellRange, SheetInfo};
use kglance::features::sheet::update::{compute_height_structures, recompute_display_indices};

fn generate_synthetic_csv(path: &Path, num_rows: usize) {
    let mut buf = String::with_capacity(num_rows * 180);
    buf.push_str(
        "id,name,price,created_at,department,description,revenue,qty,score,status,notes,region\n",
    );
    let depts = ["Engineering", "Marketing", "Sales", "Operations", "Finance"];
    let statuses = ["Active", "Pending", "Archived", "Review"];
    let regions = ["US-East", "EU-West", "APAC", "LATAM"];

    for i in 0..num_rows {
        let id = i + 1;
        let dept = depts[i % depts.len()];
        let status = statuses[i % statuses.len()];
        let region = regions[i % regions.len()];
        let price = (i as f64 * 1.37) + 10.25;
        let rev = 1000.0 + (i as f64 * 12.5);
        let qty = (i % 250) + 1;
        let score = (i % 100) as f64 * 0.95;
        let day = (i % 28) + 1;
        let month = (i % 12) + 1;
        let year = 2020 + (i % 6);
        let name = if i % 7 == 0 {
            format!("Product Alpha {id:05}")
        } else {
            format!("Item Beta {id:05}")
        };
        let desc = if i % 5 == 0 {
            format!(
                "\"Multi-line specification for item {id}\nIncludes extended warranty and priority support across {region} regions\""
            )
        } else {
            format!("Standard catalog entry {id} for {dept}")
        };
        let note = if i % 4 == 0 { "" } else { "verified" };

        let _ = writeln!(
            buf,
            "{id},{name},{price:.2},{year:04}-{month:02}-{day:02} 12:30:00,{dept},{desc},\"${rev:.2}\",{qty},{score:.2},{status},{note},{region}"
        );
    }

    let mut file = std::fs::File::create(path).expect("create synthetic csv");
    file.write_all(buf.as_bytes()).expect("write synthetic csv");
}

fn load_sheet_info(path: &Path) -> SheetInfo {
    let parser = CsvParser;
    let ParsedContent::Spreadsheet { mut sheets } = parser.parse(path).expect("parse csv") else {
        panic!("expected spreadsheet");
    };
    let sheet = sheets.remove(0);
    let columns = infer_column_types_and_widths(&sheet.headers, &sheet.rows);
    SheetInfo {
        name: sheet.name,
        headers: sheet.headers,
        rows: sheet.rows,
        columns,
        merged_cells: Vec::new(),
        formulas: std::collections::HashMap::new(),
    }
}

fn bench_sheet(c: &mut Criterion) {
    let tmp_dir = tempfile::tempdir().expect("tempdir");
    let csv_path = tmp_dir.path().join("bench_5k.csv");
    generate_synthetic_csv(&csv_path, 5_000);

    let sheet_info = load_sheet_info(&csv_path);
    let all_indices: Vec<usize> = (0..sheet_info.rows.len()).collect();
    let range_1k = CellRange {
        start: CellCoord { row: 0, col: 0 },
        end: CellCoord { row: 999, col: 11 },
    };
    let range_500 = CellRange {
        start: CellCoord { row: 0, col: 0 },
        end: CellCoord { row: 499, col: 11 },
    };
    let range_200 = CellRange {
        start: CellCoord { row: 0, col: 0 },
        end: CellCoord { row: 199, col: 11 },
    };

    let mut group = c.benchmark_group("sheet_perf");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(2));

    group.bench_function("workflow_5k", |b| {
        let parser = CsvParser;
        b.iter(|| {
            let ParsedContent::Spreadsheet { mut sheets } =
                parser.parse(black_box(&csv_path)).expect("parse")
            else {
                panic!("expected spreadsheet");
            };
            let raw = sheets.remove(0);
            let columns = infer_column_types_and_widths(&raw.headers, &raw.rows);
            let info = SheetInfo {
                name: raw.name,
                headers: raw.headers,
                rows: raw.rows,
                columns,
                merged_cells: Vec::new(),
                formulas: std::collections::HashMap::new(),
            };
            let indices = recompute_display_indices(&info, "", None, None);
            let heights = compute_height_structures(&info, &indices, 14.0);
            let filtered = recompute_display_indices(&info, "alpha", Some(2), Some(false));
            let sorted_dates = recompute_display_indices(&info, "", Some(3), Some(true));
            let stats = calculate_selection_stats(&info, &sorted_dates, range_1k);
            let tsv = build_tsv_text(&info, &sorted_dates, range_500);
            let html = build_html_table(&info, &sorted_dates, range_200);
            let formatted = format_number_with_commas("1234567.89");
            black_box((heights, filtered, stats, tsv, html, formatted.into_owned()));
        });
    });

    group.bench_function("csv_parse_5k", |b| {
        let parser = CsvParser;
        b.iter(|| {
            let res = parser.parse(black_box(&csv_path)).expect("parse");
            black_box(res);
        });
    });

    group.bench_function("infer_types_5k", |b| {
        b.iter(|| {
            let cols = infer_column_types_and_widths(
                black_box(&sheet_info.headers),
                black_box(&sheet_info.rows),
            );
            black_box(cols);
        });
    });

    group.bench_function("compute_heights_5k", |b| {
        b.iter(|| {
            let res = compute_height_structures(
                black_box(&sheet_info),
                black_box(&all_indices),
                black_box(14.0),
            );
            black_box(res);
        });
    });

    group.bench_function("sort_date_5k", |b| {
        b.iter(|| {
            let res = recompute_display_indices(
                black_box(&sheet_info),
                black_box(""),
                black_box(Some(3)),
                black_box(Some(true)),
            );
            black_box(res);
        });
    });

    group.bench_function("search_5k", |b| {
        b.iter(|| {
            let res = recompute_display_indices(
                black_box(&sheet_info),
                black_box("alpha"),
                black_box(None),
                black_box(None),
            );
            black_box(res);
        });
    });

    group.bench_function("stats_1k", |b| {
        b.iter(|| {
            let res = calculate_selection_stats(
                black_box(&sheet_info),
                black_box(&all_indices),
                black_box(range_1k),
            );
            black_box(res);
        });
    });

    group.finish();
}

criterion_group!(benches, bench_sheet);
criterion_main!(benches);
