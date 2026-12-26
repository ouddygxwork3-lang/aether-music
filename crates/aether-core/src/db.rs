use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{AppError, Result};
use crate::models::{
    AppSettings, AppSettingsPatch, ArtistRef, HistoryEntry, LikesResponse, LocalTrackRecord,
    LyricsResponse, PlaylistDetail, PlaylistExportJson, PlaylistImportResult, PlaylistSummary,
    PlaylistTrackEntry, ReplayArtistStat, ReplayMonthStat, ReplayResponse, ReplayTrackStat, Track,
};
use crate::security::validate_track_id;

/// Stored metadata for a local track row (including on-disk filenames).
#[derive(Debug, Clone)]
pub struct LocalTrackRow {
    pub record: LocalTrackRecord,
    pub stored_name: String,
    pub art_name: Option<String>,
}

/// Thread-safe SQLite database handle backed by bundled `rusqlite`.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Opens `<data_dir>/aether.db` (creating parent directories if needed) and applies migrations.
    pub fn open_in_dir(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let db_path = data_dir.join("aether.db");
        let conn = Connection::open(db_path)?;
        Self::init(conn)
    }

    /// Opens an in-memory SQLite database (ideal for unit tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS likes (
                video_id TEXT PRIMARY KEY,
                track_json TEXT NOT NULL,
                liked_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                entry_id TEXT PRIMARY KEY,
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                video_id TEXT NOT NULL,
                track_json TEXT NOT NULL,
                added_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_playlist_tracks_order
                ON playlist_tracks(playlist_id, position);

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                artist TEXT NOT NULL,
                track_json TEXT NOT NULL,
                played_ms INTEGER NOT NULL,
                played_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_played_at
                ON history(played_at DESC);
            CREATE INDEX IF NOT EXISTS idx_history_video_id
                ON history(video_id);

            CREATE TABLE IF NOT EXISTS local_tracks (
                id TEXT PRIMARY KEY,
                file_name TEXT NOT NULL,
                stored_name TEXT NOT NULL,
                art_name TEXT,
                file_size_bytes INTEGER NOT NULL,
                mime_type TEXT NOT NULL,
                format TEXT NOT NULL,
                sample_rate INTEGER,
                channels INTEGER,
                bitrate_kbps INTEGER,
                duration_ms INTEGER NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT,
                added_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS lyrics_cache (
                cache_key TEXT PRIMARY KEY,
                response_json TEXT NOT NULL,
                cached_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS lyrics_translation_cache (
                cache_key TEXT PRIMARY KEY,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                translated_json TEXT NOT NULL,
                cached_at TEXT NOT NULL
            );
            ",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Internal("Database lock poisoned".into()))
    }

    // -------------------------------------------------------------------------
    // Likes
    // -------------------------------------------------------------------------

    pub fn list_likes(&self) -> Result<LikesResponse> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT video_id, track_json FROM likes ORDER BY liked_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let video_id: String = row.get(0)?;
            let track_json: String = row.get(1)?;
            Ok((video_id, track_json))
        })?;

        let mut tracks = Vec::new();
        let mut liked_ids = Vec::new();
        for item in rows {
            let (vid, json) = item?;
            if let Ok(track) = serde_json::from_str::<Track>(&json) {
                liked_ids.push(vid);
                tracks.push(track);
            }
        }
        Ok(LikesResponse { tracks, liked_ids })
    }

    pub fn like_track(&self, track: &Track) -> Result<String> {
        validate_track_id(&track.video_id)?;
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(track)?;
        conn.execute(
            "INSERT INTO likes (video_id, track_json, liked_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(video_id) DO UPDATE SET track_json = excluded.track_json, liked_at = excluded.liked_at",
            params![track.video_id, json, now],
        )?;
        Ok(track.video_id.clone())
    }

    pub fn unlike_track(&self, video_id: &str) -> Result<String> {
        validate_track_id(video_id)?;
        let conn = self.lock()?;
        conn.execute("DELETE FROM likes WHERE video_id = ?1", params![video_id])?;
        Ok(video_id.to_string())
    }

    // -------------------------------------------------------------------------
    // Playlists
    // -------------------------------------------------------------------------

    pub fn list_playlists(&self) -> Result<Vec<PlaylistSummary>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, created_at, updated_at
             FROM playlists
             ORDER BY updated_at DESC, created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;

        let mut list = Vec::new();
        for row in rows {
            let (id, name, description, created_at, updated_at) = row?;
            let entries = Self::load_playlist_entries(&conn, &id)?;
            let cover_url = entries
                .iter()
                .find_map(|e| e.track.thumbnail_url.clone());
            let total_duration_ms = entries.iter().map(|e| e.track.duration_ms).sum();
            list.push(PlaylistSummary {
                id,
                name,
                description,
                cover_url,
                track_count: entries.len(),
                total_duration_ms,
                created_at,
                updated_at,
            });
        }
        Ok(list)
    }

    fn load_playlist_entries(conn: &Connection, playlist_id: &str) -> Result<Vec<PlaylistTrackEntry>> {
        let mut stmt = conn.prepare(
            "SELECT entry_id, position, track_json, added_at
             FROM playlist_tracks
             WHERE playlist_id = ?1
             ORDER BY position ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![playlist_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (entry_id, position, track_json, added_at) = row?;
            if let Ok(track) = serde_json::from_str::<Track>(&track_json) {
                out.push(PlaylistTrackEntry {
                    entry_id,
                    position: position.max(0) as usize,
                    added_at,
                    track,
                });
            }
        }
        Ok(out)
    }

    fn get_playlist_locked(conn: &Connection, id: &str) -> Result<PlaylistDetail> {
        let meta: Option<(String, String, String, String, String)> = conn
            .query_row(
                "SELECT id, name, description, created_at, updated_at FROM playlists WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?;

        let (id, name, description, created_at, updated_at) =
            meta.ok_or_else(|| AppError::NotFound(format!("Playlist '{id}' not found")))?;
        let tracks = Self::load_playlist_entries(conn, &id)?;
        let cover_url = tracks.iter().find_map(|e| e.track.thumbnail_url.clone());
        let total_duration_ms = tracks.iter().map(|e| e.track.duration_ms).sum();
        Ok(PlaylistDetail {
            id,
            name,
            description,
            cover_url,
            track_count: tracks.len(),
            total_duration_ms,
            created_at,
            updated_at,
            tracks,
        })
    }

    pub fn get_playlist(&self, id: &str) -> Result<PlaylistDetail> {
        let conn = self.lock()?;
        Self::get_playlist_locked(&conn, id)
    }

    pub fn create_playlist(
        &self,
        name: &str,
        description: Option<&str>,
        initial_tracks: &[Track],
    ) -> Result<PlaylistDetail> {
        let clean_name = name.trim();
        if clean_name.is_empty() || clean_name.len() > 160 {
            return Err(AppError::BadRequest(
                "Playlist name must be between 1 and 160 characters".into(),
            ));
        }
        let clean_desc = description.unwrap_or("").trim().chars().take(1000).collect::<String>();
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO playlists (id, name, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, clean_name, clean_desc, now, now],
        )?;

        for (idx, track) in initial_tracks.iter().enumerate() {
            if validate_track_id(&track.video_id).is_err() {
                continue;
            }
            let entry_id = Uuid::new_v4().to_string();
            let track_json = serde_json::to_string(track)?;
            tx.execute(
                "INSERT INTO playlist_tracks (entry_id, playlist_id, position, video_id, track_json, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![entry_id, id, idx as i64, track.video_id, track_json, now],
            )?;
        }
        tx.commit()?;
        Self::get_playlist_locked(&conn, &id)
    }

    pub fn update_playlist(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<PlaylistDetail> {
        let conn = self.lock()?;
        let existing = Self::get_playlist_locked(&conn, id)?;
        let new_name = match name {
            Some(n) => {
                let t = n.trim();
                if t.is_empty() || t.len() > 160 {
                    return Err(AppError::BadRequest(
                        "Playlist name must be between 1 and 160 characters".into(),
                    ));
                }
                t.to_string()
            }
            None => existing.name,
        };
        let new_desc = match description {
            Some(d) => d.trim().chars().take(1000).collect(),
            None => existing.description,
        };
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE playlists SET name = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
            params![new_name, new_desc, now, id],
        )?;
        Self::get_playlist_locked(&conn, id)
    }

    pub fn delete_playlist(&self, id: &str) -> Result<String> {
        let conn = self.lock()?;
        let changed = conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("Playlist '{id}' not found")));
        }
        Ok(id.to_string())
    }

    pub fn add_playlist_tracks(&self, playlist_id: &str, tracks: &[Track]) -> Result<PlaylistDetail> {
        if tracks.is_empty() {
            return self.get_playlist(playlist_id);
        }
        let mut conn = self.lock()?;
        // Verify playlist exists
        let _ = Self::get_playlist_locked(&conn, playlist_id)?;
        let max_pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);

        let now = Utc::now().to_rfc3339();
        let tx = conn.transaction()?;
        let mut pos = max_pos + 1;
        for track in tracks {
            validate_track_id(&track.video_id)?;
            let entry_id = Uuid::new_v4().to_string();
            let track_json = serde_json::to_string(track)?;
            tx.execute(
                "INSERT INTO playlist_tracks (entry_id, playlist_id, position, video_id, track_json, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![entry_id, playlist_id, pos, track.video_id, track_json, now],
            )?;
            pos += 1;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist_id],
        )?;
        tx.commit()?;
        Self::get_playlist_locked(&conn, playlist_id)
    }

    pub fn remove_playlist_track(
        &self,
        playlist_id: &str,
        entry_or_video_id: &str,
    ) -> Result<PlaylistDetail> {
        let mut conn = self.lock()?;
        let _ = Self::get_playlist_locked(&conn, playlist_id)?;
        let now = Utc::now().to_rfc3339();
        let tx = conn.transaction()?;
        let removed = tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND entry_id = ?2",
            params![playlist_id, entry_or_video_id],
        )?;
        if removed == 0 {
            // Fallback: remove first matching video_id entry (§4.3)
            tx.execute(
                "DELETE FROM playlist_tracks
                 WHERE entry_id = (
                     SELECT entry_id FROM playlist_tracks
                     WHERE playlist_id = ?1 AND video_id = ?2
                     ORDER BY position ASC LIMIT 1
                 )",
                params![playlist_id, entry_or_video_id],
            )?;
        }
        // Re-compact positions 0..N-1
        let remaining_ids: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT entry_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC, rowid ASC",
            )?;
            let mapped = stmt.query_map(params![playlist_id], |r| r.get(0))?;
            mapped.collect::<std::result::Result<Vec<_>, _>>()?
        };
        for (idx, eid) in remaining_ids.iter().enumerate() {
            tx.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE entry_id = ?2",
                params![idx as i64, eid],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist_id],
        )?;
        tx.commit()?;
        Self::get_playlist_locked(&conn, playlist_id)
    }

    pub fn reorder_playlist_tracks(
        &self,
        playlist_id: &str,
        ordered_entry_ids: &[String],
    ) -> Result<PlaylistDetail> {
        let mut conn = self.lock()?;
        let existing = Self::get_playlist_locked(&conn, playlist_id)?;
        let mut remaining: Vec<String> = existing.tracks.iter().map(|e| e.entry_id.clone()).collect();
        let valid_set: HashSet<&str> = remaining.iter().map(|s| s.as_str()).collect();

        let mut final_order = Vec::with_capacity(remaining.len());
        let mut seen = HashSet::new();
        for eid in ordered_entry_ids {
            if valid_set.contains(eid.as_str()) && seen.insert(eid.clone()) {
                final_order.push(eid.clone());
            }
        }
        for eid in remaining.drain(..) {
            if seen.insert(eid.clone()) {
                final_order.push(eid);
            }
        }

        let now = Utc::now().to_rfc3339();
        let tx = conn.transaction()?;
        for (idx, eid) in final_order.iter().enumerate() {
            tx.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND entry_id = ?3",
                params![idx as i64, playlist_id, eid],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist_id],
        )?;
        tx.commit()?;
        Self::get_playlist_locked(&conn, playlist_id)
    }

    pub fn export_playlist_json(&self, playlist_id: &str) -> Result<PlaylistExportJson> {
        let detail = self.get_playlist(playlist_id)?;
        Ok(PlaylistExportJson {
            format: "aether-playlist-v1".to_string(),
            exported_at: Utc::now().to_rfc3339(),
            name: detail.name,
            description: detail.description,
            tracks: detail.tracks.into_iter().map(|e| e.track).collect(),
        })
    }

    pub fn export_playlist_m3u8(&self, playlist_id: &str) -> Result<(String, String)> {
        let detail = self.get_playlist(playlist_id)?;
        let mut out = String::new();
        out.push_str("#EXTM3U\n");
        out.push_str(&format!("#PLAYLIST:{}\n", detail.name.replace(['\r', '\n'], " ")));
        for entry in &detail.tracks {
            let secs = (entry.track.duration_ms / 1000) as i64;
            let artist = entry.track.artist.replace(['\r', '\n'], " ");
            let title = entry.track.title.replace(['\r', '\n'], " ");
            out.push_str(&format!("#EXTINF:{secs},{artist} - {title}\n"));
            out.push_str(&format!("aether://track/{}\n", entry.track.video_id));
        }
        Ok((detail.name, out))
    }

    pub fn import_playlist(
        &self,
        format: &str,
        content: &str,
        name_override: Option<&str>,
    ) -> Result<PlaylistImportResult> {
        match format.to_ascii_lowercase().as_str() {
            "json" => self.import_playlist_json(content, name_override),
            "m3u8" | "m3u" => self.import_playlist_m3u8(content, name_override),
            other => Err(AppError::BadRequest(format!(
                "Unsupported playlist import format '{other}': expected 'json' or 'm3u8'"
            ))),
        }
    }

    fn import_playlist_json(
        &self,
        content: &str,
        name_override: Option<&str>,
    ) -> Result<PlaylistImportResult> {
        let parsed: PlaylistExportJson = serde_json::from_str(content)?;
        let name = name_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if parsed.name.trim().is_empty() {
                    "Imported Playlist"
                } else {
                    parsed.name.trim()
                }
            });
        let mut valid_tracks = Vec::new();
        let mut skipped = 0usize;
        for t in parsed.tracks {
            if validate_track_id(&t.video_id).is_ok() {
                valid_tracks.push(t);
            } else {
                skipped += 1;
            }
        }
        let imported_count = valid_tracks.len();
        let playlist = self.create_playlist(name, Some(&parsed.description), &valid_tracks)?;
        Ok(PlaylistImportResult {
            playlist,
            imported_count,
            skipped_count: skipped,
        })
    }

    fn import_playlist_m3u8(
        &self,
        content: &str,
        name_override: Option<&str>,
    ) -> Result<PlaylistImportResult> {
        let mut parsed_name: Option<String> = None;
        let mut pending_meta: Option<(u64, String, String)> = None; // (duration_ms, artist, title)
        let mut tracks = Vec::new();
        let mut skipped = 0usize;

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("#PLAYLIST:") {
                let n = rest.trim();
                if !n.is_empty() {
                    parsed_name = Some(n.to_string());
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("#EXTINF:") {
                let (dur_part, label_part) = rest.split_once(',').unwrap_or((rest, ""));
                let secs = dur_part.trim().parse::<i64>().unwrap_or(0).max(0) as u64;
                let (artist, title) = if let Some((a, t)) = label_part.split_once(" - ") {
                    (a.trim().to_string(), t.trim().to_string())
                } else {
                    ("Unknown Artist".to_string(), label_part.trim().to_string())
                };
                pending_meta = Some((secs * 1000, artist, title));
                continue;
            }
            if line.starts_with('#') {
                continue;
            }

            // Parse URI line: `aether://track/<videoId>` or YouTube watch/music URL or raw 11-char ID
            let extracted_id = extract_track_id_from_m3u_uri(line);
            if let Some(video_id) = extracted_id {
                let (duration_ms, artist, title) = pending_meta.take().unwrap_or_else(|| {
                    (0, "Unknown Artist".to_string(), video_id.clone())
                });
                let is_local = video_id.starts_with("local:");
                let local_id = video_id.strip_prefix("local:").map(str::to_string);
                let duration_text = if duration_ms > 0 {
                    Some(format_duration_ms(duration_ms))
                } else {
                    None
                };
                let thumb = if is_local {
                    local_id.as_ref().map(|lid| format!("/api/local/{lid}/art"))
                } else {
                    Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))
                };
                tracks.push(Track {
                    video_id,
                    title: if title.is_empty() {
                        "Untitled Track".to_string()
                    } else {
                        title
                    },
                    artist: artist.clone(),
                    artists: vec![ArtistRef {
                        name: artist,
                        browse_id: None,
                    }],
                    album: None,
                    album_id: None,
                    duration_ms,
                    duration_text,
                    thumbnail_url: thumb,
                    is_explicit: false,
                    is_video: false,
                    source: if is_local { "local" } else { "youtube" }.to_string(),
                    local_id,
                    bitrate_kbps: None,
                    format: None,
                });
            } else {
                pending_meta = None;
                skipped += 1;
            }
        }

        let final_name = name_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(parsed_name)
            .unwrap_or_else(|| "Imported M3U8 Playlist".to_string());
        let imported_count = tracks.len();
        let playlist = self.create_playlist(&final_name, Some("Imported from M3U8"), &tracks)?;
        Ok(PlaylistImportResult {
            playlist,
            imported_count,
            skipped_count: skipped,
        })
    }

    // -------------------------------------------------------------------------
    // History & Replay
    // -------------------------------------------------------------------------

    pub fn list_history(&self, limit: usize) -> Result<Vec<HistoryEntry>> {
        let clamped = limit.clamp(1, 500) as i64;
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, played_at, played_ms, track_json
             FROM history
             ORDER BY played_at DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, played_at, played_ms, track_json) = row?;
            if let Ok(track) = serde_json::from_str::<Track>(&track_json) {
                out.push(HistoryEntry {
                    id,
                    played_at,
                    played_ms: played_ms.max(0) as u64,
                    track,
                });
            }
        }
        Ok(out)
    }

    pub fn record_history(&self, track: &Track, played_ms: u64) -> Result<(i64, String)> {
        validate_track_id(&track.video_id)?;
        let now = Utc::now().to_rfc3339();
        let track_json = serde_json::to_string(track)?;
        let artist_name = if track.artist.trim().is_empty() {
            "Unknown Artist".to_string()
        } else {
            track.artist.trim().to_string()
        };
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO history (video_id, artist, track_json, played_ms, played_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![track.video_id, artist_name, track_json, played_ms as i64, now],
        )?;
        let id = conn.last_insert_rowid();
        Ok((id, now))
    }

    /// Replaces the listening time of an entry, which is first saved while its song still plays.
    pub fn update_history_played_ms(&self, id: i64, played_ms: u64) -> Result<()> {
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE history SET played_ms = ?2 WHERE id = ?1",
            params![id, played_ms as i64],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound("History entry not found".into()));
        }
        Ok(())
    }

    pub fn delete_history_entry(&self, id: i64) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn compute_replay(&self, period: &str) -> Result<ReplayResponse> {
        let normalized_period = match period.to_ascii_lowercase().as_str() {
            "month" => "month",
            "year" => "year",
            _ => "all",
        };
        let now = Utc::now();
        let cutoff: Option<DateTime<Utc>> = match normalized_period {
            "month" => Some(now - Duration::days(30)),
            "year" => Some(now - Duration::days(365)),
            _ => None,
        };

        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT video_id, artist, track_json, played_ms, played_at
             FROM history
             ORDER BY played_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;

        let mut total_plays: u64 = 0;
        let mut total_listening_ms: u64 = 0;
        let mut track_map: HashMap<String, (Track, u64, u64)> = HashMap::new();
        let mut artist_map: HashMap<String, (String, Option<String>, Option<String>, u64, u64)> =
            HashMap::new();
        let mut month_map: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut active_days: HashSet<NaiveDate> = HashSet::new();
        let mut hour_counts = [0u64; 24];

        for row in rows {
            let (video_id, artist, track_json, played_ms_i64, played_at_str) = row?;
            let played_dt = DateTime::parse_from_rfc3339(&played_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or(now);
            if let Some(min_dt) = cutoff {
                if played_dt < min_dt {
                    continue;
                }
            }
            let track: Track = match serde_json::from_str(&track_json) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let played_ms = played_ms_i64.max(0) as u64;
            let effective_ms = if played_ms > 0 {
                played_ms
            } else {
                track.duration_ms
            };

            total_plays += 1;
            total_listening_ms += effective_ms;
            active_days.insert(played_dt.date_naive());
            hour_counts[played_dt.hour() as usize] += 1;

            let month_key = format!("{:04}-{:02}", played_dt.year(), played_dt.month());
            let m_entry = month_map.entry(month_key).or_insert((0, 0));
            m_entry.0 += 1;
            m_entry.1 += effective_ms;

            let t_entry = track_map
                .entry(video_id)
                .or_insert_with(|| (track.clone(), 0, 0));
            t_entry.1 += 1;
            t_entry.2 += effective_ms;

            let artist_key = artist.to_ascii_lowercase();
            let artist_id = track
                .artists
                .first()
                .and_then(|a| a.browse_id.clone());
            let a_entry = artist_map.entry(artist_key).or_insert_with(|| {
                (artist.clone(), artist_id, track.thumbnail_url.clone(), 0, 0)
            });
            if a_entry.2.is_none() && track.thumbnail_url.is_some() {
                a_entry.2 = track.thumbnail_url.clone();
            }
            a_entry.3 += 1;
            a_entry.4 += effective_ms;
        }

        let unique_tracks = track_map.len() as u64;
        let unique_artists = artist_map.len() as u64;

        // Calculate listening streak (consecutive UTC days ending today or yesterday; fallback longest streak in period)
        let today = now.date_naive();
        let mut streak_days: u64 = 0;
        let mut cursor = if active_days.contains(&today) {
            Some(today)
        } else if active_days.contains(&(today - Duration::days(1))) {
            Some(today - Duration::days(1))
        } else {
            None
        };
        while let Some(day) = cursor {
            if active_days.contains(&day) {
                streak_days += 1;
                cursor = day.pred_opt();
            } else {
                break;
            }
        }
        if streak_days == 0 && !active_days.is_empty() {
            let mut sorted_days: Vec<NaiveDate> = active_days.into_iter().collect();
            sorted_days.sort();
            let mut best = 1u64;
            let mut run = 1u64;
            for w in sorted_days.windows(2) {
                if w[1] == w[0] + Duration::days(1) {
                    run += 1;
                    best = best.max(run);
                } else {
                    run = 1;
                }
            }
            streak_days = best;
        }

        let top_hour = hour_counts
            .iter()
            .enumerate()
            .filter(|(_, c)| **c > 0)
            .max_by_key(|(_, c)| *c)
            .map(|(h, _)| h as u32);

        let mut top_tracks: Vec<ReplayTrackStat> = track_map
            .into_values()
            .map(|(track, play_count, total_ms)| ReplayTrackStat {
                track,
                play_count,
                total_ms,
            })
            .collect();
        top_tracks.sort_by(|a, b| {
            b.play_count
                .cmp(&a.play_count)
                .then_with(|| b.total_ms.cmp(&a.total_ms))
        });
        top_tracks.truncate(15);

        let mut top_artists: Vec<ReplayArtistStat> = artist_map
            .into_values()
            .map(
                |(artist, artist_id, thumbnail_url, play_count, total_ms)| ReplayArtistStat {
                    artist,
                    artist_id,
                    thumbnail_url,
                    play_count,
                    total_ms,
                },
            )
            .collect();
        top_artists.sort_by(|a, b| {
            b.play_count
                .cmp(&a.play_count)
                .then_with(|| b.total_ms.cmp(&a.total_ms))
        });
        top_artists.truncate(15);

        let mut recent_months: Vec<ReplayMonthStat> = month_map
            .into_iter()
            .map(|(month, (plays, listening_ms))| ReplayMonthStat {
                month,
                plays,
                listening_ms,
            })
            .collect();
        if recent_months.len() > 12 {
            recent_months = recent_months.split_off(recent_months.len() - 12);
        }

        Ok(ReplayResponse {
            period: normalized_period.to_string(),
            total_plays,
            total_listening_ms,
            total_minutes: total_listening_ms / 60_000,
            unique_tracks,
            unique_artists,
            streak_days,
            top_hour,
            top_tracks,
            top_artists,
            recent_months,
        })
    }

    // -------------------------------------------------------------------------
    // Local Audio Tracks
    // -------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn insert_local_track(
        &self,
        id: &str,
        file_name: &str,
        stored_name: &str,
        art_name: Option<&str>,
        file_size_bytes: u64,
        mime_type: &str,
        format: &str,
        sample_rate: Option<u32>,
        channels: Option<u32>,
        bitrate_kbps: Option<u32>,
        duration_ms: u64,
        title: &str,
        artist: &str,
        album: Option<&str>,
    ) -> Result<LocalTrackRecord> {
        let added_at = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO local_tracks (
                id, file_name, stored_name, art_name, file_size_bytes, mime_type, format,
                sample_rate, channels, bitrate_kbps, duration_ms, title, artist, album, added_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                id,
                file_name,
                stored_name,
                art_name,
                file_size_bytes as i64,
                mime_type,
                format,
                sample_rate.map(|v| v as i64),
                channels.map(|v| v as i64),
                bitrate_kbps.map(|v| v as i64),
                duration_ms as i64,
                title,
                artist,
                album,
                added_at
            ],
        )?;
        Ok(build_local_track_record(
            id.to_string(),
            file_name.to_string(),
            art_name.is_some(),
            file_size_bytes,
            mime_type.to_string(),
            format.to_string(),
            sample_rate,
            channels,
            bitrate_kbps,
            duration_ms,
            title.to_string(),
            artist.to_string(),
            album.map(str::to_string),
            added_at,
        ))
    }

    pub fn list_local_tracks(&self) -> Result<Vec<LocalTrackRecord>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, file_name, stored_name, art_name, file_size_bytes, mime_type, format,
                    sample_rate, channels, bitrate_kbps, duration_ms, title, artist, album, added_at
             FROM local_tracks
             ORDER BY added_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([], map_local_track_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?.record);
        }
        Ok(out)
    }

    pub fn get_local_track(&self, id: &str) -> Result<LocalTrackRow> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, file_name, stored_name, art_name, file_size_bytes, mime_type, format,
                        sample_rate, channels, bitrate_kbps, duration_ms, title, artist, album, added_at
                 FROM local_tracks WHERE id = ?1",
                params![id],
                map_local_track_row,
            )
            .optional()?;
        row.ok_or_else(|| AppError::NotFound(format!("Local track '{id}' not found")))
    }

    pub fn delete_local_track(&self, id: &str) -> Result<LocalTrackRow> {
        let row = self.get_local_track(id)?;
        let conn = self.lock()?;
        conn.execute("DELETE FROM local_tracks WHERE id = ?1", params![id])?;
        Ok(row)
    }

    // -------------------------------------------------------------------------
    // Settings
    // -------------------------------------------------------------------------

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => {
                // Merge onto defaults so newly added fields always get clean defaults
                let mut base = AppSettings::default();
                if let Ok(patch) = serde_json::from_str::<AppSettingsPatch>(&json) {
                    base.apply_patch(patch);
                }
                Ok(base)
            }
            None => Ok(AppSettings::default()),
        }
    }

    pub fn update_settings(&self, patch: AppSettingsPatch) -> Result<AppSettings> {
        let mut current = self.get_settings()?;
        current.apply_patch(patch);
        let json = serde_json::to_string(&current)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value_json) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json],
        )?;
        Ok(current)
    }

    // -------------------------------------------------------------------------
    // UI state
    // -------------------------------------------------------------------------

    pub fn get_ui_state(&self, key: &str) -> Result<serde_json::Value> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'state.' || ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    }

    pub fn set_ui_state(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value_json) VALUES ('state.' || ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![key, value.to_string()],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Lyrics & Translation Cache
    // -------------------------------------------------------------------------

    pub fn get_cached_lyrics(&self, cache_key: &str) -> Result<Option<LyricsResponse>> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT response_json FROM lyrics_cache WHERE cache_key = ?1",
                params![cache_key],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).ok()),
            None => Ok(None),
        }
    }

    pub fn put_cached_lyrics(&self, cache_key: &str, response: &LyricsResponse) -> Result<()> {
        let json = serde_json::to_string(response)?;
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO lyrics_cache (cache_key, response_json, cached_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(cache_key) DO UPDATE SET response_json = excluded.response_json, cached_at = excluded.cached_at",
            params![cache_key, json, now],
        )?;
        Ok(())
    }

    pub fn get_cached_translation(
        &self,
        cache_key: &str,
    ) -> Result<Option<(String, String, Vec<String>)>> {
        let conn = self.lock()?;
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT source_lang, target_lang, translated_json
                 FROM lyrics_translation_cache WHERE cache_key = ?1",
                params![cache_key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match row {
            Some((src, tgt, json)) => match serde_json::from_str::<Vec<String>>(&json) {
                Ok(lines) => Ok(Some((src, tgt, lines))),
                Err(_) => Ok(None),
            },
            None => Ok(None),
        }
    }

    pub fn put_cached_translation(
        &self,
        cache_key: &str,
        source_lang: &str,
        target_lang: &str,
        lines: &[String],
    ) -> Result<()> {
        let json = serde_json::to_string(lines)?;
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO lyrics_translation_cache (cache_key, source_lang, target_lang, translated_json, cached_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(cache_key) DO UPDATE SET
                 source_lang = excluded.source_lang,
                 target_lang = excluded.target_lang,
                 translated_json = excluded.translated_json,
                 cached_at = excluded.cached_at",
            params![cache_key, source_lang, target_lang, json, now],
        )?;
        Ok(())
    }
}

fn map_local_track_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LocalTrackRow> {
    let id: String = row.get(0)?;
    let file_name: String = row.get(1)?;
    let stored_name: String = row.get(2)?;
    let art_name: Option<String> = row.get(3)?;
    let file_size_bytes = row.get::<_, i64>(4)?.max(0) as u64;
    let mime_type: String = row.get(5)?;
    let format: String = row.get(6)?;
    let sample_rate: Option<u32> = row.get::<_, Option<i64>>(7)?.map(|v| v.max(0) as u32);
    let channels: Option<u32> = row.get::<_, Option<i64>>(8)?.map(|v| v.max(0) as u32);
    let bitrate_kbps: Option<u32> = row.get::<_, Option<i64>>(9)?.map(|v| v.max(0) as u32);
    let duration_ms = row.get::<_, i64>(10)?.max(0) as u64;
    let title: String = row.get(11)?;
    let artist: String = row.get(12)?;
    let album: Option<String> = row.get(13)?;
    let added_at: String = row.get(14)?;

    let has_art = art_name.is_some();
    let record = build_local_track_record(
        id,
        file_name,
        has_art,
        file_size_bytes,
        mime_type,
        format,
        sample_rate,
        channels,
        bitrate_kbps,
        duration_ms,
        title,
        artist,
        album,
        added_at,
    );
    Ok(LocalTrackRow {
        record,
        stored_name,
        art_name,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_local_track_record(
    id: String,
    file_name: String,
    has_art: bool,
    file_size_bytes: u64,
    mime_type: String,
    format: String,
    sample_rate: Option<u32>,
    channels: Option<u32>,
    bitrate_kbps: Option<u32>,
    duration_ms: u64,
    title: String,
    artist: String,
    album: Option<String>,
    added_at: String,
) -> LocalTrackRecord {
    let duration_text = if duration_ms > 0 {
        Some(format_duration_ms(duration_ms))
    } else {
        None
    };
    let thumbnail_url = if has_art {
        Some(format!("/api/local/{id}/art"))
    } else {
        None
    };
    let track = Track {
        video_id: format!("local:{id}"),
        title,
        artist: artist.clone(),
        artists: vec![ArtistRef {
            name: artist,
            browse_id: None,
        }],
        album,
        album_id: None,
        duration_ms,
        duration_text,
        thumbnail_url,
        is_explicit: false,
        is_video: false,
        source: "local".to_string(),
        local_id: Some(id.clone()),
        bitrate_kbps,
        format: Some(format.clone()),
    };

    LocalTrackRecord {
        id,
        file_name,
        file_size_bytes,
        mime_type,
        format,
        sample_rate,
        channels,
        bitrate_kbps,
        has_art,
        added_at,
        track,
    }
}

fn extract_track_id_from_m3u_uri(line: &str) -> Option<String> {
    if let Some(id) = line
        .strip_prefix("rinoto://track/")
        .or_else(|| line.strip_prefix("aether://track/"))
    {
        let cleaned = id.trim();
        if validate_track_id(cleaned).is_ok() {
            return Some(cleaned.to_string());
        }
    }
    if validate_track_id(line).is_ok() {
        return Some(line.to_string());
    }
    if let Ok(url) = url::Url::parse(line) {
        if let Some((_, v)) = url.query_pairs().find(|(k, _)| k == "v") {
            if validate_track_id(&v).is_ok() {
                return Some(v.into_owned());
            }
        }
        if url.host_str() == Some("youtu.be") {
            if let Some(seg) = url.path_segments().and_then(|mut s| s.next()) {
                if validate_track_id(seg).is_ok() {
                    return Some(seg.to_string());
                }
            }
        }
    }
    None
}

pub fn format_duration_ms(duration_ms: u64) -> String {
    let total_secs = duration_ms / 1000;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str, title: &str, artist: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            artists: vec![ArtistRef {
                name: artist.to_string(),
                browse_id: None,
            }],
            album: Some("Test Album".to_string()),
            album_id: None,
            duration_ms: 210_000,
            duration_text: Some("3:30".to_string()),
            thumbnail_url: Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg".to_string()),
            is_explicit: false,
            is_video: false,
            source: "youtube".to_string(),
            local_id: None,
            bitrate_kbps: None,
            format: None,
        }
    }

    #[test]
    fn likes_playlists_import_export_and_replay_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        let t1 = sample_track("dQw4w9WgXcQ", "Never Gonna Give You Up", "Rick Astley");
        let t2 = sample_track("jfKfPfyJRdk", "Lofi Hip Hop Radio", "Lofi Girl");

        // Likes
        db.like_track(&t1).unwrap();
        let likes = db.list_likes().unwrap();
        assert_eq!(likes.liked_ids, vec!["dQw4w9WgXcQ"]);
        db.unlike_track("dQw4w9WgXcQ").unwrap();
        assert!(db.list_likes().unwrap().tracks.is_empty());

        // Playlists + reorder
        let pl = db
            .create_playlist("Chill Mix", Some("Late night vibes"), &[t1.clone(), t2.clone()])
            .unwrap();
        assert_eq!(pl.track_count, 2);
        let rev_ids = vec![pl.tracks[1].entry_id.clone(), pl.tracks[0].entry_id.clone()];
        let reordered = db.reorder_playlist_tracks(&pl.id, &rev_ids).unwrap();
        assert_eq!(reordered.tracks[0].track.video_id, "jfKfPfyJRdk");

        // Export JSON & re-import
        let exported_json = serde_json::to_string(&db.export_playlist_json(&pl.id).unwrap()).unwrap();
        let imported_json = db.import_playlist("json", &exported_json, Some("JSON Copy")).unwrap();
        assert_eq!(imported_json.imported_count, 2);
        assert_eq!(imported_json.playlist.name, "JSON Copy");

        // Export M3U8 & re-import (plus rinoto://track/ compatibility)
        let (_, m3u8) = db.export_playlist_m3u8(&pl.id).unwrap();
        assert!(m3u8.contains("#EXTM3U"));
        assert!(m3u8.contains("aether://track/jfKfPfyJRdk"));
        let imported_m3u8 = db.import_playlist("m3u8", &m3u8, None).unwrap();
        assert_eq!(imported_m3u8.imported_count, 2);
        assert_eq!(imported_m3u8.playlist.name, "Chill Mix");

        let rinoto_m3u8 = m3u8.replace("aether://track/", "rinoto://track/");
        let imported_rinoto = db
            .import_playlist("m3u8", &rinoto_m3u8, Some("Rinoto M3U"))
            .unwrap();
        assert_eq!(imported_rinoto.imported_count, 2);

        // History & Replay
        db.record_history(&t1, 180_000).unwrap();
        db.record_history(&t1, 210_000).unwrap();
        db.record_history(&t2, 120_000).unwrap();
        let replay = db.compute_replay("all").unwrap();
        assert_eq!(replay.total_plays, 3);
        assert_eq!(replay.total_listening_ms, 510_000);
        assert_eq!(replay.unique_tracks, 2);
        assert_eq!(replay.streak_days, 1);
        assert_eq!(replay.top_tracks[0].track.video_id, "dQw4w9WgXcQ");
        assert_eq!(replay.top_tracks[0].play_count, 2);

        // A song that was skipped after 15 s counts as 15 s
        let (id, _) = db.record_history(&t2, 12_000).unwrap();
        db.update_history_played_ms(id, 15_000).unwrap();
        let replay = db.compute_replay("all").unwrap();
        assert_eq!(replay.total_plays, 4);
        assert_eq!(replay.total_listening_ms, 525_000);
        assert!(matches!(
            db.update_history_played_ms(id + 1, 15_000),
            Err(AppError::NotFound(_))
        ));

        // Settings defaults, persistence & clamping
        let defaults = db.get_settings().unwrap();
        assert_eq!(defaults.accent, "celadon");
        let updated = db
            .update_settings(AppSettingsPatch {
                theme: Some("light".into()),
                accent: Some("azure".into()),
                crossfade_seconds: Some(99), // clamped to 12
                eq_bands: Some(vec![20.0, -25.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(updated.theme, "light");
        assert_eq!(updated.accent, "azure");
        assert_eq!(updated.crossfade_seconds, 12);
        assert_eq!(updated.eq_bands[0], 12.0);
        assert_eq!(updated.eq_bands[1], -12.0);
        let back_to_celadon = db
            .update_settings(AppSettingsPatch {
                accent: Some("celadon".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(back_to_celadon.accent, "celadon");
    }
}
