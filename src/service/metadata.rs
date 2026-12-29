use std::path::Path;

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{ItemKey, Tag};

use crate::domain::{Album, Track};
use crate::error::AppError;

pub struct TrackMetadata<'a> {
    pub track: &'a Track,
    pub album: &'a Album,
    pub lyrics: Option<&'a str>,
    pub cover_data: Option<&'a [u8]>,
}

/// Embed standard music tags, optional lyrics and front cover into a FLAC/M4A file.
pub fn embed_track_metadata(path: &Path, metadata: &TrackMetadata<'_>) -> Result<(), AppError> {
    if !path.exists() {
        return Err(AppError::Metadata(format!(
            "file does not exist: {}",
            path.display()
        )));
    }

    let mut tagged_file = lofty::read_from_path(path)
        .map_err(|error| AppError::Metadata(format!("could not read tags: {error}")))?;

    let tag_type = tagged_file.primary_tag_type();
    let mut tag = Tag::new(tag_type);

    let track = metadata.track;
    let album = metadata.album;

    tag.insert_text(ItemKey::TrackTitle, track.title_version());
    let artists = track.display_artists();
    if !artists.is_empty() {
        tag.insert_text(ItemKey::TrackArtist, artists);
    }
    if !album.title.is_empty() {
        tag.insert_text(ItemKey::AlbumTitle, album.title.clone());
    }
    let album_artist = album.artist_name();
    if !album_artist.is_empty() {
        tag.insert_text(ItemKey::AlbumArtist, album_artist);
    }
    if track.track_number > 0 {
        tag.insert_text(ItemKey::TrackNumber, track.track_number.to_string());
    }
    if track.volume_number > 0 {
        tag.insert_text(ItemKey::DiscNumber, track.volume_number.to_string());
    }
    if let Some(date) = album.release_date.as_deref().and_then(format_date) {
        tag.insert_text(ItemKey::RecordingDate, date);
    }
    if let Some(year) = album.year() {
        tag.insert_text(ItemKey::Year, year.to_owned());
    }
    if let Some(copyright) = track
        .copyright
        .clone()
        .filter(|value| !value.is_empty())
        .or_else(|| album.copyright.clone().filter(|value| !value.is_empty()))
    {
        tag.insert_text(ItemKey::CopyrightMessage, copyright);
    }
    if let Some(isrc) = track.isrc.clone().filter(|value| !value.is_empty()) {
        tag.insert_text(ItemKey::Isrc, isrc);
    }
    if let Some(bpm) = track.bpm.filter(|bpm| *bpm > 0) {
        tag.insert_text(ItemKey::IntegerBpm, bpm.to_string());
    }
    if let Some(lyrics) = metadata.lyrics.filter(|lyrics| !lyrics.trim().is_empty()) {
        tag.insert_text(ItemKey::Lyrics, lyrics.to_owned());
    }

    if let Some(cover_data) = metadata.cover_data.filter(|data| !data.is_empty()) {
        let picture = Picture::unchecked(cover_data.to_vec())
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Jpeg)
            .build();
        tag.push_picture(picture);
    }

    tagged_file.insert_tag(tag);
    tagged_file
        .save_to_path(path, WriteOptions::default())
        .map_err(|error| AppError::Metadata(format!("could not save tags: {error}")))
}

fn format_date(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 10
        && trimmed.as_bytes()[0..4].iter().all(u8::is_ascii_digit)
        && trimmed.as_bytes()[4] == b'-'
    {
        Some(trimmed[..10].to_owned())
    } else if !trimmed.is_empty() {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ArtistRef, TidalId};
    use std::process::Command;

    fn make_track() -> (Track, Album) {
        let album = Album {
            id: TidalId("1".into()),
            title: "Test Album".into(),
            release_date: Some("2023-04-05T00:00:00.000+0000".into()),
            artist: Some(ArtistRef {
                name: "Test Artist".into(),
                ..ArtistRef::default()
            }),
            copyright: Some("2023 Test".into()),
            ..Album::default()
        };
        let track = Track {
            id: TidalId("2".into()),
            title: "Test Song".into(),
            version: Some("Live".into()),
            track_number: 2,
            volume_number: 1,
            copyright: Some("2023 Test".into()),
            isrc: Some("US1234567890".into()),
            bpm: Some(120),
            artists: vec![ArtistRef {
                id: TidalId("3".into()),
                name: "Test Artist".into(),
                kind: Some("MAIN".into()),
                picture: None,
            }],
            ..Track::default()
        };
        (track, album)
    }

    fn ffmpeg_available() -> bool {
        Command::new("ffmpeg")
            .arg("-version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn embeds_flac_and_m4a_tags_when_ffmpeg_is_available() {
        if !ffmpeg_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let (track, album) = make_track();

        for (ext, codec) in [("flac", "flac"), ("m4a", "aac")] {
            let path = dir.path().join(format!("track.{ext}"));
            let status = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=0.1",
                    "-c:a",
                    codec,
                    path.to_str().unwrap(),
                ])
                .output()
                .unwrap();
            assert!(
                status.status.success(),
                "ffmpeg failed: {:?}",
                status.stderr
            );

            embed_track_metadata(
                &path,
                &TrackMetadata {
                    track: &track,
                    album: &album,
                    lyrics: Some("[00:00.00] Hello"),
                    cover_data: None,
                },
            )
            .unwrap();

            let tagged = lofty::read_from_path(&path).unwrap();
            let tag = tagged.primary_tag().expect("primary tag");
            assert_eq!(
                tag.get_string(ItemKey::TrackTitle),
                Some("Test Song (Live)")
            );
            assert_eq!(tag.get_string(ItemKey::AlbumTitle), Some("Test Album"));
            assert_eq!(tag.get_string(ItemKey::TrackNumber), Some("2"));
            assert_eq!(tag.get_string(ItemKey::RecordingDate), Some("2023-04-05"));
            assert_eq!(tag.get_string(ItemKey::Lyrics), Some("[00:00.00] Hello"));
            assert_eq!(tag.get_string(ItemKey::Isrc), Some("US1234567890"));
        }
    }
}
