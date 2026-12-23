use aether_core::error::AppError;
use axum::extract::Request;
use axum::http::{header, HeaderMap, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::ApiError;

/// Rejects state-changing requests that another website made the user's browser send.
///
/// Reads need no check here: without CORS headers other origins cannot see the responses.
pub async fn reject_cross_site(req: Request, next: Next) -> Response {
    let is_read = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if is_read || !is_cross_site(req.headers()) {
        return next.run(req).await;
    }
    ApiError(AppError::Forbidden(
        "Cross-site requests are not allowed".into(),
    ))
    .into_response()
}

fn is_cross_site(headers: &HeaderMap) -> bool {
    let get = |name: &str| headers.get(name).map(|v| v.to_str().unwrap_or_default());

    // Browsers send Sec-Fetch-Site only to HTTPS and localhost; for http://<LAN IP> compare
    // Origin with Host instead. Clients that send neither header are not browsers.
    if let Some(site) = get("sec-fetch-site") {
        return !matches!(site, "same-origin" | "none");
    }
    let Some(origin) = get(header::ORIGIN.as_str()) else {
        return false;
    };
    let origin_host = origin.split_once("://").map(|(_, host)| host);
    let host = get(header::HOST.as_str());
    !matches!((origin_host, host), (Some(o), Some(h)) if o.eq_ignore_ascii_case(h))
}
