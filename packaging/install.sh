#!/usr/bin/env bash
set -euo pipefail

APP_DIR="$HOME/.local/share/voxora"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "╔════════════════════════════════════════════════╗"
echo "║   Voxora — Installazione automatica per Linux    ║"
echo "╚════════════════════════════════════════════════╝"
echo ""

# 0. Install the small set of native build/UI dependencies on Debian/Ubuntu.
# Models and libvosk are downloaded separately from the Settings screen.
if command -v apt-get >/dev/null 2>&1; then
    NEED_PACKAGES=0
    for bin in cargo pkg-config; do command -v "$bin" >/dev/null 2>&1 || NEED_PACKAGES=1; done
    python3 -c 'import gi; gi.require_version("Gtk", "4.0"); gi.require_version("Adw", "1"); from gi.repository import Gtk, Adw' >/dev/null 2>&1 || NEED_PACKAGES=1
    if [ "$NEED_PACKAGES" -eq 1 ]; then
        echo "==> Installazione delle dipendenze necessarie (GTK4, Libadwaita, Rust e audio)..."
        sudo apt-get update -qq
        sudo apt-get install -y cargo rustc pkg-config libasound2-dev python3-gi gir1.2-gtk-4.0 gir1.2-adw-1
    fi
fi

# 1. On Wayland, automatically set up ydotool + uinput so direct typing works everywhere
if [ "${XDG_SESSION_TYPE:-}" = "wayland" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
    NEED_SUDO=0
    command -v ydotool >/dev/null 2>&1 || NEED_SUDO=1
    [ -w /dev/uinput ] 2>/dev/null || NEED_SUDO=1

    if [ "$NEED_SUDO" -eq 1 ] && command -v apt-get >/dev/null 2>&1; then
        echo "==> Configurazione digitazione diretta su Wayland (ydotool + uinput)."
        echo "    Potrebbe essere richiesta la password di amministratore:"
        if ! command -v ydotool >/dev/null 2>&1; then
            sudo apt-get update -qq && sudo apt-get install -y ydotool
        fi
        # Ensure /dev/uinput is usable by members of the input group
        if [ ! -f /etc/udev/rules.d/80-voxora-uinput.rules ]; then
            echo 'KERNEL=="uinput", GROUP="input", MODE="0660", TAG+="uaccess"' | \
                sudo tee /etc/udev/rules.d/80-voxora-uinput.rules >/dev/null
            sudo udevadm control --reload-rules >/dev/null 2>&1 || true
            sudo udevadm trigger --subsystem-match=misc --sysname-match=uinput >/dev/null 2>&1 || true
        fi
        if ! id -nG "$USER" | grep -qw input; then
            sudo usermod -aG input "$USER"
            echo "    ℹ️  Utente aggiunto al gruppo 'input' (attivo al prossimo accesso)."
        fi
        if command -v systemctl >/dev/null 2>&1; then
            systemctl --user enable --now ydotoold.service >/dev/null 2>&1 || true
        fi
    fi
fi

# 2. Check optional runtime tools
if ! command -v xprop >/dev/null 2>&1 && command -v apt-get >/dev/null 2>&1; then
    echo "==> Installazione x11-utils (per finestra sempre in sovraimpressione)..."
    sudo apt-get install -y x11-utils || true
fi

# 3. Build Rust release binary if missing
mkdir -p "$APP_DIR/ui" "$BIN_DIR" "$DESKTOP_DIR" "$ICON_DIR"
if [ ! -f "$REPO_DIR/target/release/voxora-engine" ]; then
    echo "==> Compilazione motore Rust (release)..."
    export PATH="$HOME/.cargo/bin:$PATH"
    (cd "$REPO_DIR" && cargo build --release)
fi

# 4. Install binary, UI, icons, and desktop entry atomically
echo "==> Installazione file in ~/.local/..."
install -m 755 "$REPO_DIR/target/release/voxora-engine" "$BIN_DIR/voxora-engine"
cp "$REPO_DIR/ui/"*.py "$APP_DIR/ui/"
chmod +x "$APP_DIR/ui/voxora_ui.py"
install -m 644 "$REPO_DIR/data/icons/voxora-mic.png" "$APP_DIR/ui/voxora-mic.png"

chmod 755 "$HOME/.local/share/icons/hicolor/scalable" "$ICON_DIR" 2>/dev/null || true
install -m 644 "$REPO_DIR/data/icons/voxora.svg" "$ICON_DIR/voxora.svg"
install -m 644 "$REPO_DIR/data/icons/voxora-mic.svg" "$ICON_DIR/voxora-mic.svg"

sed -e "s|^Exec=.*|Exec=$BIN_DIR/voxora-engine settings|" \
    -e "s|^Icon=.*|Icon=$ICON_DIR/voxora.svg|" \
    "$REPO_DIR/data/voxora.desktop" > "$DESKTOP_DIR/voxora.desktop"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

# 5. Register default GNOME global shortcut (Super + Alt + H)
"$BIN_DIR/voxora-engine" apply-hotkey || true

echo ""
echo "✅ Voxora installato e pronto all'uso!"
echo "   • Scorciatoia globale: Super + Alt + H (personalizzabile dalle Impostazioni)"
echo "   • Apri Impostazioni:   cerca 'Voxora' nel menu app oppure: voxora-engine settings"
echo "   • Diagnostica:         voxora-engine doctor"
