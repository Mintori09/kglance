#!/usr/bin/env bash
set -euo pipefail

# Headless Wayland E2E test runner for Kglance.
# Launches kglance --standalone <fixture> inside a headless Wayland compositor,
# injects real keystrokes & scroll gestures, and captures screenshots.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
FIXTURE_DIR="${REPO_ROOT}/tests/fixtures/e2e"
OUT_DIR="${KGLANCE_E2E_OUT:-/tmp/kglance-e2e-headless}"

FIXTURES=(
    "sample.md"
    "sample.pdf"
    "sample.png"
    "sample.csv"
)

PIDS=()

cleanup() {
    local exit_code=$?
    for pid in "${PIDS[@]:-}"; do
        if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            wait "$pid" 2>/dev/null || true
        fi
    done
    exit "$exit_code"
}
trap cleanup EXIT INT TERM

log() {
    printf '[e2e-headless] %s\n' "$*"
}

warn() {
    printf '[e2e-headless] WARN: %s\n' "$*" >&2
}

resolve_kglance_bin() {
    if [[ -n "${KGLANCE_BIN:-}" ]] && [[ -x "${KGLANCE_BIN}" ]]; then
        printf '%s\n' "${KGLANCE_BIN}"
        return 0
    fi
    for candidate in \
        "${REPO_ROOT}/target/release/kglance" \
        "${REPO_ROOT}/target/debug/kglance"
    do
        if [[ -x "$candidate" ]]; then
            printf '%s\n' "$candidate"
            return 0
        fi
    done
    if command -v kglance >/dev/null 2>&1; then
        command -v kglance
        return 0
    fi
    return 1
}

detect_compositor() {
    if command -v cage >/dev/null 2>&1; then
        printf 'cage\n'
    elif command -v kwin_wayland >/dev/null 2>&1; then
        printf 'kwin_wayland\n'
    elif command -v weston >/dev/null 2>&1; then
        printf 'weston\n'
    else
        printf 'none\n'
    fi
}

detect_input_tool() {
    if command -v ydotool >/dev/null 2>&1; then
        printf 'ydotool\n'
    elif command -v wtype >/dev/null 2>&1; then
        printf 'wtype\n'
    else
        printf 'none\n'
    fi
}

start_compositor() {
    local compositor="$1"
    local socket_name="kglance-e2e-$$"
    export WAYLAND_DISPLAY="$socket_name"

    case "$compositor" in
        cage)
            # cage wraps a single client; we launch a sleep/shell or handle per-fixture
            log "Using cage (per-fixture launch mode)"
            ;;
        kwin_wayland)
            log "Starting headless kwin_wayland on WAYLAND_DISPLAY=${WAYLAND_DISPLAY}"
            QT_QPA_PLATFORM=wayland kwin_wayland --virtual --socket="$socket_name" --no-lockscreen --no-global-shortcuts >/dev/null 2>&1 &
            PIDS+=("$!")
            sleep 1.5
            ;;
        weston)
            log "Starting headless weston on WAYLAND_DISPLAY=${WAYLAND_DISPLAY}"
            weston --backend=headless-backend.so --socket="$socket_name" >/dev/null 2>&1 &
            PIDS+=("$!")
            sleep 1.0
            ;;
        *)
            return 1
            ;;
    esac
}

inject_key() {
    local input_tool="$1"
    local key="$2"

    case "$input_tool" in
        ydotool)
            case "$key" in
                PageDown) ydotool key 109:1 109:0 ;;
                Ctrl+,)   ydotool key 29:1 51:1 51:0 29:0 ;;
                Esc)      ydotool key 1:1 1:0 ;;
                *)        warn "Unsupported ydotool key: $key" ;;
            esac
            ;;
        wtype)
            case "$key" in
                PageDown) wtype -k Next ;;
                Ctrl+,)   wtype -M ctrl -k comma -m ctrl ;;
                Esc)      wtype -k Escape ;;
                *)        warn "Unsupported wtype key: $key" ;;
            esac
            ;;
        none)
            ;;
    esac
}

inject_fast_scroll() {
    local input_tool="$1"
    case "$input_tool" in
        ydotool)
            # Fast downward wheel scroll burst
            for _ in 1 2 3 4 5; do
                ydotool mousemove -w -- 0 -5
                sleep 0.02
            done
            ;;
        wtype)
            # wtype does not support pointer scroll; fallback to rapid PageDown
            for _ in 1 2 3; do
                wtype -k Next
                sleep 0.03
            done
            ;;
        none)
            ;;
    esac
}

capture_screenshot() {
    local dest="$1"
    if command -v spectacle >/dev/null 2>&1; then
        spectacle -b -n -a -o "$dest" || warn "spectacle failed for $dest"
    elif command -v grim >/dev/null 2>&1; then
        grim "$dest" || warn "grim failed for $dest"
    fi
}

run_fixture_test() {
    local kglance_bin="$1"
    local compositor="$2"
    local input_tool="$3"
    local has_grim="$4"
    local fixture="$5"
    local fixture_path="${FIXTURE_DIR}/${fixture}"
    local fixture_out="${OUT_DIR}/${fixture//./_}"

    if [[ ! -f "$fixture_path" ]]; then
        warn "Fixture not found, skipping: $fixture_path"
        return 0
    fi

    mkdir -p "$fixture_out"
    log "Testing fixture: $fixture"

    local app_pid=""
    if [[ "$compositor" == "cage" ]]; then
        cage -d -- "$kglance_bin" --standalone "$fixture_path" >/dev/null 2>&1 &
        app_pid="$!"
    else
        "$kglance_bin" --standalone "$fixture_path" >/dev/null 2>&1 &
        app_pid="$!"
    fi
    PIDS+=("$app_pid")

    # Wait for window to render
    sleep 1.0

    if [[ "$has_grim" == "yes" ]]; then
        capture_screenshot "${fixture_out}/01_before.png"
    fi

    if [[ "$input_tool" != "none" ]]; then
        log "  Injecting PageDown, fast scroll, Ctrl+,, Esc via $input_tool"
        inject_key "$input_tool" "PageDown"
        sleep 0.2

        inject_fast_scroll "$input_tool"

        if [[ "$has_grim" == "yes" ]]; then
            for frame in 1 2 3 4 5; do
                capture_screenshot "${fixture_out}/02_scroll_frame_${frame}.png"
                sleep 0.05
            done
        else
            sleep 0.25
        fi

        inject_key "$input_tool" "Ctrl+,"
        sleep 0.2

        if [[ "$has_grim" == "yes" ]]; then
            capture_screenshot "${fixture_out}/03_after_settings.png"
        fi

        inject_key "$input_tool" "Esc"
        sleep 0.2
    else
        log "  Skipping input injection (no ydotool/wtype)"
    fi

    if kill -0 "$app_pid" 2>/dev/null; then
        kill "$app_pid" 2>/dev/null || true
        wait "$app_pid" 2>/dev/null || true
    fi
}

main() {
    local kglance_bin
    if ! kglance_bin="$(resolve_kglance_bin)"; then
        warn "kglance binary not found. Build with 'just build' or set KGLANCE_BIN=/path/to/kglance."
        exit 0
    fi
    log "Using kglance binary: $kglance_bin"

    local compositor
    compositor="$(detect_compositor)"
    if [[ "$compositor" == "none" ]]; then
        warn "No headless Wayland compositor found (checked: cage, kwin_wayland, weston)."
        warn "Install one of: cage, kwin_wayland (plasma-workspace), or weston to run headless Wayland E2E tests."
        exit 0
    fi
    log "Detected Wayland compositor: $compositor"

    local input_tool
    input_tool="$(detect_input_tool)"
    if [[ "$input_tool" == "none" ]]; then
        warn "No Wayland input injection tool found (checked: ydotool, wtype)."
        warn "Install ydotool (with ydotoold running) or wtype to enable keystroke/scroll injection."
    else
        log "Detected input tool: $input_tool"
    fi

    local has_screenshot="no"
    if command -v spectacle >/dev/null 2>&1; then
        has_screenshot="yes"
        log "Detected screenshot tool: spectacle"
    elif command -v grim >/dev/null 2>&1; then
        has_screenshot="yes"
        log "Detected screenshot tool: grim"
    else
        warn "Neither spectacle nor grim found; screenshots and 5-frame kinetic scroll capture will be skipped."
        warn "Install spectacle (KDE) or grim to enable Wayland screenshot verification."
    fi

    mkdir -p "$OUT_DIR"
    if command -v spectacle >/dev/null 2>&1 && [[ -n "${WAYLAND_DISPLAY:-}" ]] && [[ "${KGLANCE_E2E_FORCE_VIRTUAL:-0}" != "1" ]]; then
        log "Using active KDE Wayland session ($WAYLAND_DISPLAY) so spectacle & ydotool target kglance directly."
    else
        start_compositor "$compositor"
    fi

    for fixture in "${FIXTURES[@]}"; do
        run_fixture_test "$kglance_bin" "$compositor" "$input_tool" "$has_screenshot" "$fixture"
    done

    log "Headless E2E run complete. Artifacts (if any) in: $OUT_DIR"
}

main "$@"
