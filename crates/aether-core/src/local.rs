use std::path::{Path, PathBuf};

use bytes::Bytes;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::MimeType;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use uuid::Uuid;

use crate::db::Database;
use crate::error::{AppError, Result};
use crate::models::LocalTrackRecord;
use crate::security::{validate_audio_magic, validate_uuid};

/// Manages safe local audio uploads, `lofty` metadata/artwork extraction, and file paths.
#[derive(Clone)]
pub struct LocalAudioManager {
    db: Database,
    audio_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct LocalStreamTarget {
    pub path: PathBuf,
    pub mime_type: String,
    pub file_size: u64,
}

#[derive(Debug, Clone)]
pub struct LocalArtTarget {
    pub bytes: Bytes,
    pub mime_type: String,
}

impl LocalAudioManager {
    pub fn new(db: Database, data_dir: &Path) -> Result<Self> {
        let audio_dir = data_dir.join("local_audio");
        std::fs::create_dir_all(&audio_dir)?;
        Ok(Self { db, audio_dir })
    }

    pub fn audio_dir(&self) -> &Path {
        &self.audio_dir
    }

    /// Validates, stores under `<data_dir>/local_audio/<uuid>.<ext>`, extracts tags & art via `lofty`,
    /// and records the track in SQLite.
    pub async fn ingest_upload(
        &self,
        original_filename: &str,
        bytes: Bytes,
    ) -> Result<LocalTrackRecord> {
        let format_info = validate_audio_magic(original_filename, &bytes)?;

        // Clean display file name (strip any directory path supplied by malicious clients)
        let display_filename = original_filename
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("audio")
            .trim()
            .to_string();
        let display_filename = if display_filename.is_empty() {
            format!("track.{}", format_info.ext)
        } else {
            display_filename
        };

        let id = Uuid::new_v4().to_string();
        let stored_name = format!("{id}.{}", format_info.ext);
        let stored_path = self.audio_dir.join(&stored_name);

        let file_size_bytes = bytes.len() as u64;
        tokio::fs::write(&stored_path, &bytes).await?;

        // Extract audio properties + tags + embedded art in a blocking task (`lofty` does sync file I/O)
        let parse_path = stored_path.clone();
        let audio_dir = self.audio_dir.clone();
        let id_clone = id.clone();
        let fallback_title = display_filename
            .rsplit_once('.')
            .map(|(stem, _)| stem.to_string())
            .unwrap_or_else(|| display_filename.clone());

        let extracted = tokio::task::spawn_blocking(move || {
            extract_metadata_and_art(&parse_path, &audio_dir, &id_clone, &fallback_title)
        })
        .await
        .map_err(|e| AppError::Internal(format!("Metadata extraction task failed: {e}")))?;

        let record = match self.db.insert_local_track(
            &id,
            &display_filename,
            &stored_name,
            extracted.art_name.as_deref(),
            file_size_bytes,
            format_info.mime_type,
            format_info.format,
            extracted.sample_rate,
            extracted.channels,
            extracted.bitrate_kbps,
            extracted.duration_ms,
            &extracted.title,
            &extracted.artist,
            extracted.album.as_deref(),
        ) {
            Ok(rec) => rec,
            Err(err) => {
                // Clean up stored files if DB insert fails
                let _ = tokio::fs::remove_file(&stored_path).await;
                if let Some(art) = &extracted.art_name {
                    let _ = tokio::fs::remove_file(self.audio_dir.join(art)).await;
                }
                return Err(err);
            }
        };

        Ok(record)
    }

    pub fn list_tracks(&self) -> Result<Vec<LocalTrackRecord>> {
        self.db.list_local_tracks()
    }

    pub async fn resolve_stream_target(&self, id: &str) -> Result<LocalStreamTarget> {
        let uuid = validate_uuid(id)?;
        let row = self.db.get_local_track(&uuid.to_string())?;
        // Double-check stored_name contains no path separators
        if row.stored_name.contains(['/', '\\']) || row.stored_name.contains("..") {
            return Err(AppError::Internal("Corrupt stored filename".into()));
        }
        let path = self.audio_dir.join(&row.stored_name);
        let meta = tokio::fs::metadata(&path).await?;
        Ok(LocalStreamTarget {
            path,
            mime_type: row.record.mime_type,
            file_size: meta.len(),
        })
    }

    pub async fn load_artwork(&self, id: &str) -> Result<LocalArtTarget> {
        let uuid = validate_uuid(id)?;
        let row = self.db.get_local_track(&uuid.to_string())?;
        let art_name = row
            .art_name
            .ok_or_else(|| AppError::NotFound("Track has no embedded artwork".into()))?;
        if art_name.contains(['/', '\\']) || art_name.contains("..") {
            return Err(AppError::Internal("Corrupt artwork filename".into()));
        }
        let path = self.audio_dir.join(&art_name);
        let bytes = tokio::fs::read(&path).await?;
        let mime_type = if art_name.ends_with(".png") {
            "image/png"
        } else if art_name.ends_with(".webp") {
            "image/webp"
        } else {
            "image/jpeg"
        }
        .to_string();
        Ok(LocalArtTarget {
            bytes: Bytes::from(bytes),
            mime_type,
        })
    }

    pub async fn delete_track(&self, id: &str) -> Result<String> {
        let uuid = validate_uuid(id)?;
        let id_str = uuid.to_string();
        let row = self.db.delete_local_track(&id_str)?;
        if !row.stored_name.contains(['/', '\\']) && !row.stored_name.contains("..") {
            let _ = tokio::fs::remove_file(self.audio_dir.join(&row.stored_name)).await;
        }
        if let Some(art_name) = row.art_name {
            if !art_name.contains(['/', '\\']) && !art_name.contains("..") {
                let _ = tokio::fs::remove_file(self.audio_dir.join(&art_name)).await;
            }
        }
        Ok(id_str)
    }
}

struct ExtractedMetadata {
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: u64,
    bitrate_kbps: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u32>,
    art_name: Option<String>,
}

fn extract_metadata_and_art(
    audio_path: &Path,
    audio_dir: &Path,
    id: &str,
    fallback_title: &str,
) -> ExtractedMetadata {
    let mut result = ExtractedMetadata {
        title: clean_fallback_title(fallback_title),
        artist: "Unknown Artist".to_string(),
        album: None,
        duration_ms: 0,
        bitrate_kbps: None,
        sample_rate: None,
        channels: None,
        art_name: None,
    };

    let Ok(probe) = Probe::open(audio_path) else {
        return result;
    };
    let Ok(tagged_file) = probe.read() else {
        return result;
    };

    let props = tagged_file.properties();
    result.duration_ms = props.duration().as_millis() as u64;
    result.bitrate_kbps = props.audio_bitrate();
    result.sample_rate = props.sample_rate();
    result.channels = props.channels().map(u32::from);

    if let Some(tag) = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())
    {
        if let Some(t) = tag.title() {
            let s = t.trim();
            if !s.is_empty() {
                result.title = s.to_string();
            }
        }
        if let Some(a) = tag.artist() {
            let s = a.trim();
            if !s.is_empty() {
                result.artist = s.to_string();
            }
        }
        if let Some(alb) = tag.album() {
            let s = alb.trim();
            if !s.is_empty() {
                result.album = Some(s.to_string());
            }
        }

        if let Some(pic) = tag.pictures().first() {
            let data = pic.data();
            if !data.is_empty() && data.len() <= 8 * 1024 * 1024 {
                let ext = match pic.mime_type() {
                    Some(MimeType::Png) => "png",
                    Some(MimeType::Unknown(s)) if s.eq_ignore_ascii_case("image/webp") => "webp",
                    _ => "jpg",
                };
                let art_name = format!("{id}.art.{ext}");
                if std::fs::write(audio_dir.join(&art_name), data).is_ok() {
                    result.art_name = Some(art_name);
                }
            }
        }
    }

    result
}

fn clean_fallback_title(stem: &str) -> String {
    let cleaned = stem.replace('_', " ").trim().to_string();
    if cleaned.is_empty() {
        "Untitled Track".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generates a minimal valid 1-second 8kHz mono PCM WAV file for upload & lofty tests.
    fn make_valid_wav() -> Vec<u8> {
        let sample_rate: u32 = 8000;
        let num_samples: u32 = 8000;
        let data_size: u32 = num_samples * 2;
        let riff_size: u32 = 36 + data_size;
        let mut buf = Vec::with_capacity((44 + data_size) as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
        buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
        buf.extend_from_slice(&2u16.to_le_bytes()); // Block align
        buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_size.to_le_bytes());
        buf.resize((44 + data_size) as usize, 0);
        buf
    }

    #[tokio::test]
    async fn local_audio_upload_and_path_traversal_guard() {
        let tmp = std::env::temp_dir().join(format!("aether_local_test_{}", Uuid::new_v4()));
        let db = Database::open_in_dir(&tmp).unwrap();
        let mgr = LocalAudioManager::new(db, &tmp).unwrap();

        let wav = Bytes::from(make_valid_wav());
        // Path traversal attempt in filename MUST be neutralized to UUID storage
        let rec = mgr.ingest_upload("../../evil/My_Cool_Song.wav", wav).await.unwrap();
        assert_eq!(rec.format, "WAV");
        assert_eq!(rec.track.source, "local");
        assert_eq!(rec.track.title, "My Cool Song");
        assert_eq!(rec.sample_rate, Some(8000));
        assert_eq!(rec.channels, Some(1));
        assert!(rec.track.duration_ms >= 900);

        let target = mgr.resolve_stream_target(&rec.id).await.unwrap();
        assert!(target.path.starts_with(mgr.audio_dir()));
        assert!(target.path.exists());

        // Path traversal in ID parameter MUST fail
        assert!(mgr.resolve_stream_target("../../etc/passwd").await.is_err());

        // Delete removes file + DB entry
        mgr.delete_track(&rec.id).await.unwrap();
        assert!(!target.path.exists());
        assert!(mgr.list_tracks().unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
