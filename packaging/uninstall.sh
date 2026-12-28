#!/usr/bin/env bash
set -euo pipefail

BIN="$HOME/.local/bin/voxora-engine"
if [ -x "$BIN" ]; then
    "$BIN" stop || true
    "$BIN" remove-hotkey || true
fi

rm -f "$BIN"
rm -f "$HOME/.local/share/applications/voxora.desktop"
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/voxora.svg"
rm -rf "$HOME/.local/share/voxora/ui"

echo "✅ Voxora rimosso. I modelli scaricati in ~/.local/share/voxora/models sono stati conservati."
echo "   Per rimuovere anche modelli e configurazione: rm -rf ~/.local/share/voxora ~/.config/voxora"
