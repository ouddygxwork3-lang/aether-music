use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use regex::Regex;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::error::{AppError, Result};
use crate::innertube::parser;
use crate::models::{
    BrowseResponse, ChartCountry, ChartsResponse, ExploreResponse, HomeResponse, MoodsResponse,
    SearchFilter, SearchResponse, SearchSuggestionsResponse, Track,
};
use crate::security::{validate_browse_id, validate_country_code, validate_youtube_video_id};

const DEFAULT_WEB_REMIX_VERSION: &str = "1.20260301.01.00";
const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";
const ANDROID_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const IOS_PRODUCER_UA: &str = "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const IOS_UA: &str = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const ANDROID_UA: &str = "com.google.android.youtube/20.10.38 (Linux; U; Android 14) gzip";
const ANDROID_MUSIC_UA: &str = "com.google.android.apps.youtube.music/7.21.50 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip";

const VISITOR_TTL: Duration = Duration::from_secs(6 * 3600);
const CLIENT_VER_TTL: Duration = Duration::from_secs(12 * 3600);

static VISITOR_DATA_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"Cg[A-Za-z0-9_%-]{40,}").expect("valid visitorData regex"));
static CLIENT_VERSION_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#""INNERTUBE_CLIENT_VERSION"\s*:\s*"([^"]+)""#).expect("valid version regex")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientProfile {
    WebRemix,
    IosProducer,
    VisionOs,
    AndroidVr,
    Ios,
    Android,
    AndroidMusic,
}

impl ClientProfile {
    pub fn tier_name(self) -> &'static str {
        match self {
            Self::IosProducer => "ios",
            Self::VisionOs => "ios",
            Self::AndroidVr => "android_vr",
            Self::Ios => "ios",
            Self::Android => "android_music",
            Self::AndroidMusic => "android_music",
            Self::WebRemix => "web_remix",
        }
    }

    pub fn log_name(self) -> &'static str {
        match self {
            Self::IosProducer => "ios_producer",
            Self::VisionOs => "visionos",
            Self::AndroidVr => "android_vr",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::AndroidMusic => "android_music",
            Self::WebRemix => "web_remix",
        }
    }

    pub fn user_agent(self) -> &'static str {
        match self {
            Self::WebRemix => CHROME_UA,
            Self::IosProducer => IOS_PRODUCER_UA,
            Self::VisionOs => VISIONOS_UA,
            Self::AndroidVr => ANDROID_VR_UA,
            Self::Ios => IOS_UA,
            Self::Android => ANDROID_UA,
            Self::AndroidMusic => ANDROID_MUSIC_UA,
        }
    }

    /// Returns exact media-request headers matching the client profile that minted a googlevideo URL.
    pub fn media_headers(self) -> Vec<(String, String)> {
        let mut h = vec![("User-Agent".to_string(), self.user_agent().to_string())];
        if self == Self::WebRemix {
            h.push(("Origin".to_string(), "https://music.youtube.com".to_string()));
            h.push(("Referer".to_string(), "https://music.youtube.com/".to_string()));
        }
        h
    }
}

struct CachedString {
    value: String,
    fetched_at: Instant,
}

#[derive(Clone)]
pub struct InnerTubeClient {
    http: reqwest::Client,
    visitor_data: Arc<RwLock<Option<CachedString>>>,
    web_remix_version: Arc<RwLock<Option<CachedString>>>,
}

impl InnerTubeClient {
    pub fn new() -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(18))
            .connect_timeout(Duration::from_secs(7))
            .build()
            .map_err(|e| AppError::Internal(format!("Failed to construct InnerTube HTTP client: {e}")))?;

        Ok(Self {
            http,
            visitor_data: Arc::new(RwLock::new(None)),
            web_remix_version: Arc::new(RwLock::new(None)),
        })
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Mints or retrieves a cached anonymous YouTube visitorData token via `/sw.js_data`.
    pub async fn get_visitor_data(&self, force_refresh: bool) -> Option<String> {
        if !force_refresh {
            let guard = self.visitor_data.read().await;
            if let Some(cached) = guard.as_ref() {
                if cached.fetched_at.elapsed() < VISITOR_TTL {
                    return Some(cached.value.clone());
                }
            }
        }

        let resp = self
            .http
            .get("https://www.youtube.com/sw.js_data")
            .header("User-Agent", CHROME_UA)
            .header("Accept", "*/*")
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let text = resp.text().await.ok()?;
        let stripped = text
            .strip_prefix(")]}'")
            .unwrap_or(&text)
            .trim_start();

        let matched = VISITOR_DATA_RE.find(stripped).map(|m| m.as_str().to_string())?;
        let mut guard = self.visitor_data.write().await;
        *guard = Some(CachedString {
            value: matched.clone(),
            fetched_at: Instant::now(),
        });
        Some(matched)
    }

    /// Scrapes live `INNERTUBE_CLIENT_VERSION` from `music.youtube.com` shell (cached 12h),
    /// falling back to `DEFAULT_WEB_REMIX_VERSION`.
    async fn get_web_remix_version(&self) -> String {
        {
            let guard = self.web_remix_version.read().await;
            if let Some(cached) = guard.as_ref() {
                if cached.fetched_at.elapsed() < CLIENT_VER_TTL {
                    return cached.value.clone();
                }
            }
        }

        let fetched = async {
            let resp = self
                .http
                .get("https://music.youtube.com/")
                .header("User-Agent", CHROME_UA)
                .header("Accept-Language", "en-US,en;q=0.9")
                .timeout(Duration::from_secs(8))
                .send()
                .await
                .ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let body = resp.text().await.ok()?;
            CLIENT_VERSION_RE
                .captures(&body)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string())
        }
        .await;

        let version = fetched.unwrap_or_else(|| DEFAULT_WEB_REMIX_VERSION.to_string());
        let mut guard = self.web_remix_version.write().await;
        *guard = Some(CachedString {
            value: version.clone(),
            fetched_at: Instant::now(),
        });
        version
    }

    /// Builds InnerTube `context` JSON + HTTP headers for a given `ClientProfile`.
    async fn build_request_envelope(
        &self,
        profile: ClientProfile,
        hl: &str,
        gl: Option<&str>,
        force_visitor_refresh: bool,
    ) -> (Value, HeaderMap) {
        let visitor = self.get_visitor_data(force_visitor_refresh).await;
        let web_ver = if profile == ClientProfile::WebRemix {
            self.get_web_remix_version().await
        } else {
            DEFAULT_WEB_REMIX_VERSION.to_string()
        };

        let mut headers = HeaderMap::new();
        headers.insert(
            reqwest::header::USER_AGENT,
            HeaderValue::from_str(profile.user_agent()).unwrap_or_else(|_| HeaderValue::from_static(CHROME_UA)),
        );
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );

        let accept_lang = if hl == "th" {
            "th,en-US;q=0.8,en;q=0.7"
        } else {
            "en-US,en;q=0.9"
        };
        headers.insert(
            reqwest::header::ACCEPT_LANGUAGE,
            HeaderValue::from_static(accept_lang),
        );

        if let Some(ref v) = visitor {
            if let Ok(hv) = HeaderValue::from_str(v) {
                headers.insert(HeaderName::from_static("x-goog-visitor-id"), hv);
            }
        }

        let mut client_obj = match profile {
            ClientProfile::WebRemix => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("67"),
                );
                if let Ok(hv) = HeaderValue::from_str(&web_ver) {
                    headers.insert(HeaderName::from_static("x-youtube-client-version"), hv);
                }
                headers.insert(
                    reqwest::header::ORIGIN,
                    HeaderValue::from_static("https://music.youtube.com"),
                );
                headers.insert(
                    reqwest::header::REFERER,
                    HeaderValue::from_static("https://music.youtube.com/"),
                );
                json!({
                    "clientName": "WEB_REMIX",
                    "clientVersion": web_ver,
                    "hl": hl,
                })
            }
            ClientProfile::IosProducer => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("92"),
                );
                headers.insert(
                    HeaderName::from_static("x-youtube-client-version"),
                    HeaderValue::from_static("0.147.945"),
                );
                json!({
                    "clientName": "IOS_PRODUCER",
                    "clientVersion": "0.147.945",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iPhone",
                    "osVersion": "18.3.2.22D82",
                    "hl": hl,
                })
            }
            ClientProfile::VisionOs => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("101"),
                );
                headers.insert(
                    HeaderName::from_static("x-youtube-client-version"),
                    HeaderValue::from_static("1.02"),
                );
                json!({
                    "clientName": "VISIONOS",
                    "clientVersion": "1.02",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "hl": hl,
                })
            }
            ClientProfile::AndroidVr => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("28"),
                );
                headers.insert(
                    HeaderName::from_static("x-youtube-client-version"),
                    HeaderValue::from_static("1.65.10"),
                );
                json!({
                    "clientName": "ANDROID_VR",
                    "clientVersion": "1.65.10",
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "androidSdkVersion": 32,
                    "osName": "Android",
                    "osVersion": "12L",
                    "hl": hl,
                })
            }
            ClientProfile::Ios => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("5"),
                );
                headers.insert(
                    HeaderName::from_static("x-youtube-client-version"),
                    HeaderValue::from_static("20.10.4"),
                );
                json!({
                    "clientName": "IOS",
                    "clientVersion": "20.10.4",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iPhone",
                    "osVersion": "18.3.2.22D82",
                    "hl": hl,
                })
            }
            ClientProfile::Android => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("3"),
                );
                headers.insert(
                    HeaderName::from_static("x-youtube-client-version"),
                    HeaderValue::from_static("20.10.38"),
                );
                json!({
                    "clientName": "ANDROID",
                    "clientVersion": "20.10.38",
                    "androidSdkVersion": 34,
                    "osName": "Android",
                    "osVersion": "14",
                    "hl": hl,
                })
            }
            ClientProfile::AndroidMusic => {
                headers.insert(
                    HeaderName::from_static("x-youtube-client-name"),
                    HeaderValue::from_static("21"),
                );
                headers.insert(
                    HeaderName::from_static("x-youtube-client-version"),
                    HeaderValue::from_static("7.21.50"),
                );
                json!({
                    "clientName": "ANDROID_MUSIC",
                    "clientVersion": "7.21.50",
                    "androidSdkVersion": 35,
                    "osName": "Android",
                    "osVersion": "15",
                    "hl": hl,
                })
            }
        };

        if let Some(gl_code) = gl {
            client_obj["gl"] = json!(gl_code);
        }
        if let Some(ref v) = visitor {
            client_obj["visitorData"] = json!(v);
        }

        let context = json!({
            "client": client_obj,
            "user": { "lockedSafetyMode": false },
            "request": { "useSsl": true }
        });

        (context, headers)
    }

    async fn post_music_api(
        &self,
        endpoint: &str,
        query_extra: &[(&str, &str)],
        mut body: Value,
        hl: &str,
        gl: Option<&str>,
    ) -> Result<Value> {
        let mut url = format!("https://music.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false&hl={hl}");
        for (k, v) in query_extra {
            url.push('&');
            url.push_str(k);
            url.push('=');
            url.push_str(&url::form_urlencoded::byte_serialize(v.as_bytes()).collect::<String>());
        }

        for attempt in 0..2 {
            let (context, headers) = self
                .build_request_envelope(ClientProfile::WebRemix, hl, gl, attempt == 1)
                .await;
            body["context"] = context;

            let resp = self
                .http
                .post(&url)
                .headers(headers)
                .json(&body)
                .send()
                .await
                .map_err(|e| AppError::UpstreamError(format!("InnerTube {endpoint} failed: {e}")))?;

            let status = resp.status();
            if status.as_u16() == 403 && attempt == 0 {
                continue;
            }
            if status.as_u16() == 429 {
                return Err(AppError::RateLimited("YouTube Music rate limit exceeded".into()));
            }
            if !status.is_success() {
                return Err(AppError::UpstreamError(format!(
                    "InnerTube {endpoint} returned HTTP {status}"
                )));
            }
            let val: Value = resp
                .json()
                .await
                .map_err(|e| AppError::UpstreamError(format!("Invalid InnerTube JSON: {e}")))?;
            return Ok(val);
        }

        Err(AppError::UpstreamError(format!(
            "InnerTube {endpoint} failed after retry"
        )))
    }

    /// Calls `player` endpoint with a specific `ClientProfile` (used by 5-tier stream waterfall).
    pub async fn player(&self, video_id: &str, profile: ClientProfile) -> Result<Value> {
        validate_youtube_video_id(video_id)?;
        let base_host = match profile {
            ClientProfile::IosProducer
            | ClientProfile::VisionOs
            | ClientProfile::AndroidVr
            | ClientProfile::Ios
            | ClientProfile::Android => "https://www.youtube.com",
            ClientProfile::AndroidMusic | ClientProfile::WebRemix => "https://music.youtube.com",
        };
        let url = format!("{base_host}/youtubei/v1/player?prettyPrint=false");

        let (context, headers) = self
            .build_request_envelope(profile, "en", Some("US"), false)
            .await;

        let body = json!({
            "context": context,
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });

        let resp = self
            .http
            .post(&url)
            .headers(headers)
            .timeout(Duration::from_secs(10))
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                AppError::UpstreamError(format!(
                    "InnerTube player ({}) failed: {e}",
                    profile.tier_name()
                ))
            })?;

        if !resp.status().is_success() {
            return Err(AppError::UpstreamError(format!(
                "InnerTube player ({}) returned HTTP {}",
                profile.tier_name(),
                resp.status()
            )));
        }
        let val: Value = resp.json().await.map_err(|e| {
            AppError::UpstreamError(format!(
                "Invalid player JSON ({}): {e}",
                profile.tier_name()
            ))
        })?;
        Ok(val)
    }

    // -------------------------------------------------------------------------
    // Discovery Endpoints
    // -------------------------------------------------------------------------

    pub async fn home(
        &self,
        continuation: Option<&str>,
        lang: Option<&str>,
    ) -> Result<HomeResponse> {
        let (hl, gl) = resolve_locale(lang);
        let json = if let Some(tok) = continuation.filter(|s| !s.trim().is_empty()) {
            self.post_music_api(
                "browse",
                &[("ctoken", tok), ("continuation", tok), ("type", "next")],
                json!({ "continuation": tok }),
                hl,
                Some(gl),
            )
            .await?
        } else {
            self.post_music_api(
                "browse",
                &[],
                json!({ "browseId": "FEmusic_home" }),
                hl,
                Some(gl),
            )
            .await?
        };
        Ok(parser::parse_home(&json))
    }

    pub async fn explore(&self, country: Option<&str>, lang: Option<&str>) -> Result<ExploreResponse> {
        let (hl, default_gl) = resolve_locale(lang);
        let country_code = match country {
            Some(c) if !c.trim().is_empty() => validate_country_code(c)?,
            _ => default_gl.to_string(),
        };

        let (explore_res, releases_res, charts_res, moods_res) = tokio::join!(
            self.post_music_api(
                "browse",
                &[],
                json!({ "browseId": "FEmusic_explore" }),
                hl,
                Some(&country_code),
            ),
            self.post_music_api(
                "browse",
                &[],
                json!({ "browseId": "FEmusic_new_releases" }),
                hl,
                Some(&country_code),
            ),
            self.post_music_api(
                "browse",
                &[],
                json!({
                    "browseId": "FEmusic_charts",
                    "formData": { "selectedValues": [country_code.as_str()] }
                }),
                hl,
                Some(&country_code),
            ),
            self.post_music_api(
                "browse",
                &[],
                json!({ "browseId": "FEmusic_moods_and_genres" }),
                hl,
                Some(&country_code),
            ),
        );

        let mut all_shelves = Vec::new();
        let mut seen_titles = HashSet::new();

        for res in [releases_res, explore_res, charts_res] {
            if let Ok(val) = res {
                let parsed = parser::parse_home(&val);
                for shelf in parsed.shelves {
                    let key = shelf.title.trim().to_ascii_lowercase();
                    if !shelf.items.is_empty() && seen_titles.insert(key) {
                        all_shelves.push(shelf);
                    }
                }
            }
        }

        let editorial = if !all_shelves.is_empty() {
            Some(all_shelves.remove(0))
        } else {
            None
        };

        let moods = match moods_res {
            Ok(val) => parser::parse_moods(&val)
                .sections
                .into_iter()
                .flat_map(|s| s.items)
                .take(16)
                .collect(),
            Err(_) => Vec::new(),
        };

        Ok(ExploreResponse {
            editorial,
            shelves: all_shelves,
            moods,
        })
    }

    pub async fn charts(&self, country: Option<&str>, lang: Option<&str>) -> Result<ChartsResponse> {
        let (hl, _) = resolve_locale(lang);
        let country_code = match country {
            Some(c) if !c.trim().is_empty() => validate_country_code(c)?,
            _ => "TH".to_string(),
        };

        let gl = if country_code == "ZZ" {
            "US"
        } else {
            country_code.as_str()
        };

        let val = self
            .post_music_api(
                "browse",
                &[],
                json!({
                    "browseId": "FEmusic_charts",
                    "formData": { "selectedValues": [country_code.as_str()] }
                }),
                hl,
                Some(gl),
            )
            .await?;

        let parsed = parser::parse_home(&val);
        let countries = vec![
            ChartCountry {
                code: "TH".into(),
                name: "Thailand".into(),
            },
            ChartCountry {
                code: "ZZ".into(),
                name: "Global".into(),
            },
            ChartCountry {
                code: "US".into(),
                name: "United States".into(),
            },
            ChartCountry {
                code: "JP".into(),
                name: "Japan".into(),
            },
            ChartCountry {
                code: "KR".into(),
                name: "South Korea".into(),
            },
            ChartCountry {
                code: "GB".into(),
                name: "United Kingdom".into(),
            },
        ];

        Ok(ChartsResponse {
            country: country_code,
            countries,
            shelves: parsed.shelves,
        })
    }

    pub async fn moods(&self, lang: Option<&str>) -> Result<MoodsResponse> {
        let (hl, gl) = resolve_locale(lang);
        let val = self
            .post_music_api(
                "browse",
                &[],
                json!({ "browseId": "FEmusic_moods_and_genres" }),
                hl,
                Some(gl),
            )
            .await?;
        Ok(parser::parse_moods(&val))
    }

    pub async fn search(
        &self,
        query: &str,
        filter: SearchFilter,
        continuation: Option<&str>,
        lang: Option<&str>,
    ) -> Result<SearchResponse> {
        let q = query.trim();
        if q.is_empty() || q.len() > 256 {
            return Err(AppError::BadRequest(
                "Search query must be between 1 and 256 characters".into(),
            ));
        }
        let (hl, _) = resolve_locale(lang);
        // Omit gl for EN search so YouTube uses natural regional relevance (§3.1)
        let gl = if hl == "th" { Some("TH") } else { None };

        let val = if let Some(tok) = continuation.filter(|s| !s.trim().is_empty()) {
            self.post_music_api(
                "search",
                &[("ctoken", tok), ("continuation", tok), ("type", "next")],
                json!({ "continuation": tok }),
                hl,
                gl,
            )
            .await?
        } else {
            let mut body = json!({ "query": q });
            if let Some(params) = filter.innertube_params() {
                body["params"] = json!(params);
            }
            self.post_music_api("search", &[], body, hl, gl).await?
        };

        Ok(parser::parse_search(&val, q, filter))
    }

    pub async fn search_suggestions(
        &self,
        query: &str,
        lang: Option<&str>,
    ) -> Result<SearchSuggestionsResponse> {
        let q = query.trim();
        if q.is_empty() || q.len() > 200 {
            return Err(AppError::BadRequest(
                "Suggestion query must be between 1 and 200 characters".into(),
            ));
        }
        let (hl, _) = resolve_locale(lang);
        let val = self
            .post_music_api(
                "music/get_search_suggestions",
                &[],
                json!({ "input": q }),
                hl,
                None,
            )
            .await?;
        let suggestions = parser::parse_search_suggestions(&val);
        Ok(SearchSuggestionsResponse {
            query: q.to_string(),
            suggestions,
        })
    }

    pub async fn browse(
        &self,
        browse_id: &str,
        params: Option<&str>,
        continuation: Option<&str>,
        lang: Option<&str>,
    ) -> Result<BrowseResponse> {
        validate_browse_id(browse_id)?;
        let (hl, gl) = resolve_locale(lang);

        let val = if let Some(tok) = continuation.filter(|s| !s.trim().is_empty()) {
            self.post_music_api(
                "browse",
                &[("ctoken", tok), ("continuation", tok), ("type", "next")],
                json!({ "continuation": tok }),
                hl,
                Some(gl),
            )
            .await?
        } else {
            let mut body = json!({ "browseId": browse_id });
            if let Some(p) = params.filter(|s| !s.trim().is_empty()) {
                body["params"] = json!(p);
            }
            self.post_music_api("browse", &[], body, hl, Some(gl)).await?
        };

        Ok(parser::parse_browse(&val, browse_id))
    }

    /// Fetches Up Next / Radio queue for a track (`POST next`, `playlistId = "RDAMVM" + videoId`).
    pub async fn next_radio(&self, video_id: &str, lang: Option<&str>) -> Result<Vec<Track>> {
        validate_youtube_video_id(video_id)?;
        let (hl, gl) = resolve_locale(lang);
        let playlist_id = format!("RDAMVM{video_id}");
        let val = self
            .post_music_api(
                "next",
                &[],
                json!({
                    "videoId": video_id,
                    "playlistId": playlist_id,
                    "isAudioOnly": true,
                    "enablePersistentPlaylistPanel": true,
                    "tunerSettingValue": "AUTOMIX_SETTING_NORMAL"
                }),
                hl,
                Some(gl),
            )
            .await?;
        Ok(parser::parse_next_radio(&val, video_id))
    }
}

fn resolve_locale(lang: Option<&str>) -> (&'static str, &'static str) {
    match lang.map(|l| l.to_ascii_lowercase()).as_deref() {
        Some("th") => ("th", "TH"),
        _ => ("en", "US"),
    }
}
