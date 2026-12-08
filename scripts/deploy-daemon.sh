#!/usr/bin/env bash
set -euo pipefail

# Authenticate once upfront and keep the sudo timestamp alive during the build
sudo -v
(
    SLEEP_PID=""
    trap '[ -n "$SLEEP_PID" ] && kill "$SLEEP_PID" 2>/dev/null || true; exit 0' TERM INT
    while kill -0 "$$" 2>/dev/null; do
        sudo -n true 2>/dev/null || exit 0
        sleep 50 &
        SLEEP_PID=$!
        wait "$SLEEP_PID" 2>/dev/null || true
        SLEEP_PID=""
    done
) &
SUDOLOOP_PID=$!
trap 'kill "$SUDOLOOP_PID" 2>/dev/null || true' EXIT

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

TARGET_RELEASE="$PROJECT_ROOT/target/release/kglance"
TARGET_DAEMON="$PROJECT_ROOT/target/release/kglance-daemon"
INSTALL_DEST="/usr/bin/kglance"
INSTALL_DAEMON_DEST="/usr/bin/kglance-daemon"

echo "==> Building kglance (release mode)..."
cd "$PROJECT_ROOT"
just release

if [ ! -f "$TARGET_RELEASE" ] || [ ! -f "$TARGET_DAEMON" ]; then
    echo "Error: Release binaries not found at $TARGET_RELEASE / $TARGET_DAEMON" >&2
    exit 1
fi

echo "==> Installing binaries to $INSTALL_DEST and $INSTALL_DAEMON_DEST (requires sudo)..."
sudo install -m 755 "$TARGET_RELEASE" "$INSTALL_DEST"
sudo install -m 755 "$TARGET_DAEMON" "$INSTALL_DAEMON_DEST"

echo "==> Restarting kglance user daemon..."
if systemctl --user is-enabled kglance >/dev/null 2>&1 || systemctl --user is-active kglance >/dev/null 2>&1; then
    systemctl --user restart kglance
    echo "✔ systemd service 'kglance.service' restarted successfully."
else
    # Fallback if not running via systemd service
    pkill -f "kglance daemon" || true
    nohup "$INSTALL_DEST" daemon >/dev/null 2>&1 &
    echo "✔ Standalone daemon restarted in background."
fi

echo "==> Done! Kglance daemon is running the latest build."
notify-send "Kglance updated" "Daemon restarted with latest build successfully!" || true
