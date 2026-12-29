#!/usr/bin/env bash
# Fetch the bundled ffmpeg binaries used for Hi-Res FLAC extraction.
# Both are static GPLv3 builds published on GitHub Releases by FFmpeg-Builds.
set -euo pipefail
cd "$(dirname "$0")/.."

TMP="$(mktemp -d /tmp/opencode/chimikaa-ffmpeg.XXXXXX 2>/dev/null || mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

CURL=(curl -fsSL --retry 5 --retry-delay 2 --retry-all-errors --connect-timeout 20 --max-time 900)
BASE="https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest"

mkdir -p assets/ffmpeg/linux-x86_64 assets/ffmpeg/windows-x86_64

if [ ! -x assets/ffmpeg/linux-x86_64/ffmpeg ]; then
  "${CURL[@]}" -o "$TMP/linux.tar.xz" \
    "$BASE/ffmpeg-n8.1-latest-linux64-gpl-8.1.tar.xz"
  mkdir -p "$TMP/linux"
  tar -xf "$TMP/linux.tar.xz" -C "$TMP/linux" --strip-components=1
  cp "$TMP/linux/bin/ffmpeg" assets/ffmpeg/linux-x86_64/ffmpeg
  chmod +x assets/ffmpeg/linux-x86_64/ffmpeg
  cp "$TMP/linux/LICENSE.txt" assets/ffmpeg/linux-x86_64/GPLv3.txt
  printf '%s\n' \
    'FFmpeg GPL build from FFmpeg-Builds:' \
    'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases' \
    > assets/ffmpeg/linux-x86_64/readme.txt
fi

if [ ! -f assets/ffmpeg/windows-x86_64/ffmpeg.exe ]; then
  "${CURL[@]}" -o "$TMP/win.zip" \
    "$BASE/ffmpeg-n8.1-latest-win64-gpl-8.1.zip"
  mkdir -p "$TMP/win"
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$TMP/win.zip" '*/bin/ffmpeg.exe' '*/LICENSE.txt' -d "$TMP/win"
  else
    PYTHON="$(command -v python3 || command -v python)"
    "$PYTHON" - "$TMP/win.zip" "$TMP/win" <<'PYEOF'
import sys, zipfile
archive, target = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(archive) as z:
    for name in z.namelist():
        if name.endswith("/bin/ffmpeg.exe") or name.endswith("/LICENSE.txt"):
            z.extract(name, target)
PYEOF
  fi
  cp "$TMP/win"/*/bin/ffmpeg.exe assets/ffmpeg/windows-x86_64/ffmpeg.exe
  cp "$TMP/win"/*/LICENSE.txt assets/ffmpeg/windows-x86_64/LICENSE.txt
  printf '%s\n' \
    'FFmpeg GPL build from FFmpeg-Builds:' \
    'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases' \
    > assets/ffmpeg/windows-x86_64/README-ffmpeg.txt
fi

echo "ffmpeg assets ready."
