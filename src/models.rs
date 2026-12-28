use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Page<T> {
    #[serde(default)]
    pub items: Vec<T>,
    #[serde(default)]
    pub cursor: String,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesSummary {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub episode_count: i32,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub category: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Series {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub episode_count: i32,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub heat: i64,
    #[serde(default)]
    pub play_count: i64,
    #[serde(default)]
    pub follow_count: i64,
    #[serde(default)]
    pub digg_count: i64,
    #[serde(default)]
    pub right_text: String,
    #[serde(default)]
    pub subtitles: Vec<String>,
    #[serde(default)]
    pub is_multi_season: bool,
    #[serde(default)]
    pub season_index: i32,
    #[serde(default)]
    pub related_album_id: String,
}

impl Series {
    pub fn to_summary(&self) -> SeriesSummary {
        SeriesSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            cover_url: self.cover_url.clone(),
            episode_count: self.episode_count,
            author: self.author.clone(),
            category: self.category.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Episode {
    pub id: String,
    #[serde(default)]
    pub series_id: String,
    #[serde(default)]
    pub number: i32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub playable: bool,
    #[serde(default)]
    pub vertical: bool,
    #[serde(default)]
    pub is_new: bool,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub comment_count: i64,
    #[serde(default)]
    pub digg_count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DanmakuPage {
    #[serde(default)]
    pub items: Vec<Danmaku>,
    #[serde(default)]
    pub start_ms: i64,
    #[serde(default)]
    pub end_ms: i64,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub cursor: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Danmaku {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub offset_ms: i64,
    #[serde(default)]
    pub likes: i64,
    #[serde(default)]
    pub plus_ones: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HotSearch {
    #[serde(default)]
    pub guesses: Vec<HotItem>,
    #[serde(default)]
    pub boards: Vec<HotBoard>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HotBoard {
    pub name: String,
    #[serde(default)]
    pub items: Vec<HotItem>,
    #[serde(default)]
    pub topics: Vec<HotTopic>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HotItem {
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub series_id: String,
    pub title: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub episode_count: i32,
    #[serde(default)]
    pub search_score: String,
    #[serde(default)]
    pub heat: String,
    #[serde(default)]
    pub tag: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HotTopic {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub heat: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RankBoard {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RankContent {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub boards: Vec<RankBoard>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RankItem {
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub rank: i32,
    #[serde(default)]
    pub series_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub actor: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub score: String,
    #[serde(default)]
    pub episode_count: i32,
    #[serde(default)]
    pub promoted: bool,
    #[serde(default)]
    pub intro: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShortRanking {
    #[serde(default)]
    pub contents: Vec<RankContent>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub board: String,
    #[serde(default)]
    pub items: Vec<RankItem>,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub cursor: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Recommend {
    #[serde(default)]
    pub items: Vec<SeriesSummary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Playback {
    pub episode_id: String,
    #[serde(default)]
    pub video_id: String,
    #[serde(default)]
    pub duration_seconds: i32,
    #[serde(default)]
    pub protected: bool,
    #[serde(default)]
    pub streams: Vec<Stream>,
    #[serde(default)]
    pub audio_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContentKey {
    pub key: String,
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stream {
    #[serde(default)]
    pub definition: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub width: i32,
    #[serde(default)]
    pub height: i32,
    #[serde(default)]
    pub bitrate: i64,
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub backup_url: String,
    #[serde(default)]
    pub hls: bool,
    #[serde(default)]
    pub dash: bool,
    #[serde(default)]
    pub protected: bool,
    #[serde(default)]
    pub encryption: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybackResult {
    pub playback: Playback,
    #[serde(default)]
    pub content_key: Option<ContentKey>,
}

impl Playback {
    /// 按分辨率与码率选择最优清晰度流，支持指定标签（如 "1080p", "720p"）
    pub fn pick_stream(&self, preferred: Option<&str>) -> Option<&Stream> {
        let mut usable: Vec<&Stream> = self
            .streams
            .iter()
            .filter(|s| !s.url.trim().is_empty())
            .collect();
        if usable.is_empty() {
            return None;
        }
        if let Some(pref) = preferred {
            if let Some(found) = usable.iter().find(|s| {
                s.definition.eq_ignore_ascii_case(pref) || s.quality.eq_ignore_ascii_case(pref)
            }) {
                return Some(*found);
            }
        }
        usable.sort_by_key(|s| (s.height, s.bitrate));
        usable.last().copied()
    }
}

pub fn format_count(n: i64) -> String {
    if n >= 100_000_000 {
        format!("{:.1}亿", n as f64 / 100_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1}万", n as f64 / 10_000.0)
    } else if n > 0 {
        n.to_string()
    } else {
        String::new()
    }
}

pub fn format_ms(ms: i64) -> String {
    let total_sec = (ms / 1000).max(0);
    let mins = total_sec / 60;
    let secs = total_sec % 60;
    format!("{:02}:{:02}", mins, secs)
}
