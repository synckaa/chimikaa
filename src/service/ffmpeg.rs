use std::path::{Path, PathBuf};

use crate::error::AppError;

const LINUX_ASSET: &str = "assets/ffmpeg/linux-x86_64/ffmpeg";
const WINDOWS_ASSET: &str = "assets/ffmpeg/windows-x86_64/ffmpeg.exe";

/// Locate the bundled ffmpeg binary, with a system PATH fallback for development.
pub fn ffmpeg_path() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(exe_name));
        // AppImage layout: usr/bin/chimikaa + usr/lib/chimikaa/ffmpeg
        candidates.push(dir.join("../lib/chimikaa").join(exe_name));
        candidates.push(dir.join("../libexec/chimikaa").join(exe_name));
    }

    let asset = if cfg!(windows) {
        WINDOWS_ASSET
    } else {
        LINUX_ASSET
    };
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join(asset));

    candidates
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| {
            // Development fallback when no bundled binary was fetched yet.
            which(exe_name)
        })
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
    })
}

/// Extract the FLAC audio stream from Tidal's MP4/DASH container without re-encoding.
pub async fn extract_flac(input: &Path, output: &Path) -> Result<(), AppError> {
    let ffmpeg = ffmpeg_path().ok_or_else(|| AppError::Ffmpeg("ffmpeg binary not found".into()))?;

    if output.exists() {
        let _ = tokio::fs::remove_file(output).await;
    }

    let mut command = tokio::process::Command::new(&ffmpeg);
    command
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(input)
        .arg("-c")
        .arg("copy")
        .arg("-f")
        .arg("flac")
        .arg(output);
    #[cfg(windows)]
    {
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command.kill_on_drop(true);

    let result = command.output().await.map_err(|error| {
        AppError::Ffmpeg(format!(
            "could not start ffmpeg ({}): {error}",
            ffmpeg.display()
        ))
    })?;

    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(AppError::Ffmpeg(format!(
            "ffmpeg exited with {}: {}",
            result.status,
            stderr.trim()
        )));
    }

    if !output.exists() {
        return Err(AppError::Ffmpeg(
            "ffmpeg did not create the FLAC file".into(),
        ));
    }

    Ok(())
}
