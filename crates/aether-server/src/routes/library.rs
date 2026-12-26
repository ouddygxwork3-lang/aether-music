use aether_core::error::AppError;
use aether_core::models::{
    HistoryEntry, LikesResponse, PlaylistDetail, PlaylistImportResult, PlaylistSummary,
    ReplayResponse, Track,
};
use aether_core::security::sanitize_download_filename;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::{ApiResult, AppState};

// -----------------------------------------------------------------------------
// Likes
// -----------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct LikeTrackBody {
    pub track: Track,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LikeToggleResponse {
    pub liked: bool,
    pub video_id: String,
}

pub async fn get_likes(State(state): State<AppState>) -> ApiResult<Json<LikesResponse>> {
    let res = state.core.db.list_likes()?;
    Ok(Json(res))
}

pub async fn post_like(
    State(state): State<AppState>,
    Json(body): Json<LikeTrackBody>,
) -> ApiResult<Json<LikeToggleResponse>> {
    let video_id = state.core.db.like_track(&body.track)?;
    Ok(Json(LikeToggleResponse {
        liked: true,
        video_id,
    }))
}

pub async fn delete_like(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
) -> ApiResult<Json<LikeToggleResponse>> {
    let id = state.core.db.unlike_track(&video_id)?;
    Ok(Json(LikeToggleResponse {
        liked: false,
        video_id: id,
    }))
}

// -----------------------------------------------------------------------------
// Playlists
// -----------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct PlaylistsListResponse {
    pub playlists: Vec<PlaylistSummary>,
}

#[derive(Debug, Serialize)]
pub struct PlaylistWrapperResponse {
    pub playlist: PlaylistDetail,
}

#[derive(Debug, Deserialize)]
pub struct CreatePlaylistBody {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePlaylistBody {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddPlaylistTracksBody {
    #[serde(default)]
    pub tracks: Vec<Track>,
    pub track: Option<Track>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReorderPlaylistBody {
    pub ordered_entry_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum ImportPlaylistBody {
    Envelope {
        format: String,
        content: String,
        name: Option<String>,
    },
    DirectJson(serde_json::Value),
}

#[derive(Debug, Serialize)]
pub struct DeletedIdResponse {
    pub deleted: bool,
    pub id: String,
}

pub async fn list_playlists(
    State(state): State<AppState>,
) -> ApiResult<Json<PlaylistsListResponse>> {
    let playlists = state.core.db.list_playlists()?;
    Ok(Json(PlaylistsListResponse { playlists }))
}

pub async fn create_playlist(
    State(state): State<AppState>,
    Json(body): Json<CreatePlaylistBody>,
) -> ApiResult<(StatusCode, Json<PlaylistWrapperResponse>)> {
    let playlist =
        state
            .core
            .db
            .create_playlist(&body.name, body.description.as_deref(), &body.tracks)?;
    Ok((
        StatusCode::CREATED,
        Json(PlaylistWrapperResponse { playlist }),
    ))
}

pub async fn get_playlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<PlaylistWrapperResponse>> {
    let playlist = state.core.db.get_playlist(&id)?;
    Ok(Json(PlaylistWrapperResponse { playlist }))
}

pub async fn update_playlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdatePlaylistBody>,
) -> ApiResult<Json<PlaylistWrapperResponse>> {
    let playlist =
        state
            .core
            .db
            .update_playlist(&id, body.name.as_deref(), body.description.as_deref())?;
    Ok(Json(PlaylistWrapperResponse { playlist }))
}

pub async fn delete_playlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<DeletedIdResponse>> {
    let deleted_id = state.core.db.delete_playlist(&id)?;
    Ok(Json(DeletedIdResponse {
        deleted: true,
        id: deleted_id,
    }))
}

pub async fn add_playlist_tracks(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut body): Json<AddPlaylistTracksBody>,
) -> ApiResult<Json<PlaylistWrapperResponse>> {
    if let Some(single) = body.track {
        body.tracks.push(single);
    }
    let playlist = state.core.db.add_playlist_tracks(&id, &body.tracks)?;
    Ok(Json(PlaylistWrapperResponse { playlist }))
}

pub async fn remove_playlist_track(
    State(state): State<AppState>,
    Path((id, entry_id)): Path<(String, String)>,
) -> ApiResult<Json<PlaylistWrapperResponse>> {
    let playlist = state.core.db.remove_playlist_track(&id, &entry_id)?;
    Ok(Json(PlaylistWrapperResponse { playlist }))
}

pub async fn reorder_playlist_tracks(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ReorderPlaylistBody>,
) -> ApiResult<Json<PlaylistWrapperResponse>> {
    let playlist = state
        .core
        .db
        .reorder_playlist_tracks(&id, &body.ordered_entry_ids)?;
    Ok(Json(PlaylistWrapperResponse { playlist }))
}

pub async fn export_playlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<ExportQuery>,
) -> ApiResult<Response> {
    let fmt = q
        .format
        .as_deref()
        .unwrap_or("json")
        .to_ascii_lowercase();
    match fmt.as_str() {
        "m3u8" | "m3u" => {
            let (name, m3u8) = state.core.db.export_playlist_m3u8(&id)?;
            let safe = sanitize_download_filename(&name, "playlist");
            let disp = format!("attachment; filename=\"{safe}.m3u8\"");
            let resp = (
                StatusCode::OK,
                [
                    (
                        header::CONTENT_TYPE,
                        HeaderValue::from_static("audio/x-mpegurl; charset=utf-8"),
                    ),
                    (
                        header::CONTENT_DISPOSITION,
                        HeaderValue::from_str(&disp)
                            .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"playlist.m3u8\"")),
                    ),
                    (
                        header::X_CONTENT_TYPE_OPTIONS,
                        HeaderValue::from_static("nosniff"),
                    ),
                ],
                m3u8,
            )
                .into_response();
            Ok(resp)
        }
        "json" => {
            let exported = state.core.db.export_playlist_json(&id)?;
            let safe = sanitize_download_filename(&exported.name, "playlist");
            let disp = format!("attachment; filename=\"{safe}.aether.json\"");
            let json_bytes = serde_json::to_vec_pretty(&exported).map_err(AppError::from)?;
            let resp = (
                StatusCode::OK,
                [
                    (
                        header::CONTENT_TYPE,
                        HeaderValue::from_static("application/json; charset=utf-8"),
                    ),
                    (
                        header::CONTENT_DISPOSITION,
                        HeaderValue::from_str(&disp)
                            .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"playlist.aether.json\"")),
                    ),
                    (
                        header::X_CONTENT_TYPE_OPTIONS,
                        HeaderValue::from_static("nosniff"),
                    ),
                ],
                json_bytes,
            )
                .into_response();
            Ok(resp)
        }
        other => Err(AppError::BadRequest(format!(
            "Unsupported export format '{other}': expected 'json' or 'm3u8'"
        ))
        .into()),
    }
}

pub async fn import_playlist(
    State(state): State<AppState>,
    Json(body): Json<ImportPlaylistBody>,
) -> ApiResult<(StatusCode, Json<PlaylistImportResult>)> {
    let result = match body {
        ImportPlaylistBody::Envelope {
            format,
            content,
            name,
        } => state
            .core
            .db
            .import_playlist(&format, &content, name.as_deref())?,
        ImportPlaylistBody::DirectJson(val) => {
            let serialized = serde_json::to_string(&val).map_err(AppError::from)?;
            state.core.db.import_playlist("json", &serialized, None)?
        }
    };
    Ok((StatusCode::CREATED, Json(result)))
}

// -----------------------------------------------------------------------------
// History & Replay
// -----------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct HistoryListResponse {
    pub entries: Vec<HistoryEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordHistoryBody {
    pub track: Track,
    #[serde(default)]
    pub played_ms: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordHistoryResponse {
    pub id: i64,
    pub played_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHistoryBody {
    pub played_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct UpdatedBoolResponse {
    pub updated: bool,
}

#[derive(Debug, Serialize)]
pub struct DeletedBoolResponse {
    pub deleted: bool,
}

#[derive(Debug, Serialize)]
pub struct ClearedBoolResponse {
    pub cleared: bool,
}

#[derive(Debug, Deserialize)]
pub struct ReplayQuery {
    pub period: Option<String>,
}

pub async fn list_history(
    State(state): State<AppState>,
    Query(q): Query<HistoryQuery>,
) -> ApiResult<Json<HistoryListResponse>> {
    let entries = state.core.db.list_history(q.limit.unwrap_or(100))?;
    Ok(Json(HistoryListResponse { entries }))
}

pub async fn record_history(
    State(state): State<AppState>,
    Json(body): Json<RecordHistoryBody>,
) -> ApiResult<(StatusCode, Json<RecordHistoryResponse>)> {
    let (id, played_at) = state.core.db.record_history(&body.track, body.played_ms)?;
    Ok((
        StatusCode::CREATED,
        Json(RecordHistoryResponse { id, played_at }),
    ))
}

pub async fn update_history_entry(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateHistoryBody>,
) -> ApiResult<Json<UpdatedBoolResponse>> {
    state.core.db.update_history_played_ms(id, body.played_ms)?;
    Ok(Json(UpdatedBoolResponse { updated: true }))
}

pub async fn delete_history_entry(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Json<DeletedBoolResponse>> {
    state.core.db.delete_history_entry(id)?;
    Ok(Json(DeletedBoolResponse { deleted: true }))
}

pub async fn clear_history(
    State(state): State<AppState>,
) -> ApiResult<Json<ClearedBoolResponse>> {
    state.core.db.clear_history()?;
    Ok(Json(ClearedBoolResponse { cleared: true }))
}

pub async fn get_replay(
    State(state): State<AppState>,
    Query(q): Query<ReplayQuery>,
) -> ApiResult<Json<ReplayResponse>> {
    let period = q.period.as_deref().unwrap_or("all");
    let res = state.core.db.compute_replay(period)?;
    Ok(Json(res))
}
