use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;
use tokio::sync::{Mutex, Notify, RwLock};
use url::Url;

use crate::db::format_duration_ms;
use crate::error::{AppError, Result};
use crate::innertube::parser::parse_track_from_player;
use crate::innertube::{ClientProfile, InnerTubeClient};
use crate::models::{ArtistRef, Track};
use crate::security::validate_youtube_video_id;

const POSITIVE_CACHE_TTL: Duration = Duration::from_secs(20 * 60);
const NEGATIVE_CACHE_TTL: Duration = Duration::from_secs(5 * 60);
const MAX_CACHE_ENTRIES: usize = 64;
/// Probe well past YouTube's 1,064,960 B (1 MiB + 16 KiB) PO-token free-window boundary.
const PAST_BOUNDARY_MIN_BYTES: u64 = 1_572_864; // 1.5 MiB
const INSTANCE_COOLDOWN: Duration = Duration::from_secs(180);

const DEFAULT_PIPED_INSTANCES: [&str; 4] = [
    "https://pipedapi.kavin.rocks",
    "https://pipedapi.adminforge.de",
    "https://api.piped.private.coffee",
    "https://pipedapi.drgns.space",
];

const DEFAULT_INVIDIOUS_INSTANCES: [&str; 3] = [
    "https://inv.nadeko.net",
    "https://yewtu.be",
    "https://invidious.nerdvpn.de",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamQuality {
    Auto,
    Low,
    Standard,
    High,
}

impl StreamQuality {
    pub fn from_str_opt(s: Option<&str>) -> Self {
        match s.map(|v| v.to_ascii_lowercase()).as_deref() {
            Some("low") => Self::Low,
            Some("standard") => Self::Standard,
            Some("high") => Self::High,
            _ => Self::Auto,
        }
    }

    pub fn max_bps(self) -> Option<u64> {
        match self {
            Self::Low => Some(72_000),
            Self::Standard => Some(144_000),
            Self::High | Self::Auto => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedStream {
    pub url: String,
    pub mime_type: String,
    pub format_label: String,
    pub bitrate_kbps: u32,
    pub content_length: Option<u64>,
    pub loudness_db: Option<f64>,
    pub headers: Vec<(String, String)>,
    pub chunk_size: u64,
    pub source_tier: String,
    pub track_meta: Option<Track>,
}

#[derive(Debug, Clone)]
struct CandidateFormat {
    url: String,
    mime_type: String,
    format_label: String,
    bitrate_bps: u64,
    content_length: Option<u64>,
    is_opus: bool,
    is_aac: bool,
}

enum ProbeOutcome {
    Verified(Option<u64>),
    Failed,
}

#[derive(Clone)]
struct CacheEntry {
    stream: ResolvedStream,
    cached_at: Instant,
}

#[derive(Clone)]
struct NegativeEntry {
    reason: String,
    cached_at: Instant,
}

/// Resilient 5-tier audio stream resolver with HTTP 200/206 probing, single-flight coalescing,
/// positive/negative TTL caching, and health-ranked Piped/Invidious fallback pools.
pub struct StreamResolver {
    innertube: InnerTubeClient,
    media_http: reqwest::Client,
    positive_cache: RwLock<HashMap<(String, StreamQuality), CacheEntry>>,
    negative_cache: RwLock<HashMap<String, NegativeEntry>>,
    inflight: Mutex<HashMap<(String, StreamQuality), Arc<Notify>>>,
    piped_instances: Vec<String>,
    invidious_instances: Vec<String>,
    instance_cooldowns: RwLock<HashMap<String, Instant>>,
}

impl StreamResolver {
    pub fn new(innertube: InnerTubeClient) -> Result<Self> {
        let media_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(25))
            .build()
            .map_err(|e| AppError::Internal(format!("Failed to build media HTTP client: {e}")))?;

        let piped_instances = load_instance_list("AETHER_PIPED_INSTANCES", &DEFAULT_PIPED_INSTANCES);
        let invidious_instances =
            load_instance_list("AETHER_INVIDIOUS_INSTANCES", &DEFAULT_INVIDIOUS_INSTANCES);

        Ok(Self {
            innertube,
            media_http,
            positive_cache: RwLock::new(HashMap::new()),
            negative_cache: RwLock::new(HashMap::new()),
            inflight: Mutex::new(HashMap::new()),
            piped_instances,
            invidious_instances,
            instance_cooldowns: RwLock::new(HashMap::new()),
        })
    }

    pub fn media_http(&self) -> reqwest::Client {
        self.media_http.clone()
    }

    pub async fn invalidate(&self, video_id: &str, quality: StreamQuality) {
        let mut cache = self.positive_cache.write().await;
        cache.remove(&(video_id.to_string(), quality));
    }

    /// Resolves a verified playable audio stream using single-flight coalescing and 5-tier waterfall.
    pub async fn resolve(&self, video_id: &str, quality: StreamQuality) -> Result<ResolvedStream> {
        validate_youtube_video_id(video_id)?;
        let key = (video_id.to_string(), quality);

        loop {
            // 1. Check positive cache
            {
                let guard = self.positive_cache.read().await;
                if let Some(entry) = guard.get(&key) {
                    if entry.cached_at.elapsed() < POSITIVE_CACHE_TTL {
                        return Ok(entry.stream.clone());
                    }
                }
            }

            // 2. Check negative cache
            {
                let guard = self.negative_cache.read().await;
                if let Some(entry) = guard.get(video_id) {
                    if entry.cached_at.elapsed() < NEGATIVE_CACHE_TTL {
                        return Err(AppError::StreamUnavailable(entry.reason.clone()));
                    }
                }
            }

            // 3. Single-flight coalescing
            let maybe_wait = {
                let mut inflight = self.inflight.lock().await;
                if let Some(notify) = inflight.get(&key) {
                    Some(notify.clone())
                } else {
                    inflight.insert(key.clone(), Arc::new(Notify::new()));
                    None
                }
            };

            if let Some(notify) = maybe_wait {
                notify.notified().await;
                continue;
            }

            // We own resolution for `key`
            let result = self.resolve_waterfall(video_id, quality).await;

            match &result {
                Ok(resolved) => {
                    let mut guard = self.positive_cache.write().await;
                    guard.retain(|_, v| v.cached_at.elapsed() < POSITIVE_CACHE_TTL);
                    if guard.len() >= MAX_CACHE_ENTRIES {
                        if let Some(oldest_key) = guard
                            .iter()
                            .min_by_key(|(_, v)| v.cached_at)
                            .map(|(k, _)| k.clone())
                        {
                            guard.remove(&oldest_key);
                        }
                    }
                    guard.insert(
                        key.clone(),
                        CacheEntry {
                            stream: resolved.clone(),
                            cached_at: Instant::now(),
                        },
                    );
                    let mut neg = self.negative_cache.write().await;
                    neg.remove(video_id);
                }
                Err(AppError::StreamUnavailable(reason)) => {
                    // Only negatively cache if permanent unplayability across all tiers
                    if reason.contains("UNPLAYABLE") || reason.contains("ERROR") {
                        let mut neg = self.negative_cache.write().await;
                        neg.insert(
                            video_id.to_string(),
                            NegativeEntry {
                                reason: reason.clone(),
                                cached_at: Instant::now(),
                            },
                        );
                    }
                }
                Err(_) => {}
            }

            // Wake any coalesced waiters
            let waiter = {
                let mut inflight = self.inflight.lock().await;
                inflight.remove(&key)
            };
            if let Some(n) = waiter {
                n.notify_waiters();
            }

            return result;
        }
    }

    async fn resolve_waterfall(
        &self,
        video_id: &str,
        quality: StreamQuality,
    ) -> Result<ResolvedStream> {
        let mut best_meta: Option<Track> = None;
        let mut failure_reasons: Vec<String> = Vec::new();

        // Direct InnerTube waterfall:
        // Tier 1: IOS_PRODUCER (streams full 0->EOF at line rate without 1 MiB PO-token cutoff)
        // Tier 2+: VISIONOS -> ANDROID_VR -> IOS -> ANDROID -> ANDROID_MUSIC -> WEB_REMIX
        let profiles = [
            ClientProfile::IosProducer,
            ClientProfile::VisionOs,
            ClientProfile::AndroidVr,
            ClientProfile::Ios,
            ClientProfile::Android,
            ClientProfile::AndroidMusic,
            ClientProfile::WebRemix,
        ];

        for profile in profiles {
            match self.innertube.player(video_id, profile).await {
                Ok(player_json) => {
                    if best_meta.is_none() {
                        best_meta = parse_track_from_player(&player_json, video_id);
                    }
                    let playability = player_json
                        .pointer("/playabilityStatus/status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("UNKNOWN");
                    let loudness_db = player_json
                        .pointer("/playerConfig/audioConfig/loudnessDb")
                        .and_then(|v| v.as_f64());

                    let candidates = extract_innertube_audio_candidates(&player_json, quality);
                    if candidates.is_empty() {
                        failure_reasons.push(format!("{}:{playability}:no-direct-audio", profile.log_name()));
                        continue;
                    }

                    let headers = profile.media_headers();
                    for cand in candidates.into_iter().take(4) {
                        if let ProbeOutcome::Verified(probed_len) =
                            self.probe_stream(&cand.url, &headers, cand.content_length).await
                        {
                            let chunk_size = compute_chunk_size(&cand.url);
                            let mut meta = best_meta.clone();
                            if let Some(ref mut m) = meta {
                                m.bitrate_kbps = Some((cand.bitrate_bps / 1000) as u32);
                                m.format = Some(cand.format_label.clone());
                            }
                            return Ok(ResolvedStream {
                                url: cand.url,
                                mime_type: cand.mime_type,
                                format_label: cand.format_label,
                                bitrate_kbps: (cand.bitrate_bps / 1000).max(1) as u32,
                                content_length: probed_len.or(cand.content_length),
                                loudness_db,
                                headers,
                                chunk_size,
                                source_tier: profile.tier_name().to_string(),
                                track_meta: meta,
                            });
                        }
                    }
                    failure_reasons.push(format!("{}:probe-failed", profile.log_name()));
                }
                Err(e) => {
                    failure_reasons.push(format!("{}:{e}", profile.log_name()));
                }
            }
        }

        // Tier 5a: Piped API Fallback Pool
        if let Some(mut resolved) = self.try_piped_pool(video_id, quality).await {
            if resolved.track_meta.is_none() {
                resolved.track_meta = best_meta.clone();
            }
            return Ok(resolved);
        }
        failure_reasons.push("piped:exhausted".to_string());

        // Tier 5b: Invidious API Fallback Pool
        if let Some(mut resolved) = self.try_invidious_pool(video_id, quality).await {
            if resolved.track_meta.is_none() {
                resolved.track_meta = best_meta.clone();
            }
            return Ok(resolved);
        }
        failure_reasons.push("invidious:exhausted".to_string());

        Err(AppError::StreamUnavailable(format!(
            "Unable to resolve playable full-length audio stream for '{video_id}' ({})",
            failure_reasons.join("; ")
        )))
    }

    /// Multi-point full-stream probe:
    /// 1) Probes `0..16383` (confirms HTTP 200/206, valid audio Content-Type, and captures `clen`).
    /// 2) When `clen > 65_536`, probes past YouTube's `1,064,960 B` PO-token cutoff at
    ///    `mid = max(1.5 MiB, clen / 2)` (clamped to `clen - 16 KiB`) AND near EOF (`clen - 16 KiB`),
    ///    guaranteeing capped 1 MiB URLs are rejected and never cached!
    async fn probe_stream(
        &self,
        url: &str,
        headers: &[(String, String)],
        known_len: Option<u64>,
    ) -> ProbeOutcome {
        let inferred_len = known_len.or_else(|| extract_clen_from_url(url));
        let head_end = match inferred_len {
            Some(clen) if clen > 0 => 16_383u64.min(clen - 1),
            _ => 16_383u64,
        };

        let Some(head_len) = self.probe_single_range(url, headers, 0, head_end).await else {
            return ProbeOutcome::Failed;
        };
        let total_len = head_len.or(inferred_len);

        if let Some(clen) = total_len {
            if clen > 65_536 {
                let eof_start = clen - 16_384;
                let mid_start = (clen / 2).max(PAST_BOUNDARY_MIN_BYTES).min(eof_start);
                let mid_end = (mid_start + 16_383).min(clen - 1);

                // Must succeed past 1.5 MiB / 50%
                let Some(mid_len) = self
                    .probe_single_range(url, headers, mid_start, mid_end)
                    .await
                else {
                    return ProbeOutcome::Failed;
                };

                // Also verify near EOF if distinct from mid probe
                if eof_start > mid_end + 1 {
                    let Some(eof_len) = self
                        .probe_single_range(url, headers, eof_start, clen - 1)
                        .await
                    else {
                        return ProbeOutcome::Failed;
                    };
                    return ProbeOutcome::Verified(eof_len.or(mid_len).or(total_len));
                }

                return ProbeOutcome::Verified(mid_len.or(total_len));
            }
        }

        ProbeOutcome::Verified(total_len)
    }

    async fn probe_single_range(
        &self,
        url: &str,
        headers: &[(String, String)],
        start: u64,
        end: u64,
    ) -> Option<Option<u64>> {
        let expected_min = (end.saturating_sub(start) + 1).min(8_192);
        let mut req = self
            .media_http
            .get(url)
            .header("Range", format!("bytes={start}-{end}"))
            .header("Accept-Encoding", "identity")
            .timeout(Duration::from_secs(6));
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }

        let mut resp = req.send().await.ok()?;
        let status = resp.status().as_u16();
        if status != 200 && status != 206 {
            return None;
        }

        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let valid_ct = ct.starts_with("audio/")
            || ct.starts_with("application/octet-stream")
            || ct.starts_with("video/mp4")
            || ct.starts_with("video/webm")
            || ct.is_empty();
        if !valid_ct {
            return None;
        }

        let total_from_range = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_total_from_content_range);
        let final_len = total_from_range.or_else(|| {
            if status == 200 {
                resp.content_length()
            } else {
                None
            }
        });

        let mut received: u64 = 0;
        while received < expected_min {
            match tokio::time::timeout(Duration::from_secs(5), resp.chunk()).await {
                Ok(Ok(Some(chunk))) => {
                    received += chunk.len() as u64;
                }
                Ok(Ok(None)) => break,
                _ => return None,
            }
        }

        if received == 0 {
            return None;
        }
        Some(final_len)
    }

    async fn is_instance_healthy(&self, base: &str) -> bool {
        let guard = self.instance_cooldowns.read().await;
        match guard.get(base) {
            Some(failed_at) => failed_at.elapsed() >= INSTANCE_COOLDOWN,
            None => true,
        }
    }

    async fn mark_instance_unhealthy(&self, base: &str) {
        let mut guard = self.instance_cooldowns.write().await;
        guard.insert(base.to_string(), Instant::now());
    }

    async fn try_piped_pool(
        &self,
        video_id: &str,
        quality: StreamQuality,
    ) -> Option<ResolvedStream> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PipedAudioStream {
            url: Option<String>,
            mime_type: Option<String>,
            bitrate: Option<u64>,
            codec: Option<String>,
            content_length: Option<i64>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PipedResp {
            title: Option<String>,
            uploader: Option<String>,
            thumbnail_url: Option<String>,
            duration: Option<i64>,
            #[serde(default)]
            audio_streams: Vec<PipedAudioStream>,
        }

        let headers = vec![(
            "User-Agent".to_string(),
            ClientProfile::WebRemix.user_agent().to_string(),
        )];

        for instance in &self.piped_instances {
            if !self.is_instance_healthy(instance).await {
                continue;
            }
            let url = format!("{}/streams/{video_id}", instance.trim_end_matches('/'));
            let resp = self
                .media_http
                .get(&url)
                .header("User-Agent", ClientProfile::WebRemix.user_agent())
                .timeout(Duration::from_secs(6))
                .send()
                .await;

            let parsed: PipedResp = match resp {
                Ok(r) if r.status().is_success() => match r.json().await {
                    Ok(p) => p,
                    Err(_) => {
                        self.mark_instance_unhealthy(instance).await;
                        continue;
                    }
                },
                _ => {
                    self.mark_instance_unhealthy(instance).await;
                    continue;
                }
            };

            let mut cands: Vec<CandidateFormat> = parsed
                .audio_streams
                .into_iter()
                .filter_map(|s| {
                    let u = s.url?;
                    if !u.starts_with("https://") {
                        return None;
                    }
                    let raw_mime = s.mime_type.unwrap_or_else(|| "audio/mp4".into());
                    let codec = s.codec.unwrap_or_default().to_ascii_lowercase();
                    let (mime_type, format_label, is_opus, is_aac) =
                        classify_audio_mime(&raw_mime, &codec);
                    let clen = s
                        .content_length
                        .filter(|&n| n > 0)
                        .map(|n| n as u64)
                        .or_else(|| extract_clen_from_url(&u));
                    Some(CandidateFormat {
                        url: u,
                        mime_type,
                        format_label,
                        bitrate_bps: s.bitrate.unwrap_or(128_000),
                        content_length: clen,
                        is_opus,
                        is_aac,
                    })
                })
                .collect();

            rank_candidates(&mut cands, quality);

            let track_meta = parsed.title.map(|t| {
                let dur_ms = parsed.duration.unwrap_or(0).max(0) as u64 * 1000;
                let artist = parsed.uploader.unwrap_or_else(|| "Unknown Artist".into());
                Track {
                    video_id: video_id.to_string(),
                    title: t,
                    artist: artist.clone(),
                    artists: vec![ArtistRef {
                        name: artist,
                        browse_id: None,
                    }],
                    album: None,
                    album_id: None,
                    duration_ms: dur_ms,
                    duration_text: if dur_ms > 0 {
                        Some(format_duration_ms(dur_ms))
                    } else {
                        None
                    },
                    thumbnail_url: parsed.thumbnail_url,
                    is_explicit: false,
                    is_video: false,
                    source: "youtube".to_string(),
                    local_id: None,
                    bitrate_kbps: None,
                    format: None,
                }
            });

            for cand in cands.into_iter().take(2) {
                if let ProbeOutcome::Verified(probed_len) =
                    self.probe_stream(&cand.url, &headers, cand.content_length).await
                {
                    return Some(ResolvedStream {
                        chunk_size: compute_chunk_size(&cand.url),
                        url: cand.url,
                        mime_type: cand.mime_type,
                        format_label: cand.format_label,
                        bitrate_kbps: (cand.bitrate_bps / 1000).max(1) as u32,
                        content_length: probed_len.or(cand.content_length),
                        loudness_db: None,
                        headers: headers.clone(),
                        source_tier: "piped".to_string(),
                        track_meta,
                    });
                }
            }
        }
        None
    }

    async fn try_invidious_pool(
        &self,
        video_id: &str,
        quality: StreamQuality,
    ) -> Option<ResolvedStream> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct InvFormat {
            url: Option<String>,
            #[serde(rename = "type")]
            mime_type: Option<String>,
            bitrate: Option<String>,
            clen: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct InvResp {
            title: Option<String>,
            author: Option<String>,
            length_seconds: Option<u64>,
            #[serde(default)]
            adaptive_formats: Vec<InvFormat>,
        }

        let headers = vec![(
            "User-Agent".to_string(),
            ClientProfile::WebRemix.user_agent().to_string(),
        )];

        for instance in &self.invidious_instances {
            if !self.is_instance_healthy(instance).await {
                continue;
            }
            let url = format!(
                "{}/api/v1/videos/{video_id}?fields=adaptiveFormats,title,author,lengthSeconds",
                instance.trim_end_matches('/')
            );
            let resp = self
                .media_http
                .get(&url)
                .header("User-Agent", ClientProfile::WebRemix.user_agent())
                .timeout(Duration::from_secs(6))
                .send()
                .await;

            let parsed: InvResp = match resp {
                Ok(r) if r.status().is_success() => match r.json().await {
                    Ok(p) => p,
                    Err(_) => {
                        self.mark_instance_unhealthy(instance).await;
                        continue;
                    }
                },
                _ => {
                    self.mark_instance_unhealthy(instance).await;
                    continue;
                }
            };

            let mut cands: Vec<CandidateFormat> = parsed
                .adaptive_formats
                .into_iter()
                .filter_map(|f| {
                    let raw_mime = f.mime_type?;
                    if !raw_mime.to_ascii_lowercase().starts_with("audio/") {
                        return None;
                    }
                    let u = f.url?;
                    let full_url = if u.starts_with("https://") {
                        u
                    } else if u.starts_with('/') {
                        format!("{}{u}", instance.trim_end_matches('/'))
                    } else {
                        return None;
                    };
                    let (mime_type, format_label, is_opus, is_aac) =
                        classify_audio_mime(&raw_mime, "");
                    let bitrate = f
                        .bitrate
                        .and_then(|b| b.parse::<u64>().ok())
                        .unwrap_or(128_000);
                    let clen = f
                        .clen
                        .and_then(|c| c.parse::<u64>().ok())
                        .or_else(|| extract_clen_from_url(&full_url));
                    Some(CandidateFormat {
                        url: full_url,
                        mime_type,
                        format_label,
                        bitrate_bps: bitrate,
                        content_length: clen,
                        is_opus,
                        is_aac,
                    })
                })
                .collect();

            rank_candidates(&mut cands, quality);

            let track_meta = parsed.title.map(|t| {
                let dur_ms = parsed.length_seconds.unwrap_or(0) * 1000;
                let artist = parsed.author.unwrap_or_else(|| "Unknown Artist".into());
                Track {
                    video_id: video_id.to_string(),
                    title: t,
                    artist: artist.clone(),
                    artists: vec![ArtistRef {
                        name: artist,
                        browse_id: None,
                    }],
                    album: None,
                    album_id: None,
                    duration_ms: dur_ms,
                    duration_text: if dur_ms > 0 {
                        Some(format_duration_ms(dur_ms))
                    } else {
                        None
                    },
                    thumbnail_url: Some(format!(
                        "https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"
                    )),
                    is_explicit: false,
                    is_video: false,
                    source: "youtube".to_string(),
                    local_id: None,
                    bitrate_kbps: None,
                    format: None,
                }
            });

            for cand in cands.into_iter().take(2) {
                if let ProbeOutcome::Verified(probed_len) =
                    self.probe_stream(&cand.url, &headers, cand.content_length).await
                {
                    return Some(ResolvedStream {
                        chunk_size: compute_chunk_size(&cand.url),
                        url: cand.url,
                        mime_type: cand.mime_type,
                        format_label: cand.format_label,
                        bitrate_kbps: (cand.bitrate_bps / 1000).max(1) as u32,
                        content_length: probed_len.or(cand.content_length),
                        loudness_db: None,
                        headers: headers.clone(),
                        source_tier: "invidious".to_string(),
                        track_meta,
                    });
                }
            }
        }
        None
    }
}

fn load_instance_list(env_var: &str, defaults: &[&str]) -> Vec<String> {
    if let Ok(val) = std::env::var(env_var) {
        let custom: Vec<String> = val
            .split(',')
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| s.starts_with("https://"))
            .collect();
        if !custom.is_empty() {
            return custom;
        }
    }
    defaults.iter().map(|s| (*s).to_string()).collect()
}

fn extract_innertube_audio_candidates(
    player_json: &Value,
    quality: StreamQuality,
) -> Vec<CandidateFormat> {
    let Some(formats) = player_json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(|v| v.as_array())
    else {
        return Vec::new();
    };

    let mut cands: Vec<CandidateFormat> = formats
        .iter()
        .filter_map(|f| {
            // Skip cipher-only streams that lack a direct `url`
            let url = f.get("url").and_then(|v| v.as_str())?.to_string();
            if !url.starts_with("https://") {
                return None;
            }
            let raw_mime = f.get("mimeType").and_then(|v| v.as_str())?;
            if !raw_mime.to_ascii_lowercase().starts_with("audio/") {
                return None;
            }
            // Prefer original audio track if multi-track dubbing exists
            if let Some(audio_track) = f.get("audioTrack") {
                let is_default = audio_track
                    .get("audioIsDefault")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                if !is_default {
                    return None;
                }
            }

            let bitrate_bps = f
                .get("averageBitrate")
                .or_else(|| f.get("bitrate"))
                .and_then(|v| v.as_u64())
                .unwrap_or(128_000);
            let content_length = f
                .get("contentLength")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| f.get("contentLength").and_then(|v| v.as_u64()))
                .or_else(|| extract_clen_from_url(&url));

            let (mime_type, format_label, is_opus, is_aac) = classify_audio_mime(raw_mime, "");
            Some(CandidateFormat {
                url,
                mime_type,
                format_label,
                bitrate_bps,
                content_length,
                is_opus,
                is_aac,
            })
        })
        .collect();

    rank_candidates(&mut cands, quality);
    cands
}

fn classify_audio_mime(raw_mime: &str, codec_hint: &str) -> (String, String, bool, bool) {
    let lower = raw_mime.to_ascii_lowercase();
    let base_mime = lower
        .split(';')
        .next()
        .unwrap_or("audio/mp4")
        .trim()
        .to_string();
    let is_opus = lower.contains("opus") || codec_hint.contains("opus") || base_mime == "audio/webm";
    let is_aac = lower.contains("mp4a") || codec_hint.contains("mp4a") || base_mime == "audio/mp4";
    let label = if is_opus {
        "OPUS"
    } else if is_aac {
        "AAC"
    } else {
        "AUDIO"
    }
    .to_string();
    (base_mime, label, is_opus, is_aac)
}

fn rank_candidates(cands: &mut Vec<CandidateFormat>, quality: StreamQuality) {
    if cands.is_empty() {
        return;
    }

    if let Some(ceiling) = quality.max_bps() {
        let under: Vec<CandidateFormat> = cands
            .iter()
            .filter(|c| c.bitrate_bps <= ceiling)
            .cloned()
            .collect();
        if !under.is_empty() {
            *cands = under;
        } else {
            // None under ceiling: pick lowest bitrate first
            cands.sort_by_key(|c| c.bitrate_bps);
            return;
        }
    }

    // Score: highest effective bitrate + AAC/M4A compatibility & googlevideo reliability bonus
    cands.sort_by(|a, b| {
        let score = |c: &CandidateFormat| -> u64 {
            let bonus = if c.is_aac {
                20_000
            } else if c.is_opus {
                10_000
            } else {
                0
            };
            c.bitrate_bps.saturating_add(bonus)
        };
        score(b).cmp(&score(a))
    });
}

/// Computes optimal upstream Range chunk cap to defeat googlevideo throttling (§3.3).
pub fn compute_chunk_size(raw_url: &str) -> u64 {
    let Ok(parsed) = Url::parse(raw_url) else {
        return 1_048_576;
    };
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if host.ends_with("googlevideo.com") {
        let client_param = parsed
            .query_pairs()
            .find(|(k, _)| k == "c")
            .map(|(_, v)| v.to_ascii_uppercase())
            .unwrap_or_default();
        if client_param == "ANDROID_VR" || client_param.starts_with("TVHTML5_SIMPLY") {
            524_288 // 512 KiB
        } else {
            1_048_576 // 1 MiB
        }
    } else {
        2_097_152 // 2 MiB for proxy instances
    }
}

fn extract_clen_from_url(raw_url: &str) -> Option<u64> {
    let parsed = Url::parse(raw_url).ok()?;
    parsed
        .query_pairs()
        .find(|(k, _)| k == "clen")
        .and_then(|(_, v)| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
}

fn parse_total_from_content_range(header: &str) -> Option<u64> {
    let (_, total_part) = header.rsplit_once('/')?;
    total_part.trim().parse::<u64>().ok().filter(|&n| n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_googlevideo_chunk_sizes() {
        assert_eq!(
            compute_chunk_size("https://rr1---sn-test.googlevideo.com/videoplayback?c=ANDROID_VR&clen=12345"),
            524_288
        );
        assert_eq!(
            compute_chunk_size("https://rr1---sn-test.googlevideo.com/videoplayback?c=IOS&clen=12345"),
            1_048_576
        );
        assert_eq!(
            compute_chunk_size("https://pipedproxy.example.com/videoplayback?clen=12345"),
            2_097_152
        );
    }

    #[test]
    fn parses_content_range_total() {
        assert_eq!(
            parse_total_from_content_range("bytes 1048576-1081343/4567890"),
            Some(4_567_890)
        );
        assert_eq!(parse_total_from_content_range("bytes 0-100/*"), None);
    }
}
