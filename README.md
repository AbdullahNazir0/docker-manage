# Dockgate

A PIN-locked desktop switchboard for Docker Compose projects. Point it at your projects folder, set a scan depth, then start or stop each stack with one switch.

## Features

- App lock with a 6-digit PIN (Argon2 hashed, stored locally)
- Custom desktop title bar with File / Edit / View / Help
- Change PIN from **Edit → Change PIN…**
- Choose a projects folder and scan depth (default `1`)
- Rescans that folder on every refresh
- Running stacks sort first, then alphabetical
- Toggle runs `docker compose up -d` or `docker compose down` (never `-v`)

Supported compose filenames: `compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml`.

## Requirements

- Docker with Compose v2 (`docker compose`)
- Rust toolchain ([rustup](https://rustup.rs/))
- Node.js 20+
- Linux packages for Tauri:

```bash
# Fedora
sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel openssl-devel

# Debian / Ubuntu
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf
```

## Run

```bash
npm install
npm run desktop
```

## Install on Fedora

1. Install build deps (once):

```bash
sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel openssl-devel gcc
```

2. Build the release app:

```bash
cd ~/Projects/docker-manage
npm install
npm run desktop:build
```

3. Install the binary:

```bash
mkdir -p ~/.local/bin
cp src-tauri/target/release/dockgate ~/.local/bin/
chmod +x ~/.local/bin/dockgate
```

Make sure `~/.local/bin` is on your `PATH`, then launch with `dockgate`.

Optional desktop entry:

```bash
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/128x128/apps
cp src-tauri/icons/128x128.png ~/.local/share/icons/hicolor/128x128/apps/dockgate.png
cat > ~/.local/share/applications/dockgate.desktop <<'EOF'
[Desktop Entry]
Name=Dockgate
Comment=Switch Docker Compose projects on and off
Exec=dockgate
Icon=dockgate
Terminal=false
Type=Application
Categories=Development;System;
EOF
update-desktop-database ~/.local/share/applications 2>/dev/null || true
```

## First use

1. Create a 6-digit PIN
2. Choose your projects folder and scan depth (`1` = direct children, `2` = nested too)
3. Flip switches to bring stacks up or down
4. **File → Lock** when you leave the desk

Change the folder later with **File → Projects Folder…**.

## Data

State lives at:

| OS | Path |
| --- | --- |
| Linux | `~/.local/share/dockgate/state.json` |
| macOS | `~/Library/Application Support/dockgate/state.json` |
| Windows | `%APPDATA%\dockgate\state.json` |
