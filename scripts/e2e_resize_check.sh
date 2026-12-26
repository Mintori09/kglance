#!/usr/bin/env bash
set -euo pipefail

BIN_FILE="${1:-target/debug/kglance-daemon}"
NEXT_FILE="${2:-README.md}"
OUT_DIR="${3:-/tmp/kglance-e2e-resize}"
KGLANCE_BIN="./target/debug/kglance"

if [[ ! -x "$KGLANCE_BIN" ]]; then
  echo "Missing executable: $KGLANCE_BIN (run 'just build' from repo root first)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"

for cmd in kdotool spectacle; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Missing required tool: $cmd" >&2
    exit 1
  fi
done

ACTIVE_PID=""
cleanup() {
  if [[ -n "$ACTIVE_PID" ]] && kill -0 "$ACTIVE_PID" >/dev/null 2>&1; then
    kill "$ACTIVE_PID" >/dev/null 2>&1 || true
    wait "$ACTIVE_PID" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

wait_for_window() {
  local win_id=""
  for _ in $(seq 1 30); do
    win_id="$(kdotool search --class "kglance" 2>/dev/null | head -n1 || true)"
    if [[ -z "$win_id" ]]; then
      win_id="$(kdotool search --name "^Kglance$" 2>/dev/null | head -n1 || true)"
    fi
    if [[ -n "$win_id" ]]; then
      echo "$win_id"
      return 0
    fi
    sleep 0.2
  done
  return 1
}

echo "Capturing native baseline for: $NEXT_FILE"
"$KGLANCE_BIN" --standalone "$NEXT_FILE" >/tmp/kglance-e2e-baseline.log 2>&1 &
ACTIVE_PID=$!
BASE_WIN_ID="$(wait_for_window || true)"
if [[ -z "$BASE_WIN_ID" ]]; then
  echo "FAIL: Could not find baseline kglance window for PID $ACTIVE_PID" >&2
  exit 1
fi
kdotool windowactivate "$BASE_WIN_ID" >/dev/null 2>&1 || true
sleep 0.6
spectacle -b -a -n -o "$OUT_DIR/00_baseline_native.png"
echo "Saved: $OUT_DIR/00_baseline_native.png"
cleanup
ACTIVE_PID=""
sleep 0.2

echo "Launching kglance --standalone with:"
echo "  1) $BIN_FILE"
echo "  2) $NEXT_FILE"

"$KGLANCE_BIN" --standalone "$BIN_FILE" "$NEXT_FILE" >/tmp/kglance-e2e.log 2>&1 &
ACTIVE_PID=$!
WIN_ID="$(wait_for_window || true)"
if [[ -z "$WIN_ID" ]]; then
  echo "FAIL: Could not find kglance window for PID $ACTIVE_PID" >&2
  exit 1
fi

kdotool windowactivate "$WIN_ID" >/dev/null 2>&1 || true
sleep 0.4

echo "Initial geometry:"
kdotool getwindowgeometry "$WIN_ID"
spectacle -b -a -n -o "$OUT_DIR/01_unsupported.png"
echo "Saved: $OUT_DIR/01_unsupported.png"

if command -v ydotool >/dev/null 2>&1; then
  # Ctrl + Shift + Right (29: Ctrl, 42: Shift, 106: Right)
  ydotool key 29:1 42:1 106:1 106:0 42:0 29:0
else
  echo "WARN: ydotool not found; skipping keystroke navigation." >&2
  exit 0
fi

sleep 0.15
echo "Geometry after 150ms:"
kdotool getwindowgeometry "$WIN_ID" || true
spectacle -b -a -n -o "$OUT_DIR/02_after_nav_150ms.png"

sleep 0.65
echo "Geometry after 800ms:"
kdotool getwindowgeometry "$WIN_ID" || true
spectacle -b -a -n -o "$OUT_DIR/03_after_nav_800ms.png"

echo "Saved:"
echo "  $OUT_DIR/02_after_nav_150ms.png"
echo "  $OUT_DIR/03_after_nav_800ms.png"

python3 - "$OUT_DIR/00_baseline_native.png" "$OUT_DIR/02_after_nav_150ms.png" "$OUT_DIR/03_after_nav_800ms.png" <<'PY'
import sys
try:
    from PIL import Image, ImageFilter, ImageStat
except ImportError:
    print("WARN: Pillow not installed; skipping sharpness comparison.")
    sys.exit(0)

def metrics(path):
    img = Image.open(path).convert("L")
    edges = img.filter(ImageFilter.FIND_EDGES)
    return img.size, ImageStat.Stat(edges).var[0]

size_b, sb = metrics(sys.argv[1])
size_1, s1 = metrics(sys.argv[2])
size_2, s2 = metrics(sys.argv[3])

r_settle = s2 / s1 if s1 > 0 else 1.0
r_150_base = s1 / sb if sb > 0 else 1.0
r_800_base = s2 / sb if sb > 0 else 1.0

print(f"Sizes: baseline={size_b}, 150ms={size_1}, 800ms={size_2}")
print(f"Sharpness: baseline={sb:.2f}, 150ms={s1:.2f}, 800ms={s2:.2f}")
print(f"Ratios: 800ms/150ms={r_settle:.2f}, 150ms/baseline={r_150_base:.2f}, 800ms/baseline={r_800_base:.2f}")

failed = False
if size_1 != size_b or size_2 != size_b:
    print("FAIL: Resized window dimensions do not match native baseline.")
    failed = True
if r_settle > 1.35:
    print("FAIL: Immediate post-resize frame appears noticeably blurrier than settled frame.")
    failed = True
if r_150_base < 0.75 or r_800_base < 0.75:
    print("FAIL: Post-resize frame is noticeably blurrier than native baseline (possible upscaling).")
    failed = True

if failed:
    sys.exit(1)
print("PASS: Post-resize frames match native baseline sharpness and dimensions.")
PY
