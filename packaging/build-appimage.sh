#!/usr/bin/env bash
# Creates an AppImage wrapper. GTK4/PyGObject and audio backends are system
# runtime dependencies; they are intentionally not copied from the build host.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ARCH="${1:-x86_64}"
case "$ARCH" in x86_64|amd64) APP_ARCH=x86_64 ;; aarch64|arm64) APP_ARCH=aarch64 ;; *) echo "Architettura non supportata: $ARCH" >&2; exit 1 ;; esac
STAGE="$ROOT/build/stage"
APPDIR="$ROOT/build/Voxora.AppDir"
OUT="$ROOT/build/Voxora-${APP_ARCH}.AppImage"
"$ROOT/packaging/stage.sh" "$STAGE" "$ARCH"
rm -rf "$APPDIR" && mkdir -p "$APPDIR"
cp -a "$STAGE/." "$APPDIR/"
cp "$ROOT/data/icons/voxora.svg" "$APPDIR/voxora.svg"
cp "$APPDIR/usr/share/applications/voxora.desktop" "$APPDIR/voxora.desktop"
sed -i 's|^Exec=.*|Exec=AppRun settings|' "$APPDIR/usr/share/applications/voxora.desktop"
cat > "$APPDIR/AppRun" <<'RUN'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
export PYTHONPATH="$HERE/usr/share/voxora/ui${PYTHONPATH:+:$PYTHONPATH}"
if (($# == 0)); then set -- settings; fi
exec "$HERE/usr/bin/voxora-engine" "$@"
RUN
chmod 755 "$APPDIR/AppRun"
if ! command -v appimagetool >/dev/null 2>&1; then
  echo "appimagetool non trovato. AppDir creato in $APPDIR" >&2
  exit 2
fi
ARCH="$APP_ARCH" appimagetool "$APPDIR" "$OUT"
echo "Creato: $OUT"
echo "Nota: GTK4, libadwaita, PyGObject e backend audio restano dipendenze del sistema."
