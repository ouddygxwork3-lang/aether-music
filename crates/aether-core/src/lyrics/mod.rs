pub mod lrclib;
pub mod translate;

use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::error::Result;
use crate::models::{AppSettings, LyricsResponse, LyricsTranslateResponse};

#[derive(Clone)]
pub struct LyricsService {
    http: reqwest::Client,
    db: Database,
}

impl LyricsService {
    pub fn new(db: Database) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!(
                "AetherMusic/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/ouddygxwork3-lang/aether-music)"
            ))
            .timeout(std::time::Duration::from_secs(12))
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()?;
        Ok(Self { http, db })
    }

    pub async fn fetch_lyrics(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<f64>,
        video_id: Option<&str>,
    ) -> Result<LyricsResponse> {
        let cache_key = build_lyrics_cache_key(title, artist, album, duration_secs, video_id);
        if let Ok(Some(cached)) = self.db.get_cached_lyrics(&cache_key) {
            return Ok(cached);
        }

        let response =
            lrclib::fetch_from_lrclib(&self.http, title, artist, album, duration_secs).await?;

        // Cache successful hits (and instrumental confirmations) in SQLite
        if response.found || response.instrumental {
            let _ = self.db.put_cached_lyrics(&cache_key, &response);
        }

        Ok(response)
    }

    pub async fn translate_lyrics(
        &self,
        lines: &[String],
        target_lang: &str,
        source_lang: Option<&str>,
        settings: &AppSettings,
    ) -> Result<LyricsTranslateResponse> {
        translate::translate_lines(&self.http, &self.db, lines, target_lang, source_lang, settings)
            .await
    }
}

fn build_lyrics_cache_key(
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<f64>,
    video_id: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    if let Some(vid) = video_id.filter(|v| !v.trim().is_empty()) {
        hasher.update(b"vid:");
        hasher.update(vid.trim().as_bytes());
        hasher.update(b"|");
    }
    hasher.update(title.trim().to_ascii_lowercase().as_bytes());
    hasher.update(b"|");
    hasher.update(artist.trim().to_ascii_lowercase().as_bytes());
    hasher.update(b"|");
    hasher.update(album.unwrap_or("").trim().to_ascii_lowercase().as_bytes());
    if let Some(d) = duration_secs {
        if d.is_finite() && d > 0.0 {
            hasher.update(format!("|{}", d.round() as u64).as_bytes());
        }
    }
    hex::encode(hasher.finalize())
}

pub type SharedLyricsService = Arc<LyricsService>;
