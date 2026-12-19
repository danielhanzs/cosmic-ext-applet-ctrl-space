#!/bin/sh
# Puts Ctrl Space's .debs together as an apt repository, with the AppStream
# data (DEP-11) through which COSMIC Store lists it, signed:
#   scripts/build-apt-repo.sh DEBS_DIR OUT_DIR KEY
# KEY: the fingerprint of a secret key in gpg's keyring.
# Needs: apt-utils (apt-ftparchive), appstream-compose, gpg, dpkg-dev.
# Served at https://ctrlspace.dhanzs.dev/apt/ (see .github/workflows/pages.yml);
# the .deb brings the source file and key that point apt there.
set -eu
debs=$(cd "$1" && pwd)
out="$2"
key="$3"
pkg=cosmic-ext-applet-ctrl-space
origin=ctrl-space
dists="dists/stable/main"
# appstreamcli runs the compose addon from here; elsewhere it can be named.
compose=${APPSTREAM_COMPOSE:-/usr/libexec/appstreamcli-compose}

rm -rf "$out"
mkdir -p "$out"
out=$(cd "$out" && pwd)
mkdir -p "$out/pool/main/c/$pkg" "$out/$dists/binary-amd64" "$out/$dists/dep11"
cp "$debs"/*.deb "$out/pool/main/c/$pkg/"
cd "$out"

apt-ftparchive packages pool > "$dists/binary-amd64/Packages"
gzip -9nk "$dists/binary-amd64/Packages"

# The store's page: the newest package's metainfo, desktop file and icon,
# composed into a catalog, which apt fetches as dep11/Components-*.yml.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
newest=$(ls pool/main/c/$pkg/*.deb | sort -V | tail -n1)
dpkg-deb -x "$newest" "$work/root"
"$compose" --no-net --origin="$origin" --result-root="$work/composed" "$work/root"
# The package it comes in, for the store to install, and whose it is.
zcat "$work/composed/usr/share/swcatalog/xml/$origin.xml.gz" \
    | sed "s|<components version=\"\([^\"]*\)\">|<components version=\"\1\" origin=\"$origin\">|; 0,/<\/id>/s|</id>|</id><pkgname>$pkg</pkgname>|" \
    > "$work/catalog.xml"
grep -q "<pkgname>$pkg</pkgname>" "$work/catalog.xml"
appstreamcli convert --format=yaml "$work/catalog.xml" "$work/Components-amd64.yml"
# Uncompressed beside compressed, as Packages: apt skips a DEP-11 index
# that the Release lists only compressed.
cp "$work/Components-amd64.yml" "$dists/dep11/"
gzip -9nk "$dists/dep11/Components-amd64.yml"
for size in "$work"/composed/usr/share/swcatalog/icons/"$origin"/*; do
    # The files at the top, no "./": as the YAML names them.
    (cd "$size" && tar --sort=name --owner=0 --group=0 -cf "$out/$dists/dep11/icons-$(basename "$size").tar" -- *.png)
    gzip -9nk "$dists/dep11/icons-$(basename "$size").tar"
done

apt-ftparchive \
    -o APT::FTPArchive::Release::Origin="Ctrl Space" \
    -o APT::FTPArchive::Release::Label="Ctrl Space" \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures=amd64 \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Description="Ctrl Space, a control panel applet for COSMIC" \
    release dists/stable > "$work/Release"
mv "$work/Release" dists/stable/Release
gpg --batch --yes --local-user "$key" --clearsign -o dists/stable/InRelease dists/stable/Release
gpg --batch --yes --local-user "$key" --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
gpg --armor --export "$key" > ctrl-space.asc
echo "$out"
