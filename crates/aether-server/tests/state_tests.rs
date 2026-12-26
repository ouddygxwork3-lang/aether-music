mod common;

use common::spawn;
use serde_json::{json, Value};

#[tokio::test]
async fn recent_searches_are_kept_by_the_server() {
    let s = spawn().await;
    let http = reqwest::Client::new();
    let url = format!("{}/api/state/recent_searches", s.base);

    let empty: Value = http.get(&url).send().await.unwrap().json().await.unwrap();
    assert_eq!(empty, json!({ "value": null }));

    for value in [json!(["bodyslam"]), json!(["palmy", "bodyslam"]), json!([])] {
        let saved = http.put(&url).json(&json!({ "value": value })).send().await.unwrap();
        assert_eq!(saved.status(), 200);
        let read: Value = http.get(&url).send().await.unwrap().json().await.unwrap();
        assert_eq!(read["value"], value);
    }

    // Kept apart from the app settings, which share the table.
    let settings: Value = http
        .get(format!("{}/api/settings", s.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(settings["accent"], "celadon");
}

#[tokio::test]
async fn state_accepts_only_known_keys_from_this_site() {
    let s = spawn().await;
    let http = reqwest::Client::new();
    let body = json!({ "value": { "theme": "light" } });

    for key in ["app_settings", "anything"] {
        let url = format!("{}/api/state/{key}", s.base);
        assert_eq!(http.get(&url).send().await.unwrap().status(), 404, "GET {key}");
        assert_eq!(http.put(&url).json(&body).send().await.unwrap().status(), 404, "PUT {key}");
    }

    let cross_site = http
        .put(format!("{}/api/state/recent_searches", s.base))
        .header("sec-fetch-site", "cross-site")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(cross_site.status(), 403);
}

#[tokio::test]
async fn history_keeps_the_time_really_listened() {
    let s = spawn().await;
    let http = reqwest::Client::new();
    let history = format!("{}/api/library/history", s.base);
    let track = json!({
        "videoId": "dQw4w9WgXcQ", "title": "Song", "artist": "Artist", "artists": [],
        "durationMs": 240_000, "isExplicit": false, "isVideo": false, "source": "youtube"
    });

    let created: Value = http
        .post(&history)
        .json(&json!({ "track": track, "playedMs": 12_000 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let entry = format!("{history}/{}", created["id"]);
    let patched = http.patch(&entry).json(&json!({ "playedMs": 15_000 })).send().await.unwrap();
    assert_eq!(patched.status(), 200);

    let replay: Value = http
        .get(format!("{}/api/library/replay?period=all", s.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(replay["totalPlays"], 1);
    assert_eq!(replay["totalListeningMs"], 15_000);

    http.delete(&entry).send().await.unwrap();
    let gone = http.patch(&entry).json(&json!({ "playedMs": 20_000 })).send().await.unwrap();
    assert_eq!(gone.status(), 404);
}
