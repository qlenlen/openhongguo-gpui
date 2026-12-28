use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::models::SeriesSummary;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchHistoryEntry {
    pub series_id: String,
    pub series_title: String,
    #[serde(default)]
    pub cover_url: String,
    pub episode_id: String,
    pub episode_number: i32,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalState {
    #[serde(default)]
    pub favorites: Vec<SeriesSummary>,
    #[serde(default)]
    pub history: Vec<WatchHistoryEntry>,
    #[serde(default)]
    pub preferred_player: String,
    #[serde(default)]
    pub preferred_quality: String,
}

impl LocalState {
    pub fn storage_path() -> PathBuf {
        let mut dir = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
        dir.push("openhongguo-gpui");
        let _ = fs::create_dir_all(&dir);
        dir.push("state.json");
        dir
    }

    pub fn load() -> Self {
        let path = Self::storage_path();
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::storage_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn is_favorite(&self, series_id: &str) -> bool {
        self.favorites.iter().any(|s| s.id == series_id)
    }

    pub fn toggle_favorite(&mut self, summary: SeriesSummary) -> bool {
        if let Some(pos) = self.favorites.iter().position(|s| s.id == summary.id) {
            self.favorites.remove(pos);
            self.save();
            false
        } else {
            self.favorites.insert(0, summary);
            self.save();
            true
        }
    }

    pub fn record_history(
        &mut self,
        series_id: String,
        series_title: String,
        cover_url: String,
        episode_id: String,
        episode_number: i32,
    ) {
        self.history.retain(|h| h.series_id != series_id);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.history.insert(
            0,
            WatchHistoryEntry {
                series_id,
                series_title,
                cover_url,
                episode_id,
                episode_number,
                timestamp: now,
            },
        );
        self.history.truncate(100);
        self.save();
    }
}
