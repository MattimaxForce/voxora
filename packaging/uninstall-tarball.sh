#!/usr/bin/env bash
set -euo pipefail
rm -f "$HOME/.local/bin/voxora-engine" \
  "$HOME/.local/share/applications/voxora.desktop" \
  "$HOME/.local/share/icons/hicolor/scalable/apps/voxora.svg"
rm -rf "$HOME/.local/share/voxora/ui" "$HOME/.config/autostart/voxora.desktop"
update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
echo 'Voxora disinstallato. Le impostazioni e i modelli in ~/.config/voxora e ~/.local/share/voxora/models non sono stati eliminati.'
