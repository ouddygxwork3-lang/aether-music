use std::collections::HashSet;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use aether_core::error::AppError;
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{ApiError, ApiResult, AppState};

const COOKIE_NAME: &str = "aether_session";
const SESSION_SECONDS: u32 = 30 * 24 * 60 * 60;
const WRONG_PASSWORD_DELAY: Duration = Duration::from_millis(500);

/// The login page's own endpoint, the health probe, and the APK hub that phones reach by QR code.
const PUBLIC_PATHS: [&str; 4] = [
    "/api/auth/login",
    "/api/health",
    "/api/apk/info",
    "/api/apk/download",
];

/// Optional single-password login. Sessions live in memory, so a restart signs everyone out.
pub struct Auth {
    password_sha256: Option<[u8; 32]>,
    sessions: RwLock<HashSet<String>>,
    login_gate: Arc<tokio::sync::Mutex<()>>,
}

impl Auth {
    /// A blank password (e.g. an empty `AETHER_PASSWORD` in a compose file) means no password.
    pub fn new(password: Option<&str>) -> Self {
        Self {
            password_sha256: password
                .filter(|p| !p.trim().is_empty())
                .map(|p| Sha256::digest(p).into()),
            sessions: RwLock::new(HashSet::new()),
            login_gate: Arc::default(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.password_sha256.is_some()
    }

    fn has_session(&self, headers: &HeaderMap) -> bool {
        let sessions = self.sessions.read().unwrap_or_else(|p| p.into_inner());
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .any(|(name, value)| name == COOKIE_NAME && sessions.contains(value))
    }
}

pub async fn require_session(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let allowed = !state.auth.is_enabled()
        || PUBLIC_PATHS.contains(&req.uri().path())
        || state.auth.has_session(req.headers());
    if allowed {
        return next.run(req).await;
    }
    ApiError(AppError::Unauthorized("Login required".into())).into_response()
}

#[derive(Deserialize)]
pub struct LoginBody {
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginBody>,
) -> ApiResult<Response> {
    let ok = Json(serde_json::json!({ "ok": true }));
    let Some(expected) = state.auth.password_sha256 else {
        return Ok(ok.into_response());
    };

    let gate = state.auth.login_gate.clone().lock_owned().await;
    // Comparing digests leaks nothing useful about the password through timing.
    if <[u8; 32]>::from(Sha256::digest(&body.password)) != expected {
        // Hold the gate from a separate task: a guesser who hangs up must not cut the delay short.
        tokio::spawn(async move {
            tokio::time::sleep(WRONG_PASSWORD_DELAY).await;
            drop(gate);
        });
        return Err(AppError::Unauthorized("Incorrect password".into()).into());
    }

    let session = Uuid::new_v4().to_string();
    // No `Secure` attribute: servers on a LAN are reached over plain HTTP.
    let cookie = format!(
        "{COOKIE_NAME}={session}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION_SECONDS}"
    );
    state
        .auth
        .sessions
        .write()
        .unwrap_or_else(|p| p.into_inner())
        .insert(session);
    Ok(([(header::SET_COOKIE, cookie)], ok).into_response())
}
