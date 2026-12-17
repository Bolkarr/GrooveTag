#!/usr/bin/env bash
# Run from the repository root after building the Linux executable.
set -euo pipefail
test "$(uname -m)" = x86_64
binary=${1:-target/release/groovetag}
out=${2:-dist}
version=$(awk -F'"' '/^version *=/ {print $2; exit}' Cargo.toml)
name="GrooveTag-$version-x86_64.AppImage"
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
dir="$tmp/GrooveTag.AppDir"
mkdir -p "$dir/usr/bin" "$dir/usr/share/applications" "$dir/usr/share/icons/hicolor/scalable/apps" "$dir/usr/share/doc/groovetag"
install -m755 "$binary" "$dir/usr/bin/groovetag"
strip "$dir/usr/bin/groovetag"
install -m755 packaging/AppRun "$dir/AppRun"
# winit loads these libraries dynamically. A minimal X11 desktop can lack them.
deps=${KEYBOARD_ROOT:-/}
mkdir -p "$dir/usr/lib"
for lib in libxkbcommon-x11.so.0 libxkbcommon.so.0 libxcb-xkb.so.1; do
    install -m644 "$deps/usr/lib/x86_64-linux-gnu/$lib" "$dir/usr/lib/$lib"
done
for package in libxkbcommon-x11-0 libxkbcommon0 libxcb-xkb1; do
    install -Dm644 "$deps/usr/share/doc/$package/copyright" "$dir/usr/share/doc/$package/copyright"
done
install -m644 packaging/groovetag.desktop "$dir/"
install -m644 packaging/groovetag.svg "$dir/"
ln -s groovetag.svg "$dir/.DirIcon"
cp "$dir/groovetag.desktop" "$dir/usr/share/applications/"
cp "$dir/groovetag.svg" "$dir/usr/share/icons/hicolor/scalable/apps/"
cp LICENSE README.md GUIDE.md "$dir/usr/share/doc/groovetag/"
# Pinned AppImage/type2-runtime build fedfad51, x86_64. Fail closed if upstream changes.
runtime="$tmp/runtime"
if [[ -n "${APPIMAGE_RUNTIME:-}" ]]; then
    cp "$APPIMAGE_RUNTIME" "$runtime"
else
    curl -fLsS --retry 3 https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$runtime"
fi
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $runtime" | sha256sum -c -
mksquashfs "$dir" "$tmp/payload" -noappend -all-root -comp zstd -no-progress
cat "$runtime" "$tmp/payload" > "$out/$name"
chmod +x "$out/$name"
(cd "$out" && sha256sum "$name" > "$name.sha256" && "./$name" --appimage-extract-and-run --version | grep -Fx "GrooveTag $version")
