use aether_core::models::{
    BrowseResponse, ChartsResponse, ExploreResponse, HomeResponse, MoodsResponse, SearchFilter,
    SearchResponse, SearchSuggestionsResponse,
};
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;

use crate::{ApiResult, AppState};

#[derive(Debug, Deserialize)]
pub struct HomeQuery {
    pub continuation: Option<String>,
    pub lang: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CountryQuery {
    pub country: Option<String>,
    pub lang: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LangQuery {
    pub lang: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub filter: Option<String>,
    pub continuation: Option<String>,
    pub lang: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SuggestionsQuery {
    pub q: String,
    pub lang: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BrowseQuery {
    pub params: Option<String>,
    pub continuation: Option<String>,
    pub lang: Option<String>,
}

fn effective_lang(state: &AppState, query_lang: Option<&str>) -> String {
    if let Some(l) = query_lang.filter(|s| !s.trim().is_empty()) {
        return l.to_string();
    }
    state
        .core
        .db
        .get_settings()
        .map(|s| s.language)
        .unwrap_or_else(|_| "en".to_string())
}

pub async fn home(
    State(state): State<AppState>,
    Query(q): Query<HomeQuery>,
) -> ApiResult<Json<HomeResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let res = state
        .core
        .innertube
        .home(q.continuation.as_deref(), Some(&lang))
        .await?;
    Ok(Json(res))
}

pub async fn explore(
    State(state): State<AppState>,
    Query(q): Query<CountryQuery>,
) -> ApiResult<Json<ExploreResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let res = state
        .core
        .innertube
        .explore(q.country.as_deref(), Some(&lang))
        .await?;
    Ok(Json(res))
}

pub async fn charts(
    State(state): State<AppState>,
    Query(q): Query<CountryQuery>,
) -> ApiResult<Json<ChartsResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let res = state
        .core
        .innertube
        .charts(q.country.as_deref(), Some(&lang))
        .await?;
    Ok(Json(res))
}

pub async fn moods(
    State(state): State<AppState>,
    Query(q): Query<LangQuery>,
) -> ApiResult<Json<MoodsResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let res = state.core.innertube.moods(Some(&lang)).await?;
    Ok(Json(res))
}

pub async fn search(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<SearchResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let filter = SearchFilter::from_str_opt(q.filter.as_deref());
    let res = state
        .core
        .innertube
        .search(&q.q, filter, q.continuation.as_deref(), Some(&lang))
        .await?;
    Ok(Json(res))
}

pub async fn search_suggestions(
    State(state): State<AppState>,
    Query(q): Query<SuggestionsQuery>,
) -> ApiResult<Json<SearchSuggestionsResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let res = state
        .core
        .innertube
        .search_suggestions(&q.q, Some(&lang))
        .await?;
    Ok(Json(res))
}

pub async fn browse_detail(
    State(state): State<AppState>,
    Path(browse_id): Path<String>,
    Query(q): Query<BrowseQuery>,
) -> ApiResult<Json<BrowseResponse>> {
    let lang = effective_lang(&state, q.lang.as_deref());
    let res = state
        .core
        .innertube
        .browse(
            &browse_id,
            q.params.as_deref(),
            q.continuation.as_deref(),
            Some(&lang),
        )
        .await?;
    Ok(Json(res))
}
