use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArtistRef {
    pub name: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub artists: Vec<ArtistRef>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub album_id: Option<String>,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub duration_text: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub is_explicit: bool,
    #[serde(default)]
    pub is_video: bool,
    #[serde(default = "default_track_source")]
    pub source: String, // "youtube" | "local"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate_kbps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

fn default_track_source() -> String {
    "youtube".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub video_id: Option<String>,
    pub browse_id: Option<String>,
    pub browse_type: String, // "track" | "album" | "artist" | "playlist" | "other"
    pub is_video: bool,
    pub is_explicit: bool,
    pub duration_ms: u64,
    pub duration_text: Option<String>,
    pub artist_id: Option<String>,
    pub album_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub layout: String, // "cards" | "list" | "video" | "speedDial"
    pub items: Vec<ShelfItem>,
    pub more_browse_id: Option<String>,
    pub more_params: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MoodCategory {
    pub title: String,
    pub browse_id: String,
    pub params: Option<String>,
    pub color_hex: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MoodSection {
    pub title: String,
    pub items: Vec<MoodCategory>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCapabilities {
    pub innertube: bool,
    pub piped_fallback: bool,
    pub local_audio: bool,
    pub apk_hub: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
    pub app: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub platform: String, // "desktop" | "android" (contract §4.3)
    pub os: String,       // "windows" | "android" | "linux" | "macos"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lan_ip: Option<String>,
    pub apk_available: bool,
    pub capabilities: HealthCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeResponse {
    pub shelves: Vec<Shelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreResponse {
    pub editorial: Option<Shelf>,
    pub shelves: Vec<Shelf>,
    pub moods: Vec<MoodCategory>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartCountry {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartsResponse {
    pub country: String,
    pub countries: Vec<ChartCountry>,
    pub shelves: Vec<Shelf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoodsResponse {
    pub sections: Vec<MoodSection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFilter {
    All,
    Songs,
    Videos,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
    pub fn from_str_opt(s: Option<&str>) -> Self {
        match s.map(|v| v.to_ascii_lowercase()).as_deref() {
            Some("songs") | Some("song") => Self::Songs,
            Some("videos") | Some("video") => Self::Videos,
            Some("albums") | Some("album") => Self::Albums,
            Some("artists") | Some("artist") => Self::Artists,
            Some("playlists") | Some("playlist") => Self::Playlists,
            _ => Self::All,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Songs => "songs",
            Self::Videos => "videos",
            Self::Albums => "albums",
            Self::Artists => "artists",
            Self::Playlists => "playlists",
        }
    }

    pub fn innertube_params(&self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Songs => Some("EgWKAQIIAWoKEAkQChAFEAMQBA=="),
            Self::Videos => Some("EgWKAQIQAWoKEAkQChAFEAMQBA=="),
            Self::Albums => Some("EgWKAQIYAWoKEAkQChAFEAMQBA=="),
            Self::Artists => Some("EgWKAQIgAWoKEAkQChAFEAMQBA=="),
            Self::Playlists => Some("EgWKAQIoAWoKEAkQChAFEAMQBA=="),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub filter: String,
    pub top_result: Option<ShelfItem>,
    pub tracks: Vec<Track>,
    pub albums: Vec<ShelfItem>,
    pub artists: Vec<ShelfItem>,
    pub playlists: Vec<ShelfItem>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSuggestionsResponse {
    pub query: String,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseResponse {
    pub browse_id: String,
    #[serde(rename = "type")]
    pub browse_type: String, // "album" | "artist" | "playlist" | "mood" | "other"
    pub title: String,
    pub subtitle: String,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub subscriber_count: Option<String>,
    pub monthly_listeners: Option<String>,
    pub tracks: Vec<Track>,
    pub shelves: Vec<Shelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub url: String,
    pub mime_type: String,
    pub bitrate_kbps: u32,
    pub content_length: Option<u64>,
    pub loudness_db: Option<f64>,
    pub source_tier: String, // "android_vr" | "ios" | "android_music" | "web_remix" | "piped" | "invidious"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackResolveResponse {
    pub track: Track,
    pub stream: StreamInfo,
    pub radio: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub end_time_ms: Option<u64>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<LyricWord>>,
    pub alignment: String, // "start" | "end"
    pub is_gap: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResponse {
    pub found: bool,
    pub synced: bool,
    pub instrumental: bool,
    pub provider: Option<String>, // "lrclib" | "youtube" | "embedded" | null
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTranslateRequest {
    pub lines: Vec<String>,
    pub target_lang: String,
    #[serde(default)]
    pub source_lang: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTranslateResponse {
    pub translated_lines: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LikesResponse {
    pub tracks: Vec<Track>,
    pub liked_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub track_count: usize,
    pub total_duration_ms: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTrackEntry {
    pub entry_id: String,
    pub position: usize,
    pub added_at: String,
    pub track: Track,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub track_count: usize,
    pub total_duration_ms: u64,
    pub created_at: String,
    pub updated_at: String,
    pub tracks: Vec<PlaylistTrackEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistExportJson {
    pub format: String, // "aether-playlist-v1"
    pub exported_at: String,
    pub name: String,
    pub description: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistImportResult {
    pub playlist: PlaylistDetail,
    pub imported_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub played_at: String,
    pub played_ms: u64,
    pub track: Track,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayTrackStat {
    pub track: Track,
    pub play_count: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayArtistStat {
    pub artist: String,
    pub artist_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub play_count: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayMonthStat {
    pub month: String,
    pub plays: u64,
    pub listening_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayResponse {
    pub period: String,
    pub total_plays: u64,
    pub total_listening_ms: u64,
    pub total_minutes: u64,
    pub unique_tracks: u64,
    pub unique_artists: u64,
    pub streak_days: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_hour: Option<u32>,
    pub top_tracks: Vec<ReplayTrackStat>,
    pub top_artists: Vec<ReplayArtistStat>,
    pub recent_months: Vec<ReplayMonthStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalTrackRecord {
    pub id: String,
    pub file_name: String,
    pub file_size_bytes: u64,
    pub mime_type: String,
    pub format: String, // "MP3" | "FLAC" | "WAV" | "OGG" | "M4A" | "OPUS"
    pub sample_rate: Option<u32>,
    pub channels: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    pub has_art: bool,
    pub added_at: String,
    pub track: Track,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub accent: String,
    pub language: String,
    pub eq_enabled: bool,
    pub eq_mode: String,
    pub eq_preset: String,
    pub eq_bands: Vec<f32>,
    pub eq_tone_x: i32,
    pub eq_tone_y: i32,
    pub eq_focused: bool,
    pub eq_balance: f32,
    pub eq_preamp_db: f32,
    pub eq_limiter_enabled: bool,
    pub crossfade_seconds: i32,
    pub playback_speed: f32,
    pub audio_quality: String,
    pub liquid_glass: bool,
    pub reduce_motion: bool,
    pub lyrics_translation_lang: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate_api_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate_api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate_api_model: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            accent: "celadon".to_string(),
            language: "th".to_string(),
            eq_enabled: false,
            eq_mode: "manual".to_string(),
            eq_preset: "flat".to_string(),
            eq_bands: vec![0.0; 10],
            eq_tone_x: 0,
            eq_tone_y: 0,
            eq_focused: false,
            eq_balance: 0.0,
            eq_preamp_db: 0.0,
            eq_limiter_enabled: true,
            crossfade_seconds: 0,
            playback_speed: 1.0,
            audio_quality: "auto".to_string(),
            liquid_glass: true,
            reduce_motion: false,
            lyrics_translation_lang: "th".to_string(),
            translate_api_url: None,
            translate_api_key: None,
            translate_api_model: None,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsPatch {
    pub theme: Option<String>,
    pub accent: Option<String>,
    pub language: Option<String>,
    pub eq_enabled: Option<bool>,
    pub eq_mode: Option<String>,
    pub eq_preset: Option<String>,
    pub eq_bands: Option<Vec<f32>>,
    pub eq_tone_x: Option<i32>,
    pub eq_tone_y: Option<i32>,
    pub eq_focused: Option<bool>,
    pub eq_balance: Option<f32>,
    pub eq_preamp_db: Option<f32>,
    pub eq_limiter_enabled: Option<bool>,
    pub crossfade_seconds: Option<i32>,
    pub playback_speed: Option<f32>,
    pub audio_quality: Option<String>,
    pub liquid_glass: Option<bool>,
    pub reduce_motion: Option<bool>,
    pub lyrics_translation_lang: Option<String>,
    pub translate_api_url: Option<String>,
    pub translate_api_key: Option<String>,
    pub translate_api_model: Option<String>,
}

impl AppSettings {
    pub fn apply_patch(&mut self, patch: AppSettingsPatch) {
        if let Some(theme) = patch.theme {
            if matches!(theme.as_str(), "dark" | "light" | "system") {
                self.theme = theme;
            }
        }
        if let Some(accent) = patch.accent {
            if matches!(
                accent.as_str(),
                "celadon"
                    | "crimson"
                    | "amber"
                    | "emerald"
                    | "cyan"
                    | "azure"
                    | "indigo"
                    | "violet"
                    | "rose"
                    | "monochrome"
            ) {
                self.accent = accent;
            }
        }
        if let Some(lang) = patch.language {
            if matches!(lang.as_str(), "th" | "en") {
                self.language = lang;
            }
        }
        if let Some(v) = patch.eq_enabled {
            self.eq_enabled = v;
        }
        if let Some(mode) = patch.eq_mode {
            if matches!(mode.as_str(), "manual" | "tone") {
                self.eq_mode = mode;
            }
        }
        if let Some(preset) = patch.eq_preset {
            let trimmed = preset.trim();
            if !trimmed.is_empty() && trimmed.len() <= 48 {
                self.eq_preset = trimmed.to_string();
            }
        }
        if let Some(bands) = patch.eq_bands {
            if bands.len() == 10 {
                self.eq_bands = bands
                    .into_iter()
                    .map(|g| {
                        if g.is_finite() {
                            g.clamp(-12.0, 12.0)
                        } else {
                            0.0
                        }
                    })
                    .collect();
            }
        }
        if let Some(x) = patch.eq_tone_x {
            self.eq_tone_x = x.clamp(-5, 5);
        }
        if let Some(y) = patch.eq_tone_y {
            self.eq_tone_y = y.clamp(-5, 5);
        }
        if let Some(f) = patch.eq_focused {
            self.eq_focused = f;
        }
        if let Some(b) = patch.eq_balance {
            if b.is_finite() {
                self.eq_balance = b.clamp(-1.0, 1.0);
            }
        }
        if let Some(p) = patch.eq_preamp_db {
            if p.is_finite() {
                self.eq_preamp_db = p.clamp(-12.0, 12.0);
            }
        }
        if let Some(l) = patch.eq_limiter_enabled {
            self.eq_limiter_enabled = l;
        }
        if let Some(cf) = patch.crossfade_seconds {
            self.crossfade_seconds = cf.clamp(0, 12);
        }
        if let Some(spd) = patch.playback_speed {
            if spd.is_finite() {
                self.playback_speed = spd.clamp(0.5, 2.0);
            }
        }
        if let Some(q) = patch.audio_quality {
            if matches!(q.as_str(), "auto" | "low" | "standard" | "high") {
                self.audio_quality = q;
            }
        }
        if let Some(lg) = patch.liquid_glass {
            self.liquid_glass = lg;
        }
        if let Some(rm) = patch.reduce_motion {
            self.reduce_motion = rm;
        }
        if let Some(tl) = patch.lyrics_translation_lang {
            let trimmed = tl.trim().to_ascii_lowercase();
            if (2..=12).contains(&trimmed.len())
                && trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                self.lyrics_translation_lang = trimmed;
            }
        }
        if let Some(url) = patch.translate_api_url {
            let t = url.trim().to_string();
            self.translate_api_url = if t.is_empty() { None } else { Some(t) };
        }
        if let Some(key) = patch.translate_api_key {
            let t = key.trim().to_string();
            self.translate_api_key = if t.is_empty() { None } else { Some(t) };
        }
        if let Some(model) = patch.translate_api_model {
            let t = model.trim().to_string();
            self.translate_api_model = if t.is_empty() { None } else { Some(t) };
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkInfoResponse {
    pub available: bool,
    pub version: String,
    pub version_code: u32,
    pub file_name: Option<String>,
    pub size_bytes: Option<u64>,
    pub sha256: Option<String>,
    pub built_at: Option<String>,
    pub modified_at: Option<String>,
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub abis: Vec<String>,
    pub download_url: String,
}
