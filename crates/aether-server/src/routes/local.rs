use aether_core::error::AppError;
use aether_core::models::LocalTrackRecord;
use aether_core::stream::{open_local_range_stream, parse_range_header};
use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::{ApiResult, AppState};

#[derive(Debug, Serialize)]
pub struct LocalTracksResponse {
    pub tracks: Vec<LocalTrackRecord>,
}

#[derive(Debug, Serialize)]
pub struct DeletedLocalResponse {
    pub deleted: bool,
    pub id: String,
}

pub async fn upload_local(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<LocalTracksResponse>)> {
    let mut uploaded = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Invalid multipart payload: {e}")))?
    {
        let file_name = field
            .file_name()
            .map(str::to_string)
            .unwrap_or_else(|| "audio.mp3".to_string());
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::BadRequest(format!("Failed reading uploaded file: {e}")))?;

        let record = state.core.local_audio.ingest_upload(&file_name, data).await?;
        uploaded.push(record);
    }

    if uploaded.is_empty() {
        return Err(AppError::BadRequest("No audio files were provided in upload".into()).into());
    }

    Ok((
        StatusCode::CREATED,
        Json(LocalTracksResponse { tracks: uploaded }),
    ))
}

pub async fn list_local_tracks(
    State(state): State<AppState>,
) -> ApiResult<Json<LocalTracksResponse>> {
    let tracks = state.core.local_audio.list_tracks()?;
    Ok(Json(LocalTracksResponse { tracks }))
}

pub async fn stream_local(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let target = state.core.local_audio.resolve_stream_target(&id).await?;
    let total = target.file_size;
    if total == 0 {
        return Err(AppError::NotFound("Local audio file is empty".into()).into());
    }

    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let (status, start, end) = if let Some(rh) = range_header {
        let (s, e) = parse_range_header(rh, total)?;
        (StatusCode::PARTIAL_CONTENT, s, e)
    } else {
        (StatusCode::OK, 0, total - 1)
    };

    let len = end - start + 1;
    let stream = open_local_range_stream(target.path, start, end).await?;

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, target.mime_type)
        .header(header::CONTENT_LENGTH, len.to_string())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");

    if status == StatusCode::PARTIAL_CONTENT {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }

    let resp = builder
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Internal(format!("Failed to build local audio response: {e}")))?;
    Ok(resp)
}

pub async fn local_artwork(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<impl IntoResponse> {
    let art = state.core.local_audio.load_artwork(&id).await?;
    let ct = HeaderValue::from_str(&art.mime_type)
        .unwrap_or_else(|_| HeaderValue::from_static("image/jpeg"));

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, ct),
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
        art.bytes,
    ))
}

pub async fn delete_local(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<DeletedLocalResponse>> {
    let deleted_id = state.core.local_audio.delete_track(&id).await?;
    Ok(Json(DeletedLocalResponse {
        deleted: true,
        id: deleted_id,
    }))
}
