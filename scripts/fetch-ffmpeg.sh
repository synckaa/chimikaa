#!/usr/bin/env bash
# Fetch the bundled ffmpeg binaries used for Hi-Res FLAC extraction.
# Linux: John Van Sickle static build (GPLv3)
# Windows: gyan.dev essentials build (GPLv3)
set -euo pipefail
cd "$(dirname "$0")/.."

TMP="$(mktemp -d /tmp/opencode/chimikaa-ffmpeg.XXXXXX 2>/dev/null || mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

mkdir -p assets/ffmpeg/linux-x86_64 assets/ffmpeg/windows-x86_64

if [ ! -x assets/ffmpeg/linux-x86_64/ffmpeg ]; then
  curl -fsSL -o "$TMP/linux.tar.xz" \
    "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz"
  mkdir -p "$TMP/linux"
  tar -xf "$TMP/linux.tar.xz" -C "$TMP/linux" --strip-components=1
  cp "$TMP/linux/ffmpeg" assets/ffmpeg/linux-x86_64/ffmpeg
  chmod +x assets/ffmpeg/linux-x86_64/ffmpeg
  cp "$TMP/linux/GPLv3.txt" assets/ffmpeg/linux-x86_64/GPLv3.txt
  cp "$TMP/linux/readme.txt" assets/ffmpeg/linux-x86_64/readme.txt
fi

if [ ! -f assets/ffmpeg/windows-x86_64/ffmpeg.exe ]; then
  curl -fsSL -o "$TMP/win.zip" \
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
  mkdir -p "$TMP/win"
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$TMP/win.zip" '*/bin/ffmpeg.exe' '*/LICENSE' '*/README.txt' -d "$TMP/win"
  else
    PYTHON="$(command -v python3 || command -v python)"
    "$PYTHON" - "$TMP/win.zip" "$TMP/win" <<'PYEOF'
import sys, zipfile
archive, target = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(archive) as z:
    for name in z.namelist():
        if name.endswith("/bin/ffmpeg.exe") or name.endswith("/LICENSE") or name.endswith("/README.txt"):
            z.extract(name, target)
PYEOF
  fi
  cp "$TMP/win"/*/bin/ffmpeg.exe assets/ffmpeg/windows-x86_64/ffmpeg.exe
  cp "$TMP/win"/*/LICENSE assets/ffmpeg/windows-x86_64/LICENSE.txt
  cp "$TMP/win"/*/README.txt assets/ffmpeg/windows-x86_64/README-ffmpeg.txt
fi

echo "ffmpeg assets ready."
