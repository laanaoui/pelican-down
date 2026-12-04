#!/usr/bin/env bash
# Build and package Pelican Down for Linux (x86_64 or aarch64):
#
#   dist/pelican-down-<version>-linux-<arch>.AppImage  any distro with glibc >= the build host's
#   dist/pelican-down-<version>-linux-<arch>.deb       Debian, Ubuntu, Mint, ...
#   dist/pelican-down-<version>-linux-<arch>.rpm       Fedora, openSUSE, RHEL, ...
#   dist/pelican-down-<version>-linux-<arch>.tar.gz    plain usr/ tree
#
# Usage: packaging/linux/package.sh [--skip-build] [--formats "appimage deb rpm tar"]
#
# Needs cargo; nfpm for deb/rpm; appimagetool for the AppImage (downloaded, pinned, if missing).
# Build on an old distro (CI: Ubuntu 22.04) so the program runs on newer ones.
# Build packages (Ubuntu): libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/packaging/linux"
VERSION="${PELICAN_DOWN_VERSION:-$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)}"
DIST="${DIST:-$ROOT/dist}"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
mkdir -p "$DIST"
DIST="$(cd "$DIST" && pwd)"

SKIP_BUILD=0
FORMATS="appimage deb rpm tar"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --formats) FORMATS="$(printf %s "$2" | tr ',' ' ')"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
has() { case " $FORMATS " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }

ARCH="${PELICAN_DOWN_ARCH:-$(uname -m)}"  # PELICAN_DOWN_ARCH/PELICAN_DOWN_BIN: package a cross-built program
case "$ARCH" in
  x86_64) DEB_ARCH=amd64 ;;
  aarch64 | arm64) ARCH=aarch64; DEB_ARCH=arm64 ;;
  *) echo "unsupported architecture $ARCH" >&2; exit 2 ;;
esac
BASENAME="pelican-down-$VERSION-linux-$ARCH"
echo "==> Pelican Down $VERSION for Linux $ARCH ($FORMATS)"

if [[ "$SKIP_BUILD" = 0 ]]; then
  (cd "$ROOT" && cargo build --release --locked)
fi

WORK="$TARGET_DIR/linux-package"
STAGE="$WORK/root"
rm -rf "$WORK"

# ---- one usr/ tree, shared by every format ----
install -Dm755 "${PELICAN_DOWN_BIN:-$TARGET_DIR/release/pelican-down}" "$STAGE/usr/bin/pelican-down"
install -Dm644 "$HERE/pelican-down.desktop" "$STAGE/usr/share/applications/pelican-down.desktop"
for s in 16 32 48 128 256; do
  install -Dm644 "$ROOT/browser-addon/icon$s.png" "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps/pelican-down.png"
done
if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$STAGE/usr/share/applications/pelican-down.desktop"; fi

if has tar; then
  mkdir -p "$WORK/tar"
  cp -R "$STAGE/usr" "$WORK/tar/$BASENAME"
  tar -C "$WORK/tar" -czf "$DIST/$BASENAME.tar.gz" "$BASENAME"
  echo "wrote $DIST/$BASENAME.tar.gz"
fi

if has deb || has rpm; then
  command -v nfpm >/dev/null || { echo "error: nfpm not found (https://nfpm.goreleaser.com/install/)" >&2; exit 1; }
  export VERSION NFPM_ARCH="$DEB_ARCH"
  sed "s|\${STAGE}|$STAGE|g" "$HERE/nfpm.yaml" >"$WORK/nfpm.yaml"
  for fmt in deb rpm; do
    if has "$fmt"; then nfpm package -f "$WORK/nfpm.yaml" -p "$fmt" -t "$DIST/$BASENAME.$fmt"; fi
  done
fi

if has appimage; then
  # Pinned tools, checked by SHA-256.
  TOOL_VERSION=1.9.1
  RUNTIME_VERSION=20251108
  case "$ARCH" in
    x86_64)
      TOOL_SHA=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
      RUNTIME_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
    aarch64)
      TOOL_SHA=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
      RUNTIME_SHA=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  esac
  fetch() { # url file sha
    if [[ ! -f "$2" ]]; then
      curl --proto '=https' -fsSL -o "$2.download" "$1"
      printf '%s  %s\n' "$3" "$2.download" | sha256sum -c -
      mv "$2.download" "$2"
    fi
    printf '%s  %s\n' "$3" "$2" | sha256sum -c -
  }
  TOOL="${APPIMAGETOOL:-$TARGET_DIR/appimagetool-$TOOL_VERSION-$ARCH.AppImage}"
  [[ -n "${APPIMAGETOOL:-}" ]] || fetch "https://github.com/AppImage/appimagetool/releases/download/$TOOL_VERSION/appimagetool-$ARCH.AppImage" "$TOOL" "$TOOL_SHA"
  chmod 755 "$TOOL"
  RUNTIME="$TARGET_DIR/appimage-runtime-$RUNTIME_VERSION-$ARCH"
  fetch "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_VERSION/runtime-$ARCH" "$RUNTIME" "$RUNTIME_SHA"

  APPDIR="$WORK/PelicanDown.AppDir"
  cp -R "$STAGE" "$APPDIR"
  ln -s usr/bin/pelican-down "$APPDIR/AppRun"
  cp "$HERE/pelican-down.desktop" "$APPDIR/pelican-down.desktop"
  cp "$ROOT/browser-addon/icon256.png" "$APPDIR/pelican-down.png"
  ln -s pelican-down.png "$APPDIR/.DirIcon"
  # Extract-and-run works without FUSE (containers, CI); the static runtime means users
  # don't need libfuse2 either.
  ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream --runtime-file "$RUNTIME" "$APPDIR" "$DIST/$BASENAME.AppImage"
  echo "wrote $DIST/$BASENAME.AppImage"
fi

ls -lh "$DIST"
