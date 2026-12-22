#!/usr/bin/env bash
# Builds a self-contained portable tarball into target/tarball/.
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

pkg="ctrl-space-${version}-${arch}"
stage="target/tarball/${pkg}"
rm -rf "$stage" "target/tarball/${pkg}.tar.gz"
mkdir -p "$stage/bin" "$stage/share/applications" "$stage/share/icons/hicolor/scalable/apps" \
         "$stage/share/metainfo" "$stage/etc/xdg/autostart"

install -Dm0755 "target/release/$bin" "$stage/bin/$bin"
ln -s "$bin" "$stage/bin/ctrl-space"
sed "s|@bindir@|/usr/local/bin|" "data/$id.desktop.in" > "$stage/share/applications/$id.desktop"
for icon in data/icons/scalable/apps/*.svg; do
    install -Dm0644 "$icon" "$stage/share/icons/hicolor/scalable/apps/$(basename "$icon")"
done
install -Dm0644 "data/$id.metainfo.xml" "$stage/share/metainfo/$id.metainfo.xml"
install -Dm0644 "data/io.github.danielhanzs.CtrlSpace.Standalone.desktop" \
    "$stage/etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop"
install -Dm0644 LICENSE "$stage/LICENSE"

cat > "$stage/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
prefix="${1:-$HOME/.local}"
cd "$(dirname "$0")"
install -Dm0755 bin/cosmic-ext-applet-ctrl-space "$prefix/bin/cosmic-ext-applet-ctrl-space"
ln -sf cosmic-ext-applet-ctrl-space "$prefix/bin/ctrl-space"
mkdir -p "$prefix/share/applications" "$prefix/share/icons/hicolor/scalable/apps" "$prefix/share/metainfo"
sed "s|/usr/local/bin|$prefix/bin|g" share/applications/*.desktop > "$prefix/share/applications/$(basename share/applications/*.desktop)"
cp -f share/icons/hicolor/scalable/apps/*.svg "$prefix/share/icons/hicolor/scalable/apps/"
cp -f share/metainfo/*.xml "$prefix/share/metainfo/"
if [[ "$prefix" == "/usr" || "$prefix" == "/usr/local" ]]; then
    install -Dm0644 etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop \
        /etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop
else
    mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/autostart"
    sed "s|^Exec=cosmic-ext-applet-ctrl-space|Exec=$prefix/bin/cosmic-ext-applet-ctrl-space|" \
        etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop \
        > "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop"
fi
echo "Installed Ctrl Space to $prefix"
EOF
chmod 0755 "$stage/install.sh"

tar -C target/tarball -czf "target/tarball/${pkg}.tar.gz" "$pkg"
echo "target/tarball/${pkg}.tar.gz"
