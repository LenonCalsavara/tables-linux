#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version =/{print $2; exit}' Cargo.toml)
arch=$(uname -m)
case "$arch" in
  x86_64) digest=617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46 ;;
  aarch64) digest=9a72a744d221576c9347ec074243acc5c3c7568896b12714e0e82e9f0bf47900 ;;
  *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac
cargo build --locked --release --bin tables
mkdir -p dist
work=$(mktemp -d dist/.build.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
root=$work/AppDir
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/tables" "$root/usr/bin/tables"
strip "$root/usr/bin/tables"
desktop-file-validate packaging/linux/app.tables.desktop
install -Dm644 packaging/linux/app.tables.desktop "$root/usr/share/applications/app.tables.desktop"
install -Dm644 assets/icon.png "$root/usr/share/icons/hicolor/1024x1024/apps/app.tables.png"
deb=tables-linux_${version}-1_$(dpkg --print-architecture).deb
app=Tables-$version-$arch.AppImage
glibc=$(objdump -T "$root/usr/bin/tables" | awk -F'GLIBC_' '/GLIBC_[0-9]/{split($2,v,")"); print v[1]}' | sort -Vu | tail -1)
test -n "$glibc"
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: tables-linux
Version: $version-1
Architecture: $(dpkg --print-architecture)
Section: office
Priority: optional
Maintainer: Tables Linux <tables-linux@localhost>
Depends: libc6 (>= $glibc), libgcc-s1, libxkbcommon0, libvulkan1, libwayland-client0 | libx11-6
Recommends: xdg-utils, xdg-desktop-portal, mesa-vulkan-drivers
Description: Minimal desktop spreadsheet for Linux (unofficial port)
CONTROL
dpkg-deb --root-owner-group -Zxz -z4 --build "$root" "$work/$deb"
mv "$root/DEBIAN" "$work/control"
ln -s usr/bin/tables "$root/AppRun"
ln -s usr/share/applications/app.tables.desktop "$root/app.tables.desktop"
ln -s usr/share/icons/hicolor/1024x1024/apps/app.tables.png "$root/app.tables.png"
ln -s app.tables.png "$root/.DirIcon"
runtime=${APPIMAGE_RUNTIME:-$work/runtime}
if [[ -z ${APPIMAGE_RUNTIME:-} ]]; then
  curl -fLsS "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-$arch" -o "$runtime"
fi
echo "$digest  $runtime" | sha256sum -c -
mksquashfs "$root" "$work/app.squashfs" -noappend -all-root -comp gzip -quiet
cat "$runtime" "$work/app.squashfs" > "$work/$app"
chmod 755 "$work/$app"
mv -f "$work/$deb" "$work/$app" dist/
(cd dist && sha256sum "$app" "$deb" > "SHA256SUMS-$arch")
