mod common;

use std::time::{Duration, Instant};

use common::{spawn_with, TestServer};
use reqwest::Response;
use serde_json::{json, Value};

const PASSWORD: &str = "รหัสลับ-42";

async fn get(s: &TestServer, path: &str, cookie: Option<&str>) -> Response {
    let mut req = reqwest::Client::new().get(format!("{}{path}", s.base));
    if let Some(cookie) = cookie {
        req = req.header("cookie", cookie);
    }
    req.send().await.unwrap()
}

async fn login(s: &TestServer, password: &str) -> Response {
    reqwest::Client::new()
        .post(format!("{}/api/auth/login", s.base))
        .json(&json!({ "password": password }))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn blank_password_means_no_password() {
    for password in [None, Some(""), Some("   ")] {
        let s = spawn_with(password).await;
        assert_eq!(get(&s, "/api/library/likes", None).await.status(), 200);

        let r = login(&s, "anything").await;
        assert_eq!(r.status(), 200);
        assert!(r.headers().get("set-cookie").is_none());
    }
}

#[tokio::test]
async fn password_protects_everything_but_the_public_endpoints() {
    let s = spawn_with(Some(PASSWORD)).await;
    for path in [
        "/api/library/likes",
        "/api/settings",
        "/api/local/tracks",
        "/api/stream/dQw4w9WgXcQ",
        "/api/artwork?url=x",
        "/api/nope",
    ] {
        let r = get(&s, path, None).await;
        assert_eq!(r.status(), 401, "{path}");
        let body: Value = r.json().await.unwrap();
        assert_eq!(body["error"]["code"], "UNAUTHORIZED", "{path}");
    }
    for path in ["/", "/download", "/login", "/api/health", "/api/apk/info"] {
        assert_eq!(get(&s, path, None).await.status(), 200, "{path}");
    }
    // Public too: this server just has no APK to offer.
    assert_eq!(get(&s, "/api/apk/download", None).await.status(), 404);
}

#[tokio::test]
async fn login_issues_a_working_session() {
    let s = spawn_with(Some(PASSWORD)).await;
    assert_eq!(login(&s, "wrong").await.status(), 401);

    let r = login(&s, PASSWORD).await;
    assert_eq!(r.status(), 200);
    let set_cookie = r.headers()["set-cookie"].to_str().unwrap().to_string();
    for attr in ["HttpOnly", "SameSite=Strict", "Path=/", "Max-Age=2592000"] {
        assert!(set_cookie.contains(attr), "{set_cookie}");
    }
    assert_eq!(r.json::<Value>().await.unwrap(), json!({ "ok": true }));

    let cookie = set_cookie.split(';').next().unwrap();
    let among_others = format!("a=1; {cookie}; b=2");
    assert_eq!(
        get(&s, "/api/library/likes", Some(&among_others))
            .await
            .status(),
        200
    );
    assert_eq!(
        get(&s, "/api/library/likes", Some("aether_session=forged"))
            .await
            .status(),
        401
    );
}

#[tokio::test]
async fn hanging_up_does_not_skip_the_wrong_password_delay() {
    let s = spawn_with(Some(PASSWORD)).await;
    let started = Instant::now();
    // Each guesser reads its answer (or gives up after 100ms) and drops the connection.
    for _ in 0..2 {
        let _ = tokio::time::timeout(Duration::from_millis(100), login(&s, "wrong")).await;
    }
    assert_eq!(login(&s, PASSWORD).await.status(), 200);
    assert!(
        started.elapsed() >= Duration::from_millis(500),
        "{:?}",
        started.elapsed()
    );
}
