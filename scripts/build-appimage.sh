#!/usr/bin/env bash
# Stages an AppDir and builds an AppImage if appimagetool is installed.
set -euo pipefail
cd "$(dirname "$0")/.."

id="io.github.danielhanzs.CosmicExtAppletCtrlSpace"
bin="cosmic-ext-applet-ctrl-space"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
arch="$(uname -m)"

export PATH="$HOME/.cargo/bin:$PATH"
if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
    cargo build --release --locked
fi

appdir="target/appimage/CtrlSpace.AppDir"
rm -rf "$appdir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/scalable/apps"

install -Dm0755 "target/release/$bin" "$appdir/usr/bin/$bin"
ln -s "$bin" "$appdir/usr/bin/ctrl-space"
cp -f "data/icons/scalable/apps/${id}.svg" "$appdir/${id}.svg"
cp -f "data/icons/scalable/apps/${id}.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/${id}.svg"

cat > "$appdir/${id}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Ctrl Space
Exec=cosmic-ext-applet-ctrl-space --standalone
Icon=${id}
Categories=Utility;System;
EOF
cp -f "$appdir/${id}.desktop" "$appdir/usr/share/applications/${id}.desktop"

cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/cosmic-ext-applet-ctrl-space" "$@"
EOF
chmod 0755 "$appdir/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
    out="target/appimage/ctrl-space-${version}-${arch}.AppImage"
    ARCH="$arch" appimagetool "$appdir" "$out"
    echo "$out"
else
    echo "Staged $appdir (install appimagetool to pack the .AppImage)."
fi
