use std::collections::HashSet;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::domain::{
    Album, AlbumDetail, Artist, ArtistDetail, AuthSource, BrowseItem, BrowseSection, HomePage, Mix,
    MixDetail, Playlist, PlaylistDetail, Quality, ResourceKind, SearchResults, SectionKey, TidalId,
    Track, TrackItem,
};
use crate::error::AppError;
use crate::service::auth::{AuthManager, ProfileToken};

const API_BASE: &str = "https://api.tidal.com";
// Tidal caps some list endpoints (playlists, favorites mixes) at 50.
const PAGE_LIMIT: u32 = 50;

#[derive(Clone)]
pub struct TidalClient {
    http: reqwest::Client,
    auth: AuthManager,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TrackStream {
    pub track_id: TidalId,
    pub asset_presentation: Option<String>,
    pub audio_mode: Option<String>,
    pub audio_quality: String,
    pub manifest_mime_type: String,
    pub manifest: String,
    pub manifest_hash: Option<String>,
    pub bit_depth: Option<u32>,
    pub sample_rate: Option<u32>,
    pub album_replay_gain: Option<f64>,
    pub album_peak_amplitude: Option<f64>,
    pub track_replay_gain: Option<f64>,
    pub track_peak_amplitude: Option<f64>,
}

impl TrackStream {
    pub fn actual_quality(&self) -> Option<Quality> {
        Quality::from_api(&self.audio_quality)
    }

    pub fn is_atmos(&self) -> bool {
        self.audio_mode.as_deref() == Some("DOLBY_ATMOS")
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TrackLyrics {
    pub lyrics: String,
    pub subtitles: String,
    pub is_right_to_left: bool,
    pub track_id: Option<TidalId>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ApiErrorBody {
    status: Option<u16>,
    sub_status: Option<u32>,
    user_message: Option<String>,
}

fn kv(key: &str, value: impl ToString) -> (String, String) {
    (key.to_owned(), value.to_string())
}

impl TidalClient {
    pub fn new(http: reqwest::Client, auth: AuthManager) -> Self {
        Self { http, auth }
    }

    pub fn auth(&self) -> &AuthManager {
        &self.auth
    }

    // ---------------------------------------------------------------- catalog

    pub async fn search(
        &self,
        query: &str,
        limit: u32,
        offset: u32,
    ) -> Result<SearchResults, AppError> {
        let value = self
            .get_value(
                "/v1/search",
                vec![kv("query", query), kv("limit", limit), kv("offset", offset)],
            )
            .await?;
        parse_json(value, "/v1/search")
    }

    pub async fn home(&self) -> Result<HomePage, AppError> {
        let value = self.get_value("/v1/pages/home", vec![]).await?;
        Ok(parse_module_page(&value, SectionKey::Api, ""))
    }

    pub async fn my_mixes(&self) -> Result<HomePage, AppError> {
        let value = self
            .get_value("/v1/pages/my_collection_my_mixes", vec![])
            .await?;
        Ok(parse_module_page(&value, SectionKey::MyMixes, ""))
    }

    pub async fn my_playlists(&self) -> Result<BrowseSection, AppError> {
        let user_id = self.auth.user_id()?;
        let (items, total) = self
            .get_paged_values(
                &format!("/v1/users/{user_id}/playlistsAndFavoritePlaylists"),
                vec![kv("order", "DATE"), kv("orderDirection", "DESC")],
            )
            .await?;
        let items = items
            .iter()
            .filter_map(|value| {
                parse_playlist_wrapped(value, &["playlist", "item"]).map(BrowseItem::Playlist)
            })
            .collect::<Vec<_>>();
        Ok(BrowseSection {
            key: SectionKey::MyPlaylists,
            title: String::new(),
            total: total.max(items.len()),
            items,
            data_api_path: None,
            limit: Some(PAGE_LIMIT),
        })
    }

    pub async fn favorites(&self) -> Result<HomePage, AppError> {
        let user_id = self.auth.user_id()?;
        let albums_path = format!("/v1/users/{user_id}/favorites/albums");
        let tracks_path = format!("/v1/users/{user_id}/favorites/tracks");
        let playlists_path = format!("/v1/users/{user_id}/favorites/playlists");
        let artists_path = format!("/v1/users/{user_id}/favorites/artists");

        let (albums, tracks, playlists, artists, mixes) = tokio::join!(
            self.get_paged_values(
                &albums_path,
                vec![kv("order", "DATE"), kv("orderDirection", "DESC")]
            ),
            self.get_paged_values(
                &tracks_path,
                vec![kv("order", "DATE"), kv("orderDirection", "DESC")]
            ),
            self.get_paged_values(
                &playlists_path,
                vec![kv("order", "DATE"), kv("orderDirection", "DESC")]
            ),
            self.get_paged_values(
                &artists_path,
                vec![kv("order", "DATE"), kv("orderDirection", "DESC")]
            ),
            self.get_paged_values("/v2/favorites/mixes", vec![]),
        );

        let (albums, albums_total) = albums?;
        let (tracks, tracks_total) = tracks?;
        let (playlists, playlists_total) = playlists?;
        let (artists, artists_total) = artists?;
        let (mixes, mixes_total) = mixes?;

        let mut sections = Vec::new();
        let album_items = albums
            .iter()
            .filter_map(|value| parse_album_wrapped(value, &["item"]).map(BrowseItem::Album))
            .collect::<Vec<_>>();
        push_section(
            &mut sections,
            SectionKey::FavoriteAlbums,
            "Favorite albums",
            album_items,
            albums_total,
        );

        let track_items = tracks
            .iter()
            .filter_map(|value| parse_track_wrapped(value, &["item"]))
            .map(BrowseItem::Track)
            .collect::<Vec<_>>();
        push_section(
            &mut sections,
            SectionKey::FavoriteTracks,
            "Favorite tracks",
            track_items,
            tracks_total,
        );

        let playlist_items = playlists
            .iter()
            .filter_map(|value| parse_playlist_wrapped(value, &["item", "playlist"]))
            .map(BrowseItem::Playlist)
            .collect::<Vec<_>>();
        push_section(
            &mut sections,
            SectionKey::FavoritePlaylists,
            "Favorite playlists",
            playlist_items,
            playlists_total,
        );

        let artist_items = artists
            .iter()
            .filter_map(|value| parse_artist_wrapped(value, &["item"]))
            .map(BrowseItem::Artist)
            .collect::<Vec<_>>();
        push_section(
            &mut sections,
            SectionKey::FavoriteArtists,
            "Favorite artists",
            artist_items,
            artists_total,
        );

        let mix_items = mixes
            .iter()
            .filter_map(parse_mix_wrapped)
            .map(BrowseItem::Mix)
            .collect::<Vec<_>>();
        push_section(
            &mut sections,
            SectionKey::FavoriteMixes,
            "Favorite mixes",
            mix_items,
            mixes_total,
        );

        Ok(HomePage { sections })
    }

    pub async fn album(&self, id: &str) -> Result<AlbumDetail, AppError> {
        let album_value = self.get_value(&format!("/v1/albums/{id}"), vec![]).await?;
        let album: Album = parse_json(album_value, "/v1/albums")?;
        let (items, _) = self
            .get_paged_values(&format!("/v1/albums/{id}/items"), vec![])
            .await?;
        let tracks = items
            .iter()
            .filter_map(|value| parse_track_wrapped(value, &["item"]))
            .collect();
        Ok(AlbumDetail { album, tracks })
    }

    pub async fn artist(&self, id: &str) -> Result<ArtistDetail, AppError> {
        let artist_value = self.get_value(&format!("/v1/artists/{id}"), vec![]).await?;
        let artist: Artist = parse_json(artist_value, "/v1/artists")?;
        let (album_values, _) = self
            .get_paged_values(
                &format!("/v1/artists/{id}/albums"),
                vec![kv("filter", "ALBUMS")],
            )
            .await?;
        let (single_values, _) = self
            .get_paged_values(
                &format!("/v1/artists/{id}/albums"),
                vec![kv("filter", "EPSANDSINGLES")],
            )
            .await?;

        let albums = dedupe_albums(
            album_values
                .iter()
                .filter_map(|value| parse_album_wrapped(value, &["item"]))
                .collect(),
        );
        let singles = dedupe_albums(
            single_values
                .iter()
                .filter_map(|value| parse_album_wrapped(value, &["item"]))
                .collect(),
        );
        Ok(ArtistDetail {
            artist,
            albums,
            singles,
        })
    }

    pub async fn playlist(&self, uuid: &str) -> Result<PlaylistDetail, AppError> {
        let playlist_value = self
            .get_value(&format!("/v1/playlists/{uuid}"), vec![])
            .await?;
        let playlist: Playlist = parse_json(playlist_value, "/v1/playlists")?;
        let (items, _) = self
            .get_paged_values(&format!("/v1/playlists/{uuid}/items"), vec![])
            .await?;
        let tracks = items
            .iter()
            .filter_map(|value| parse_track_wrapped(value, &["item"]))
            .collect();
        Ok(PlaylistDetail { playlist, tracks })
    }

    pub async fn mix(&self, id: &str) -> Result<MixDetail, AppError> {
        let page_value = self
            .get_value("/v1/pages/mix", vec![kv("mixId", id)])
            .await?;
        let mix = extract_mix_from_page(&page_value).ok_or_else(|| {
            AppError::Other(format!("mix metadata not found in page response for {id}"))
        })?;
        let (items, _) = self
            .get_paged_values(&format!("/v1/mixes/{id}/items"), vec![])
            .await?;
        let tracks = items
            .iter()
            .filter_map(|value| parse_track_wrapped(value, &["item"]))
            .collect();
        Ok(MixDetail { mix, tracks })
    }

    pub async fn track(&self, id: &str) -> Result<Track, AppError> {
        let value = self.get_value(&format!("/v1/tracks/{id}"), vec![]).await?;
        parse_json(value, "/v1/tracks")
    }

    pub async fn lyrics(&self, track_id: &str) -> Result<TrackLyrics, AppError> {
        let value = self
            .get_value(&format!("/v1/tracks/{track_id}/lyrics"), vec![])
            .await?;
        parse_json(value, "/v1/tracks/lyrics")
    }

    /// Resolve a queue item into (album context, tracks). Used by the download engine.
    pub async fn resolve_tracks(
        &self,
        kind: ResourceKind,
        id: &str,
    ) -> Result<ResolvedTracks, AppError> {
        match kind {
            ResourceKind::Track => {
                let track = self.track(id).await?;
                let album = if track.album.id.is_empty() {
                    Album::default()
                } else if track.album.artist_name().is_empty()
                    || track.album.release_date.is_none()
                    || track.album.number_of_volumes.is_none()
                {
                    self.album(track.album.id.as_str())
                        .await
                        .map(|detail| detail.album)
                        .unwrap_or_else(|_| track.album.clone())
                } else {
                    track.album.clone()
                };
                Ok(ResolvedTracks {
                    album: Some(album),
                    tracks: vec![track],
                    ..ResolvedTracks::default()
                })
            }
            ResourceKind::Album => {
                let detail = self.album(id).await?;
                Ok(ResolvedTracks {
                    album: Some(detail.album),
                    tracks: detail.tracks,
                    ..ResolvedTracks::default()
                })
            }
            ResourceKind::Playlist => {
                let detail = self.playlist(id).await?;
                Ok(ResolvedTracks {
                    album: None,
                    tracks: detail.tracks,
                    ..ResolvedTracks::default()
                })
            }
            ResourceKind::Mix => {
                let detail = self.mix(id).await?;
                Ok(ResolvedTracks {
                    album: None,
                    tracks: detail.tracks,
                    ..ResolvedTracks::default()
                })
            }
            ResourceKind::Artist => {
                let detail = self.artist(id).await?;
                let mut albums = detail.albums;
                albums.extend(detail.singles);
                Ok(ResolvedTracks {
                    album: None,
                    tracks: Vec::new(),
                    artist_albums: albums,
                })
            }
        }
    }

    pub async fn album_by_id(&self, id: &str) -> Result<Album, AppError> {
        let value = self.get_value(&format!("/v1/albums/{id}"), vec![]).await?;
        parse_json(value, "/v1/albums")
    }

    // --------------------------------------------------------------- playback

    /// Fetch the stream description for a track.
    ///
    /// MAX requests first try the Hi-Res profile token (tiddl PR #427) and
    /// transparently fall back to the normal session, including imported
    /// browser tokens, when that profile is unavailable.
    pub async fn get_track_stream(
        &self,
        track_id: &str,
        api_quality: &str,
    ) -> Result<TrackStream, AppError> {
        if api_quality == "HI_RES_LOSSLESS" {
            match self.auth.hires_token(false).await {
                Ok(profile) => {
                    let mut response = self
                        .send_playback(track_id, api_quality, &profile, false)
                        .await?;
                    if response.status().as_u16() == 401
                        && let Ok(refreshed) = self.auth.hires_token(true).await
                    {
                        response = self
                            .send_playback(track_id, api_quality, &refreshed, false)
                            .await?;
                    }
                    if response.status().is_success() {
                        return response.json::<TrackStream>().await.map_err(|error| {
                            AppError::Other(format!("invalid stream response: {error}"))
                        });
                    }
                    tracing::warn!(
                        "hi-res playback profile failed ({}); falling back to session token",
                        response.status()
                    );
                }
                Err(error) => {
                    tracing::warn!("hi-res profile token unavailable: {error}");
                }
            }
        }

        let session = self.auth.valid_session().await?;
        let browser_params = session.source == AuthSource::Browser;
        let profile = ProfileToken {
            access_token: session.token.clone(),
            client_id: "",
            expires_at: session.expires_at,
        };
        let mut response = self
            .send_playback(track_id, api_quality, &profile, browser_params)
            .await?;

        if response.status().as_u16() == 401 {
            let refreshed = self.auth.refresh_after_unauthorized(&session.token).await?;
            let refreshed_profile = ProfileToken {
                access_token: refreshed.token,
                client_id: "",
                expires_at: refreshed.expires_at,
            };
            response = self
                .send_playback(track_id, api_quality, &refreshed_profile, browser_params)
                .await?;
        }

        let label = path_label(track_id);
        parse_response(&label, response)
            .await
            .and_then(|value| parse_json(value, "/tracks/playback"))
    }

    async fn send_playback(
        &self,
        track_id: &str,
        api_quality: &str,
        token: &ProfileToken,
        browser_params: bool,
    ) -> Result<reqwest::Response, AppError> {
        // Without immersiveaudio=false Tidal returns Dolby Atmos (E-AC-3) for Atmos tracks.
        let mut params = vec![
            kv("audioquality", api_quality),
            kv("playbackmode", "STREAM"),
            kv("assetpresentation", "FULL"),
            kv("immersiveaudio", "false"),
        ];
        if browser_params {
            if let Ok(country) = self.auth.country_code() {
                params.push(kv("countryCode", country));
            }
            params.push(kv("deviceType", "BROWSER"));
            params.push(kv("locale", "en_US"));
        }

        let mut request = self
            .http
            .get(format!(
                "{API_BASE}/v1/tracks/{track_id}/playbackinfopostpaywall"
            ))
            .query(&params)
            .bearer_auth(&token.access_token)
            .header("Accept", "application/json");
        if !token.client_id.is_empty() {
            request = request.header("X-Tidal-Token", token.client_id);
        }
        Ok(request.send().await?)
    }

    // ------------------------------------------------------------- transport

    async fn get_value(&self, path: &str, extra: Vec<(String, String)>) -> Result<Value, AppError> {
        let session = self.auth.valid_session().await?;
        let token = session.token.clone();
        let mut params = vec![
            kv("countryCode", &session.country_code),
            kv("deviceType", "BROWSER"),
            kv("locale", "en_US"),
        ];
        params.extend(extra);

        let response = self
            .send_get(path, &params, &token)
            .await
            .map_err(AppError::from)?;

        if response.status().as_u16() == 401 {
            let refreshed = self.auth.refresh_after_unauthorized(&token).await?;
            let response = self.send_get(path, &params, &refreshed.token).await?;
            return parse_response(path, response).await;
        }

        parse_response(path, response).await
    }

    async fn send_get(
        &self,
        path: &str,
        params: &[(String, String)],
        token: &str,
    ) -> Result<reqwest::Response, reqwest::Error> {
        self.http
            .get(format!("{API_BASE}{path}"))
            .query(params)
            .bearer_auth(token)
            .header("Accept", "application/json")
            .send()
            .await
    }

    async fn get_paged_values(
        &self,
        path: &str,
        extra: Vec<(String, String)>,
    ) -> Result<(Vec<Value>, usize), AppError> {
        let mut all = Vec::new();
        let mut offset = 0u32;
        let mut total = None;
        for _ in 0..200 {
            let mut params = extra.clone();
            params.push(kv("limit", PAGE_LIMIT));
            params.push(kv("offset", offset));
            let value = self.get_value(path, params).await?;
            let items = value
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let page_total = value
                .get("totalNumberOfItems")
                .and_then(Value::as_u64)
                .map(|value| value as usize);
            if let Some(page_total) = page_total {
                total = Some(page_total);
            }
            let count = items.len();
            all.extend(items);
            offset += count as u32;
            let total = total.unwrap_or(all.len());
            if count == 0 || offset as usize >= total || count < PAGE_LIMIT as usize {
                break;
            }
        }
        let total = total.unwrap_or(all.len());
        let all_len = all.len();
        Ok((all, total.max(all_len)))
    }

    pub fn http_client(&self) -> &reqwest::Client {
        &self.http
    }

    pub async fn fetch_image(&self, url: &str) -> Result<Vec<u8>, AppError> {
        let response = self.http.get(url).send().await?;
        if !response.status().is_success() {
            return Err(AppError::Other(format!(
                "cover download failed ({})",
                response.status()
            )));
        }
        Ok(response.bytes().await?.to_vec())
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResolvedTracks {
    pub album: Option<Album>,
    pub tracks: Vec<Track>,
    pub artist_albums: Vec<Album>,
}

fn path_label(track_id: &str) -> String {
    format!("/v1/tracks/{track_id}/playbackinfopostpaywall")
}

async fn parse_response(path: &str, response: reqwest::Response) -> Result<Value, AppError> {
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let error: ApiErrorBody = serde_json::from_str(&body).unwrap_or_default();
        let message = error
            .user_message
            .filter(|message| !message.is_empty())
            .unwrap_or_else(|| {
                if body.is_empty() {
                    status
                        .canonical_reason()
                        .unwrap_or("unknown error")
                        .to_owned()
                } else {
                    body.chars().take(240).collect()
                }
            });
        tracing::warn!(
            "Tidal {} -> {} (subStatus={:?}): {}",
            path,
            status.as_u16(),
            error.sub_status,
            message
        );
        return Err(AppError::Api {
            status: status.as_u16(),
            message,
        });
    }

    response
        .json::<Value>()
        .await
        .map_err(|error| AppError::Other(format!("invalid JSON from {path}: {error}")))
}

fn parse_json<T: DeserializeOwned>(value: Value, source: &str) -> Result<T, AppError> {
    serde_json::from_value(value)
        .map_err(|error| AppError::Other(format!("unexpected response from {source}: {error}")))
}

fn push_section(
    sections: &mut Vec<BrowseSection>,
    key: SectionKey,
    title: &str,
    items: Vec<BrowseItem>,
    total: usize,
) {
    if items.is_empty() {
        return;
    }
    sections.push(BrowseSection {
        key,
        title: title.to_owned(),
        total: total.max(items.len()),
        items,
        data_api_path: None,
        limit: Some(PAGE_LIMIT),
    });
}

fn parse_wrapped<T: DeserializeOwned>(value: &Value, keys: &[&str]) -> Option<T> {
    let candidate = keys.iter().find_map(|key| value.get(*key)).unwrap_or(value);
    serde_json::from_value(candidate.clone()).ok()
}

fn parse_album_wrapped(value: &Value, keys: &[&str]) -> Option<Album> {
    let album: Album = parse_wrapped(value, keys)?;
    (!album.id.is_empty() && !album.title.is_empty()).then_some(album)
}

fn parse_artist_wrapped(value: &Value, keys: &[&str]) -> Option<Artist> {
    let artist: Artist = parse_wrapped(value, keys)?;
    (!artist.id.is_empty() && !artist.name.is_empty()).then_some(artist)
}

fn parse_playlist_wrapped(value: &Value, keys: &[&str]) -> Option<Playlist> {
    let playlist: Playlist = parse_wrapped(value, keys)?;
    (!playlist.uuid.is_empty() && !playlist.title.is_empty()).then_some(playlist)
}

fn parse_mix_wrapped(value: &Value) -> Option<Mix> {
    let mix: Mix = parse_wrapped(value, &["mix", "item"])?;
    (!mix.id.is_empty() && !mix.title.is_empty()).then_some(mix)
}

fn parse_track_wrapped(value: &Value, keys: &[&str]) -> Option<Track> {
    if value.get("type").and_then(Value::as_str) == Some("video") {
        return None;
    }
    let candidate = keys.iter().find_map(|key| value.get(*key)).unwrap_or(value);
    if candidate.get("type").and_then(Value::as_str) == Some("video") {
        return None;
    }
    // Video cards use `imageId`; audio tracks always have trackNumber/album.
    if candidate.get("imageId").is_some() && candidate.get("trackNumber").is_none() {
        return None;
    }
    let track: Track = serde_json::from_value(candidate.clone()).ok()?;
    (!track.id.is_empty() && !track.title.is_empty()).then_some(track)
}

fn parse_browse_item(module_type: &str, value: &Value) -> Option<BrowseItem> {
    match module_type {
        "ALBUM_LIST" | "USER_ALBUM_LIST" => {
            parse_album_wrapped(value, &["item"]).map(BrowseItem::Album)
        }
        "ARTIST_LIST" | "USER_ARTIST_LIST" => {
            parse_artist_wrapped(value, &["item"]).map(BrowseItem::Artist)
        }
        "TRACK_LIST" | "ALBUM_ITEMS" | "USER_TRACK_LIST" => {
            parse_track_wrapped(value, &["item"]).map(BrowseItem::Track)
        }
        "PLAYLIST_LIST" | "USER_PLAYLIST_LIST" => {
            parse_playlist_wrapped(value, &["playlist", "item"]).map(BrowseItem::Playlist)
        }
        "MIXED_TYPES_LIST" => infer_browse_item(value),
        "MIX_LIST" => parse_mix_wrapped(value).map(BrowseItem::Mix),
        "VIDEO_LIST" => None,
        _ => infer_browse_item(value),
    }
}

fn infer_browse_item(value: &Value) -> Option<BrowseItem> {
    let candidate = value
        .get("item")
        .or_else(|| value.get("playlist"))
        .or_else(|| value.get("mix"))
        .unwrap_or(value);

    if (candidate.get("uuid").is_some()
        || candidate.get("squareImage").is_some()
        || candidate.get("square_image").is_some())
        && let Some(playlist) = parse_playlist_wrapped(candidate, &[])
    {
        return Some(BrowseItem::Playlist(playlist));
    }
    if (candidate.get("mixType").is_some() || candidate.get("images").is_some())
        && let Some(mix) = parse_mix_wrapped(candidate)
    {
        return Some(BrowseItem::Mix(mix));
    }
    if (candidate.get("trackNumber").is_some() || candidate.get("isrc").is_some())
        && let Some(track) = parse_track_wrapped(candidate, &["item"])
    {
        return Some(BrowseItem::Track(track));
    }
    if (candidate.get("numberOfTracks").is_some() || candidate.get("cover").is_some())
        && let Some(album) = parse_album_wrapped(candidate, &["item"])
    {
        return Some(BrowseItem::Album(album));
    }
    if candidate.get("name").is_some()
        && candidate.get("title").is_none()
        && let Some(artist) = parse_artist_wrapped(candidate, &["item"])
    {
        return Some(BrowseItem::Artist(artist));
    }
    None
}

fn parse_module_page(value: &Value, key: SectionKey, fallback_title: &str) -> HomePage {
    let mut sections = Vec::new();
    let Some(rows) = value.get("rows").and_then(Value::as_array) else {
        return HomePage::default();
    };

    for row in rows {
        let Some(modules) = row.get("modules").and_then(Value::as_array) else {
            continue;
        };
        for module in modules {
            let module_type = module
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(paged) = module.get("pagedList") else {
                continue;
            };
            let values = paged
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let items = values
                .iter()
                .filter_map(|item| parse_browse_item(module_type, item))
                .collect::<Vec<_>>();
            if items.is_empty() {
                continue;
            }
            let total = paged
                .get("totalNumberOfItems")
                .and_then(Value::as_u64)
                .map(|value| value as usize)
                .unwrap_or(items.len())
                .max(items.len());
            let title = module
                .get("title")
                .and_then(Value::as_str)
                .filter(|title| !title.is_empty())
                .unwrap_or(fallback_title)
                .to_owned();
            sections.push(BrowseSection {
                key,
                title,
                items,
                total,
                data_api_path: paged
                    .get("dataApiPath")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                limit: paged
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map(|value| value as u32),
            });
        }
    }

    HomePage { sections }
}

fn extract_mix_from_page(value: &Value) -> Option<Mix> {
    let rows = value.get("rows")?.as_array()?;
    for row in rows {
        let Some(modules) = row.get("modules").and_then(Value::as_array) else {
            continue;
        };
        for module in modules {
            if let Some(mix_value) = module.get("mix")
                && let Ok(mix) = serde_json::from_value::<Mix>(mix_value.clone())
                && !mix.id.is_empty()
            {
                return Some(mix);
            }
        }
    }
    None
}

fn dedupe_albums(albums: Vec<Album>) -> Vec<Album> {
    let mut seen_ids = HashSet::new();
    let mut by_title: Vec<Album> = Vec::new();
    for album in albums {
        if !seen_ids.insert(album.id.to_string()) {
            continue;
        }
        let title = album.title.to_lowercase();
        let title = title.trim().to_owned();
        if let Some(index) = by_title
            .iter()
            .position(|existing| existing.title.to_lowercase().trim() == title)
        {
            if album.explicit == Some(true) && by_title[index].explicit != Some(true) {
                by_title[index] = album;
            }
        } else {
            by_title.push(album);
        }
    }
    by_title
}

/// Helper used by tests and the download engine to iterate tracks from mixed wrappers.
#[allow(dead_code)]
pub fn track_items_from_values(values: &[Value]) -> Vec<Track> {
    values
        .iter()
        .filter_map(|value| parse_wrapped::<TrackItem>(value, &["item"]).map(|item| item.item))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_module_page_with_album_and_track_sections() {
        let page = serde_json::json!({
            "rows": [
                { "modules": [{
                    "type": "ALBUM_LIST",
                    "title": "Popular albums",
                    "pagedList": {
                        "items": [{ "id": 1, "title": "One", "artists": [{ "id": 9, "name": "A", "type": "MAIN" }] }],
                        "totalNumberOfItems": 30,
                        "limit": 20,
                        "dataApiPath": "pages/home/albums"
                    }
                }]},
                { "modules": [{
                    "type": "TRACK_LIST",
                    "title": "Tracks",
                    "pagedList": {
                        "items": [{ "id": 2, "title": "Song", "trackNumber": 1, "album": {"id": 1, "title": "One"} }],
                        "totalNumberOfItems": 1
                    }
                }]},
                { "modules": [{
                    "type": "VIDEO_LIST",
                    "title": "Videos",
                    "pagedList": { "items": [{ "id": 3, "title": "Clip", "imageId": "x" }], "totalNumberOfItems": 1 }
                }]}
            ]
        });

        let home = parse_module_page(&page, SectionKey::Api, "Home");
        assert_eq!(home.sections.len(), 2);
        assert_eq!(home.sections[0].title, "Popular albums");
        assert_eq!(home.sections[0].total, 30);
        assert_eq!(
            home.sections[0].data_api_path.as_deref(),
            Some("pages/home/albums")
        );
        assert!(matches!(home.sections[0].items[0], BrowseItem::Album(_)));
        assert!(matches!(home.sections[1].items[0], BrowseItem::Track(_)));
    }

    #[test]
    fn parses_wrapped_user_playlists_and_favorites() {
        let value = serde_json::json!({
            "items": [{ "playlist": { "uuid": "abc", "title": "My list", "numberOfTracks": 3 } }],
            "totalNumberOfItems": 1
        });
        let playlist = parse_playlist_wrapped(&value["items"][0], &["playlist", "item"]).unwrap();
        assert_eq!(playlist.uuid.as_str(), "abc");

        let mixed = serde_json::json!({ "item": { "uuid": "xyz", "title": "Fav list" } });
        assert!(matches!(
            infer_browse_item(&mixed),
            Some(BrowseItem::Playlist(_))
        ));
    }

    #[test]
    fn extracts_mix_from_page() {
        let page = serde_json::json!({
            "rows": [{ "modules": [{ "mix": {
                "id": "00999",
                "title": "My Mix",
                "subTitle": "Made for you",
                "images": { "SMALL": { "url": "https://img/small.jpg" } }
            }}]}]
        });
        let mix = extract_mix_from_page(&page).unwrap();
        assert_eq!(mix.id.as_str(), "00999");
        assert_eq!(mix.title, "My Mix");
    }

    #[test]
    fn dedupes_albums_preferring_explicit() {
        let clean = Album {
            id: "1".into(),
            title: "Same".into(),
            explicit: Some(false),
            ..Album::default()
        };
        let explicit = Album {
            id: "2".into(),
            title: "Same".into(),
            explicit: Some(true),
            ..Album::default()
        };
        let result = dedupe_albums(vec![clean, explicit]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].id.as_str(), "2");
        assert_eq!(result[0].explicit, Some(true));
    }
}
