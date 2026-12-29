use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedSender, unbounded};
use futures::stream;
use futures::{FutureExt, StreamExt};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::domain::{Album, Quality, QueueItem, ResourceKind, Settings, Track, cover_url};
use crate::error::{AppError, Failure};
use crate::service::ffmpeg;
use crate::service::format::{album_dir, cover_path, lrc_path, track_stem, with_extension};
use crate::service::manifest::parse_track_manifest;
use crate::service::metadata::{TrackMetadata, embed_track_metadata};
use crate::service::tidal::TidalClient;

const MAX_PARALLEL_TRACKS: usize = 3;
const MAX_ATTEMPTS: u32 = 3;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone)]
pub enum DownloadEvent {
    Total {
        total_tracks: u32,
    },
    Progress {
        progress: f32,
        done_tracks: u32,
        total_tracks: u32,
        current_track: Option<String>,
        actual_quality: Option<Quality>,
    },
    Completed(DownloadReport),
}

#[derive(Debug, Clone, Default)]
pub struct DownloadReport {
    pub total_tracks: u32,
    pub done_tracks: u32,
    pub skipped_tracks: u32,
    pub failed_tracks: u32,
    pub actual_quality: Option<Quality>,
    pub path: Option<PathBuf>,
    pub failure: Option<Failure>,
}

/// Stream the download of one queue item, emitting progress and a final report.
///
/// The future runs inside the stream, so it can be driven by `iced::Task::run`
/// without spawning a separate task.
pub fn item_download_stream(
    client: TidalClient,
    settings: Settings,
    item: QueueItem,
    cancel: CancellationToken,
) -> impl futures::Stream<Item = DownloadEvent> + Send + 'static {
    async_stream::stream! {
        let (sender, receiver) = unbounded::<DownloadEvent>();
        let download = run_item_download(client, settings, item, cancel, sender).fuse();
        futures::pin_mut!(download);
        let receiver = receiver.fuse();
        futures::pin_mut!(receiver);

        loop {
            futures::select! {
                event = receiver.next() => {
                    if let Some(event) = event {
                        yield event;
                    }
                }
                report = download => {
                    while let Some(event) = receiver.next().await {
                        yield event;
                    }
                    yield DownloadEvent::Completed(report);
                    break;
                }
            }
        }
    }
}

async fn run_item_download(
    client: TidalClient,
    settings: Settings,
    item: QueueItem,
    cancel: CancellationToken,
    sender: UnboundedSender<DownloadEvent>,
) -> DownloadReport {
    if cancel.is_cancelled() {
        return DownloadReport {
            failure: Some(Failure::Cancelled),
            ..DownloadReport::default()
        };
    }

    let prepared = match prepare_jobs(&client, &settings, &item, &cancel).await {
        Ok(prepared) => prepared,
        Err(error) => {
            tracing::warn!("prepare download {} failed: {error}", item.key);
            return DownloadReport {
                failure: Some(if cancel.is_cancelled() {
                    Failure::Cancelled
                } else {
                    error.failure()
                }),
                ..DownloadReport::default()
            };
        }
    };

    let total = prepared.jobs.len() as u32;
    let base_path = prepared.base_path.clone();
    let tracker = Arc::new(StdMutex::new(Tracker::new(sender.clone(), total)));
    let _ = sender.unbounded_send(DownloadEvent::Total {
        total_tracks: total,
    });
    let covers: Arc<StdMutex<HashMap<String, Vec<u8>>>> = Arc::new(StdMutex::new(HashMap::new()));
    let saved_covers: Arc<tokio::sync::Mutex<HashSet<PathBuf>>> =
        Arc::new(tokio::sync::Mutex::new(HashSet::new()));

    let worker_client = client.clone();
    let worker_settings = settings.clone();
    let worker_cancel = cancel.clone();
    let worker_tracker = tracker.clone();
    let worker_covers = covers.clone();
    let worker_saved_covers = saved_covers.clone();
    let jobs = prepared.jobs;
    let outcomes = stream::iter(jobs)
        .map(move |job| {
            let client = worker_client.clone();
            let settings = worker_settings.clone();
            let cancel = worker_cancel.clone();
            let tracker = worker_tracker.clone();
            let covers = worker_covers.clone();
            let saved_covers = worker_saved_covers.clone();
            async move {
                let index = job.index;
                {
                    let mut tracker = tracker.lock().unwrap_or_else(|error| error.into_inner());
                    tracker.start(index, job.track.title.clone());
                }
                let outcome = download_track_with_retry(
                    &client,
                    &settings,
                    &job,
                    &cancel,
                    &tracker,
                    &covers,
                    &saved_covers,
                )
                .await;
                {
                    let mut tracker = tracker.lock().unwrap_or_else(|error| error.into_inner());
                    tracker.complete(index, &outcome);
                }
                outcome
            }
        })
        .buffer_unordered(MAX_PARALLEL_TRACKS)
        .collect::<Vec<_>>()
        .await;
    let _ = outcomes;

    let state = tracker.lock().unwrap_or_else(|error| error.into_inner());
    let failure = if cancel.is_cancelled() {
        Some(Failure::Cancelled)
    } else {
        state.first_failure.clone()
    };
    DownloadReport {
        total_tracks: state.total,
        done_tracks: state.downloaded,
        skipped_tracks: state.skipped,
        failed_tracks: state.failed,
        actual_quality: state.min_quality,
        path: base_path,
        failure,
    }
}

struct Prepared {
    jobs: Vec<TrackJob>,
    base_path: Option<PathBuf>,
}

struct TrackJob {
    index: u32,
    track: Track,
    album: Album,
    quality: Quality,
}

async fn prepare_jobs(
    client: &TidalClient,
    settings: &Settings,
    item: &QueueItem,
    cancel: &CancellationToken,
) -> Result<Prepared, AppError> {
    ensure_not_cancelled(cancel)?;
    let resolved = client.resolve_tracks(item.kind, &item.id).await?;
    ensure_not_cancelled(cancel)?;
    let base = &settings.download_dir;

    let (pairs, base_path): (Vec<(Track, Album)>, PathBuf) = match item.kind {
        ResourceKind::Track | ResourceKind::Album => {
            let album = resolved.album.unwrap_or_default();
            let directory = album_dir(base, &album);
            let pairs = resolved
                .tracks
                .into_iter()
                .map(|track| (track, album.clone()))
                .collect();
            (pairs, directory)
        }
        ResourceKind::Playlist | ResourceKind::Mix => {
            let tracks = resolved.tracks;
            let contexts = resolve_album_contexts(client, &tracks).await;
            ensure_not_cancelled(cancel)?;
            let pairs = tracks
                .into_iter()
                .map(|track| {
                    let album = contexts
                        .get(track.album.id.as_str())
                        .cloned()
                        .unwrap_or_else(|| track.album.clone());
                    (track, album)
                })
                .collect();
            (pairs, base.clone())
        }
        ResourceKind::Artist => {
            let album_refs = resolved.artist_albums;
            let details = stream::iter(album_refs)
                .map(|album| async move { client.album(album.id.as_str()).await })
                .buffer_unordered(4)
                .collect::<Vec<_>>()
                .await;
            let mut pairs = Vec::new();
            for detail in details {
                match detail {
                    Ok(detail) => {
                        for track in detail.tracks {
                            pairs.push((track, detail.album.clone()));
                        }
                    }
                    Err(error) => tracing::warn!("artist album fetch failed: {error}"),
                }
            }
            (pairs, base.clone())
        }
    };

    ensure_not_cancelled(cancel)?;
    if pairs.is_empty() {
        return Err(AppError::Other("no downloadable tracks were found".into()));
    }

    let jobs = pairs
        .into_iter()
        .enumerate()
        .map(|(index, (track, album))| TrackJob {
            index: index as u32,
            track,
            album,
            quality: item.quality,
        })
        .collect();

    Ok(Prepared {
        jobs,
        base_path: Some(base_path),
    })
}

async fn resolve_album_contexts(client: &TidalClient, tracks: &[Track]) -> HashMap<String, Album> {
    let mut ids: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for track in tracks {
        let id = track.album.id.as_str();
        if !id.is_empty() && seen.insert(id.to_owned()) {
            ids.push(id.to_owned());
        }
    }

    let results = stream::iter(ids)
        .map(|id| async move {
            let result = client.album_by_id(&id).await;
            (id, result)
        })
        .buffer_unordered(5)
        .collect::<Vec<_>>()
        .await;

    let mut contexts = HashMap::new();
    for (id, result) in results {
        match result {
            Ok(album) => {
                contexts.insert(id, album);
            }
            Err(error) => tracing::warn!("album context {id} failed: {error}"),
        }
    }
    contexts
}

struct TrackOutcome {
    quality: Option<Quality>,
    downloaded: bool,
    skipped: bool,
    failure: Option<Failure>,
}

impl TrackOutcome {
    fn skipped(quality: Quality) -> Self {
        Self {
            quality: Some(quality),
            downloaded: false,
            skipped: true,
            failure: None,
        }
    }

    fn downloaded(quality: Quality) -> Self {
        Self {
            quality: Some(quality),
            downloaded: true,
            skipped: false,
            failure: None,
        }
    }

    fn failed(failure: Failure) -> Self {
        Self {
            quality: None,
            downloaded: false,
            skipped: false,
            failure: Some(failure),
        }
    }
}

struct Tracker {
    sender: UnboundedSender<DownloadEvent>,
    total: u32,
    finished: u32,
    in_flight: HashMap<u32, f32>,
    current_track: Option<String>,
    last_emit: Instant,
    min_quality: Option<Quality>,
    downloaded: u32,
    skipped: u32,
    failed: u32,
    first_failure: Option<Failure>,
}

impl Tracker {
    fn new(sender: UnboundedSender<DownloadEvent>, total: u32) -> Self {
        Self {
            sender,
            total,
            finished: 0,
            in_flight: HashMap::new(),
            current_track: None,
            last_emit: Instant::now()
                .checked_sub(PROGRESS_INTERVAL)
                .unwrap_or_else(Instant::now),
            min_quality: None,
            downloaded: 0,
            skipped: 0,
            failed: 0,
            first_failure: None,
        }
    }

    fn start(&mut self, index: u32, title: String) {
        self.in_flight.insert(index, 0.0);
        self.current_track = Some(title);
        self.emit(false);
    }

    fn set_fraction(&mut self, index: u32, fraction: f32) {
        self.in_flight.insert(index, fraction.clamp(0.0, 1.0));
        self.emit(false);
    }

    fn complete(&mut self, index: u32, outcome: &TrackOutcome) {
        self.in_flight.remove(&index);
        self.finished += 1;
        if outcome.skipped {
            self.skipped += 1;
        } else if let Some(failure) = &outcome.failure {
            self.failed += 1;
            if self.first_failure.is_none() {
                self.first_failure = Some(failure.clone());
            }
        } else if outcome.downloaded {
            self.downloaded += 1;
        }
        if let Some(quality) = outcome.quality {
            self.min_quality = Some(
                self.min_quality
                    .map_or(quality, |current| current.min(quality)),
            );
        }
        self.emit(true);
    }

    fn overall(&self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        let active: f32 = self.in_flight.values().copied().sum();
        ((self.finished as f32 + active) / self.total as f32).clamp(0.0, 1.0)
    }

    fn emit(&mut self, force: bool) {
        let now = Instant::now();
        if !force && now.duration_since(self.last_emit) < PROGRESS_INTERVAL {
            return;
        }
        self.last_emit = now;
        let _ = self.sender.unbounded_send(DownloadEvent::Progress {
            progress: self.overall(),
            done_tracks: self.finished,
            total_tracks: self.total,
            current_track: self.current_track.clone(),
            actual_quality: self.min_quality,
        });
    }
}

async fn download_track_with_retry(
    client: &TidalClient,
    settings: &Settings,
    job: &TrackJob,
    cancel: &CancellationToken,
    tracker: &Arc<StdMutex<Tracker>>,
    covers: &Arc<StdMutex<HashMap<String, Vec<u8>>>>,
    saved_covers: &Arc<tokio::sync::Mutex<HashSet<PathBuf>>>,
) -> TrackOutcome {
    let mut attempt = 0u32;
    loop {
        if cancel.is_cancelled() {
            return TrackOutcome::failed(Failure::Cancelled);
        }
        match download_track_attempt(client, settings, job, cancel, tracker, covers, saved_covers)
            .await
        {
            Ok(outcome) => return outcome,
            Err(error) => {
                if cancel.is_cancelled() || error.is_cancelled() {
                    return TrackOutcome::failed(Failure::Cancelled);
                }
                attempt += 1;
                tracing::warn!("track {} attempt {attempt} failed: {error}", job.track.id);
                if is_retryable(&error) && attempt < MAX_ATTEMPTS {
                    let delay = Duration::from_secs(2 * u64::from(attempt));
                    tokio::select! {
                        _ = cancel.cancelled() => return TrackOutcome::failed(Failure::Cancelled),
                        _ = tokio::time::sleep(delay) => {}
                    }
                    continue;
                }
                return TrackOutcome::failed(error.failure());
            }
        }
    }
}

fn is_retryable(error: &AppError) -> bool {
    match error {
        AppError::Network(_) => true,
        AppError::Api { status, .. } => *status == 429 || *status >= 500,
        _ => false,
    }
}

async fn download_track_attempt(
    client: &TidalClient,
    settings: &Settings,
    job: &TrackJob,
    cancel: &CancellationToken,
    tracker: &Arc<StdMutex<Tracker>>,
    covers: &Arc<StdMutex<HashMap<String, Vec<u8>>>>,
    saved_covers: &Arc<tokio::sync::Mutex<HashSet<PathBuf>>>,
) -> Result<TrackOutcome, AppError> {
    ensure_not_cancelled(cancel)?;
    let track = &job.track;
    let album = &job.album;

    if track.allow_streaming == Some(false) {
        return Err(AppError::Api {
            status: 403,
            message: format!("track {} is not streamable", track.id),
        });
    }

    let available = track.audio_quality.as_deref().and_then(Quality::from_api);
    let predicted_quality = match available {
        Some(quality) => quality.min(job.quality),
        None => job.quality,
    };
    let predicted_ext = if predicted_quality.is_lossless() {
        "flac"
    } else {
        "m4a"
    };
    let alt_predicted_ext = if predicted_ext == "flac" {
        "m4a"
    } else {
        "flac"
    };

    let directory = album_dir(&settings.download_dir, album);
    let stem = track_stem(album, track);
    let predicted_path = with_extension(&directory.join(&stem), predicted_ext);
    let alt_predicted_path = with_extension(&directory.join(&stem), alt_predicted_ext);
    if predicted_path.exists() || alt_predicted_path.exists() {
        return Ok(TrackOutcome::skipped(predicted_quality));
    }

    let requested_api = job.quality.request_quality(track);
    let stream = client
        .get_track_stream(track.id.as_str(), requested_api)
        .await?;
    ensure_not_cancelled(cancel)?;
    if stream.is_atmos() {
        return Err(AppError::Other(
            "Dolby Atmos stream is not supported".into(),
        ));
    }

    let actual_quality = stream.actual_quality().unwrap_or(predicted_quality);
    let manifest = parse_track_manifest(&stream.manifest_mime_type, &stream.manifest)?;
    let codecs = manifest.codecs.to_lowercase();
    let is_flac = codecs.starts_with("flac");
    let is_mp4 = codecs.starts_with("mp4") || codecs == "aac";
    let (final_ext, needs_extract) = if is_flac {
        ("flac", stream.manifest_mime_type == "application/dash+xml")
    } else if is_mp4 {
        ("m4a", false)
    } else {
        return Err(AppError::Other(format!(
            "unsupported audio codec: {}",
            manifest.codecs
        )));
    };

    let final_path = with_extension(&directory.join(&stem), final_ext);
    let alt_final = with_extension(
        &directory.join(&stem),
        if final_ext == "flac" { "m4a" } else { "flac" },
    );
    if final_path.exists() || alt_final.exists() {
        return Ok(TrackOutcome::skipped(actual_quality));
    }

    let temp_path = with_extension(&directory.join(&stem), &format!("{final_ext}.part"));
    if let Some(parent) = temp_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let http = client.http_client();
    let index = job.index;
    let download_result = download_urls(http, &manifest.urls, &temp_path, cancel, |fraction| {
        let mut tracker = tracker.lock().unwrap_or_else(|error| error.into_inner());
        tracker.set_fraction(index, fraction);
    })
    .await;
    if let Err(error) = download_result {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err(error);
    }

    if needs_extract {
        let extract_result = ffmpeg::extract_flac(&temp_path, &final_path).await;
        let _ = tokio::fs::remove_file(&temp_path).await;
        extract_result?;
    } else {
        place_file(&temp_path, &final_path).await?;
    }

    // Optional cover + lyrics (best-effort after the audio is already on disk).
    let cover_id = album
        .cover
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .or_else(|| {
            track
                .album
                .cover
                .as_deref()
                .filter(|id| !id.trim().is_empty())
        });
    let cover_bytes = match cover_id {
        Some(id) => fetch_cover(client, id, covers).await,
        None => None,
    };

    if settings.save_cover
        && let Some(bytes) = &cover_bytes
        && let Err(error) = save_cover_file(&directory, bytes, saved_covers).await
    {
        tracing::warn!("cover save failed for {}: {error}", track.id);
    }

    let lyrics_text = if settings.embed_lyrics {
        match client.lyrics(track.id.as_str()).await {
            Ok(lyrics) => {
                let timed = lyrics.subtitles.trim();
                let plain = lyrics.lyrics.trim();
                let text = if !timed.is_empty() { timed } else { plain };
                if text.is_empty() {
                    None
                } else {
                    let lrc = lrc_path(&final_path);
                    if let Err(error) = tokio::fs::write(&lrc, text.as_bytes()).await {
                        tracing::warn!("lrc write failed for {}: {error}", track.id);
                    }
                    Some(text.to_owned())
                }
            }
            Err(error) => {
                tracing::warn!("lyrics fetch failed for {}: {error}", track.id);
                None
            }
        }
    } else {
        None
    };

    let meta_path = final_path.clone();
    let meta_track = track.clone();
    let meta_album = album.clone();
    let meta_lyrics = lyrics_text;
    let meta_cover = cover_bytes;
    let metadata_result = tokio::task::spawn_blocking(move || {
        embed_track_metadata(
            &meta_path,
            &TrackMetadata {
                track: &meta_track,
                album: &meta_album,
                lyrics: meta_lyrics.as_deref(),
                cover_data: meta_cover.as_deref(),
            },
        )
    })
    .await;
    match metadata_result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!("metadata for track {} failed: {error}", track.id),
        Err(error) => tracing::warn!("metadata task for track {} failed: {error}", track.id),
    }

    Ok(TrackOutcome::downloaded(actual_quality))
}

async fn place_file(temp_path: &Path, final_path: &Path) -> Result<(), AppError> {
    if final_path.exists() {
        let _ = tokio::fs::remove_file(final_path).await;
    }
    tokio::fs::rename(temp_path, final_path)
        .await
        .map_err(AppError::Io)
}

async fn download_urls<F: FnMut(f32)>(
    client: &reqwest::Client,
    urls: &[String],
    dest: &Path,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> Result<(), AppError> {
    if urls.is_empty() {
        return Err(AppError::Other("stream has no urls".into()));
    }
    let mut file = tokio::fs::File::create(dest).await?;
    let total_units = urls.len() as f32;

    for (index, url) in urls.iter().enumerate() {
        ensure_not_cancelled(cancel)?;
        let response = tokio::select! {
            _ = cancel.cancelled() => return Err(AppError::Cancelled),
            response = client.get(url).send() => response?,
        };
        let status = response.status();
        if !status.is_success() {
            return Err(AppError::Network(format!(
                "audio segment download failed ({status})"
            )));
        }
        let content_length = response.content_length();
        let mut downloaded: u64 = 0;
        let mut body = response.bytes_stream();
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return Err(AppError::Cancelled),
                chunk = body.next() => {
                    match chunk {
                        Some(Ok(bytes)) => {
                            file.write_all(&bytes).await?;
                            downloaded += bytes.len() as u64;
                            let partial = match content_length {
                                Some(len) if len > 0 => (downloaded as f32 / len as f32).min(1.0),
                                _ => 0.0,
                            };
                            on_progress(((index as f32) + partial) / total_units);
                        }
                        Some(Err(error)) => return Err(AppError::Network(error.to_string())),
                        None => break,
                    }
                }
            }
        }
        on_progress(((index + 1) as f32) / total_units);
    }

    file.flush().await?;
    file.sync_all().await?;
    Ok(())
}

async fn fetch_cover(
    client: &TidalClient,
    cover_id: &str,
    covers: &Arc<StdMutex<HashMap<String, Vec<u8>>>>,
) -> Option<Vec<u8>> {
    if let Some(cached) = covers
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(cover_id)
        .cloned()
    {
        return Some(cached);
    }
    let url = cover_url(cover_id, 1280)?;
    match client.fetch_image(&url).await {
        Ok(bytes) if !bytes.is_empty() => {
            covers
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .insert(cover_id.to_owned(), bytes.clone());
            Some(bytes)
        }
        Ok(_) => None,
        Err(error) => {
            tracing::warn!("cover {cover_id} fetch failed: {error}");
            None
        }
    }
}

async fn save_cover_file(
    directory: &Path,
    bytes: &[u8],
    saved_covers: &Arc<tokio::sync::Mutex<HashSet<PathBuf>>>,
) -> Result<(), AppError> {
    let target = cover_path(directory);
    let mut saved = saved_covers.lock().await;
    if saved.contains(&target) {
        return Ok(());
    }
    if !target.exists() {
        let temp = cover_path(directory).with_file_name("cover.jpg.part");
        tokio::fs::write(&temp, bytes).await?;
        if target.exists() {
            let _ = tokio::fs::remove_file(&target).await;
        }
        tokio::fs::rename(&temp, &target).await?;
    }
    saved.insert(target);
    Ok(())
}

fn ensure_not_cancelled(cancel: &CancellationToken) -> Result<(), AppError> {
    if cancel.is_cancelled() {
        Err(AppError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retryable_covers_network_rate_limit_and_server_errors() {
        assert!(is_retryable(&AppError::Network("x".into())));
        assert!(is_retryable(&AppError::Api {
            status: 429,
            message: String::new()
        }));
        assert!(is_retryable(&AppError::Api {
            status: 502,
            message: String::new()
        }));
        assert!(!is_retryable(&AppError::Api {
            status: 403,
            message: String::new()
        }));
        assert!(!is_retryable(&AppError::InvalidInput("x".into())));
    }

    #[test]
    fn tracker_reports_monotonic_progress_and_min_quality() {
        let (sender, mut receiver) = unbounded();
        let mut tracker = Tracker::new(sender, 2);
        tracker.start(0, "One".into());
        tracker.set_fraction(0, 0.5);
        tracker.complete(0, &TrackOutcome::downloaded(Quality::Max));
        tracker.start(1, "Two".into());
        tracker.complete(1, &TrackOutcome::skipped(Quality::High));

        let mut last_progress = 0.0f32;
        let mut saw_complete = false;
        while let Ok(event) = receiver.try_recv() {
            if let DownloadEvent::Progress {
                progress,
                done_tracks,
                actual_quality,
                ..
            } = event
            {
                assert!(progress >= last_progress);
                last_progress = progress;
                if done_tracks == 2 {
                    saw_complete = true;
                    assert_eq!(actual_quality, Some(Quality::High));
                }
            }
        }
        assert!(saw_complete);
        assert_eq!(last_progress, 1.0);
        let state = tracker;
        assert_eq!(state.downloaded, 1);
        assert_eq!(state.skipped, 1);
        assert_eq!(state.failed, 0);
        assert_eq!(state.min_quality, Some(Quality::High));
    }

    #[test]
    fn tracker_records_first_failure() {
        let (sender, _receiver) = unbounded();
        let mut tracker = Tracker::new(sender, 1);
        tracker.complete(0, &TrackOutcome::failed(Failure::RateLimited));
        assert_eq!(tracker.failed, 1);
        assert_eq!(tracker.first_failure, Some(Failure::RateLimited));
    }
}
