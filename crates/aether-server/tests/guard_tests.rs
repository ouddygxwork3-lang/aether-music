mod common;

use common::spawn;
use serde_json::{json, Value};

#[tokio::test]
async fn cross_site_writes_are_rejected() {
    let s = spawn().await;
    let http = reqwest::Client::new();
    for (header, value, expected) in [
        ("sec-fetch-site", "cross-site", 403),
        ("sec-fetch-site", "same-site", 403),
        ("sec-fetch-site", "same-origin", 200),
        ("sec-fetch-site", "none", 200),
        ("origin", "http://evil.example", 403),
        ("origin", "null", 403),
        // Browsers send only Origin to http://<LAN IP>, which is not a trustworthy URL.
        ("origin", s.base.as_str(), 200),
        // curl and native apps send neither header.
        ("x-no-browser", "1", 200),
    ] {
        let r = http
            .put(format!("{}/api/settings", s.base))
            .header(header, value)
            .json(&json!({ "theme": "light" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), expected, "{header}: {value}");
        if expected == 403 {
            let body: Value = r.json().await.unwrap();
            assert_eq!(body["error"]["code"], "FORBIDDEN");
        }
    }
}

#[tokio::test]
async fn api_sends_no_cors_headers() {
    let s = spawn().await;
    let r = reqwest::Client::new()
        .get(format!("{}/api/library/likes", s.base))
        .header("origin", "http://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers().get("access-control-allow-origin").is_none());
}
