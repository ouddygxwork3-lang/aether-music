mod auth;
mod guard;
pub mod routes;

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use aether_core::error::AppError;
use aether_core::CoreServices;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, patch, post, put};
use axum::{Json, Router};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, RwLock};
use tokio::task::JoinHandle;
use tower_http::services::{ServeDir, ServeFile};

use crate::auth::Auth;
use crate::routes::{browse, library, local, lyrics, media, system};

/// Configuration for `aether-server` (shared by desktop CLI binary and Android JNI loopback).
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub data_dir: PathBuf,
    pub web_dir: Option<PathBuf>,
    pub apk_dir: Option<PathBuf>,
    pub is_android: bool,
    /// Password required by `/api/*`; `None` or blank leaves the server open.
    pub password: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("data"),
            web_dir: Some(PathBuf::from("web/dist")),
            apk_dir: Some(PathBuf::from("dist/apk")),
            is_android: cfg!(target_os = "android"),
            password: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CachedApkMeta {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified: Option<SystemTime>,
    pub sha256: String,
    pub version: String,
    pub version_code: u32,
    pub modified_iso: String,
}

/// Shared application state passed into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub core: Arc<CoreServices>,
    pub config: Arc<ServerConfig>,
    pub started_at: Instant,
    pub apk_cache: Arc<RwLock<Option<CachedApkMeta>>>,
    pub bound_port: Arc<AtomicU16>,
    pub auth: Arc<Auth>,
}

impl AppState {
    pub fn new(config: ServerConfig) -> anyhow::Result<Self> {
        let core = CoreServices::new(&config.data_dir)
            .map_err(|e| anyhow::anyhow!("Failed to initialize Aether core services: {e}"))?;
        let auth = Auth::new(config.password.as_deref());
        Ok(Self {
            core: Arc::new(core),
            config: Arc::new(config),
            started_at: Instant::now(),
            apk_cache: Arc::new(RwLock::new(None)),
            bound_port: Arc::new(AtomicU16::new(0)),
            auth: Arc::new(auth),
        })
    }

    pub fn set_bound_port(&self, port: u16) {
        self.bound_port.store(port, Ordering::Relaxed);
    }
}

/// Thin wrapper converting `aether_core::error::AppError` into a canonical Axum JSON response.
pub struct ApiError(pub AppError);

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        Self(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.status_code())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let envelope = self.0.to_envelope();
        let mut resp = (status, Json(envelope)).into_response();
        resp.headers_mut().insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        if let AppError::RangeNotSatisfiable { total } = self.0 {
            if let Ok(hv) = HeaderValue::from_str(&format!("bytes */{total}")) {
                resp.headers_mut().insert(header::CONTENT_RANGE, hv);
            }
        }
        resp
    }
}

pub type ApiResult<T> = std::result::Result<T, ApiError>;

/// Builds the complete Aether HTTP router (`/api/*` + static Web UI with SPA fallback).
pub async fn build_router(state: AppState) -> Router {
    let upload_route = Router::new()
        .route("/api/local/upload", post(local::upload_local))
        .layer(DefaultBodyLimit::max(160 * 1024 * 1024));

    let api_router = Router::new()
        .route("/api/auth/login", post(auth::login))
        // System, Settings & APK Hub
        .route("/api/health", get(system::health))
        .route("/api/settings", get(system::get_settings).put(system::put_settings))
        .route("/api/state/{key}", get(system::get_state).put(system::put_state))
        .route("/api/apk/info", get(system::apk_info))
        .route("/api/apk/download", get(system::apk_download))
        // Discovery & Browse
        .route("/api/home", get(browse::home))
        .route("/api/explore", get(browse::explore))
        .route("/api/charts", get(browse::charts))
        .route("/api/moods", get(browse::moods))
        .route("/api/search", get(browse::search))
        .route("/api/search/suggestions", get(browse::search_suggestions))
        .route("/api/browse/{browse_id}", get(browse::browse_detail))
        // Track, Stream Proxy & Artwork Proxy
        .route("/api/track/{video_id}", get(media::track_detail))
        .route("/api/stream/{video_id}", get(media::stream_audio))
        .route("/api/artwork", get(media::artwork_proxy))
        // Lyrics & Translation
        .route("/api/lyrics", get(lyrics::get_lyrics))
        .route("/api/lyrics/translate", post(lyrics::translate_lyrics))
        // Persistent Library: Likes, Playlists, History, Replay
        .route(
            "/api/library/likes",
            get(library::get_likes).post(library::post_like),
        )
        .route("/api/library/likes/{video_id}", delete(library::delete_like))
        .route(
            "/api/library/playlists",
            get(library::list_playlists).post(library::create_playlist),
        )
        .route(
            "/api/library/playlists/import",
            post(library::import_playlist),
        )
        .route(
            "/api/library/playlists/{id}",
            get(library::get_playlist)
                .put(library::update_playlist)
                .delete(library::delete_playlist),
        )
        .route(
            "/api/library/playlists/{id}/tracks",
            post(library::add_playlist_tracks),
        )
        .route(
            "/api/library/playlists/{id}/tracks/reorder",
            put(library::reorder_playlist_tracks),
        )
        .route(
            "/api/library/playlists/{id}/tracks/{entry_id}",
            delete(library::remove_playlist_track),
        )
        .route(
            "/api/library/playlists/{id}/export",
            get(library::export_playlist),
        )
        .route(
            "/api/library/history",
            get(library::list_history)
                .post(library::record_history)
                .delete(library::clear_history),
        )
        .route(
            "/api/library/history/{id}",
            patch(library::update_history_entry).delete(library::delete_history_entry),
        )
        .route("/api/library/replay", get(library::get_replay))
        // Local Audio (except upload which has raised body limit)
        .route("/api/local/tracks", get(local::list_local_tracks))
        .route("/api/local/{id}/stream", get(local::stream_local))
        .route("/api/local/{id}/art", get(local::local_artwork))
        .route("/api/local/{id}", delete(local::delete_local))
        // Guarantee unknown /api/* paths return JSON 404 instead of SPA index.html
        .route("/api/{*rest}", any(api_not_found))
        .merge(upload_route)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ))
        .layer(middleware::from_fn(guard::reject_cross_site))
        .with_state(state.clone());

    // Static Web UI + SPA fallback
    if let Some(web_dir) = &state.config.web_dir {
        if web_dir.exists() {
            let index_html = web_dir.join("index.html");
            let serve_dir = ServeDir::new(web_dir).fallback(ServeFile::new(index_html));
            return api_router.fallback_service(serve_dir);
        }
    }

    api_router.fallback(get(missing_web_ui))
}

async fn api_not_found() -> ApiError {
    ApiError(AppError::NotFound("API endpoint not found".into()))
}

async fn missing_web_ui() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        )],
        "<!doctype html><html><body style='background:#061416;color:#fff;font-family:sans-serif;padding:2rem'><h1>Rinoto Music Server</h1><p>API is running. Build <code>web/dist</code> to serve the Web UI.</p></body></html>",
    )
}

/// Starts the Aether server bound to `addr` and returns `(bound_port, server_join_handle)`.
pub async fn start_server_on(
    addr: SocketAddr,
    config: ServerConfig,
) -> anyhow::Result<(u16, JoinHandle<()>)> {
    let state = AppState::new(config)?;
    let listener = TcpListener::bind(addr).await?;
    let port = listener.local_addr()?.port();
    state.set_bound_port(port);

    let router = build_router(state).await;
    let handle = tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, router).await {
            tracing::error!("Rinoto HTTP server exited with error: {err}");
        }
    });

    Ok((port, handle))
}

/// Starts the Rinoto server bound to `addr` with an explicit graceful-shutdown oneshot handle
/// (used by `aether-android-ffi` so `NativeBridge.stopServer()` shuts down cleanly).
pub async fn start_server_with_shutdown(
    addr: SocketAddr,
    config: ServerConfig,
) -> anyhow::Result<(u16, oneshot::Sender<()>, JoinHandle<()>)> {
    let state = AppState::new(config)?;
    let listener = TcpListener::bind(addr).await?;
    let port = listener.local_addr()?.port();
    state.set_bound_port(port);

    let router = build_router(state).await;
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let handle = tokio::spawn(async move {
        let server = axum::serve(listener, router).with_graceful_shutdown(async move {
            let _ = shutdown_rx.await;
        });
        if let Err(err) = server.await {
            tracing::error!("Rinoto HTTP server exited with error: {err}");
        }
    });

    Ok((port, shutdown_tx, handle))
}

/// Detects the primary non-loopback local LAN IPv4 address without sending any network packets.
pub fn detect_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    let local = sock.local_addr().ok()?;
    match local.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified() => Some(v4.to_string()),
        _ => None,
    }
}
