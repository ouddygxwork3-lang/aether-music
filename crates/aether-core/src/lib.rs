//! Core backend engine for Aether Music Player:
//! InnerTube client/parser, resilient 5-tier audio stream waterfall, chunked Range proxy,
//! SSRF-hardened artwork proxy, LRCLIB synced lyrics + translation, SQLite library, and local audio.

pub mod artwork;
pub mod db;
pub mod error;
pub mod innertube;
pub mod local;
pub mod lyrics;
pub mod models;
pub mod security;
pub mod stream;

use std::path::Path;
use std::sync::Arc;

use artwork::ArtworkProxy;
use db::Database;
use error::Result;
use innertube::InnerTubeClient;
use local::LocalAudioManager;
use lyrics::LyricsService;
use stream::StreamResolver;

/// Aggregated core services shared across HTTP handlers (desktop and Android loopback).
#[derive(Clone)]
pub struct CoreServices {
    pub db: Database,
    pub innertube: InnerTubeClient,
    pub stream_resolver: Arc<StreamResolver>,
    pub artwork: ArtworkProxy,
    pub lyrics: LyricsService,
    pub local_audio: LocalAudioManager,
}

impl CoreServices {
    pub fn new(data_dir: &Path) -> Result<Self> {
        let db = Database::open_in_dir(data_dir)?;
        let innertube = InnerTubeClient::new()?;
        let stream_resolver = Arc::new(StreamResolver::new(innertube.clone())?);
        let artwork = ArtworkProxy::new()?;
        let lyrics = LyricsService::new(db.clone())?;
        let local_audio = LocalAudioManager::new(db.clone(), data_dir)?;
        Ok(Self {
            db,
            innertube,
            stream_resolver,
            artwork,
            lyrics,
            local_audio,
        })
    }
}
