use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::Language;

/// Error type used by services. Details are for logs; users see a [`Failure`].
#[derive(Debug, Error)]
pub enum AppError {
    #[error("network error: {0}")]
    Network(String),
    #[error("Tidal API error ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("not signed in")]
    NotLoggedIn,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ffmpeg failed: {0}")]
    Ffmpeg(String),
    #[error("metadata error: {0}")]
    Metadata(String),
    #[error("download cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    /// Classifies the error into something that can be shown locally in either language.
    pub fn failure(&self) -> Failure {
        match self {
            Self::NotLoggedIn | Self::Auth(_) => Failure::Auth,
            Self::Network(_) => Failure::Network,
            Self::Api { status: 401, .. } => Failure::Auth,
            Self::Api { status: 429, .. } => Failure::RateLimited,
            Self::Api { status: 403, .. } => Failure::RegionOrPlan,
            Self::Io(_) => Failure::Storage,
            Self::Ffmpeg(_) | Self::Metadata(_) => Failure::Processing,
            Self::InvalidInput(detail) => Failure::InvalidInput(detail.clone()),
            Self::Cancelled => Failure::Cancelled,
            Self::Api { message, .. } | Self::Other(message) => Failure::Other(message.clone()),
        }
    }
}

impl From<reqwest::Error> for AppError {
    fn from(error: reqwest::Error) -> Self {
        Self::Network(error.to_string())
    }
}

/// A failure that can be persisted with a queue item and localized when displayed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Failure {
    Network,
    Auth,
    RateLimited,
    RegionOrPlan,
    Storage,
    Processing,
    Cancelled,
    InvalidInput(String),
    Other(String),
}

impl Failure {
    pub fn message(&self, language: Language) -> String {
        match (language, self) {
            (Language::Indonesian, Self::Network) => {
                "Tidak dapat terhubung ke Tidal. Periksa koneksi internet, lalu coba lagi.".into()
            }
            (Language::English, Self::Network) => {
                "Can't reach Tidal. Check your internet connection, then try again.".into()
            }
            (Language::Indonesian, Self::Auth) => {
                "Sesi Tidal berakhir. Silakan masuk kembali, lalu coba lagi.".into()
            }
            (Language::English, Self::Auth) => {
                "Your Tidal session expired. Sign in again, then try again.".into()
            }
            (Language::Indonesian, Self::RateLimited) => {
                "Tidal sedang membatasi unduhan. Tunggu beberapa menit, lalu coba lagi.".into()
            }
            (Language::English, Self::RateLimited) => {
                "Tidal is limiting downloads. Wait a few minutes, then try again.".into()
            }
            (Language::Indonesian, Self::RegionOrPlan) => {
                "Tidak tersedia untuk akun atau wilayahmu. Periksa langganan Tidal, lalu coba lagi."
                    .into()
            }
            (Language::English, Self::RegionOrPlan) => {
                "Not available for your account or region. Check your Tidal plan, then try again."
                    .into()
            }
            (Language::Indonesian, Self::Storage) => {
                "Gagal menyimpan file. Periksa izin folder unduhan, lalu coba lagi.".into()
            }
            (Language::English, Self::Storage) => {
                "Couldn't save the file. Check your download folder permissions, then try again."
                    .into()
            }
            (Language::Indonesian, Self::Processing) => {
                "Gagal mengolah file audio. Coba unduh ulang lagu ini.".into()
            }
            (Language::English, Self::Processing) => {
                "Couldn't process the audio file. Try downloading this track again.".into()
            }
            (Language::Indonesian, Self::Cancelled) => "Unduhan dibatalkan.".into(),
            (Language::English, Self::Cancelled) => "Download cancelled.".into(),
            (Language::Indonesian, Self::InvalidInput(detail)) => {
                format!("Tautan atau masukan tidak valid. {detail}")
            }
            (Language::English, Self::InvalidInput(detail)) => {
                format!("Invalid link or input. {detail}")
            }
            (Language::Indonesian, Self::Other(_)) => {
                "Terjadi kesalahan saat mengunduh. Coba lagi.".into()
            }
            (Language::English, Self::Other(_)) => {
                "Something went wrong while downloading. Try again.".into()
            }
        }
    }
}
