#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$PATH"

for cmd in cargo dpkg-deb dpkg strip; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "Error: required command '$cmd' not found in PATH." >&2
        exit 1
    fi
done

PKG_NAME="rustyemu"
VERSION="$(awk '
    /^\[workspace\.package\]/ { in_ws=1; next }
    /^\[/ { in_ws=0 }
    in_ws && /^version[[:space:]]*=/ {
        gsub(/.*=[[:space:]]*"|".*/, "", $0)
        print $0
        exit
    }
' Cargo.toml)"

if [ -z "$VERSION" ]; then
    echo "Error: could not determine workspace version from Cargo.toml." >&2
    exit 1
fi

ARCH="$(dpkg --print-architecture)"
STAGE="target/deb/${PKG_NAME}_${VERSION}_${ARCH}"
OUT_DEB="target/${PKG_NAME}_${VERSION}_${ARCH}.deb"

echo "Building release binaries..."
cargo build --release --workspace

echo "Staging ${PKG_NAME} ${VERSION} (${ARCH})..."
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" \
         "$STAGE/usr/bin" \
         "$STAGE/usr/share/applications" \
         "$STAGE/usr/share/pixmaps" \
         "$STAGE/usr/share/doc/${PKG_NAME}"

for bin in emu-launcher nes-emu snes-emu; do
    install -m 0755 "target/release/${bin}" "$STAGE/usr/bin/${bin}"
    strip "$STAGE/usr/bin/${bin}"
done

install -m 0644 "assets/logo_simple_v1_8bit.png" "$STAGE/usr/share/pixmaps/rustyemu.png"
install -m 0644 "LICENSE" "$STAGE/usr/share/doc/${PKG_NAME}/copyright"
install -m 0644 "packaging/deb/rustyemu.desktop" "$STAGE/usr/share/applications/rustyemu.desktop"

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$STAGE/usr/share/applications/rustyemu.desktop"
fi

if command -v dpkg-shlibdeps >/dev/null 2>&1; then
    SHLIB_TMP="target/deb/shlibtmp"
    rm -rf "$SHLIB_TMP"
    mkdir -p "$SHLIB_TMP/debian"
    touch "$SHLIB_TMP/debian/control"
    DEPS="$(cd "$SHLIB_TMP" && dpkg-shlibdeps -O \
        "../../deb/${PKG_NAME}_${VERSION}_${ARCH}/usr/bin/emu-launcher" \
        "../../deb/${PKG_NAME}_${VERSION}_${ARCH}/usr/bin/nes-emu" \
        "../../deb/${PKG_NAME}_${VERSION}_${ARCH}/usr/bin/snes-emu" \
        | sed 's/^shlibs:Depends=//')"
    rm -rf "$SHLIB_TMP"
else
    DEPS="libc6 (>= 2.34), libgcc-s1 (>= 4.2), libsdl2-2.0-0 (>= 2.0.12)"
fi

INSTALLED_SIZE="$(du -sk "$STAGE" | awk '{print $1}')"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: ${PKG_NAME}
Version: ${VERSION}
Section: games
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Depends: ${DEPS}
Maintainer: fsantibanezc <fsantibanezc@users.noreply.github.com>
Homepage: https://github.com/fsantibanezc/RustyEmu
Description: Cycle-accurate NTSC NES & SNES emulator and launcher
 RustyEmu is a cycle-accurate NTSC NES and SNES emulator with a graphical
 SDL2 launcher (emu-launcher) and standalone CLI runners (nes-emu, snes-emu).
EOF
chmod 0644 "$STAGE/DEBIAN/control"

find "$STAGE" -type d -exec chmod 0755 {} +

if command -v fakeroot >/dev/null 2>&1; then
    fakeroot dpkg-deb --build --root-owner-group "$STAGE" "$OUT_DEB"
else
    dpkg-deb --build --root-owner-group "$STAGE" "$OUT_DEB"
fi

echo ""
echo "Built: ${OUT_DEB}"
echo "Install with: sudo apt install ./${OUT_DEB}"
