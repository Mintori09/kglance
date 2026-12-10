# E2E Test Fixtures

Deterministic, minimal (< 500 KB) fixtures for Kglance end-to-end tests.

Generated via:

```bash
bash scripts/generate_e2e_fixtures.sh
```

## Text & Structured Fixtures

- `sample.md` — Minimal Markdown with heading, list, and fenced code block
- `sample.json` — Minimal JSON object
- `sample.csv` — 3-row CSV table
- `sample.tsv` — 3-row TSV table
- `sample.rs` — Minimal Rust source file
- `sample.svg` — 120x120 SVG with rect and circle
- `sample.typ` — Minimal valid Typst document
- `broken.typ` — Intentionally malformed Typst document for error handling tests
- `sample.ipynb` — Minimal Jupyter notebook (nbformat 4.5)
- `sample.sqlite` — SQLite database with `users` table (2 rows)
- `sample.zip` — ZIP archive containing `hello.txt` and `nested/data.json`
- `empty.txt` — 0-byte empty text file
- `corrupt.pdf` — Intentionally corrupted PDF header/body for error handling tests

## Binary Fixtures

- `sample.pdf` — Minimal valid 1-page PDF-1.4 document
- `sample_multi.pdf` — 20-page PDF for PDF scroll/lazy-loading tests
- `sample_large.pdf` — 120-page PDF for PDF memory/cache tests
- `sample.epub` — Minimal valid EPUB 2.0 archive
- `sample.png` — 64x64 solid PNG image
- `sample.mp3` — 1-second 440 Hz sine wave MP3
- `sample.mp4` — 1-second 128x128 H.264 MP4 video
- `sample.docx` — Minimal valid OOXML Word document
- `sample.xlsx` — Minimal valid OOXML Excel workbook
- `sample.obj` — Minimal Wavefront OBJ triangle
- `sample.ttf` — Minimal TrueType font copied from system fonts
