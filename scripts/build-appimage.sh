#!/usr/bin/env bash
# Build a Linux AppImage into dist/Chimikaa-<version>-x86_64.AppImage.
set -euo pipefail
cd "$(dirname "$0")/.."

PYTHON="$(command -v python3 || command -v python)"
VERSION="$(cargo metadata --no-deps --format-version 1 | "$PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')"
APPDIR="dist/AppDir"

if [ ! -x assets/ffmpeg/linux-x86_64/ffmpeg ]; then
  echo "missing assets/ffmpeg/linux-x86_64/ffmpeg; run scripts/fetch-ffmpeg.sh first" >&2
  exit 1
fi

cargo build --release --locked

rm -rf "$APPDIR"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/lib/chimikaa" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/512x512/apps" \
  "$APPDIR/usr/share/doc/chimikaa" \
  "$APPDIR/usr/share/licenses/chimikaa"

cp target/release/chimikaa "$APPDIR/usr/bin/chimikaa"
cp assets/ffmpeg/linux-x86_64/ffmpeg "$APPDIR/usr/lib/chimikaa/ffmpeg"
cp assets/chimikaa.png "$APPDIR/chimikaa.png"
cp assets/chimikaa.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/chimikaa.png"
cp packaging/chimikaa.desktop "$APPDIR/chimikaa.desktop"
cp packaging/chimikaa.desktop "$APPDIR/usr/share/applications/chimikaa.desktop"
cp packaging/AppRun "$APPDIR/AppRun"
chmod +x "$APPDIR/AppRun" "$APPDIR/usr/bin/chimikaa" "$APPDIR/usr/lib/chimikaa/ffmpeg"

cp assets/ffmpeg/linux-x86_64/GPLv3.txt "$APPDIR/usr/share/licenses/chimikaa/FFmpeg-GPLv3.txt"
cp assets/ffmpeg/linux-x86_64/readme.txt "$APPDIR/usr/share/licenses/chimikaa/FFmpeg-README.txt"
cp assets/fonts/Inter-LICENSE.txt "$APPDIR/usr/share/licenses/chimikaa/Inter-LICENSE.txt"
cp assets/icons/LICENSE.txt "$APPDIR/usr/share/licenses/chimikaa/Lucide-LICENSE.txt"
cp assets/ffmpeg/linux-x86_64/GPLv3.txt "$APPDIR/usr/share/doc/chimikaa/FFmpeg-GPLv3.txt"

TOOL="${APPIMAGETOOL:-${TMPDIR:-/tmp}/chimikaa-appimagetool-x86_64.AppImage}"
if [ ! -x "$TOOL" ]; then
  mkdir -p "$(dirname "$TOOL")"
  curl -fsSL -o "$TOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$TOOL"
fi

mkdir -p dist
OUT="dist/Chimikaa-${VERSION}-x86_64.AppImage"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" "$APPDIR" "$OUT"
chmod +x "$OUT"
echo "Built $OUT"
