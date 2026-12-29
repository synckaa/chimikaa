# Chimikaa

Chimikaa is a native desktop application for downloading music from TIDAL. It is built with Rust and [iced](https://iced.rs) and ships as a single AppImage on Linux and an NSIS installer on Windows. The app supports the full quality range, including **Max (Hi-Res lossless)**, and requires no separate runtime, browser, or environment configuration.

## Features

- **TIDAL sign-in** using the device verification flow, with a fallback for pasting a browser access and refresh token.
- **Quality selection** from Low to Max, with automatic per-track fallback to the best available quality and a clear display of the quality actually downloaded.
- **Search and browse** albums, artists, tracks, playlists, mixes, personal mixes, personal playlists, and favorites. TIDAL URLs can also be pasted directly into the search field.
- **Download queue** with per-item progress, cancel, retry, and "open folder" actions. Up to three tracks are downloaded in parallel within one item.
- **Library-ready files** with embedded metadata, cover art, and optional lyrics. `.lrc` files and `cover.jpg` can be saved alongside the audio.
- **Download history** in the Collection screen.
- **Minimal settings**: download folder, default quality, cover art, lyrics and `.lrc`, theme, and language (Indonesian / English).
- **Light and dark themes** that follow the system preference by default.
- **No server, database, Node, Python, or Docker** required to run the app.

## Download quality

| Setting | Format |
| --- | --- |
| Low | 96 kbps AAC |
| Normal | 320 kbps AAC |
| High | 16-bit / 44.1 kHz FLAC |
| Max | Up to 24-bit / 192 kHz FLAC (when available) |

Quality is negotiated per track. If a Hi-Res master is not available, Chimikaa falls back to the best lossless or lossy stream offered by TIDAL and reports the actual quality after downloading. Only stereo streams are downloaded; tracks with a Dolby Atmos mix use their stereo version.

### How Max works

A standard TIDAL device session can request lossless FLAC. For Max, Chimikaa requests a Hi-Res playback profile token using the same refresh token and sends it through the `X-Tidal-Token` header, following the approach from [`oskvr37/tiddl#427`](https://github.com/oskvr37/tiddl/pull/427) (not merged into tiddl at the time of writing).

If TIDAL rejects the Hi-Res profile, Chimikaa transparently falls back to the regular session, including imported browser tokens. This technique depends on the client ID used by that PR; if TIDAL changes it, the browser token fallback remains available.

## Usage

1. Launch Chimikaa and select **Sign in with TIDAL**. Approve the verification link or code in your browser. If needed, choose the option to paste an access token and refresh token from tidal.com.
2. Search for a track, album, artist, playlist, or mix, or paste a TIDAL link into the search field.
3. Choose the quality in the top-right corner (default: Max), then press **Download**.
4. Files are saved using the following layout:

   ```text
   <download folder>/<Artist>/<Year> - <Album>/<NN> - <Title>.flac
   ```

   Multi-disc releases add a `Disc N` subfolder. `cover.jpg` is saved in the album folder, and `.lrc` files are placed next to their tracks when enabled. Existing files are skipped.

Application data and credentials are stored in the OS configuration directory (`~/.config/Chimikaa` on Linux, `%APPDATA%\Chimikaa` on Windows). The default download folder is `~/Music/Chimikaa` on Linux and the user's Music folder with a `Chimikaa` subfolder on Windows.

## Build from source

### Prerequisites

- Rust 1.88 or newer (edition 2024)
- Linux only: system libraries required by iced/winit (X11, Wayland, xkbcommon)
- Packaging only: Docker for the Linux AppImage, `makensis` for Windows, and `cargo-xwin` when cross-compiling the Windows installer from Linux

On Ubuntu/Debian, the Linux build dependencies are:

```sh
sudo apt-get install -y pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxcb-randr0-dev libxcb-xinput-dev libxcb-icccm4-dev \
  libxcb-image0-dev libxcb-keysyms1-dev libxcb-xkb-dev
```

### Checks

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

### Linux AppImage

```sh
bash scripts/build-appimage-docker.sh
```

This builds the AppImage inside Ubuntu 22.04 via Docker (glibc 2.35), so it also runs on distributions with an older glibc than the host. The script fetches FFmpeg, the Rust toolchain, and `appimagetool` automatically. The output is written to `dist/Chimikaa-<version>-x86_64.AppImage`.

`bash scripts/build-appimage.sh` remains available for a native host build; the resulting AppImage requires the host's glibc or newer.

### Windows installer

On Linux (cross-compilation):

```sh
bash scripts/fetch-ffmpeg.sh
bash scripts/build-windows-installer.sh
```

On Windows, run the same commands in Git Bash with the MSVC toolchain and NSIS installed. The output is written to `dist/Chimikaa-Setup-<version>.exe`.

`scripts/fetch-ffmpeg.sh` downloads static FFmpeg builds into `assets/ffmpeg/` for both platforms. The binaries are not committed to the repository; the release packages bundle FFmpeg together with its license files.

### Release

There is no CI workflow; builds are run locally and published manually:

1. Run the checks above.
2. Build the AppImage with `bash scripts/build-appimage-docker.sh`.
3. Build the Windows installer with `bash scripts/build-windows-installer.sh`.
4. Create a GitHub release with a tag matching the `Cargo.toml` version (for example `v0.1.0`) and attach `dist/Chimikaa-<version>-x86_64.AppImage` and `dist/Chimikaa-Setup-<version>.exe`.

## Project structure

```text
src/
  main.rs          # application entry point
  app.rs           # application state, update logic, view, and subscriptions
  screen/          # login, home, downloads, collection, and settings screens
  widget/          # reusable UI components
  theme.rs         # colors, radii, spacing, typography, and themes
  domain/          # TIDAL models, quality, queue, auth, and settings (no iced)
  service/         # auth, TIDAL API, downloads, metadata, ffmpeg, storage (no iced)
  error.rs         # AppError and localized Failure types
assets/            # Inter fonts, Lucide icons, application icon, FFmpeg (gitignored)
packaging/         # AppRun, .desktop entry, NSIS script, and AppImage Dockerfile
scripts/           # FFmpeg fetch, AppImage builds, and Windows installer build
```

## Known limitations

- Release targets are x86_64 Linux (AppImage) and x86_64 Windows (NSIS installer).
- Release AppImages are built with Docker on Ubuntu 22.04 and require glibc 2.35 or newer. Distros with an older glibc (for example Ubuntu 20.04) are not supported.
- The queue processes one large item (album, playlist, or artist) at a time, with up to three tracks in parallel inside that item.
- Network flows are not covered by automated tests. Manual verification is performed against a real TIDAL account (device login and Max downloads).
- Only stereo audio is supported. Dolby Atmos downloads and music videos are not included.

## License and attribution

Chimikaa's source code is licensed under the [MIT License](LICENSE).

Bundled third-party components:

- [Inter](https://rsms.me/inter/) font family — SIL Open Font License 1.1
- [Lucide](https://lucide.dev/) icons — ISC License
- [FFmpeg](https://ffmpeg.org/) — GPLv3; license files are included in the release packages

Chimikaa is not affiliated with or endorsed by TIDAL. Use it for personal use and support artists through official channels.
