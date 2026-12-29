#!/usr/bin/env bash
# Build a Linux AppImage inside Ubuntu 22.04 (glibc 2.35) so it also runs on
# distros with an older glibc than the host.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ ! -x assets/ffmpeg/linux-x86_64/ffmpeg ]; then
  bash scripts/fetch-ffmpeg.sh
fi

IMAGE=chimikaa-appimage-builder
docker build -q -t "$IMAGE" -f packaging/Dockerfile.appimage packaging >/dev/null

docker run --rm \
  -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
  -e APPIMAGETOOL=/work/target/appimagetool-x86_64.AppImage \
  -v "$PWD":/work \
  -w /work \
  -v chimikaa-appimage-target:/work/target \
  -v chimikaa-cargo-registry:/usr/local/cargo/registry \
  -v chimikaa-cargo-git:/usr/local/cargo/git \
  "$IMAGE" \
  bash -c 'bash scripts/build-appimage.sh && rm -rf dist/AppDir && chown -R "$HOST_UID:$HOST_GID" dist'
