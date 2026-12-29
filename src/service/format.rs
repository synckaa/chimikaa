use std::path::{Path, PathBuf};

use crate::domain::{Album, Track};

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Clean one path component for Linux and Windows filesystems.
pub fn sanitize_segment(input: &str) -> String {
    let mut cleaned = String::with_capacity(input.len());
    let mut last_was_space = false;

    for character in input.chars() {
        if character.is_whitespace() {
            if !last_was_space {
                cleaned.push(' ');
                last_was_space = true;
            }
            continue;
        }
        if matches!(
            character,
            '\\' | '/' | ':' | '"' | '*' | '?' | '<' | '>' | '|'
        ) || character.is_control()
        {
            continue;
        }
        cleaned.push(character);
        last_was_space = false;
    }

    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", ".");
    }

    let cleaned = cleaned
        .trim()
        .trim_end_matches(['.', ' '])
        .trim()
        .to_owned();
    let cleaned = if cleaned.chars().count() > 150 {
        cleaned.chars().take(150).collect::<String>()
    } else {
        cleaned
    };
    let cleaned = cleaned.trim_end_matches(['.', ' ']).to_owned();

    if cleaned.is_empty() {
        return "_".into();
    }

    let upper = cleaned.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or_default();
    if WINDOWS_RESERVED.contains(&stem) {
        format!("_{cleaned}")
    } else {
        cleaned
    }
}

/// Album directory: `<base>/<artist>/<year> - <album>` (year omitted when unknown).
pub fn album_dir(base: &Path, album: &Album) -> PathBuf {
    let artist = album.artist_name();
    let folder_title = match album.year() {
        Some(year) => format!("{year} - {}", album.title),
        None => album.title.clone(),
    };
    let mut path = base.to_path_buf();
    if !artist.is_empty() {
        path.push(sanitize_segment(&artist));
    }
    if !folder_title.trim().is_empty() {
        path.push(sanitize_segment(&folder_title));
    }
    path
}

/// Relative path (without extension) for a track inside an album directory.
///
/// Multi-disc albums get a `Disc N` subfolder so track numbers do not collide.
pub fn track_stem(album: &Album, track: &Track) -> PathBuf {
    let mut path = PathBuf::new();
    let multi_disc = album.number_of_volumes.unwrap_or(1) > 1 || track.volume_number > 1;
    if multi_disc {
        let disc = if track.volume_number == 0 {
            1
        } else {
            track.volume_number
        };
        path.push(format!("Disc {disc}"));
    }

    let title = sanitize_segment(&track.title_version());
    let file_name = if track.track_number == 0 {
        title
    } else {
        format!("{:02} - {title}", track.track_number)
    };
    path.push(file_name);
    path
}

/// Append an extension without treating dots in the title as an extension.
pub fn with_extension(path: &Path, extension: &str) -> PathBuf {
    let extension = extension.trim_start_matches('.');
    let mut result = path.to_path_buf();
    let mut name = result
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    if !extension.is_empty() {
        name.push(".");
        name.push(extension);
    }
    result.set_file_name(name);
    result
}

/// Full track path for an album context.
pub fn track_path(base: &Path, album: &Album, track: &Track, extension: &str) -> PathBuf {
    let mut path = album_dir(base, album);
    let stem = track_stem(album, track);
    path.push(stem);
    with_extension(&path, extension)
}

pub fn lrc_path(track_path: &Path) -> PathBuf {
    track_path.with_extension("lrc")
}

pub fn cover_path(album_dir: &Path) -> PathBuf {
    album_dir.join("cover.jpg")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ArtistRef, TidalId};

    fn album() -> Album {
        Album {
            id: TidalId("1".into()),
            title: "Great: Album?".into(),
            release_date: Some("2024-01-01".into()),
            artist: Some(ArtistRef {
                name: "AC/DC".into(),
                ..ArtistRef::default()
            }),
            number_of_volumes: Some(1),
            ..Album::default()
        }
    }

    fn track() -> Track {
        Track {
            id: TidalId("2".into()),
            title: "Song/One".into(),
            track_number: 3,
            volume_number: 1,
            version: Some("Live".into()),
            ..Track::default()
        }
    }

    #[test]
    fn sanitizes_forbidden_characters() {
        assert_eq!(sanitize_segment("AC/DC: Live?"), "ACDC Live");
        assert_eq!(sanitize_segment("  ..dots..  "), ".dots");
        assert_eq!(sanitize_segment("CON"), "_CON");
        assert_eq!(sanitize_segment("   "), "_");
        assert_eq!(sanitize_segment("a\tb\nc"), "a b c");
    }

    #[test]
    fn builds_album_dir_and_track_path() {
        let base = Path::new("/music");
        assert_eq!(
            album_dir(base, &album()),
            PathBuf::from("/music/ACDC/2024 - Great Album")
        );
        let path = track_path(base, &album(), &track(), "flac");
        assert_eq!(
            path,
            PathBuf::from("/music/ACDC/2024 - Great Album/03 - SongOne (Live).flac")
        );
        assert_eq!(
            lrc_path(&path),
            PathBuf::from("/music/ACDC/2024 - Great Album/03 - SongOne (Live).lrc")
        );
    }

    #[test]
    fn multi_disc_gets_disc_folder() {
        let mut album = album();
        album.number_of_volumes = Some(2);
        let mut track = track();
        track.volume_number = 2;
        let stem = track_stem(&album, &track);
        assert_eq!(stem, PathBuf::from("Disc 2/03 - SongOne (Live)"));
    }
}
