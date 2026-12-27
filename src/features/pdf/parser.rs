use std::path::Path;

use mupdf::{Colorspace, Document, Error, Matrix};

use crate::features::common::parser::traits::{ParseError, PreviewParser};
use crate::features::common::parser::types::ParsedContent;
use crate::features::pdf::types::PageData;

const TARGET_PAGE_RENDER_WIDTH: f32 = 1400.0;
const TARGET_THUMB_RENDER_WIDTH: f32 = 160.0;

fn pixmap_rgb_to_rgba(pixmap: &mupdf::Pixmap) -> PageData {
    let w = pixmap.width();
    let h = pixmap.height();
    let rgb = pixmap.samples();
    let pixel_count = (w as usize) * (h as usize);
    let mut data = vec![255u8; pixel_count * 4];
    for (dst, src) in data
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(rgb.as_chunks::<3>().0.iter())
    {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
    }
    PageData {
        width: w,
        height: h,
        data,
    }
}

fn render_page(doc: &Document, page_index: i32) -> Result<PageData, Error> {
    let page = doc.load_page(page_index)?;
    let bounds = page.bounds().unwrap_or(mupdf::Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 595.0,
        y1: 842.0,
    });
    let pt_w = (bounds.x1 - bounds.x0).abs().max(1.0);
    let scale = (TARGET_PAGE_RENDER_WIDTH / pt_w).clamp(0.2, 6.0);

    let pixmap = page.to_pixmap(
        &Matrix::new_scale(scale, scale),
        &Colorspace::device_rgb(),
        false,
        true,
    )?;
    Ok(pixmap_rgb_to_rgba(&pixmap))
}

fn render_page_at_dpi(doc: &Document, page_index: i32, _dpi: f32) -> Result<PageData, Error> {
    let page = doc.load_page(page_index)?;
    let bounds = page.bounds().unwrap_or(mupdf::Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 595.0,
        y1: 842.0,
    });
    let pt_w = (bounds.x1 - bounds.x0).abs().max(1.0);
    let scale = (TARGET_THUMB_RENDER_WIDTH / pt_w).clamp(0.02, 2.0);

    let pixmap = page.to_pixmap(
        &Matrix::new_scale(scale, scale),
        &Colorspace::device_rgb(),
        false,
        true,
    )?;
    Ok(pixmap_rgb_to_rgba(&pixmap))
}

fn is_office_document(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "docx" | "doc" | "pptx" | "ppt" | "odt" | "odp" | "ods" | "xlsx" | "xls"
            )
        })
}

fn resolve_document_path(path: &Path) -> std::borrow::Cow<'_, Path> {
    if is_office_document(path)
        && let Ok(pdf_path) = crate::features::office::parser::get_or_compile_office_to_pdf(path)
    {
        return std::borrow::Cow::Owned(pdf_path);
    }
    std::borrow::Cow::Borrowed(path)
}

pub fn render_pdf_page(path: &Path, page_index: u32) -> Result<PageData, ParseError> {
    let resolved = resolve_document_path(path);
    let doc =
        Document::open(resolved.as_ref()).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    render_page(&doc, page_index as i32).map_err(|e| ParseError::ParseFailed(e.to_string()))
}

pub use kglance_pdf::dimensions::empty_mupdf_store;

pub fn extract_page_text_from_doc(
    doc: &Document,
    page_index: i32,
) -> Option<crate::features::pdf::selection::PdfPageText> {
    let page = doc.load_page(page_index).ok()?;
    let text_page = page.to_text_page(mupdf::TextPageFlags::empty()).ok()?;
    let structured = text_page.structured();
    let mut lines = Vec::new();

    for block in structured.blocks {
        if let mupdf::TextBlockContent::Text { lines: block_lines } = block.content {
            for line in block_lines {
                let mut chars = Vec::with_capacity(line.chars.len());
                let mut min_x = f32::MAX;
                let mut max_x = f32::MIN;
                let mut min_y = f32::MAX;
                let mut max_y = f32::MIN;

                for ch in line.chars {
                    let r = mupdf::Rect::from(ch.quad);
                    let cx0 = r.x0.min(r.x1);
                    let cx1 = r.x0.max(r.x1);
                    let cy0 = r.y0.min(r.y1);
                    let cy1 = r.y0.max(r.y1);

                    min_x = min_x.min(cx0);
                    max_x = max_x.max(cx1);
                    min_y = min_y.min(cy0);
                    max_y = max_y.max(cy1);

                    chars.push(crate::features::pdf::selection::PdfChar {
                        ch: ch.ch,
                        rect: [cx0, cy0, cx1, cy1],
                    });
                }

                let (line_x0, line_x1) = (
                    line.bounds.x0.min(line.bounds.x1),
                    line.bounds.x0.max(line.bounds.x1),
                );
                let (line_y0, line_y1) = (
                    line.bounds.y0.min(line.bounds.y1),
                    line.bounds.y0.max(line.bounds.y1),
                );

                if min_x > max_x {
                    min_x = line_x0;
                    max_x = line_x1;
                } else {
                    min_x = min_x.min(line_x0);
                    max_x = max_x.max(line_x1);
                }

                if min_y > max_y {
                    min_y = line_y0;
                    max_y = line_y1;
                } else {
                    min_y = min_y.min(line_y0);
                    max_y = max_y.max(line_y1);
                }

                if chars.windows(2).any(|w| w[0].rect[0] > w[1].rect[0]) {
                    chars.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
                }

                lines.push(crate::features::pdf::selection::PdfLine {
                    text: line.text,
                    rect: [min_x, min_y, max_x, max_y],
                    chars,
                });
            }
        }
    }

    sort_lines_reading_order(&mut lines);

    Some(crate::features::pdf::selection::PdfPageText {
        page_index: page_index as usize,
        lines,
    })
}

pub fn sort_lines_reading_order(lines: &mut Vec<crate::features::pdf::selection::PdfLine>) {
    crate::features::pdf::layout::sort_lines_reading_order(lines);
}

pub fn extract_pdf_pages_text_batch(
    path: &Path,
    pages: &[usize],
) -> Vec<(usize, Option<crate::features::pdf::selection::PdfPageText>)> {
    if pages.is_empty() {
        return Vec::new();
    }
    let resolved = resolve_document_path(path);
    let doc = match Document::open(resolved.as_ref()) {
        Ok(d) => d,
        Err(_) => return pages.iter().map(|&p| (p, None)).collect(),
    };
    let res = pages
        .iter()
        .map(|&page_index| {
            let text = extract_page_text_from_doc(&doc, page_index as i32);
            (page_index, text)
        })
        .collect();
    empty_mupdf_store();
    res
}

pub fn extract_pdf_page_text(
    path: &Path,
    page_index: usize,
) -> Option<crate::features::pdf::selection::PdfPageText> {
    extract_pdf_pages_text_batch(path, &[page_index])
        .into_iter()
        .next()
        .and_then(|(_, text)| text)
}

pub fn render_pdf_pages_batch_with_text(
    path: &Path,
    pages: &[usize],
) -> Vec<(
    usize,
    Result<PageData, ParseError>,
    Option<crate::features::pdf::selection::PdfPageText>,
)> {
    let resolved = resolve_document_path(path);
    let doc = match Document::open(resolved.as_ref()) {
        Ok(d) => d,
        Err(e) => {
            return pages
                .iter()
                .map(|&p| (p, Err(ParseError::ParseFailed(e.to_string())), None))
                .collect();
        }
    };
    let res: Vec<_> = pages
        .iter()
        .map(|&page_index| {
            let res = render_page(&doc, page_index as i32)
                .map_err(|e| ParseError::ParseFailed(e.to_string()));
            let text = extract_page_text_from_doc(&doc, page_index as i32);
            (page_index, res, text)
        })
        .collect();
    empty_mupdf_store();
    res
}

pub fn render_pdf_pages_batch(
    path: &Path,
    pages: &[usize],
) -> Vec<(usize, Result<PageData, ParseError>)> {
    if pages.is_empty() {
        return Vec::new();
    }
    let resolved = resolve_document_path(path);
    let doc = match Document::open(resolved.as_ref()) {
        Ok(d) => d,
        Err(e) => {
            return pages
                .iter()
                .map(|&p| (p, Err(ParseError::ParseFailed(e.to_string()))))
                .collect();
        }
    };
    let res: Vec<_> = pages
        .iter()
        .map(|&page_index| {
            let res = render_page(&doc, page_index as i32)
                .map_err(|e| ParseError::ParseFailed(e.to_string()));
            (page_index, res)
        })
        .collect();
    empty_mupdf_store();
    res
}

pub fn render_pdf_pages_batch_at_dpi(
    path: &Path,
    pages: &[usize],
    dpi: f32,
) -> Vec<(usize, Result<PageData, ParseError>)> {
    let resolved = resolve_document_path(path);
    let doc = match Document::open(resolved.as_ref()) {
        Ok(d) => d,
        Err(e) => {
            return pages
                .iter()
                .map(|&p| (p, Err(ParseError::ParseFailed(e.to_string()))))
                .collect();
        }
    };
    let res: Vec<_> = pages
        .iter()
        .map(|&page_index| {
            let res = render_page_at_dpi(&doc, page_index as i32, dpi)
                .map_err(|e| ParseError::ParseFailed(e.to_string()));
            (page_index, res)
        })
        .collect();
    empty_mupdf_store();
    res
}

pub fn render_pdf_page_at_dpi(
    path: &Path,
    page_index: u32,
    dpi: f32,
) -> Result<PageData, ParseError> {
    let resolved = resolve_document_path(path);
    let doc =
        Document::open(resolved.as_ref()).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
    let res = render_page_at_dpi(&doc, page_index as i32, dpi)
        .map_err(|e| ParseError::ParseFailed(e.to_string()));
    empty_mupdf_store();
    res
}

pub use kglance_pdf::types::PdfTocEntry;

fn extract_outline_nodes(
    nodes: &[mupdf::Outline],
    doc: &Document,
    level: u8,
    out: &mut Vec<PdfTocEntry>,
) {
    for node in nodes {
        let title = node.title.clone();
        let page = crate::features::pdf::outline::resolve_outline_page(node, doc);
        if !title.is_empty() {
            out.push(PdfTocEntry { title, page, level });
        }
        if !node.down.is_empty() {
            extract_outline_nodes(&node.down, doc, level + 1, out);
        }
    }
}

pub fn extract_pdf_toc(doc: &Document) -> Vec<PdfTocEntry> {
    let mut toc = Vec::new();
    if let Ok(outlines) = doc.outlines() {
        extract_outline_nodes(&outlines, doc, 1, &mut toc);
    }
    toc
}

pub const EXTENSIONS: &[&str] = &["pdf"];

pub struct PdfParser;

impl PreviewParser for PdfParser {
    fn supported_extensions(&self) -> &[&str] {
        EXTENSIONS
    }

    fn capabilities(&self) -> kglance_core::ParserCapabilities {
        kglance_core::ParserCapabilities {
            is_slow: true,
            max_file_size: 500 * kglance_core::storage::limit::MB,
            allow_preload: false,
        }
    }

    fn parse(&self, path: &Path) -> Result<ParsedContent, ParseError> {
        let doc = Document::open(path).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
        let page_count = doc
            .page_count()
            .map_err(|e| ParseError::ParseFailed(e.to_string()))? as u32;
        let outline = extract_pdf_toc(&doc);
        let page_dimensions = crate::features::pdf::dimensions::extract_page_dimensions(&doc)
            .map_err(|e| ParseError::ParseFailed(e.to_string()))?;
        let (first_page, first_page_text) = if page_count > 0 {
            let raw_page =
                render_page(&doc, 0).map_err(|e| ParseError::ParseFailed(e.to_string()))?;
            let text = extract_page_text_from_doc(&doc, 0);
            let compressed = crate::features::pdf::compress::compress_rgba_to_png(
                &raw_page.data,
                raw_page.width,
                raw_page.height,
            )
            .unwrap_or(raw_page.data);
            (
                PageData {
                    width: raw_page.width,
                    height: raw_page.height,
                    data: compressed,
                },
                text,
            )
        } else {
            (
                PageData {
                    width: 0,
                    height: 0,
                    data: Vec::new(),
                },
                None,
            )
        };
        empty_mupdf_store();
        Ok(ParsedContent::Pdf {
            page_count,
            first_page,
            outline,
            page_dimensions,
            first_page_text,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pdf_metadata() {
        let pdf_bytes = create_simple_pdf();
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("test.pdf");
        std::fs::write(&file_path, &pdf_bytes).unwrap();

        let parser = PdfParser;
        let result = parser.parse(&file_path);

        match result {
            Ok(ParsedContent::Pdf {
                page_count,
                first_page,
                first_page_text,
                ..
            }) => {
                assert_eq!(page_count, 1);
                assert!(first_page.width > 0);
                assert!(first_page_text.is_some());
                let text = first_page_text.unwrap();
                assert!(!text.lines.is_empty());
                assert!(text.lines[0].text.contains("Hello PDF!"));
                assert!(!text.lines[0].chars.is_empty());
                let first_char = &text.lines[0].chars[0];
                assert_eq!(first_char.ch, 'H');
                assert!(first_char.rect[2] > first_char.rect[0]); // x1 > x0
                assert!(first_char.rect[3] > first_char.rect[1]); // y1 > y0

                // Test selection computation
                let sel = crate::features::pdf::selection::PdfSelection::new(
                    crate::features::pdf::selection::PdfPosition {
                        page: 0,
                        line: 0,
                        char_idx: 0,
                    },
                    crate::features::pdf::selection::PdfPosition {
                        page: 0,
                        line: 0,
                        char_idx: 5,
                    },
                );
                let rects = crate::features::pdf::selection::compute_selection_rects(
                    &text, 0, &sel, 1.0, 100.0, 50.0,
                );
                assert_eq!(rects.len(), 1);
                assert!(rects[0].width > 10.0);
                assert!(rects[0].height > 10.0);
            }
            _ => panic!("Expected Pdf variant"),
        }
    }

    #[test]
    fn render_pdf_page_works() {
        let pdf_bytes = create_simple_pdf();
        let dir = std::env::temp_dir().join("kglance-pdf-render-test");
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join("test.pdf");
        assert!(std::fs::write(&file_path, &pdf_bytes).is_ok());

        let result = render_pdf_page(&file_path, 0);
        let _ = std::fs::remove_dir_all(&dir);

        let page = result.expect("render_pdf_page should succeed");
        assert!(page.width > 0);
        assert!(page.height > 0);
        assert!(!page.data.is_empty());
    }

    #[test]
    fn supports_pdf_extension() {
        let parser = PdfParser;
        assert!(parser.is_supported(Path::new("doc.pdf")));
        assert!(!parser.is_supported(Path::new("doc.txt")));
        assert!(!parser.is_supported(Path::new("file.png")));
    }

    #[test]
    fn returns_error_for_invalid_pdf() {
        let mut tmp = tempfile::Builder::new().suffix(".pdf").tempfile().unwrap();
        use std::io::Write;
        write!(tmp, "not a pdf file").unwrap();
        let parser = PdfParser;
        let result = parser.parse(tmp.path());
        assert!(result.is_err());
    }

    #[test]
    fn extract_pdf_pages_text_batch_works() {
        let pdf_bytes = create_simple_pdf();
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("test_batch.pdf");
        std::fs::write(&file_path, &pdf_bytes).unwrap();

        let batch_results = extract_pdf_pages_text_batch(&file_path, &[0]);
        assert_eq!(batch_results.len(), 1);
        assert_eq!(batch_results[0].0, 0);
        assert!(batch_results[0].1.is_some());
        let text = batch_results[0].1.as_ref().unwrap();
        assert!(!text.lines.is_empty());
        assert!(text.lines[0].text.contains("Hello PDF!"));

        let empty_results = extract_pdf_pages_text_batch(&file_path, &[]);
        assert!(empty_results.is_empty());
    }

    fn create_simple_pdf() -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"%PDF-1.4\n");
        buf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        buf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
        buf.extend_from_slice(
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792]
            /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n",
        );
        buf.extend_from_slice(
            b"4 0 obj\n<< /Length 44 >>\nstream\nBT /F1 24 Tf 100 700 Td (Hello PDF!) Tj ET\nendstream\nendobj\n",
        );
        buf.extend_from_slice(
            b"5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
        );
        buf.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n0000000266 00000 n \n0000000364 00000 n \ntrailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n435\n%%EOF\n");
        for b in &mut buf {
            if *b == b'\t' {
                *b = b' ';
            }
        }
        buf
    }

    use crate::features::pdf::selection::PdfLine;

    #[test]
    fn test_sort_lines_reading_order_scattered_presentation_blocks() {
        let mut lines = vec![
            PdfLine {
                text: "Bullet 4 (Bottom)".to_string(),
                rect: [100.0, 280.0, 500.0, 310.0],
                chars: vec![],
            },
            PdfLine {
                text: "Slide Header (Top)".to_string(),
                rect: [100.0, 20.0, 500.0, 50.0],
                chars: vec![],
            },
            PdfLine {
                text: "Bullet 2".to_string(),
                rect: [100.0, 180.0, 500.0, 210.0],
                chars: vec![],
            },
            PdfLine {
                text: "Section a".to_string(),
                rect: [100.0, 80.0, 500.0, 110.0],
                chars: vec![],
            },
            PdfLine {
                text: "Bullet 3".to_string(),
                rect: [100.0, 230.0, 500.0, 260.0],
                chars: vec![],
            },
            PdfLine {
                text: "Bullet 1".to_string(),
                rect: [100.0, 130.0, 500.0, 160.0],
                chars: vec![],
            },
        ];

        sort_lines_reading_order(&mut lines);

        assert_eq!(lines[0].text, "Slide Header (Top)");
        assert_eq!(lines[1].text, "Section a");
        assert_eq!(lines[2].text, "Bullet 1");
        assert_eq!(lines[3].text, "Bullet 2");
        assert_eq!(lines[4].text, "Bullet 3");
        assert_eq!(lines[5].text, "Bullet 4 (Bottom)");
    }

    #[test]
    fn test_sort_lines_reading_order_two_columns() {
        let mut lines = vec![
            PdfLine {
                text: "Left Title".to_string(),
                rect: [50.0, 50.0, 200.0, 70.0],
                chars: vec![],
            },
            PdfLine {
                text: "Right Title".to_string(),
                rect: [300.0, 50.0, 450.0, 70.0],
                chars: vec![],
            },
            PdfLine {
                text: "Left Line 1".to_string(),
                rect: [50.0, 80.0, 250.0, 95.0],
                chars: vec![],
            },
            PdfLine {
                text: "Right Line 1".to_string(),
                rect: [300.0, 80.0, 500.0, 95.0],
                chars: vec![],
            },
            PdfLine {
                text: "Left Line 2".to_string(),
                rect: [50.0, 100.0, 250.0, 115.0],
                chars: vec![],
            },
            PdfLine {
                text: "Right Line 2".to_string(),
                rect: [300.0, 100.0, 500.0, 115.0],
                chars: vec![],
            },
        ];

        sort_lines_reading_order(&mut lines);

        assert_eq!(lines[0].text, "Left Title");
        assert_eq!(lines[1].text, "Left Line 1");
        assert_eq!(lines[2].text, "Left Line 2");
        assert_eq!(lines[3].text, "Right Title");
        assert_eq!(lines[4].text, "Right Line 1");
        assert_eq!(lines[5].text, "Right Line 2");
    }

    #[test]
    fn test_inspect_test_2col_file() {
        let p = std::path::Path::new("test_2col.local.pdf");
        if !p.exists() {
            return;
        }
        let text = extract_pdf_page_text(p, 0).expect("extract text");
        // Verify that the lines are sorted into columns rather than interleaved
        let first_left = text
            .lines
            .iter()
            .position(|l| l.text.contains("Cột Bên Trái"))
            .unwrap();
        let first_right = text
            .lines
            .iter()
            .position(|l| l.text.contains("Cột Bên Phải"))
            .unwrap();
        assert!(
            first_left < first_right,
            "Left column must come before right column"
        );
        // Verify all left column lines come before first right column line
        let last_left = text
            .lines
            .iter()
            .rposition(|l| l.text.contains("cột 1"))
            .unwrap();
        assert!(
            last_left < first_right,
            "All left column lines must precede right column"
        );
    }

    #[test]
    fn test_sort_lines_reading_order_total_order_stability() {
        let mut lines = Vec::new();
        for i in 0..100 {
            let y = (i as f32) * 1.5;
            let x = if i % 2 == 0 { 200.0 } else { 50.0 };
            lines.push(PdfLine {
                text: format!("Line {i}"),
                rect: [x, y, x + 100.0, y + 10.0],
                chars: vec![],
            });
        }

        sort_lines_reading_order(&mut lines);
        assert_eq!(lines.len(), 100);
    }
}
