#!/bin/sh
# Installs Comix for the current user (~/.local). Run "./install.sh --uninstall" to remove it.
set -e
cd "$(dirname "$0")"
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor/scalable/apps"

if [ "$1" = "--uninstall" ]; then
    rm -f "$BIN/comix" "$APPS/comix.desktop" "$ICONS/comix.svg"
    echo "Comix desinstalado."
    exit 0
fi

mkdir -p "$BIN" "$APPS" "$ICONS"
install -m 755 comix "$BIN/comix"
install -m 644 comix.desktop "$APPS/comix.desktop"
install -m 644 comix.svg "$ICONS/comix.svg"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
echo "Comix instalado en $BIN/comix"
command -v bsdtar >/dev/null || command -v unrar >/dev/null || command -v 7z >/dev/null ||
    echo "Aviso: para leer RAR/CBR instala bsdtar (paquete libarchive-tools), unrar o 7z."
