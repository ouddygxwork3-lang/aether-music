use aether_core::error::AppError;
use aether_core::models::{LyricsResponse, LyricsTranslateRequest, LyricsTranslateResponse};
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;

use crate::{ApiResult, AppState};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsQuery {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: Option<f64>,
    pub video_id: Option<String>,
}

pub async fn get_lyrics(
    State(state): State<AppState>,
    Query(q): Query<LyricsQuery>,
) -> ApiResult<Json<LyricsResponse>> {
    if q.title.trim().is_empty() || q.artist.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Both 'title' and 'artist' query parameters are required".into(),
        )
        .into());
    }
    let res = state
        .core
        .lyrics
        .fetch_lyrics(
            &q.title,
            &q.artist,
            q.album.as_deref(),
            q.duration,
            q.video_id.as_deref(),
        )
        .await?;
    Ok(Json(res))
}

pub async fn translate_lyrics(
    State(state): State<AppState>,
    Json(body): Json<LyricsTranslateRequest>,
) -> ApiResult<Json<LyricsTranslateResponse>> {
    let settings = state.core.db.get_settings()?;
    let res = state
        .core
        .lyrics
        .translate_lyrics(
            &body.lines,
            &body.target_lang,
            body.source_lang.as_deref(),
            &settings,
        )
        .await?;
    Ok(Json(res))
}
