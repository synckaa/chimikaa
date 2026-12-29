use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::domain::{AuthData, HistoryEntry, QueueItem, Settings};
use crate::error::AppError;

/// Filesystem locations owned by Chimikaa. No environment configuration is required.
#[derive(Debug, Clone)]
pub struct Storage {
    config_dir: PathBuf,
}

impl Storage {
    pub fn discover() -> Self {
        let config_dir = directories::BaseDirs::new()
            .map(|dirs| dirs.config_dir().join("Chimikaa"))
            .unwrap_or_else(|| PathBuf::from(".chimikaa"));
        Self { config_dir }
    }

    pub fn with_config_dir(config_dir: impl Into<PathBuf>) -> Self {
        Self {
            config_dir: config_dir.into(),
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    fn path(&self, name: &str) -> PathBuf {
        self.config_dir.join(name)
    }

    pub fn load_settings(&self) -> Settings {
        self.read_json("settings.json").unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), AppError> {
        self.write_json("settings.json", settings, false)
    }

    pub fn load_auth(&self) -> Option<AuthData> {
        let auth: AuthData = self.read_json("auth.json").ok()?;
        auth.is_complete().then_some(auth)
    }

    pub fn save_auth(&self, auth: &AuthData) -> Result<(), AppError> {
        self.write_json("auth.json", auth, true)
    }

    pub fn clear_auth(&self) -> Result<(), AppError> {
        let path = self.path("auth.json");
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn load_history(&self) -> Vec<HistoryEntry> {
        self.read_json("history.json").unwrap_or_default()
    }

    pub fn save_history(&self, history: &[HistoryEntry]) -> Result<(), AppError> {
        self.write_json("history.json", &history, false)
    }

    pub fn load_queue(&self) -> Vec<QueueItem> {
        self.read_json("queue.json").unwrap_or_default()
    }

    pub fn save_queue(&self, queue: &[QueueItem]) -> Result<(), AppError> {
        self.write_json("queue.json", &queue, false)
    }

    fn read_json<T: DeserializeOwned>(&self, name: &str) -> Result<T, AppError> {
        let path = self.path(name);
        let bytes = fs::read(&path)?;
        serde_json::from_slice(&bytes)
            .map_err(|error| AppError::Other(format!("invalid {}: {error}", path.display())))
    }

    fn write_json<T: Serialize>(
        &self,
        name: &str,
        value: &T,
        private: bool,
    ) -> Result<(), AppError> {
        #[cfg(not(unix))]
        let _ = private;
        fs::create_dir_all(&self.config_dir)?;
        let path = self.path(name);
        let temp_path = self.path(&format!("{name}.tmp"));
        let payload = serde_json::to_vec_pretty(value)
            .map_err(|error| AppError::Other(format!("serialize {name}: {error}")))?;

        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&temp_path)?;
        file.write_all(&payload)?;
        file.sync_all()?;
        drop(file);

        #[cfg(unix)]
        if private {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp_path, fs::Permissions::from_mode(0o600))?;
        }

        fs::rename(&temp_path, &path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Quality;

    #[test]
    fn round_trips_settings_and_auth() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::with_config_dir(dir.path());

        let settings = Settings {
            default_quality: Quality::High,
            save_cover: true,
            ..Settings::default()
        };
        storage.save_settings(&settings).unwrap();
        let loaded = storage.load_settings();
        assert_eq!(loaded.default_quality, Quality::High);
        assert!(loaded.save_cover);

        let auth = AuthData {
            token: "token".into(),
            refresh_token: "refresh".into(),
            expires_at: 123,
            user_id: "42".into(),
            country_code: "ID".into(),
            ..AuthData::default()
        };
        storage.save_auth(&auth).unwrap();
        assert_eq!(storage.load_auth().unwrap(), auth);
        storage.clear_auth().unwrap();
        assert!(storage.load_auth().is_none());
    }

    #[test]
    fn corrupted_files_fall_back_or_error() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::with_config_dir(dir.path());
        fs::write(dir.path().join("settings.json"), b"not json").unwrap();
        assert_eq!(storage.load_settings().default_quality, Quality::Max);
        fs::write(dir.path().join("queue.json"), b"not json").unwrap();
        assert!(storage.load_queue().is_empty());
        fs::write(dir.path().join("auth.json"), b"not json").unwrap();
        assert!(storage.load_auth().is_none());
    }
}
