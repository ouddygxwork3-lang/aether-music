use aether_core::error::AppError;
use aether_core::models::{ArtistRef, StreamInfo, Track, TrackResolveResponse};
use aether_core::security::validate_youtube_video_id;
use aether_core::stream::{
    create_chunked_stream, open_upstream_slice, parse_range_header, StreamQuality,
};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use crate::{ApiResult, AppState};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackQuery {
    pub include_radio: Option<bool>,
    pub quality: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StreamQuery {
    pub quality: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ArtworkQuery {
    pub url: String,
    pub size: Option<u32>,
}

pub async fn track_detail(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
    Query(q): Query<TrackQuery>,
) -> ApiResult<Json<TrackResolveResponse>> {
    validate_youtube_video_id(&video_id)?;

    let quality = StreamQuality::from_str_opt(q.quality.as_deref());
    let include_radio = q.include_radio.unwrap_or(true);
    let lang = state
        .core
        .db
        .get_settings()
        .map(|s| s.language)
        .unwrap_or_else(|_| "en".to_string());

    let (stream_res, radio_res) = tokio::join!(
        state.core.stream_resolver.resolve(&video_id, quality),
        async {
            if include_radio {
                state
                    .core
                    .innertube
                    .next_radio(&video_id, Some(&lang))
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        }
    );

    let resolved = stream_res?;
    let track = resolved.track_meta.clone().unwrap_or_else(|| Track {
        video_id: video_id.clone(),
        title: video_id.clone(),
        artist: "Unknown Artist".to_string(),
        artists: vec![ArtistRef {
            name: "Unknown Artist".to_string(),
            browse_id: None,
        }],
        album: None,
        album_id: None,
        duration_ms: 0,
        duration_text: None,
        thumbnail_url: Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
        is_explicit: false,
        is_video: false,
        source: "youtube".to_string(),
        local_id: None,
        bitrate_kbps: Some(resolved.bitrate_kbps),
        format: Some(resolved.format_label.clone()),
    });

    let stream = StreamInfo {
        url: format!("/api/stream/{video_id}"),
        mime_type: resolved.mime_type,
        bitrate_kbps: resolved.bitrate_kbps,
        content_length: resolved.content_length,
        loudness_db: resolved.loudness_db,
        source_tier: resolved.source_tier,
    };

    Ok(Json(TrackResolveResponse {
        track,
        stream,
        radio: radio_res,
    }))
}

/// Chunked upstream Range streaming proxy (`/api/stream/:videoId`) supporting full HTTP 206 seeking.
pub async fn stream_audio(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
    Query(q): Query<StreamQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    validate_youtube_video_id(&video_id)?;

    let quality_str = match q.quality {
        Some(v) => Some(v),
        None => state
            .core
            .db
            .get_settings()
            .ok()
            .map(|s| s.audio_quality),
    };
    let quality = StreamQuality::from_str_opt(quality_str.as_deref());
    let resolved = state.core.stream_resolver.resolve(&video_id, quality).await?;

    let range_header = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());

    let mime_hv = HeaderValue::from_str(&resolved.mime_type)
        .unwrap_or_else(|_| HeaderValue::from_static("audio/mp4"));
    let tier_hv = HeaderValue::from_str(&resolved.source_tier)
        .unwrap_or_else(|_| HeaderValue::from_static("unknown"));
    let bitrate_hv = HeaderValue::from_str(&resolved.bitrate_kbps.to_string())
        .unwrap_or_else(|_| HeaderValue::from_static("128"));

    if let Some(total) = resolved.content_length {
        if total == 0 {
            return Err(AppError::StreamUnavailable("Upstream audio has zero length".into()).into());
        }

        let (status, start, end) = if let Some(rh) = range_header {
            let (s, e) = parse_range_header(rh, total)?;
            (StatusCode::PARTIAL_CONTENT, s, e)
        } else {
            (StatusCode::OK, 0, total - 1)
        };

        // Pre-open the very first upstream slice BEFORE sending 206/200 headers.
        // If a cached URL has expired or returns 403/410, invalidate and re-resolve once!
        let mut active_resolved = resolved;
        let media_http = state.core.stream_resolver.media_http();
        let first_slice_end = (start + active_resolved.chunk_size.max(65_536) - 1).min(end);
        let first_resp = match open_upstream_slice(&media_http, &active_resolved, start, first_slice_end).await {
            Ok(r) => r,
            Err((code, msg)) => {
                if code == 403 || code == 410 || code == 404 {
                    state.core.stream_resolver.invalidate(&video_id, quality).await;
                    active_resolved = state.core.stream_resolver.resolve(&video_id, quality).await?;
                    let retry_end = (start + active_resolved.chunk_size.max(65_536) - 1).min(end);
                    open_upstream_slice(&media_http, &active_resolved, start, retry_end)
                        .await
                        .map_err(|(_, m)| AppError::StreamUnavailable(m))?
                } else {
                    return Err(AppError::StreamUnavailable(msg).into());
                }
            }
        };

        let effective_first_end = (start + active_resolved.chunk_size.max(65_536) - 1).min(end);
        let len = end - start + 1;
        let byte_stream = create_chunked_stream(
            media_http,
            state.core.stream_resolver.clone(),
            video_id,
            quality,
            active_resolved,
            start,
            end,
            Some((first_resp, effective_first_end)),
        );

        let mut builder = Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, mime_hv)
            .header(header::CONTENT_LENGTH, len.to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(HeaderName::from_static("x-aether-stream-source"), tier_hv)
            .header(HeaderName::from_static("x-aether-bitrate-kbps"), bitrate_hv);

        if status == StatusCode::PARTIAL_CONTENT {
            builder = builder.header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total}"),
            );
        }

        let resp = builder
            .body(Body::from_stream(byte_stream))
            .map_err(|e| AppError::Internal(format!("Failed to construct audio response: {e}")))?;
        return Ok(resp);
    }

    // Fallback when upstream omits Content-Length: direct streaming passthrough
    let mut req = state.core.stream_resolver.media_http().get(&resolved.url);
    for (k, v) in &resolved.headers {
        req = req.header(k.as_str(), v.as_str());
    }
    if let Some(rh) = range_header {
        req = req.header(header::RANGE, rh);
    }
    let upstream = req
        .send()
        .await
        .map_err(|e| AppError::UpstreamError(format!("Audio passthrough failed: {e}")))?;
    if !upstream.status().is_success() {
        state.core.stream_resolver.invalidate(&video_id, quality).await;
        return Err(AppError::StreamUnavailable(format!(
            "Upstream audio returned HTTP {}",
            upstream.status()
        ))
        .into());
    }

    let status = StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::OK);
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime_hv)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(HeaderName::from_static("x-aether-stream-source"), tier_hv)
        .header(HeaderName::from_static("x-aether-bitrate-kbps"), bitrate_hv);
    if let Some(cl) = upstream.headers().get(header::CONTENT_LENGTH) {
        builder = builder.header(header::CONTENT_LENGTH, cl.clone());
    }
    if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
        builder = builder.header(header::CONTENT_RANGE, cr.clone());
    }

    let resp = builder
        .body(Body::from_stream(upstream.bytes_stream()))
        .map_err(|e| AppError::Internal(format!("Failed to build passthrough response: {e}")))?;
    Ok(resp)
}

/// Safe SSRF-hardened artwork proxy (`/api/artwork?url=...&size=...`).
pub async fn artwork_proxy(
    State(state): State<AppState>,
    Query(q): Query<ArtworkQuery>,
) -> ApiResult<impl IntoResponse> {
    let (bytes, content_type) = state.core.artwork.fetch(&q.url, q.size).await?;
    let ct_hv = HeaderValue::from_str(&content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("image/jpeg"));

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, ct_hv),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=86400"),
            ),
            (
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        bytes,
    ))
}
