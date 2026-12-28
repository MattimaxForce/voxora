#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
STAGE="${1:-$ROOT/build/stage}"
ARCH="${2:-$(uname -m)}"
case "$ARCH" in
  x86_64|amd64) ARCH=amd64 ;;
  aarch64|arm64) ARCH=arm64 ;;
  *) echo "Architettura non supportata: $ARCH" >&2; exit 1 ;;
esac

export PATH="${HOME}/.cargo/bin:${PATH}"
(cd "$ROOT" && cargo build --locked --release)
rm -rf "$STAGE"
install -d "$STAGE/usr/bin" "$STAGE/usr/share/voxora/ui" \
  "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/scalable/apps" \
  "$STAGE/usr/share/doc/voxora"
install -m 755 "$ROOT/target/release/voxora-engine" "$STAGE/usr/bin/voxora-engine"
install -m 644 "$ROOT"/ui/*.py "$STAGE/usr/share/voxora/ui/"
install -m 644 "$ROOT/data/icons/voxora-mic.png" "$STAGE/usr/share/voxora/ui/voxora-mic.png"
install -m 644 "$ROOT/data/icons/voxora.svg" "$STAGE/usr/share/icons/hicolor/scalable/apps/voxora.svg"
install -m 644 "$ROOT/data/voxora.desktop" "$STAGE/usr/share/applications/voxora.desktop"
install -m 644 "$ROOT/README.md" "$STAGE/usr/share/doc/voxora/README.md"
install -m 644 "$ROOT/LICENSE" "$STAGE/usr/share/doc/voxora/copyright"
echo "$ARCH" > "$STAGE/.voxora-architecture"
echo "Staging completato: $STAGE ($ARCH)"
