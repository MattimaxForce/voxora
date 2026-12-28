#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${HOME}/.local"
install -d "$DEST/bin" "$DEST/share/voxora/ui" "$DEST/share/applications" "$DEST/share/icons/hicolor/scalable/apps"
install -m 755 "$ROOT/usr/bin/voxora-engine" "$DEST/bin/voxora-engine"
cp -a "$ROOT/usr/share/voxora/ui/." "$DEST/share/voxora/ui/"
sed -e "s|^Exec=.*|Exec=$DEST/bin/voxora-engine settings|" \
  "$ROOT/usr/share/applications/voxora.desktop" > "$DEST/share/applications/voxora.desktop"
install -m 644 "$ROOT/usr/share/icons/hicolor/scalable/apps/voxora.svg" "$DEST/share/icons/hicolor/scalable/apps/voxora.svg"
update-desktop-database "$DEST/share/applications" >/dev/null 2>&1 || true
printf '\nVoxora installato. Aprilo dal menu applicazioni oppure esegui: %s/bin/voxora-engine settings\n' "$DEST"
printf 'Il modello vocale NON è stato scaricato. Sceglilo dalla scheda Modelli al primo avvio.\n'
