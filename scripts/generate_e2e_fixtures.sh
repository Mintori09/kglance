#!/usr/bin/env bash
set -euo pipefail

OUT_DIR="tests/fixtures/e2e"
mkdir -p "$OUT_DIR"

# 1. Text / Structured fixtures
cat > "$OUT_DIR/sample.md" <<'EOF'
# Sample Markdown

This is a **scrollable** E2E fixture for Kglance.

- Item 1
- Item 2

> Quote block for visual verification.

| Column A | Column B |
| :--- | :--- |
| Value 1 | Value 2 |
| Value 3 | Value 4 |

```rust
fn main() {
    println!("hello");
}
```
EOF

for i in $(seq 1 12); do
    cat >> "$OUT_DIR/sample.md" <<EOF

## Section $i

Paragraph $i for kinetic scroll and TOC testing in Kglance. Lorem ipsum dolor sit amet, consectetur adipiscing elit.
EOF
done

cat > "$OUT_DIR/sample.json" <<'EOF'
{
  "name": "kglance-e2e",
  "version": 1,
  "items": ["alpha", "beta", "gamma"],
  "enabled": true
}
EOF

cat > "$OUT_DIR/sample.csv" <<'EOF'
id,name,score
1,Alice,95.5
2,Bob,88.0
3,Charlie,91.2
EOF

printf "id\tname\tscore\n1\tAlice\t95.5\n2\tBob\t88.0\n3\tCharlie\t91.2\n" > "$OUT_DIR/sample.tsv"

cat > "$OUT_DIR/sample.rs" <<'EOF'
/// Minimal Rust fixture for syntax highlighting.
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn main() {
    let sum = add(2, 3);
    println!("sum={sum}");
}
EOF

cat > "$OUT_DIR/sample.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120">
  <rect width="120" height="120" fill="#1e293b"/>
  <circle cx="60" cy="60" r="40" fill="#38bdf8"/>
</svg>
EOF

cat > "$OUT_DIR/sample.typ" <<'EOF'
= Sample Typst Document

Hello from *Typst* E2E fixture.

$ E = m c^2 $
EOF

cat > "$OUT_DIR/broken.typ" <<'EOF'
= Broken Typst Document

#let x = (1 + 
#unclosed_function(
EOF

cat > "$OUT_DIR/sample.ipynb" <<'EOF'
{
 "cells": [
  {
   "cell_type": "markdown",
   "metadata": {},
   "source": ["# Sample Notebook\n", "Minimal E2E fixture."]
  },
  {
   "cell_type": "code",
   "execution_count": 1,
   "metadata": {},
   "outputs": [
    {
     "name": "stdout",
     "output_type": "stream",
     "text": ["42\n"]
    }
   ],
   "source": ["print(40 + 2)"]
  }
 ],
 "metadata": {
  "kernelspec": {
   "display_name": "Python 3",
   "language": "python",
   "name": "python3"
  }
 },
 "nbformat": 4,
 "nbformat_minor": 5
}
EOF

: > "$OUT_DIR/empty.txt"

printf '%%PDF-1.4\n%%CORRUPT_E2E_FIXTURE\nnot-a-valid-pdf-body\n' > "$OUT_DIR/corrupt.pdf"

# 2. SQLite fixture
rm -f "$OUT_DIR/sample.sqlite"
sqlite3 "$OUT_DIR/sample.sqlite" <<'SQL'
CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, role TEXT NOT NULL);
INSERT INTO users (name, role) VALUES ('Alice', 'admin'), ('Bob', 'viewer');
SQL

# 3. ZIP fixture
python3 - <<PY
import zipfile
with zipfile.ZipFile("$OUT_DIR/sample.zip", "w", compression=zipfile.ZIP_DEFLATED) as zf:
    zf.writestr("hello.txt", "Hello from sample.zip\n")
    zf.writestr("nested/data.json", '{"ok": true}\n')
PY

# 4. Minimal valid PDF
python3 - <<PY
pdf_objects = [
    b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
    b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
    b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n",
    b"4 0 obj\n<< /Length 44 >>\nstream\nBT /F1 12 Tf 20 100 Td (Hello E2E PDF) Tj ET\nendstream\nendobj\n",
    b"5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
]
header = b"%PDF-1.4\n"
body = bytearray(header)
offsets = [0]
for obj in pdf_objects:
    offsets.append(len(body))
    body.extend(obj)
xref_pos = len(body)
body.extend(f"xref\n0 {len(offsets)}\n".encode())
body.append(b"0000000000 65535 f \n") if False else None
xref_lines = ["0000000000 65535 f \n"] + [f"{off:010d} 00000 n \n" for off in offsets[1:]]
body.extend("".join(xref_lines).encode())
body.extend(f"trailer\n<< /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n".encode())
with open("$OUT_DIR/sample.pdf", "wb") as f:
    f.write(body)
PY

# 4b. Multi-page PDFs for scroll/lazy-loading and memory tests
python3 - <<PY
def build_multipage_pdf(path, page_count):
    objs = {}
    page_ids = [4 + 2 * i for i in range(page_count)]
    content_ids = [5 + 2 * i for i in range(page_count)]
    objs[1] = b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n"
    kids = " ".join(f"{pid} 0 R" for pid in page_ids)
    objs[2] = f"2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {page_count} >>\nendobj\n".encode()
    objs[3] = b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n"
    for i in range(page_count):
        pid, cid = page_ids[i], content_ids[i]
        objs[pid] = (
            f"{pid} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] "
            f"/Contents {cid} 0 R /Resources << /Font << /F1 3 0 R >> >> >>\nendobj\n"
        ).encode()
        stream = f"BT /F1 12 Tf 20 100 Td (Page {i + 1}) Tj ET".encode()
        objs[cid] = (
            f"{cid} 0 obj\n<< /Length {len(stream)} >>\nstream\n".encode()
            + stream
            + b"\nendstream\nendobj\n"
        )
    body = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for oid in sorted(objs):
        offsets[oid] = len(body)
        body.extend(objs[oid])
    xref_pos = len(body)
    max_id = max(objs)
    body.extend(f"xref\n0 {max_id + 1}\n0000000000 65535 f \n".encode())
    for oid in range(1, max_id + 1):
        body.extend(f"{offsets[oid]:010d} 00000 n \n".encode())
    body.extend(f"trailer\n<< /Size {max_id + 1} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n".encode())
    with open(path, "wb") as f:
        f.write(body)

build_multipage_pdf("$OUT_DIR/sample_multi.pdf", 20)
build_multipage_pdf("$OUT_DIR/sample_large.pdf", 120)
PY

# 5. Minimal valid EPUB
python3 - <<PY
import zipfile
with zipfile.ZipFile("$OUT_DIR/sample.epub", "w") as zf:
    zf.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    zf.writestr("META-INF/container.xml", '''<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>''')
    zf.writestr("OEBPS/content.opf", '''<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="BookId" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Sample E2E EPUB</dc:title>
    <dc:language>en</dc:language>
    <dc:identifier id="BookId">urn:uuid:00000000-0000-0000-0000-000000000001</dc:identifier>
  </metadata>
  <manifest>
    <item id="chap1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="chap1"/>
  </spine>
</package>''')
    zf.writestr("OEBPS/chapter1.xhtml", '''<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>Chapter 1</title></head>
  <body><h1>Chapter 1</h1><p>Minimal EPUB fixture.</p></body>
</html>''')
PY

# 6. Minimal valid PNG
magick -size 64x64 xc:#38bdf8 "$OUT_DIR/sample.png"

# 7. Minimal valid MP3 & MP4
ffmpeg -y -loglevel error -f lavfi -i "sine=frequency=440:duration=1" -b:a 32k "$OUT_DIR/sample.mp3"
ffmpeg -y -loglevel error -f lavfi -i "color=c=blue:s=128x128:d=1" -c:v libx264 -pix_fmt yuv420p -t 1 "$OUT_DIR/sample.mp4"

# 8. Minimal valid DOCX
python3 - <<PY
import zipfile
with zipfile.ZipFile("$OUT_DIR/sample.docx", "w", compression=zipfile.ZIP_DEFLATED) as zf:
    zf.writestr("[Content_Types].xml", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>''')
    zf.writestr("_rels/.rels", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>''')
    zf.writestr("word/document.xml", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Hello from sample.docx</w:t></w:r></w:p>
  </w:body>
</w:document>''')
PY

# 9. Minimal valid XLSX
python3 - <<PY
import zipfile
with zipfile.ZipFile("$OUT_DIR/sample.xlsx", "w", compression=zipfile.ZIP_DEFLATED) as zf:
    zf.writestr("[Content_Types].xml", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>''')
    zf.writestr("_rels/.rels", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>''')
    zf.writestr("xl/_rels/workbook.xml.rels", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>''')
    zf.writestr("xl/workbook.xml", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets>
</workbook>''')
    zf.writestr("xl/worksheets/sheet1.xml", '''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1"><c r="A1" t="inlineStr"><is><t>Name</t></is></c><c r="B1" t="inlineStr"><is><t>Value</t></is></c></row>
    <row r="2"><c r="A2" t="inlineStr"><is><t>Alpha</t></is></c><c r="B2"><v>42</v></c></row>
  </sheetData>
</worksheet>''')
PY

# 10. Minimal Wavefront OBJ
cat > "$OUT_DIR/sample.obj" <<'EOF'
# Minimal triangle
v 0.0 0.0 0.0
v 1.0 0.0 0.0
v 0.0 1.0 0.0
f 1 2 3
EOF

# 11. Minimal TTF (copy smallest system .ttf under 500 KB)
TTF_SRC=$(python3 - <<'PY'
import os, subprocess
out = subprocess.check_output(["fc-list", "--format=%{file}\n"], text=True)
best = None
for line in out.splitlines():
    p = line.strip()
    if p.endswith(".ttf") and os.path.isfile(p):
        sz = os.path.getsize(p)
        if sz < 512000 and (best is None or sz < best[0]):
            best = (sz, p)
if best:
    print(best[1])
PY
)

if [ -n "${TTF_SRC:-}" ] && [ -f "$TTF_SRC" ]; then
  cp "$TTF_SRC" "$OUT_DIR/sample.ttf"
else
  echo "Warning: no small system .ttf found" >&2
  exit 1
fi

echo "Generated E2E fixtures in $OUT_DIR"
