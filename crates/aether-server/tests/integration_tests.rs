use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use aether_server::{start_server_with_shutdown, ServerConfig};
use serde_json::{json, Value};
use uuid::Uuid;

fn make_temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_valid_wav_bytes() -> Vec<u8> {
    let sample_rate: u32 = 8000;
    let num_samples: u32 = 8000;
    let data_size: u32 = num_samples * 2;
    let riff_size: u32 = 36 + data_size;
    let mut buf = Vec::with_capacity((44 + data_size) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());
    buf.resize((44 + data_size) as usize, 0x12);
    buf
}

#[tokio::test]
async fn server_endpoints_security_library_local_and_apk_e2e() {
    let root = make_temp_dir("aether_srv_e2e");
    let data_dir = root.join("data");
    let web_dir = root.join("web");
    let apk_dir = root.join("apk");
    std::fs::create_dir_all(&web_dir).unwrap();
    std::fs::create_dir_all(&apk_dir).unwrap();
    std::fs::write(web_dir.join("index.html"), "<html><body>Aether SPA</body></html>").unwrap();

    // Place a mock APK (ZIP header PK\x03\x04) in apk_dir to test /api/apk/info & /api/apk/download
    let fake_apk_bytes = b"PK\x03\x04mock-aether-apk-payload-for-sha256-check".to_vec();
    std::fs::write(apk_dir.join("Aether-v1.0.1-arm64-v8a.apk"), &fake_apk_bytes).unwrap();

    let config = ServerConfig {
        data_dir,
        web_dir: Some(web_dir),
        apk_dir: Some(apk_dir),
        is_android: false,
        password: None,
    };

    let (port, shutdown_tx, _handle) =
        start_server_with_shutdown(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), config)
            .await
            .unwrap();
    let base = format!("http://127.0.0.1:{port}");
    let http = reqwest::Client::new();

    // 1. /api/health
    let health: Value = http
        .get(format!("{base}/api/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["app"], "aether");
    assert_eq!(health["apkAvailable"], true);

    // 2. SPA fallback vs JSON 404 for unknown /api/*
    let spa = http.get(format!("{base}/equalizer")).send().await.unwrap();
    assert_eq!(spa.status(), 200);
    assert!(spa.text().await.unwrap().contains("Aether SPA"));

    let api_404 = http.get(format!("{base}/api/does-not-exist")).send().await.unwrap();
    assert_eq!(api_404.status(), 404);
    let err_json: Value = api_404.json().await.unwrap();
    assert_eq!(err_json["error"]["code"], "NOT_FOUND");

    // 3. Artwork proxy SSRF protection MUST reject private/loopback/non-allowlisted hosts with 403
    for bad_url in [
        "http://127.0.0.1/secret",
        "https://127.0.0.1/secret",
        "https://169.254.169.254/latest/meta-data/",
        "https://evil.example.com/pic.jpg",
    ] {
        let r = http
            .get(format!("{base}/api/artwork"))
            .query(&[("url", bad_url)])
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 403, "Expected 403 SSRF block for {bad_url}");
    }

    // 4. Settings GET/PUT
    let s1: Value = http
        .put(format!("{base}/api/settings"))
        .json(&json!({ "theme": "light", "accent": "emerald", "crossfadeSeconds": 6 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(s1["theme"], "light");
    assert_eq!(s1["accent"], "emerald");
    assert_eq!(s1["crossfadeSeconds"], 6);

    // 5. Library: likes, playlists, export/import, history, replay
    let sample_track = json!({
        "videoId": "dQw4w9WgXcQ",
        "title": "Never Gonna Give You Up",
        "artist": "Rick Astley",
        "artists": [{ "name": "Rick Astley", "browseId": null }],
        "album": "Whenever You Need Somebody",
        "albumId": null,
        "durationMs": 213000,
        "durationText": "3:33",
        "thumbnailUrl": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
        "isExplicit": false,
        "isVideo": false,
        "source": "youtube"
    });

    let like_res = http
        .post(format!("{base}/api/library/likes"))
        .json(&json!({ "track": sample_track }))
        .send()
        .await
        .unwrap();
    assert_eq!(like_res.status(), 200);

    let likes: Value = http
        .get(format!("{base}/api/library/likes"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(likes["likedIds"][0], "dQw4w9WgXcQ");

    let pl_created: Value = http
        .post(format!("{base}/api/library/playlists"))
        .json(&json!({ "name": "Favorites", "description": "Best hits", "tracks": [sample_track] }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pl_id = pl_created["playlist"]["id"].as_str().unwrap().to_string();

    let m3u8_text = http
        .get(format!("{base}/api/library/playlists/{pl_id}/export?format=m3u8"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(m3u8_text.contains("#EXTM3U"));
    assert!(m3u8_text.contains("aether://track/dQw4w9WgXcQ"));

    let hist_res = http
        .post(format!("{base}/api/library/history"))
        .json(&json!({ "track": sample_track, "playedMs": 200000 }))
        .send()
        .await
        .unwrap();
    assert_eq!(hist_res.status(), 201);

    let replay: Value = http
        .get(format!("{base}/api/library/replay?period=all"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(replay["totalPlays"], 1);
    assert_eq!(replay["streakDays"], 1);

    // 6. Local audio multipart upload + Range 206 seeking + delete
    let wav_bytes = make_valid_wav_bytes();
    let boundary = "----AetherTestBoundary987654";
    let mut multipart_body = Vec::new();
    multipart_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"Demo_Audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    multipart_body.extend_from_slice(&wav_bytes);
    multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let upload_resp = http
        .post(format!("{base}/api/local/upload"))
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(multipart_body)
        .send()
        .await
        .unwrap();
    assert_eq!(upload_resp.status(), 201);
    let uploaded: Value = upload_resp.json().await.unwrap();
    let local_id = uploaded["tracks"][0]["id"].as_str().unwrap().to_string();

    let range_resp = http
        .get(format!("{base}/api/local/{local_id}/stream"))
        .header("Range", "bytes=0-1023")
        .send()
        .await
        .unwrap();
    assert_eq!(range_resp.status(), 206);
    assert_eq!(
        range_resp.headers().get("accept-ranges").unwrap(),
        "bytes"
    );
    let chunk = range_resp.bytes().await.unwrap();
    assert_eq!(chunk.len(), 1024);
    assert_eq!(&chunk[..4], b"RIFF");

    let del_resp = http
        .delete(format!("{base}/api/local/{local_id}"))
        .send()
        .await
        .unwrap();
    assert_eq!(del_resp.status(), 200);

    // 7. APK Info & Download
    let apk_info: Value = http
        .get(format!("{base}/api/apk/info"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(apk_info["available"], true);
    assert_eq!(apk_info["sizeBytes"], fake_apk_bytes.len() as u64);
    assert_eq!(apk_info["version"], "1.0.1");
    assert_eq!(apk_info["versionCode"], 10_001);

    let apk_dl = http
        .get(format!("{base}/api/apk/download"))
        .send()
        .await
        .unwrap();
    assert_eq!(apk_dl.status(), 200);
    assert_eq!(
        apk_dl.headers().get("content-type").unwrap(),
        "application/vnd.android.package-archive"
    );
    assert_eq!(
        apk_dl.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    let downloaded_apk = apk_dl.bytes().await.unwrap();
    assert_eq!(downloaded_apk.as_ref(), fake_apk_bytes.as_slice());

    let _ = shutdown_tx.send(());
    let _ = std::fs::remove_dir_all(&root);
}

/// Live network integration test verifying real YouTube InnerTube feeds, search,
/// playable audio stream resolution + Range 206 streaming, and LRCLIB synced lyrics.
#[tokio::test]
async fn live_innertube_stream_and_lyrics_smoke_test() {
    let root = make_temp_dir("aether_live_smoke");
    let config = ServerConfig {
        data_dir: root.join("data"),
        web_dir: None,
        apk_dir: None,
        is_android: false,
        password: None,
    };

    let (port, shutdown_tx, _handle) =
        start_server_with_shutdown(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), config)
            .await
            .unwrap();
    let base = format!("http://127.0.0.1:{port}");
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap();

    // 1. Live /api/home
    let home_resp = http.get(format!("{base}/api/home?lang=en")).send().await.unwrap();
    assert_eq!(home_resp.status(), 200);
    let home_json: Value = home_resp.json().await.unwrap();
    let home_shelves = home_json["shelves"].as_array().unwrap();
    println!("LIVE /api/home: {} shelves", home_shelves.len());
    assert!(!home_shelves.is_empty(), "Expected non-empty home shelves");

    // 2. Live /api/search?q=lofi
    let search_resp = http
        .get(format!("{base}/api/search?q=lofi&filter=songs"))
        .send()
        .await
        .unwrap();
    assert_eq!(search_resp.status(), 200);
    let search_json: Value = search_resp.json().await.unwrap();
    let tracks = search_json["tracks"].as_array().unwrap();
    println!("LIVE /api/search?q=lofi: {} tracks", tracks.len());
    assert!(!tracks.is_empty(), "Expected search tracks for 'lofi'");

    let first_video_id = tracks[0]["videoId"].as_str().unwrap().to_string();
    let first_title = tracks[0]["title"].as_str().unwrap().to_string();
    let first_artist = tracks[0]["artist"].as_str().unwrap().to_string();
    println!("LIVE first track: {first_video_id} - {first_title} by {first_artist}");

    // 3. Live /api/track/:videoId + /api/stream/:videoId HTTP Range probe
    let track_resp = http
        .get(format!("{base}/api/track/{first_video_id}"))
        .send()
        .await
        .unwrap();
    let track_status = track_resp.status();
    let track_body = track_resp.text().await.unwrap();
    assert_eq!(
        track_status, 200,
        "Expected /api/track/{first_video_id} to resolve, got {track_status}: {track_body}"
    );
    let track_json: Value = serde_json::from_str(&track_body).unwrap();
    println!(
        "LIVE /api/track/{first_video_id}: tier={} bitrate={}kbps mime={} radio={}",
        track_json["stream"]["sourceTier"],
        track_json["stream"]["bitrateKbps"],
        track_json["stream"]["mimeType"],
        track_json["radio"].as_array().map(|a| a.len()).unwrap_or(0)
    );

    let stream_resp = http
        .get(format!("{base}/api/stream/{first_video_id}"))
        .header("Range", "bytes=0-65535")
        .send()
        .await
        .unwrap();
    let stream_status = stream_resp.status().as_u16();
    assert!(
        stream_status == 206 || stream_status == 200,
        "Expected 206/200 from /api/stream/{first_video_id}, got {stream_status}"
    );
    let stream_ct = stream_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let stream_tier = stream_resp
        .headers()
        .get("x-aether-stream-source")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let stream_bytes = stream_resp.bytes().await.unwrap();
    println!(
        "LIVE /api/stream/{first_video_id}: HTTP {stream_status}, Content-Type={stream_ct}, tier={stream_tier}, bytes={}",
        stream_bytes.len()
    );
    assert!(stream_bytes.len() >= 16_384, "Expected playable audio bytes");

    // 3b. Verify past-1.5MiB HTTP 206 Range seek on an iconic track (4NRXx6U8ABQ)
    let seek_resp = http
        .get(format!("{base}/api/stream/4NRXx6U8ABQ"))
        .header("Range", "bytes=1500000-1565535")
        .send()
        .await
        .unwrap();
    let seek_status = seek_resp.status().as_u16();
    let seek_ct = seek_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let seek_cr = seek_resp
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let seek_tier = seek_resp
        .headers()
        .get("x-aether-stream-source")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let seek_bytes = seek_resp.bytes().await.unwrap();
    println!(
        "LIVE /api/stream/4NRXx6U8ABQ (seek 1.5M): HTTP {seek_status}, Content-Type={seek_ct}, Content-Range={seek_cr}, tier={seek_tier}, bytes={}",
        seek_bytes.len()
    );
    assert_eq!(seek_status, 206);
    assert!(seek_cr.starts_with("bytes 1500000-1565535/"));
    assert_eq!(seek_bytes.len(), 65_536);

    // 3c. Verify FULL 0->EOF multi-chunk streaming (`Range: bytes=0-`) on ewfdRy5jfF8 (~3.2 MiB)
    let full_resp = http
        .get(format!("{base}/api/stream/ewfdRy5jfF8"))
        .header("Range", "bytes=0-")
        .send()
        .await
        .unwrap();
    assert_eq!(full_resp.status().as_u16(), 206);
    let expected_len: usize = full_resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
        .unwrap();
    let full_bytes = full_resp.bytes().await.unwrap();
    println!(
        "LIVE /api/stream/ewfdRy5jfF8 (FULL 0->EOF): received {}/{} bytes cleanly!",
        full_bytes.len(),
        expected_len
    );
    assert!(expected_len > 2_000_000, "Expected > 2 MiB full song");
    assert_eq!(full_bytes.len(), expected_len, "Must stream 100% of bytes to EOF with zero mid-stream 403");

    // 4. Live /api/lyrics (known iconic track for synced LRCLIB lyrics) + /api/lyrics/translate
    let lyrics_resp = http
        .get(format!("{base}/api/lyrics"))
        .query(&[
            ("title", "Blinding Lights"),
            ("artist", "The Weeknd"),
            ("duration", "200"),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(lyrics_resp.status(), 200);
    let lyrics_json: Value = lyrics_resp.json().await.unwrap();
    println!(
        "LIVE /api/lyrics: found={} synced={} lines={}",
        lyrics_json["found"],
        lyrics_json["synced"],
        lyrics_json["lines"].as_array().map(|a| a.len()).unwrap_or(0)
    );
    assert_eq!(lyrics_json["found"], true);
    assert_eq!(lyrics_json["synced"], true);

    let trans_resp = http
        .post(format!("{base}/api/lyrics/translate"))
        .json(&json!({
            "lines": ["I said, ooh, I'm blinded by the lights", "", "No, I can't sleep until I feel your touch"],
            "targetLang": "th"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(trans_resp.status(), 200);
    let trans_json: Value = trans_resp.json().await.unwrap();
    println!("LIVE /api/lyrics/translate -> TH: {:?}", trans_json["translatedLines"]);
    let trans_lines = trans_json["translatedLines"].as_array().unwrap();
    assert_eq!(trans_lines.len(), 3);
    assert_eq!(trans_lines[1].as_str().unwrap(), "");
    assert!(!trans_lines[0].as_str().unwrap().is_empty());

    let _ = shutdown_tx.send(());
    let _ = std::fs::remove_dir_all(&root);
}
