#!/bin/sh
# Builds Ctrl Space as a .deb (installed under /usr) into target/debian/:
#   scripts/build-deb.sh
# Opened from the Files app, COSMIC Store installs it. Built against this
# system's libraries: it runs on this release of Pop!_OS/Ubuntu and later.
set -e
cd "$(dirname "$0")/.."
id=io.github.danielhanzs.CosmicExtAppletCtrlSpace
bin=cosmic-ext-applet-ctrl-space
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
arch=$(dpkg --print-architecture)
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --locked

root="$PWD/target/debian/root"
rm -rf "$root"
install -Dm0755 "target/release/$bin" "$root/usr/bin/$bin"
ln -s "$bin" "$root/usr/bin/ctrl-space"
install -Dm0644 "data/io.github.danielhanzs.CtrlSpace.Standalone.desktop" "$root/etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop"
mkdir -p "$root/usr/share/applications"
sed "s|@bindir@|/usr/bin|" "data/$id.desktop.in" > "$root/usr/share/applications/$id.desktop"
for icon in data/icons/scalable/apps/*.svg; do
    install -Dm0644 "$icon" "$root/usr/share/icons/hicolor/scalable/apps/$(basename "$icon")"
done
install -Dm0644 "data/$id.metainfo.xml" "$root/usr/share/metainfo/$id.metainfo.xml"
install -Dm0644 LICENSE "$root/usr/share/doc/$bin/copyright"
# The apt repository (see build-apt-repo.sh) and its key: updates, and the
# COSMIC Store's page, come from there once this is installed.
key=data/apt/ctrl-space.asc
if [ -f "$key" ]; then
    install -Dm0644 "$key" "$root/usr/share/keyrings/ctrl-space.asc"
    install -Dm0644 data/apt/ctrl-space.sources "$root/etc/apt/sources.list.d/ctrl-space.sources"
else
    echo "warning: no $key: the package won't add the apt repository" >&2
fi

# The libraries it links, as packages. dpkg-shlibdeps wants a debian/control.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/debian"
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$bin" "$bin" > "$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O "$root/usr/bin/$bin" | sed -n 's/^shlibs:Depends=//p')
[ -n "$depends" ] || { echo "dpkg-shlibdeps found no dependencies" >&2; exit 1; }

mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: $bin
Version: $version
Architecture: $arch
Maintainer: Dániel Hánzs <danielhanzs@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $depends
Section: utils
Priority: optional
Homepage: https://ctrlspace.dhanzs.dev/
Description: Control panel applet for the COSMIC desktop
 Quick toggles, sliders, calendar, media, clipboard history and desktop
 widgets in one popup on the COSMIC panel.
EOF

# What's under /etc is the user's to change, and kept when they do.
(cd "$root" && find etc -type f 2>/dev/null | sed 's|^|/|') > "$root/DEBIAN/conffiles"
[ -s "$root/DEBIAN/conffiles" ] || rm "$root/DEBIAN/conffiles"

deb="target/debian/${bin}_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$root" "$deb" >/dev/null
echo "$deb"
