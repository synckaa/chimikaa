#!/usr/bin/env bash
# Build the Windows installer (NSIS) from the cross-compiled release binary.
# Requires: cargo-xwin (cargo xwin build) and makensis (NSIS >= 3.08).
set -euo pipefail
cd "$(dirname "$0")/.."

PYTHON="$(command -v python3 || command -v python)"
VERSION="$(cargo metadata --no-deps --format-version 1 | "$PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')"
MAKENSIS="${MAKENSIS:-makensis}"
if [ ! -f assets/ffmpeg/windows-x86_64/ffmpeg.exe ]; then
  echo "missing assets/ffmpeg/windows-x86_64/ffmpeg.exe; run scripts/fetch-ffmpeg.sh first" >&2
  exit 1
fi

if [ "${OS:-}" = "Windows_NT" ]; then
  cargo build --release --locked --target x86_64-pc-windows-msvc
else
  cargo xwin build --release --locked --target x86_64-pc-windows-msvc
fi

mkdir -p dist
if command -v cygpath >/dev/null 2>&1; then
  ROOT="$(cygpath -m "$(pwd)")"
else
  ROOT="$(pwd)"
fi
OUT="dist/Chimikaa-Setup-${VERSION}.exe"
"$MAKENSIS" -V2 -DROOT="$ROOT" -DVERSION="$VERSION" -DOUTFILE="$ROOT/$OUT" packaging/chimikaa.nsi
echo "Built $OUT"
