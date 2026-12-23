use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use once_cell::sync::Lazy;
use regex::Regex;
use reqwest::redirect::Policy;
use tokio::sync::RwLock;

use crate::error::{AppError, Result};
use crate::security::{validate_artwork_url_with_dns, MAX_ARTWORK_BYTES};

const CACHE_TTL: Duration = Duration::from_secs(3600);
const MAX_CACHE_ENTRIES: usize = 128;
const MAX_CACHE_TOTAL_BYTES: usize = 32 * 1024 * 1024; // 32 MiB

static GOOGLE_SIZE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"=w\d+-h\d+[^/?&]*$|=s\d+[^/?&]*$").expect("valid google size regex"));

#[derive(Clone)]
pub struct CachedArtwork {
    pub bytes: Bytes,
    pub content_type: String,
    cached_at: Instant,
}

#[derive(Clone)]
pub struct ArtworkProxy {
    http: reqwest::Client,
    cache: Arc<RwLock<HashMap<String, CachedArtwork>>>,
}

impl ArtworkProxy {
    pub fn new() -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36")
            .redirect(Policy::none())
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| AppError::Internal(format!("Failed to build artwork HTTP client: {e}")))?;

        Ok(Self {
            http,
            cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Rewrites `googleusercontent.com` size suffix when an explicit `?size=` hint is provided.
    fn normalize_url_size(raw_url: &str, size: Option<u32>) -> String {
        let Some(px) = size else {
            return raw_url.to_string();
        };
        let clamped = px.clamp(64, 1440);
        if raw_url.contains("googleusercontent.com/") {
            if GOOGLE_SIZE_RE.is_match(raw_url) {
                return GOOGLE_SIZE_RE
                    .replace(raw_url, format!("=w{clamped}-h{clamped}-l90-rj"))
                    .into_owned();
            }
        }
        raw_url.to_string()
    }

    /// Validates, fetches (with SSRF DNS checks & re-validated redirects), and caches artwork bytes.
    pub async fn fetch(&self, raw_url: &str, size: Option<u32>) -> Result<(Bytes, String)> {
        let target_url_str = Self::normalize_url_size(raw_url.trim(), size);

        // Always validate URL + DNS first (even before cache hit, so non-allowlisted URLs always 403).
        let (mut current_url, _) = validate_artwork_url_with_dns(&target_url_str).await?;
        let cache_key = current_url.to_string();

        // Check in-memory cache
        {
            let guard = self.cache.read().await;
            if let Some(entry) = guard.get(&cache_key) {
                if entry.cached_at.elapsed() < CACHE_TTL {
                    return Ok((entry.bytes.clone(), entry.content_type.clone()));
                }
            }
        }

        // Fetch with manual SSRF-validated redirects (max 2 hops)
        let mut resp = None;
        for _hop in 0..=2 {
            let r = self
                .http
                .get(current_url.clone())
                .header("Accept", "image/webp,image/jpeg,image/png,image/*;q=0.8")
                .send()
                .await
                .map_err(|e| AppError::UpstreamError(format!("Artwork fetch failed: {e}")))?;

            if r.status().is_redirection() {
                let loc = r
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| AppError::ForbiddenHost("Redirect missing Location".into()))?;
                let next_url = current_url
                    .join(loc)
                    .map_err(|_| AppError::ForbiddenHost("Invalid redirect URL".into()))?;
                let (validated, _) = validate_artwork_url_with_dns(next_url.as_str()).await?;
                current_url = validated;
                continue;
            }
            resp = Some(r);
            break;
        }

        let resp = resp.ok_or_else(|| {
            AppError::UpstreamError("Too many redirects while fetching artwork".into())
        })?;

        if !resp.status().is_success() {
            return Err(AppError::UpstreamError(format!(
                "Artwork upstream returned HTTP {}",
                resp.status()
            )));
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        if !content_type.starts_with("image/") {
            return Err(AppError::UpstreamError(format!(
                "Artwork upstream returned non-image Content-Type '{content_type}'"
            )));
        }

        if let Some(clen) = resp.content_length() {
            if clen as usize > MAX_ARTWORK_BYTES {
                return Err(AppError::PayloadTooLarge(
                    "Upstream artwork exceeds 10 MiB limit".into(),
                ));
            }
        }

        let mut buf = Vec::with_capacity(
            resp.content_length()
                .map(|c| (c as usize).min(MAX_ARTWORK_BYTES))
                .unwrap_or(64 * 1024),
        );
        let mut resp = resp;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| AppError::UpstreamError(format!("Artwork stream read failed: {e}")))?
        {
            if buf.len() + chunk.len() > MAX_ARTWORK_BYTES {
                return Err(AppError::PayloadTooLarge(
                    "Upstream artwork exceeds 10 MiB limit".into(),
                ));
            }
            buf.extend_from_slice(&chunk);
        }

        let bytes = Bytes::from(buf);

        // Insert into bounded cache
        {
            let mut guard = self.cache.write().await;
            guard.retain(|_, v| v.cached_at.elapsed() < CACHE_TTL);
            let total_bytes: usize = guard.values().map(|v| v.bytes.len()).sum();
            if guard.len() >= MAX_CACHE_ENTRIES || total_bytes + bytes.len() > MAX_CACHE_TOTAL_BYTES
            {
                // Evict oldest half
                let mut by_age: Vec<(String, Instant)> = guard
                    .iter()
                    .map(|(k, v)| (k.clone(), v.cached_at))
                    .collect();
                by_age.sort_by_key(|(_, ts)| *ts);
                let evict_count = (by_age.len() / 2).max(1);
                for (k, _) in by_age.into_iter().take(evict_count) {
                    guard.remove(&k);
                }
            }
            guard.insert(
                cache_key,
                CachedArtwork {
                    bytes: bytes.clone(),
                    content_type: content_type.clone(),
                    cached_at: Instant::now(),
                },
            );
        }

        Ok((bytes, content_type))
    }
}
