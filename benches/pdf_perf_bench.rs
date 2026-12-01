use std::fmt::Write as FmtWrite;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;

use criterion::{Criterion, criterion_group, criterion_main};

use kglance::features::common::parser::traits::PreviewParser;
use kglance::features::pdf::layout::sort_lines_reading_order;
use kglance::features::pdf::parser::{
    PdfParser, extract_pdf_pages_text_batch, render_pdf_pages_batch,
};
use kglance::features::pdf::search::find_matches_in_page;
use kglance::features::pdf::selection::{PdfChar, PdfLine, PdfPageText};

/// Generates a deterministic, valid multi-page PDF with dense text lines per page.
fn generate_synthetic_pdf(path: &Path, num_pages: usize, lines_per_page: usize) {
    let mut pdf = Vec::new();
    let mut offsets = Vec::new();

    pdf.extend_from_slice(b"%PDF-1.4\n");

    let push_obj = |buf: &mut Vec<u8>, offs: &mut Vec<usize>, id: usize, body: &[u8]| {
        offs.push(buf.len());
        let _ = writeln!(buf, "{id} 0 obj");
        buf.extend_from_slice(body);
        buf.extend_from_slice(b"\nendobj\n");
    };

    // Object 1: Catalog
    push_obj(
        &mut pdf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );

    // Object 2: Pages
    let mut kids = String::from("<< /Type /Pages /Kids [");
    for i in 0..num_pages {
        let page_id = 4 + i * 2;
        let _ = write!(kids, "{page_id} 0 R ");
    }
    let _ = write!(kids, "] /Count {num_pages} >>");
    push_obj(&mut pdf, &mut offsets, 2, kids.as_bytes());

    // Object 3: Font
    push_obj(
        &mut pdf,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );

    // Page & Content objects
    for i in 0..num_pages {
        let page_id = 4 + i * 2;
        let content_id = page_id + 1;
        let page_obj = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {content_id} 0 R /Resources << /Font << /F1 3 0 R >> >> >>"
        );
        push_obj(&mut pdf, &mut offsets, page_id, page_obj.as_bytes());

        let mut stream = String::from("BT\n/F1 11 Tf\n");
        for l in 0..lines_per_page {
            let y = 790 - (l as i32 * 14);
            let _ = writeln!(
                stream,
                "1 0 0 1 50 {y} Tm (Page {i} Line {l}: Kglance PDF performance benchmark sample text with searchable keywords.) Tj"
            );
        }
        stream.push_str("ET\n");
        let content_obj = format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream.len(),
            stream
        );
        push_obj(&mut pdf, &mut offsets, content_id, content_obj.as_bytes());
    }

    let xref_offset = pdf.len();
    let total_objs = offsets.len() + 1;
    let _ = writeln!(pdf, "xref\n0 {total_objs}\n0000000000 65535 f ");
    for off in &offsets {
        let _ = writeln!(pdf, "{off:010} 00000 n ");
    }
    let _ = writeln!(
        pdf,
        "trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF"
    );

    let mut file = std::fs::File::create(path).expect("create synthetic pdf");
    file.write_all(&pdf).expect("write synthetic pdf");
}

fn make_synthetic_page_text(num_lines: usize, two_col: bool) -> PdfPageText {
    let mut lines = Vec::with_capacity(num_lines);
    let sample = "Kglance PDF benchmark line with multiple words and searchable query target.";
    for i in 0..num_lines {
        let (x0, y0) = if two_col && i >= num_lines / 2 {
            let row = i - num_lines / 2;
            (320.0, 40.0 + row as f32 * 14.0)
        } else {
            (40.0, 40.0 + i as f32 * 14.0)
        };
        let chars: Vec<PdfChar> = sample
            .chars()
            .enumerate()
            .map(|(ci, ch)| PdfChar {
                ch,
                rect: [
                    x0 + ci as f32 * 5.0,
                    y0,
                    x0 + (ci + 1) as f32 * 5.0,
                    y0 + 10.0,
                ],
            })
            .collect();
        lines.push(PdfLine {
            text: sample.to_string(),
            rect: [x0, y0, x0 + sample.len() as f32 * 5.0, y0 + 10.0],
            chars,
        });
    }
    PdfPageText {
        page_index: 0,
        lines,
    }
}

fn bench_pdf(c: &mut Criterion) {
    let tmp_dir = tempfile::tempdir().expect("tempdir");
    let pdf_path = tmp_dir.path().join("bench_5p.pdf");
    generate_synthetic_pdf(&pdf_path, 5, 45);
    let pages: Vec<usize> = (0..5).collect();

    let mut group = c.benchmark_group("pdf_perf");
    group.sample_size(20);

    group.bench_function("parse_first_page", |b| {
        let parser = PdfParser;
        b.iter(|| {
            let res = parser.parse(black_box(&pdf_path)).expect("parse pdf");
            black_box(res);
        });
    });

    group.bench_function("render_batch_5p", |b| {
        b.iter(|| {
            let res = render_pdf_pages_batch(black_box(&pdf_path), black_box(&pages));
            black_box(res);
        });
    });

    group.bench_function("extract_text_batch_5p", |b| {
        b.iter(|| {
            let res = extract_pdf_pages_text_batch(black_box(&pdf_path), black_box(&pages));
            black_box(res);
        });
    });

    let dense_page = make_synthetic_page_text(120, false);
    group.bench_function("search_dense_page_120l", |b| {
        b.iter(|| {
            let matches = find_matches_in_page(black_box(&dense_page), black_box("Searchable"));
            black_box(matches);
        });
    });

    let single_col = make_synthetic_page_text(200, false);
    group.bench_function("layout_sort_single_200l", |b| {
        b.iter(|| {
            let mut lines = single_col.lines.clone();
            sort_lines_reading_order(black_box(&mut lines));
            black_box(lines);
        });
    });

    let two_col = make_synthetic_page_text(200, true);
    group.bench_function("layout_sort_two_col_200l", |b| {
        b.iter(|| {
            let mut lines = two_col.lines.clone();
            sort_lines_reading_order(black_box(&mut lines));
            black_box(lines);
        });
    });

    group.finish();
}

criterion_group!(benches, bench_pdf);
criterion_main!(benches);
