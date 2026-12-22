#!/usr/bin/env bash
# Builds an RPM package using rpmbuild (or prints instructions if missing).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v rpmbuild >/dev/null 2>&1; then
    echo "rpmbuild not installed. Install rpm-build (Fedora/openSUSE) or run in CI." >&2
    exit 1
fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
topdir="$PWD/target/rpm"
rm -rf "$topdir"
mkdir -p "$topdir"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}

sed "s/^Version:.*/Version:        ${version}/" packaging/rpm/ctrl-space.spec \
    > "$topdir/SPECS/ctrl-space.spec"
git archive --format=tar.gz --prefix="ctrl-space-${version}/" HEAD \
    -o "$topdir/SOURCES/v${version}.tar.gz"

RPMBUILD_FLAGS="${RPMBUILD_FLAGS:-}"
# shellcheck disable=SC2086
rpmbuild --define "_topdir $topdir" $RPMBUILD_FLAGS -ba "$topdir/SPECS/ctrl-space.spec"
find "$topdir/RPMS" -name '*.rpm' -print
