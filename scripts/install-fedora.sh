#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN_SRC="$ROOT/src-tauri/target/release/dockgate"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "Release binary not found. Build first:"
  echo "  npm install && npm run build && (cd src-tauri && cargo build --release)"
  exit 1
fi

mkdir -p "$HOME/.local/bin"
cp -f "$BIN_SRC" "$HOME/.local/bin/dockgate"
chmod +x "$HOME/.local/bin/dockgate"

for size in 32 64 128 256 512; do
  dir="$HOME/.local/share/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$dir"
  if [[ -f "$ROOT/src-tauri/icons/${size}x${size}.png" ]]; then
    cp -f "$ROOT/src-tauri/icons/${size}x${size}.png" "$dir/dockgate.png"
  else
    python3 - <<PY
from PIL import Image
Image.open("$ROOT/src-tauri/icons/128x128.png").resize(($size, $size), Image.Resampling.LANCZOS).save("$dir/dockgate.png")
PY
  fi
done

mkdir -p "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/dockgate.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Dockgate
Comment=Switch Docker Compose projects on and off
Exec=$HOME/.local/bin/dockgate
Icon=dockgate
Terminal=false
Categories=Development;System;Utility;
StartupNotify=true
StartupWMClass=dockgate
EOF
chmod +x "$HOME/.local/share/applications/dockgate.desktop"

if [[ -d "$HOME/Desktop" ]]; then
  cp -f "$HOME/.local/share/applications/dockgate.desktop" "$HOME/Desktop/dockgate.desktop"
  chmod +x "$HOME/Desktop/dockgate.desktop"
  gio set "$HOME/Desktop/dockgate.desktop" metadata::trusted true 2>/dev/null || true
fi

update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Installed Dockgate to ~/.local/bin/dockgate"
echo "Launcher: search 'Dockgate' in your app menu, or use ~/Desktop/dockgate.desktop"
