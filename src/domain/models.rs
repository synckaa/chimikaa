use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use super::{Language, ResourceRef};

/// Tidal identifiers arrive as numbers in some endpoints and strings in others.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(transparent)]
pub struct TidalId(pub String);

impl TidalId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<&str> for TidalId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for TidalId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<u64> for TidalId {
    fn from(value: u64) -> Self {
        Self(value.to_string())
    }
}

impl fmt::Display for TidalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for TidalId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct IdVisitor;

        impl<'de> Visitor<'de> for IdVisitor {
            type Value = TidalId;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a Tidal id represented as a number or string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(TidalId(value.to_owned()))
            }

            fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
                Ok(TidalId(value))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(TidalId(value.to_string()))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(TidalId(value.to_string()))
            }

            fn visit_u128<E: de::Error>(self, value: u128) -> Result<Self::Value, E> {
                Ok(TidalId(value.to_string()))
            }

            fn visit_i128<E: de::Error>(self, value: i128) -> Result<Self::Value, E> {
                Ok(TidalId(value.to_string()))
            }
        }

        deserializer.deserialize_any(IdVisitor)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    Normal,
    High,
    #[default]
    Max,
}

impl Quality {
    pub const ALL: [Self; 4] = [Self::Low, Self::Normal, Self::High, Self::Max];

    /// Value used by the Tidal playback endpoint.
    pub fn api_quality(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Normal => "HIGH",
            Self::High => "LOSSLESS",
            Self::Max => "HI_RES_LOSSLESS",
        }
    }

    /// The quality that should actually be requested for this track.
    ///
    /// Tidal only returns Hi-Res when the track has a Hi-Res master; requesting
    /// it for other tracks wastes a round trip, so fall back to lossless.
    pub fn request_quality(self, track: &Track) -> &'static str {
        if self == Self::Max && !track.has_hires() {
            Self::High.api_quality()
        } else {
            self.api_quality()
        }
    }

    pub fn from_api(value: &str) -> Option<Self> {
        match value {
            "LOW" => Some(Self::Low),
            "HIGH" => Some(Self::Normal),
            "LOSSLESS" => Some(Self::High),
            "HI_RES_LOSSLESS" => Some(Self::Max),
            _ => None,
        }
    }

    pub fn codec_hint(self) -> &'static str {
        match self {
            Self::Low => "96 kbps AAC",
            Self::Normal => "320 kbps AAC",
            Self::High => "16-bit / 44.1 kHz FLAC",
            Self::Max => "24-bit / 192 kHz FLAC",
        }
    }

    pub fn is_lossless(self) -> bool {
        matches!(self, Self::High | Self::Max)
    }
}

impl fmt::Display for Quality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
            Self::Max => "Max",
        })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaMetadata {
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtistRef {
    pub id: TidalId,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub picture: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Artist {
    pub id: TidalId,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub url: Option<String>,
    pub picture: Option<String>,
    pub popularity: Option<i64>,
    pub artist_types: Vec<String>,
    pub artist_roles: Vec<serde_json::Value>,
    pub mixes: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Album {
    pub id: TidalId,
    pub title: String,
    pub duration: Option<u64>,
    pub stream_ready: Option<bool>,
    pub allow_streaming: Option<bool>,
    pub number_of_tracks: Option<u32>,
    pub number_of_videos: Option<u32>,
    pub number_of_volumes: Option<u32>,
    pub release_date: Option<String>,
    pub copyright: Option<String>,
    #[serde(rename = "type")]
    pub album_type: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub cover: Option<String>,
    pub vibrant_color: Option<String>,
    pub video_cover: Option<String>,
    pub explicit: Option<bool>,
    pub upc: Option<String>,
    pub popularity: Option<i64>,
    pub audio_quality: Option<String>,
    pub audio_modes: Vec<String>,
    pub media_metadata: MediaMetadata,
    pub artist: Option<ArtistRef>,
    pub artists: Vec<ArtistRef>,
}

impl Album {
    pub fn artist_name(&self) -> String {
        self.artist
            .as_ref()
            .map(|artist| artist.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                self.artists
                    .iter()
                    .find(|artist| artist.kind.as_deref() == Some("MAIN"))
                    .or_else(|| self.artists.first())
                    .map(|artist| artist.name.clone())
            })
            .unwrap_or_default()
    }

    pub fn year(&self) -> Option<&str> {
        self.release_date.as_deref().and_then(|date| {
            let year = date.get(0..4)?;
            year.chars()
                .all(|character| character.is_ascii_digit())
                .then_some(year)
        })
    }

    pub fn has_hires(&self) -> bool {
        self.media_metadata
            .tags
            .iter()
            .any(|tag| tag == "HIRES_LOSSLESS")
            || self.audio_quality.as_deref() == Some("HI_RES_LOSSLESS")
    }

    /// Album folder: "Artist/Year - Album", or "Artist/Album" without a year.
    pub fn folder_name(&self) -> String {
        let artist = self.artist_name();
        let album = match self.year() {
            Some(year) => format!("{year} - {}", self.title),
            None => self.title.clone(),
        };
        if artist.is_empty() {
            album
        } else {
            format!("{artist}/{album}")
        }
    }

    pub fn display_type(&self) -> &str {
        self.album_type.as_deref().unwrap_or("ALBUM")
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub id: TidalId,
    pub title: String,
    pub duration: Option<u64>,
    pub track_number: u32,
    pub volume_number: u32,
    pub version: Option<String>,
    pub copyright: Option<String>,
    pub bpm: Option<u32>,
    pub isrc: Option<String>,
    pub url: Option<String>,
    pub explicit: Option<bool>,
    pub allow_streaming: Option<bool>,
    pub stream_ready: Option<bool>,
    pub audio_quality: Option<String>,
    pub audio_modes: Vec<String>,
    pub media_metadata: MediaMetadata,
    pub artist: Option<ArtistRef>,
    pub artists: Vec<ArtistRef>,
    pub album: Album,
    pub release_date: Option<String>,
    pub replay_gain: Option<f64>,
    pub peak: Option<f64>,
    pub popularity: Option<i64>,
}

impl Track {
    pub fn artist_name(&self) -> String {
        self.artist
            .as_ref()
            .map(|artist| artist.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                self.artists
                    .iter()
                    .find(|artist| artist.kind.as_deref() == Some("MAIN"))
                    .or_else(|| self.artists.first())
                    .map(|artist| artist.name.clone())
            })
            .unwrap_or_default()
    }

    /// Artists joined for the metadata tag; main artists first.
    pub fn artist_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .artists
            .iter()
            .filter(|artist| artist.kind.as_deref() != Some("FEATURED"))
            .map(|artist| artist.name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();

        if names.is_empty()
            && let Some(artist) = &self.artist
            && !artist.name.trim().is_empty()
        {
            names.push(artist.name.trim().to_owned());
        }

        names.sort();
        names.dedup();
        names
    }

    pub fn title_version(&self) -> String {
        match self.version.as_deref().map(str::trim) {
            Some(version) if !version.is_empty() => format!("{} ({version})", self.title),
            _ => self.title.clone(),
        }
    }

    pub fn has_hires(&self) -> bool {
        self.media_metadata
            .tags
            .iter()
            .any(|tag| tag == "HIRES_LOSSLESS")
            || self.audio_quality.as_deref() == Some("HI_RES_LOSSLESS")
    }

    pub fn has_atmos(&self) -> bool {
        self.media_metadata
            .tags
            .iter()
            .any(|tag| tag == "DOLBY_ATMOS")
            || self.audio_modes.iter().any(|mode| mode == "DOLBY_ATMOS")
    }

    pub fn display_artists(&self) -> String {
        let names = self.artist_names();
        if names.is_empty() {
            self.artist_name()
        } else {
            names.join(", ")
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Playlist {
    #[serde(alias = "id")]
    pub uuid: TidalId,
    pub title: String,
    pub number_of_tracks: Option<u32>,
    pub number_of_videos: Option<u32>,
    pub description: Option<String>,
    pub duration: Option<u64>,
    pub last_updated: Option<String>,
    pub created: Option<String>,
    #[serde(rename = "type")]
    pub playlist_type: Option<String>,
    pub public_playlist: Option<bool>,
    pub url: Option<String>,
    pub image: Option<String>,
    pub square_image: Option<String>,
    pub popularity: Option<i64>,
    pub last_item_added_at: Option<String>,
    pub creator: Option<serde_json::Value>,
    pub promoted_artists: Vec<ArtistRef>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct MixImage {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct MixImages {
    #[serde(rename = "SMALL")]
    pub small: Option<MixImage>,
    #[serde(rename = "MEDIUM")]
    pub medium: Option<MixImage>,
    #[serde(rename = "LARGE")]
    pub large: Option<MixImage>,
}

impl MixImages {
    pub fn url_for(&self, size: u32) -> Option<String> {
        let preferred = match size {
            0..=320 => self
                .small
                .as_ref()
                .or(self.medium.as_ref())
                .or(self.large.as_ref()),
            321..=640 => self
                .medium
                .as_ref()
                .or(self.large.as_ref())
                .or(self.small.as_ref()),
            _ => self
                .large
                .as_ref()
                .or(self.medium.as_ref())
                .or(self.small.as_ref()),
        };
        preferred.and_then(|image| image.url.clone())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Mix {
    pub id: TidalId,
    pub title: String,
    pub sub_title: Option<String>,
    pub images: MixImages,
    pub detail_images: MixImages,
    #[serde(rename = "mixType")]
    pub mix_type: Option<String>,
    pub master: Option<bool>,
    pub mix_number: Option<i64>,
    pub sharing_images: Option<serde_json::Value>,
}

impl Mix {
    pub fn is_video_mix(&self) -> bool {
        self.mix_type.as_deref() == Some("VIDEO_DAILY_MIX")
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct PagedSection<T> {
    pub items: Vec<T>,
    pub total_number_of_items: usize,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
    pub data_api_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchResults {
    pub albums: PagedSection<Album>,
    pub artists: PagedSection<Artist>,
    pub tracks: PagedSection<Track>,
    pub playlists: PagedSection<Playlist>,
    pub top_hit: Option<serde_json::Value>,
}

impl SearchResults {
    pub fn total(&self) -> usize {
        self.albums.total_number_of_items
            + self.artists.total_number_of_items
            + self.tracks.total_number_of_items
            + self.playlists.total_number_of_items
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TrackItem {
    pub item: Track,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct AlbumItem {
    pub item: Album,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

#[allow(clippy::large_enum_variant)] // short-lived UI list items; avoids boxing every variant
#[derive(Debug, Clone)]
pub enum BrowseItem {
    Album(Album),
    Track(Track),
    Artist(Artist),
    Playlist(Playlist),
    Mix(Mix),
}

impl BrowseItem {
    pub fn kind(&self) -> super::ResourceKind {
        match self {
            Self::Album(_) => super::ResourceKind::Album,
            Self::Track(_) => super::ResourceKind::Track,
            Self::Artist(_) => super::ResourceKind::Artist,
            Self::Playlist(_) => super::ResourceKind::Playlist,
            Self::Mix(_) => super::ResourceKind::Mix,
        }
    }

    pub fn resource_ref(&self) -> ResourceRef {
        match self {
            Self::Album(album) => {
                ResourceRef::new(super::ResourceKind::Album, album.id.to_string())
            }
            Self::Track(track) => {
                ResourceRef::new(super::ResourceKind::Track, track.id.to_string())
            }
            Self::Artist(artist) => {
                ResourceRef::new(super::ResourceKind::Artist, artist.id.to_string())
            }
            Self::Playlist(playlist) => {
                ResourceRef::new(super::ResourceKind::Playlist, playlist.uuid.to_string())
            }
            Self::Mix(mix) => ResourceRef::new(super::ResourceKind::Mix, mix.id.to_string()),
        }
    }

    pub fn key(&self) -> String {
        self.resource_ref().key()
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Album(album) => &album.title,
            Self::Track(track) => &track.title,
            Self::Artist(artist) => &artist.name,
            Self::Playlist(playlist) => &playlist.title,
            Self::Mix(mix) => &mix.title,
        }
    }

    pub fn subtitle(&self) -> String {
        match self {
            Self::Album(album) => album.artist_name(),
            Self::Track(track) => {
                let artist = track.artist_name();
                if track.album.title.is_empty() || track.album.title == track.title {
                    artist
                } else if artist.is_empty() {
                    track.album.title.clone()
                } else {
                    format!("{artist} — {}", track.album.title)
                }
            }
            Self::Artist(_) => String::new(),
            Self::Playlist(playlist) => playlist
                .description
                .clone()
                .filter(|description| !description.is_empty())
                .unwrap_or_default(),
            Self::Mix(mix) => mix.sub_title.clone().unwrap_or_default(),
        }
    }

    pub fn cover_url(&self, size: u32) -> Option<String> {
        match self {
            Self::Album(album) => album.cover.as_deref().and_then(|id| cover_url(id, size)),
            Self::Track(track) => track
                .album
                .cover
                .as_deref()
                .and_then(|id| cover_url(id, size))
                .or_else(|| {
                    track
                        .artists
                        .first()
                        .and_then(|artist| artist.picture.as_deref())
                        .and_then(|id| cover_url(id, size))
                }),
            Self::Artist(artist) => artist.picture.as_deref().and_then(|id| cover_url(id, size)),
            Self::Playlist(playlist) => playlist
                .square_image
                .as_deref()
                .or(playlist.image.as_deref())
                .and_then(|id| cover_url(id, size)),
            Self::Mix(mix) => mix
                .images
                .url_for(size)
                .or_else(|| mix.detail_images.url_for(size)),
        }
    }

    pub fn quality(&self) -> Option<Quality> {
        match self {
            Self::Track(track) => track.audio_quality.as_deref().and_then(Quality::from_api),
            Self::Album(album) => album.audio_quality.as_deref().and_then(Quality::from_api),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionKey {
    #[default]
    Api,
    MyMixes,
    MyPlaylists,
    FavoriteAlbums,
    FavoriteTracks,
    FavoritePlaylists,
    FavoriteArtists,
    FavoriteMixes,
    ArtistAlbums,
    ArtistSingles,
}

#[derive(Debug, Clone, Default)]
pub struct BrowseSection {
    pub key: SectionKey,
    pub title: String,
    pub items: Vec<BrowseItem>,
    pub total: usize,
    pub data_api_path: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct HomePage {
    pub sections: Vec<BrowseSection>,
}

#[derive(Debug, Clone, Default)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Default)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Default)]
pub struct MixDetail {
    pub mix: Mix,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Default)]
pub struct ArtistDetail {
    pub artist: Artist,
    pub albums: Vec<Album>,
    pub singles: Vec<Album>,
}

/// Build a `resources.tidal.com` cover URL from a Tidal image id.
pub fn cover_url(id: &str, size: u32) -> Option<String> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    let path = id.replace('-', "/");
    Some(format!(
        "https://resources.tidal.com/images/{path}/{size}x{size}.jpg"
    ))
}

pub fn track_quality_label(track: &Track, language: Language) -> String {
    let Some(quality) = track.audio_quality.as_deref().and_then(Quality::from_api) else {
        return String::new();
    };
    match language {
        Language::Indonesian => match quality {
            Quality::Low => "Low".into(),
            Quality::Normal => "Normal".into(),
            Quality::High => "High".into(),
            Quality::Max => "Max".into(),
        },
        Language::English => quality.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_accept_numbers_and_strings() {
        let numeric: TidalId = serde_json::from_str("12345").unwrap();
        let textual: TidalId = serde_json::from_str("\"abc-def\"").unwrap();
        assert_eq!(numeric.to_string(), "12345");
        assert_eq!(textual.to_string(), "abc-def");
    }

    #[test]
    fn album_folder_uses_year_and_artist() {
        let album = Album {
            title: "Good Album".into(),
            release_date: Some("2024-05-01T00:00:00.000+0000".into()),
            artist: Some(ArtistRef {
                name: "Artist".into(),
                ..ArtistRef::default()
            }),
            ..Album::default()
        };
        assert_eq!(album.folder_name(), "Artist/2024 - Good Album");
    }

    #[test]
    fn quality_falls_back_when_hires_is_missing() {
        let track = Track::default();
        assert_eq!(Quality::Max.request_quality(&track), "LOSSLESS");
        assert_eq!(Quality::High.request_quality(&track), "LOSSLESS");
        assert_eq!(Quality::Normal.request_quality(&track), "HIGH");
    }

    #[test]
    fn cover_url_converts_ids() {
        assert_eq!(
            cover_url("3867b422-cc16-48cc-8f38-577e1ec8a045", 320).unwrap(),
            "https://resources.tidal.com/images/3867b422/cc16/48cc/8f38/577e1ec8a045/320x320.jpg"
        );
        assert!(cover_url("", 320).is_none());
    }
}
