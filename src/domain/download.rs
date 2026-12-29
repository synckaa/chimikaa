use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Failure;

use super::{BrowseItem, Quality, ResourceKind, ResourceRef};

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub resource: ResourceRef,
    pub title: String,
    pub subtitle: String,
    pub cover_url: Option<String>,
}

impl DownloadRequest {
    pub fn from_browse(item: &BrowseItem) -> Self {
        Self {
            resource: item.resource_ref(),
            title: item.title().to_owned(),
            subtitle: item.subtitle(),
            cover_url: item.cover_url(640),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DownloadStatus {
    #[default]
    Queued,
    Downloading {
        progress: f32,
    },
    Done,
    Failed,
}

impl DownloadStatus {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Queued | Self::Downloading { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub key: String,
    pub kind: ResourceKind,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub cover_url: Option<String>,
    pub quality: Quality,
    #[serde(default)]
    pub status: DownloadStatus,
    #[serde(default)]
    pub done_tracks: u32,
    #[serde(default)]
    pub total_tracks: u32,
    #[serde(default)]
    pub current_track: Option<String>,
    #[serde(default)]
    pub actual_quality: Option<Quality>,
    #[serde(default)]
    pub failure: Option<Failure>,
    #[serde(default)]
    pub failed_tracks: u32,
    #[serde(default)]
    pub path: Option<PathBuf>,
    pub enqueued_at: i64,
}

impl QueueItem {
    pub fn from_browse(item: &BrowseItem, quality: Quality, now: i64) -> Self {
        Self::from_request(&DownloadRequest::from_browse(item), quality, now)
    }

    pub fn from_request(request: &DownloadRequest, quality: Quality, now: i64) -> Self {
        Self {
            key: request.resource.key(),
            kind: request.resource.kind,
            id: request.resource.id.clone(),
            title: request.title.clone(),
            subtitle: request.subtitle.clone(),
            cover_url: request.cover_url.clone(),
            quality,
            status: DownloadStatus::Queued,
            done_tracks: 0,
            total_tracks: 0,
            current_track: None,
            actual_quality: None,
            failure: None,
            failed_tracks: 0,
            path: None,
            enqueued_at: now,
        }
    }

    pub fn resource_ref(&self) -> super::ResourceRef {
        super::ResourceRef::new(self.kind, self.id.clone())
    }

    pub fn is_active(&self) -> bool {
        self.status.is_active()
    }

    pub fn set_progress(&mut self, progress: f32, done: u32, total: u32, current: Option<String>) {
        self.status = DownloadStatus::Downloading {
            progress: progress.clamp(0.0, 1.0),
        };
        self.done_tracks = done;
        self.total_tracks = total;
        self.current_track = current;
    }

    pub fn history_entry(&self, now: i64) -> HistoryEntry {
        HistoryEntry {
            key: self.key.clone(),
            kind: self.kind,
            id: self.id.clone(),
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            cover_url: self.cover_url.clone(),
            quality: self.actual_quality.or(Some(self.quality)),
            completed_at: now,
            path: self.path.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HistoryEntry {
    pub key: String,
    pub kind: ResourceKind,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub cover_url: Option<String>,
    pub quality: Option<Quality>,
    pub completed_at: i64,
    pub path: Option<PathBuf>,
}
