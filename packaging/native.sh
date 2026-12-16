#!/usr/bin/env bash
# Build distro packages from the same executable as the AppImage.
set -euo pipefail
umask 022
version=$(awk -F'"' '/^version *=/ {print $2; exit}' Cargo.toml)
pkgver=${version/-/\~}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
root=$tmp/root
mkdir -p dist
install -Dm755 "${1:-target/release/groovetag}" "$root/usr/bin/groovetag"
strip "$root/usr/bin/groovetag"
install -Dm644 packaging/groovetag.desktop "$root/usr/share/applications/groovetag.desktop"
install -Dm644 packaging/groovetag.svg "$root/usr/share/icons/hicolor/scalable/apps/groovetag.svg"
install -Dm644 LICENSE "$root/usr/share/doc/groovetag/copyright"
install -m644 GUIDE.md README.md "$root/usr/share/doc/groovetag/"
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: groovetag
Version: $pkgver
Architecture: amd64
Maintainer: GrooveTag contributors <noreply@users.noreply.github.com>
Depends: libc6 (>= 2.31), libgcc-s1, libgl1, libx11-6, libxkbcommon-x11-0, libwayland-client0, ffmpeg, curl, xdg-utils
Description: Music tag editor and batch file organizer for Linux
CONTROL
base=GrooveTag-$version-x86_64
dpkg-deb --root-owner-group --build "$root" "dist/$base.deb"
if [[ ${2:-} != deb ]]; then
cat > "$tmp/groovetag.spec" <<SPEC
Name: groovetag
Version: $pkgver
Release: 1
Summary: Music tag editor and batch file organizer
License: GPL-3.0-or-later
Requires: libxkbcommon-x11, libX11, libglvnd-glx, wayland-libs, curl, xdg-utils
Recommends: ffmpeg-free
%description
Linux desktop music metadata editor with verified batch writes.
%install
mkdir -p %{buildroot}
cp -a "$root/usr" %{buildroot}/
%files
/usr/bin/groovetag
/usr/share/applications/groovetag.desktop
/usr/share/icons/hicolor/scalable/apps/groovetag.svg
/usr/share/doc/groovetag
SPEC
rpmbuild --define "_topdir $tmp/rpm" --define "debug_package %{nil}" -bb "$tmp/groovetag.spec"
cp "$tmp"/rpm/RPMS/x86_64/groovetag-*.rpm "dist/$base.rpm"
fi
(cd dist; for f in "$base.deb" "$base.rpm"; do
    if test -f "$f"; then sha256sum "$f" > "$f.sha256"; fi
done)
