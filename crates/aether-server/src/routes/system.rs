use std::path::PathBuf;
use std::time::SystemTime;

use aether_core::error::AppError;
use aether_core::models::{
    ApkInfoResponse, AppSettings, AppSettingsPatch, HealthCapabilities, HealthResponse,
};
use aether_core::security::sanitize_download_filename;
use aether_core::stream::open_local_range_stream;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{detect_lan_ip, ApiResult, AppState, CachedApkMeta};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_APK_STEM: &str = concat!("Aether-v", env!("CARGO_PKG_VERSION"), "-arm64-v8a");
const DEFAULT_APK_NAME: &str = concat!("Aether-v", env!("CARGO_PKG_VERSION"), "-arm64-v8a.apk");

pub async fn health(State(state): State<AppState>) -> ApiResult<Json<HealthResponse>> {
    let apk_available = inspect_apk(&state).await.is_some();
    let platform = if state.config.is_android || cfg!(target_os = "android") {
        "android"
    } else {
        "desktop"
    }
    .to_string();

    Ok(Json(HealthResponse {
        status: "ok".to_string(),
        app: "aether".to_string(),
        version: VERSION.to_string(),
        uptime_seconds: state.started_at.elapsed().as_secs(),
        platform,
        os: std::env::consts::OS.to_string(),
        lan_ip: if state.config.is_android {
            None
        } else {
            detect_lan_ip()
        },
        apk_available,
        capabilities: HealthCapabilities {
            innertube: true,
            piped_fallback: true,
            local_audio: true,
            apk_hub: true,
        },
    }))
}

pub async fn get_settings(State(state): State<AppState>) -> ApiResult<Json<AppSettings>> {
    let settings = state.core.db.get_settings()?;
    Ok(Json(settings))
}

pub async fn put_settings(
    State(state): State<AppState>,
    Json(patch): Json<AppSettingsPatch>,
) -> ApiResult<Json<AppSettings>> {
    let updated = state.core.db.update_settings(patch)?;
    Ok(Json(updated))
}

/// What `/api/state/{key}` stores. The Android app keeps it here because its engine gets a new port,
/// and with it an empty `localStorage`, at every launch.
const STATE_KEYS: [&str; 1] = ["recent_searches"];

#[derive(Debug, Serialize, Deserialize)]
pub struct StateValue {
    pub value: serde_json::Value,
}

fn known_state_key(key: &str) -> ApiResult<&str> {
    if STATE_KEYS.contains(&key) {
        Ok(key)
    } else {
        Err(AppError::NotFound("Unknown state key".into()).into())
    }
}

pub async fn get_state(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> ApiResult<Json<StateValue>> {
    let value = state.core.db.get_ui_state(known_state_key(&key)?)?;
    Ok(Json(StateValue { value }))
}

pub async fn put_state(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(body): Json<StateValue>,
) -> ApiResult<Json<StateValue>> {
    state.core.db.set_ui_state(known_state_key(&key)?, &body.value)?;
    Ok(Json(body))
}

pub async fn apk_info(State(state): State<AppState>) -> ApiResult<Json<ApkInfoResponse>> {
    if let Some(meta) = inspect_apk(&state).await {
        return Ok(Json(ApkInfoResponse {
            available: true,
            version: meta.version,
            version_code: meta.version_code,
            file_name: Some(meta.file_name),
            size_bytes: Some(meta.size_bytes),
            sha256: Some(meta.sha256),
            built_at: Some(meta.modified_iso.clone()),
            modified_at: Some(meta.modified_iso),
            min_sdk: 26,
            target_sdk: 35,
            abis: vec!["arm64-v8a".to_string()],
            download_url: "/api/apk/download".to_string(),
        }));
    }

    Ok(Json(ApkInfoResponse {
        available: false,
        version: VERSION.to_string(),
        version_code: version_code_of(VERSION).unwrap_or_default(),
        file_name: None,
        size_bytes: None,
        sha256: None,
        built_at: None,
        modified_at: None,
        min_sdk: 26,
        target_sdk: 35,
        abis: vec!["arm64-v8a".to_string()],
        download_url: "/api/apk/download".to_string(),
    }))
}

pub async fn apk_download(State(state): State<AppState>) -> ApiResult<Response> {
    let meta = inspect_apk(&state).await.ok_or_else(|| {
        AppError::NotFound("No compiled Android APK is currently available in apk_dir".into())
    })?;

    if meta.size_bytes == 0 {
        return Err(AppError::NotFound("APK file is empty".into()).into());
    }

    let safe_name = sanitize_download_filename(
        meta.file_name.trim_end_matches(".apk"),
        DEFAULT_APK_STEM,
    );
    let disp = format!("attachment; filename=\"{safe_name}.apk\"");
    let stream = open_local_range_stream(meta.path, 0, meta.size_bytes - 1).await?;

    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/vnd.android.package-archive"),
        )
        .header(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&disp).unwrap_or_else(|_| {
                HeaderValue::from_static(concat!(
                    "attachment; filename=\"Aether-v",
                    env!("CARGO_PKG_VERSION"),
                    "-arm64-v8a.apk\""
                ))
            }),
        )
        .header(header::CONTENT_LENGTH, meta.size_bytes.to_string())
        .header(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        )
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Internal(format!("Failed to build APK stream response: {e}")))?;

    Ok(resp)
}

/// Scans `config.apk_dir` for the newest `*.apk` and caches its SHA-256 checksum by `(path, size, mtime)`.
pub async fn inspect_apk(state: &AppState) -> Option<CachedApkMeta> {
    let apk_dir = state.config.apk_dir.as_ref()?;
    let candidate = find_latest_apk(apk_dir)?;
    let fs_meta = tokio::fs::metadata(&candidate).await.ok()?;
    let size_bytes = fs_meta.len();
    let modified = fs_meta.modified().ok();

    // Check cache validity
    {
        let guard = state.apk_cache.read().await;
        if let Some(cached) = guard.as_ref() {
            if cached.path == candidate
                && cached.size_bytes == size_bytes
                && cached.modified == modified
            {
                return Some(cached.clone());
            }
        }
    }

    // Compute SHA-256 on blocking thread pool
    let hash_path = candidate.clone();
    let sha256 = tokio::task::spawn_blocking(move || compute_file_sha256(&hash_path))
        .await
        .ok()??;

    let file_name = candidate
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(DEFAULT_APK_NAME)
        .to_string();

    let version = extract_version_from_filename(&file_name)
        .unwrap_or_else(|| VERSION.to_string());
    let version_code = version_code_of(&version)
        .or_else(|| version_code_of(VERSION))
        .unwrap_or_default();
    let modified_iso = modified
        .map(|st| DateTime::<Utc>::from(st).to_rfc3339())
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    let meta = CachedApkMeta {
        path: candidate,
        file_name,
        size_bytes,
        modified,
        sha256,
        version,
        version_code,
        modified_iso,
    };

    let mut guard = state.apk_cache.write().await;
    *guard = Some(meta.clone());
    Some(meta)
}

fn find_latest_apk(dir: &PathBuf) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut apks: Vec<(PathBuf, Option<SystemTime>)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("apk"))
                    .unwrap_or(false)
            {
                let mtime = entry.metadata().ok().and_then(|m| m.modified().ok());
                Some((path, mtime))
            } else {
                None
            }
        })
        .collect();

    if apks.is_empty() {
        return None;
    }

    apks.sort_by(|a, b| b.1.cmp(&a.1));
    Some(apks.remove(0).0)
}

fn compute_file_sha256(path: &PathBuf) -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

fn extract_version_from_filename(name: &str) -> Option<String> {
    // e.g. "Aether-v1.0.0-arm64-v8a.apk" -> "1.0.0"
    let idx = name.find("-v").or_else(|| name.find("_v"))?;
    let rest = &name[idx + 2..];
    let ver: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if ver.contains('.') {
        Some(ver)
    } else {
        None
    }
}

/// Android `versionCode` for a `major.minor.patch` version (same formula as `build.gradle.kts`).
fn version_code_of(version: &str) -> Option<u32> {
    let parts: Vec<u32> = version
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let &[major, minor, patch] = parts.as_slice() else {
        return None;
    };
    major
        .checked_mul(10_000)?
        .checked_add(minor.checked_mul(100)?)?
        .checked_add(patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_code_matches_the_android_formula() {
        assert_eq!(version_code_of("1.0.1"), Some(10_001));
        assert_eq!(version_code_of("2.13.4"), Some(21_304));
        assert_eq!(version_code_of("1.0"), None);
    }
}
