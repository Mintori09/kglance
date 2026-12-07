#!/usr/bin/env bash
set -euo pipefail
sudo -v

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

TARGET_RELEASE="$PROJECT_ROOT/target/release-fast/kglance"
TARGET_DAEMON="$PROJECT_ROOT/target/release-fast/kglance-daemon"
INSTALL_DEST="/usr/bin/kglance"
INSTALL_DAEMON_DEST="/usr/bin/kglance-daemon"

echo "==> Building kglance (release-fast mode)..."
cd "$PROJECT_ROOT"
just release-fast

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
