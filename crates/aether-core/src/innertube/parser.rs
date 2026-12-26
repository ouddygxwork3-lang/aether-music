use std::collections::HashSet;

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value;

use crate::db::format_duration_ms;
use crate::models::{
    ArtistRef, BrowseResponse, HomeResponse, MoodCategory, MoodSection, MoodsResponse,
    SearchFilter, SearchResponse, Shelf, ShelfItem, Track,
};

static DURATION_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^\d{1,2}:\d{2}(?::\d{2})?$").expect("valid duration regex"));

const MOOD_FALLBACK_COLORS: [&str; 8] = [
    "#0EE0C2", "#FF9F0A", "#30D158", "#40C8E0", "#0A84FF", "#5E5CE6", "#BF5AF2", "#FF375F",
];

// -----------------------------------------------------------------------------
// Low-level JSON helpers
// -----------------------------------------------------------------------------

fn join_runs(val: &Value) -> String {
    if let Some(s) = val.get("simpleText").and_then(|v| v.as_str()) {
        return s.trim().to_string();
    }
    let Some(runs) = val.get("runs").and_then(|v| v.as_array()) else {
        return String::new();
    };
    let mut out = String::new();
    for run in runs {
        if let Some(t) = run.get("text").and_then(|v| v.as_str()) {
            out.push_str(t);
        }
    }
    out.trim().to_string()
}

fn best_thumbnail(val: &Value) -> Option<String> {
    let thumbs = val
        .pointer("/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| val.pointer("/croppedSquareThumbnailRenderer/thumbnail/thumbnails"))
        .or_else(|| val.pointer("/thumbnail/thumbnails"))
        .or_else(|| val.get("thumbnails"))
        .and_then(|v| v.as_array())?;

    let best = thumbs
        .iter()
        .filter_map(|t| {
            let url = t.get("url").and_then(|u| u.as_str())?;
            let w = t.get("width").and_then(|n| n.as_u64()).unwrap_or(0);
            Some((w, url))
        })
        .max_by_key(|(w, _)| *w)
        .or_else(|| {
            thumbs
                .last()
                .and_then(|t| t.get("url").and_then(|u| u.as_str()))
                .map(|u| (0, u))
        })?;

    Some(normalize_thumb_url(best.1))
}

fn normalize_thumb_url(raw: &str) -> String {
    if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with("http://") {
        raw.replacen("http://", "https://", 1)
    } else {
        raw.to_string()
    }
}

pub fn parse_duration_text(text: &str) -> u64 {
    let trimmed = text.trim();
    if !DURATION_RE.is_match(trimmed) {
        return 0;
    }
    let parts: Vec<u64> = trimmed
        .split(':')
        .filter_map(|p| p.parse::<u64>().ok())
        .collect();
    match parts.as_slice() {
        [m, s] => (m * 60 + s) * 1000,
        [h, m, s] => (h * 3600 + m * 60 + s) * 1000,
        _ => 0,
    }
}

fn has_explicit_badge(renderer: &Value) -> bool {
    let Some(badges) = renderer.get("badges").and_then(|v| v.as_array()) else {
        return false;
    };
    badges.iter().any(|b| {
        b.pointer("/musicInlineBadgeRenderer/icon/iconType")
            .and_then(|v| v.as_str())
            == Some("MUSIC_EXPLICIT_BADGE")
    })
}

fn page_type_of_nav(nav: &Value) -> Option<&str> {
    nav.pointer("/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
        .and_then(|v| v.as_str())
}

fn video_type_of_watch(nav: &Value) -> Option<&str> {
    nav.pointer("/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .and_then(|v| v.as_str())
}

fn classify_browse_type(browse_id: Option<&str>, page_type: Option<&str>) -> &'static str {
    if let Some(pt) = page_type {
        if pt.contains("ARTIST") || pt.contains("USER_CHANNEL") {
            return "artist";
        }
        if pt.contains("ALBUM") {
            return "album";
        }
        if pt.contains("PLAYLIST") {
            return "playlist";
        }
    }
    if let Some(id) = browse_id {
        if id.starts_with("UC") {
            return "artist";
        }
        if id.starts_with("MPREb") || id.starts_with("OLAK") {
            return "album";
        }
        if id.starts_with("VL") || id.starts_with("PL") || id.starts_with("RDCLAK") {
            return "playlist";
        }
    }
    "other"
}

fn extract_continuation(root: &Value) -> Option<String> {
    let mut found = None;
    walk_value(root, &mut |v| {
        if found.is_some() {
            return;
        }
        if let Some(tok) = v
            .pointer("/nextContinuationData/continuation")
            .and_then(|x| x.as_str())
        {
            found = Some(tok.to_string());
            return;
        }
        if let Some(ci) = v.get("continuationItemRenderer") {
            if let Some(tok) = ci
                .pointer("/continuationEndpoint/continuationCommand/token")
                .and_then(|x| x.as_str())
            {
                found = Some(tok.to_string());
                return;
            }
            if let Some(cmds) = ci
                .pointer("/continuationEndpoint/commandExecutorCommand/commands")
                .and_then(|x| x.as_array())
            {
                for cmd in cmds {
                    if let Some(tok) = cmd
                        .pointer("/continuationCommand/token")
                        .and_then(|x| x.as_str())
                    {
                        found = Some(tok.to_string());
                        return;
                    }
                }
            }
        }
    });
    found
}

fn walk_value<F>(val: &Value, f: &mut F)
where
    F: FnMut(&Value),
{
    f(val);
    match val {
        Value::Object(map) => {
            for v in map.values() {
                walk_value(v, f);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                walk_value(v, f);
            }
        }
        _ => {}
    }
}

fn slugify_shelf_id(title: &str, idx: usize) -> String {
    let slug: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if slug.is_empty() {
        format!("shelf-{idx}")
    } else {
        format!("{slug}-{idx}")
    }
}

fn argb_int_to_hex(color_int: i64) -> String {
    let rgb = (color_int as u64) & 0x00FF_FFFF;
    format!("#{rgb:06X}")
}

// -----------------------------------------------------------------------------
// Renderer Parsers
// -----------------------------------------------------------------------------

fn parse_two_row_item(r: &Value) -> Option<ShelfItem> {
    let title = join_runs(r.get("title")?);
    if title.is_empty() {
        return None;
    }
    let subtitle = r.get("subtitle").map(join_runs).unwrap_or_default();
    let thumbnail_url = r.get("thumbnailRenderer").and_then(best_thumbnail);
    let nav = r.get("navigationEndpoint").unwrap_or(&Value::Null);

    let mut video_id = nav
        .pointer("/watchEndpoint/videoId")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let mut browse_id = nav
        .pointer("/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let page_type = page_type_of_nav(nav);

    // Handle MPED<videoId> episode/track links (§3.2)
    if let Some(ref bid) = browse_id {
        if let Some(stripped) = bid.strip_prefix("MPED") {
            if stripped.len() == 11 {
                video_id = Some(stripped.to_string());
                browse_id = None;
            }
        }
    }

    // Fallback: play overlay watchEndpoint
    if video_id.is_none() && browse_id.is_none() {
        video_id = r
            .pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
    }

    let browse_type = if video_id.is_some() && browse_id.is_none() {
        "track"
    } else {
        classify_browse_type(browse_id.as_deref(), page_type)
    };

    let is_video = matches!(
        video_type_of_watch(nav),
        Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
    );

    let mut artist_id = None;
    let mut album_id = None;
    if let Some(runs) = r.pointer("/subtitle/runs").and_then(|v| v.as_array()) {
        for run in runs {
            if let Some(rnav) = run.get("navigationEndpoint") {
                let pt = page_type_of_nav(rnav).unwrap_or("");
                let bid = rnav.pointer("/browseEndpoint/browseId").and_then(|v| v.as_str());
                if pt.contains("ARTIST") && artist_id.is_none() {
                    artist_id = bid.map(str::to_string);
                } else if pt.contains("ALBUM") && album_id.is_none() {
                    album_id = bid.map(str::to_string);
                }
            }
        }
    }

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id,
        browse_id,
        browse_type: browse_type.to_string(),
        is_video,
        is_explicit: has_explicit_badge(r),
        duration_ms: 0,
        duration_text: None,
        artist_id,
        album_id,
    })
}

fn parse_responsive_list_item(
    r: &Value,
    fallback_artist: Option<&str>,
    fallback_album: Option<&str>,
    fallback_album_id: Option<&str>,
    fallback_thumb: Option<&str>,
) -> Option<(ShelfItem, Option<Track>)> {
    let flex_cols = r.get("flexColumns").and_then(|v| v.as_array())?;
    let col0_text = flex_cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));
    let title = col0_text.map(join_runs).unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let col1_text = flex_cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));
    let subtitle_raw = col1_text.map(join_runs).unwrap_or_default();

    // Check browse navigationEndpoint FIRST so albums/artists/playlists with play overlays
    // are not misclassified as tracks (§3.2).
    let nav = r.get("navigationEndpoint").unwrap_or(&Value::Null);
    let nav_browse_id = nav
        .pointer("/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let nav_page_type = page_type_of_nav(nav);

    let title_run_nav = col0_text
        .and_then(|t| t.pointer("/runs/0/navigationEndpoint"))
        .unwrap_or(&Value::Null);
    let title_watch_vid = title_run_nav
        .pointer("/watchEndpoint/videoId")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let playlist_item_vid = r
        .pointer("/playlistItemData/videoId")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let overlay_watch_nav = r
        .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint")
        .unwrap_or(&Value::Null);
    let overlay_vid = overlay_watch_nav
        .pointer("/watchEndpoint/videoId")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let video_id = playlist_item_vid.or(title_watch_vid).or(overlay_vid);

    let is_browse_entity = nav_browse_id.is_some()
        && matches!(
            classify_browse_type(nav_browse_id.as_deref(), nav_page_type),
            "album" | "artist" | "playlist"
        );

    let thumbnail_url = r
        .get("thumbnail")
        .and_then(best_thumbnail)
        .or_else(|| fallback_thumb.map(str::to_string));

    // Extract duration from fixedColumns OR subtitle segments
    let mut duration_text: Option<String> = None;
    if let Some(fixed_cols) = r.get("fixedColumns").and_then(|v| v.as_array()) {
        for fc in fixed_cols {
            if let Some(txt) = fc.pointer("/musicResponsiveListItemFixedColumnRenderer/text") {
                let s = join_runs(txt);
                if DURATION_RE.is_match(&s) {
                    duration_text = Some(s);
                    break;
                }
            }
        }
    }

    let mut artists: Vec<ArtistRef> = Vec::new();
    let mut album: Option<String> = None;
    let mut album_id: Option<String> = None;

    if let Some(runs) = col1_text
        .and_then(|t| t.get("runs"))
        .and_then(|v| v.as_array())
    {
        for run in runs {
            let text = run.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
            if text.is_empty() || text == "•" || text == "·" || text == "&" || text == "," {
                continue;
            }
            if DURATION_RE.is_match(text) {
                if duration_text.is_none() {
                    duration_text = Some(text.to_string());
                }
                continue;
            }
            if let Some(rnav) = run.get("navigationEndpoint") {
                let pt = page_type_of_nav(rnav).unwrap_or("");
                let bid = rnav
                    .pointer("/browseEndpoint/browseId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                if pt.contains("ARTIST") || pt.contains("USER_CHANNEL") {
                    artists.push(ArtistRef {
                        name: text.to_string(),
                        browse_id: bid,
                    });
                } else if pt.contains("ALBUM") {
                    album = Some(text.to_string());
                    album_id = bid;
                }
            }
        }
    }

    // Fallback artist extraction from subtitle bullet segments if no linked artist runs
    if artists.is_empty() && !subtitle_raw.is_empty() {
        let skip_labels = [
            "song",
            "video",
            "album",
            "single",
            "ep",
            "artist",
            "playlist",
            "เพลง",
            "วิดีโอ",
            "อัลบั้ม",
            "ซิงเกิล",
            "ศิลปิน",
            "เพลย์ลิสต์",
        ];
        for seg in subtitle_raw.split('•').map(str::trim) {
            if seg.is_empty() || DURATION_RE.is_match(seg) {
                continue;
            }
            let lower = seg.to_ascii_lowercase();
            if skip_labels.contains(&lower.as_str())
                || lower.ends_with(" plays")
                || lower.ends_with(" views")
                || lower.ends_with(" songs")
                || lower.ends_with(" subscribers")
            {
                continue;
            }
            artists.push(ArtistRef {
                name: seg.to_string(),
                browse_id: None,
            });
            break;
        }
    }
    if artists.is_empty() {
        if let Some(fa) = fallback_artist.filter(|s| !s.trim().is_empty()) {
            artists.push(ArtistRef {
                name: fa.to_string(),
                browse_id: None,
            });
        }
    }
    if album.is_none() {
        album = fallback_album.map(str::to_string);
    }
    if album_id.is_none() {
        album_id = fallback_album_id.map(str::to_string);
    }

    let duration_ms = duration_text
        .as_deref()
        .map(parse_duration_text)
        .unwrap_or(0);
    let is_explicit = has_explicit_badge(r);
    let watch_type = video_type_of_watch(title_run_nav).or_else(|| video_type_of_watch(overlay_watch_nav));
    let is_video = matches!(
        watch_type,
        Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
    );

    let artist_display = if artists.is_empty() {
        "Unknown Artist".to_string()
    } else {
        artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let artist_id = artists.first().and_then(|a| a.browse_id.clone());

    let browse_type = if is_browse_entity {
        classify_browse_type(nav_browse_id.as_deref(), nav_page_type)
    } else if video_id.is_some() {
        "track"
    } else {
        classify_browse_type(nav_browse_id.as_deref(), nav_page_type)
    };

    let shelf_item = ShelfItem {
        title: title.clone(),
        subtitle: if subtitle_raw.is_empty() {
            artist_display.clone()
        } else {
            subtitle_raw
        },
        thumbnail_url: thumbnail_url.clone(),
        video_id: if is_browse_entity {
            None
        } else {
            video_id.clone()
        },
        browse_id: nav_browse_id,
        browse_type: browse_type.to_string(),
        is_video,
        is_explicit,
        duration_ms,
        duration_text: duration_text.clone(),
        artist_id,
        album_id: album_id.clone(),
    };

    let track = if !is_browse_entity {
        video_id.map(|vid| Track {
            video_id: vid,
            title,
            artist: artist_display,
            artists,
            album,
            album_id,
            duration_ms,
            duration_text,
            thumbnail_url,
            is_explicit,
            is_video,
            source: "youtube".to_string(),
            local_id: None,
            bitrate_kbps: None,
            format: None,
        })
    } else {
        None
    };

    Some((shelf_item, track))
}

fn parse_shelf_renderer(shelf_val: &Value, idx: usize) -> Option<Shelf> {
    if let Some(carousel) = shelf_val.get("musicCarouselShelfRenderer") {
        let header = carousel
            .pointer("/header/musicCarouselShelfBasicHeaderRenderer")
            .unwrap_or(&Value::Null);
        let title = header
            .get("title")
            .map(join_runs)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Featured".to_string());
        let subtitle = header
            .get("strapline")
            .map(join_runs)
            .filter(|s| !s.is_empty());
        let more_nav = header
            .pointer("/moreContentButton/buttonRenderer/navigationEndpoint")
            .unwrap_or(&Value::Null);
        let more_browse_id = more_nav
            .pointer("/browseEndpoint/browseId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let more_params = more_nav
            .pointer("/browseEndpoint/params")
            .and_then(|v| v.as_str())
            .map(str::to_string);

        let contents = carousel.get("contents").and_then(|v| v.as_array())?;
        let mut items = Vec::new();
        let mut responsive_count = 0usize;
        for c in contents {
            if let Some(two) = c.get("musicTwoRowItemRenderer") {
                if let Some(item) = parse_two_row_item(two) {
                    items.push(item);
                }
            } else if let Some(resp) = c.get("musicResponsiveListItemRenderer") {
                if let Some((item, _)) = parse_responsive_list_item(resp, None, None, None, None) {
                    responsive_count += 1;
                    items.push(item);
                }
            }
        }
        if items.is_empty() {
            return None;
        }

        let lower_title = title.to_ascii_lowercase();
        let video_count = items.iter().filter(|i| i.is_video).count();
        let layout = if lower_title.contains("speed dial") || lower_title.contains("ฟังด่วน") {
            "speedDial"
        } else if responsive_count > items.len() / 2
            || lower_title.contains("quick picks")
            || lower_title.contains("listen again")
            || lower_title.contains("เลือกให้คุณ")
        {
            "list"
        } else if video_count > items.len() / 2 {
            "video"
        } else {
            "cards"
        };

        return Some(Shelf {
            id: slugify_shelf_id(&title, idx),
            title,
            subtitle,
            layout: layout.to_string(),
            items,
            more_browse_id,
            more_params,
        });
    }

    if let Some(shelf) = shelf_val.get("musicShelfRenderer") {
        let title = shelf
            .get("title")
            .map(join_runs)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Songs".to_string());
        let more_nav = shelf.get("bottomEndpoint").unwrap_or(&Value::Null);
        let more_browse_id = more_nav
            .pointer("/browseEndpoint/browseId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let more_params = more_nav
            .pointer("/browseEndpoint/params")
            .and_then(|v| v.as_str())
            .map(str::to_string);

        let contents = shelf.get("contents").and_then(|v| v.as_array())?;
        let mut items = Vec::new();
        for c in contents {
            if let Some(resp) = c.get("musicResponsiveListItemRenderer") {
                if let Some((item, _)) = parse_responsive_list_item(resp, None, None, None, None) {
                    items.push(item);
                }
            } else if let Some(two) = c.get("musicTwoRowItemRenderer") {
                if let Some(item) = parse_two_row_item(two) {
                    items.push(item);
                }
            }
        }
        if items.is_empty() {
            return None;
        }
        return Some(Shelf {
            id: slugify_shelf_id(&title, idx),
            title,
            subtitle: None,
            layout: "list".to_string(),
            items,
            more_browse_id,
            more_params,
        });
    }

    if let Some(grid) = shelf_val.get("gridRenderer") {
        let title = grid
            .pointer("/header/gridHeaderRenderer/title")
            .map(join_runs)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Browse".to_string());
        let grid_items = grid.get("items").and_then(|v| v.as_array())?;
        let mut items = Vec::new();
        for g in grid_items {
            if let Some(two) = g.get("musicTwoRowItemRenderer") {
                if let Some(item) = parse_two_row_item(two) {
                    items.push(item);
                }
            }
        }
        if items.is_empty() {
            return None;
        }
        return Some(Shelf {
            id: slugify_shelf_id(&title, idx),
            title,
            subtitle: None,
            layout: "cards".to_string(),
            items,
            more_browse_id: None,
            more_params: None,
        });
    }

    None
}

// -----------------------------------------------------------------------------
// Top-Level Endpoint Parsers
// -----------------------------------------------------------------------------

pub fn parse_home(root: &Value) -> HomeResponse {
    let mut shelves = Vec::new();
    let mut idx = 0usize;

    walk_value(root, &mut |node| {
        if node.get("musicCarouselShelfRenderer").is_some()
            || node.get("musicShelfRenderer").is_some()
            || node.get("gridRenderer").is_some()
        {
            if let Some(shelf) = parse_shelf_renderer(node, idx) {
                idx += 1;
                shelves.push(shelf);
            }
        }
    });

    let continuation = extract_continuation(root);
    HomeResponse {
        shelves,
        continuation,
    }
}

pub fn parse_moods(root: &Value) -> MoodsResponse {
    let mut sections = Vec::new();
    let mut color_idx = 0usize;

    walk_value(root, &mut |node| {
        if let Some(grid) = node.get("gridRenderer") {
            let title = grid
                .pointer("/header/gridHeaderRenderer/title")
                .map(join_runs)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Moods & Genres".to_string());
            let mut items = Vec::new();
            if let Some(arr) = grid.get("items").and_then(|v| v.as_array()) {
                for entry in arr {
                    if let Some(btn) = entry.get("musicNavigationButtonRenderer") {
                        let label = btn.get("buttonText").map(join_runs).unwrap_or_default();
                        let browse_id = btn
                            .pointer("/clickCommand/browseEndpoint/browseId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if label.is_empty() || browse_id.is_empty() {
                            continue;
                        }
                        let params = btn
                            .pointer("/clickCommand/browseEndpoint/params")
                            .and_then(|v| v.as_str())
                            .map(str::to_string);
                        let color_hex = btn
                            .pointer("/solid/leftStripeColor")
                            .and_then(|v| v.as_i64())
                            .map(argb_int_to_hex)
                            .unwrap_or_else(|| {
                                let c = MOOD_FALLBACK_COLORS[color_idx % MOOD_FALLBACK_COLORS.len()];
                                color_idx += 1;
                                c.to_string()
                            });
                        items.push(MoodCategory {
                            title: label,
                            browse_id,
                            params,
                            color_hex,
                            thumbnail_url: None,
                        });
                    }
                }
            }
            if !items.is_empty() {
                sections.push(MoodSection { title, items });
            }
        }
    });

    MoodsResponse { sections }
}

pub fn parse_search(root: &Value, query: &str, filter: SearchFilter) -> SearchResponse {
    let mut top_result: Option<ShelfItem> = None;
    let mut tracks: Vec<Track> = Vec::new();
    let mut albums: Vec<ShelfItem> = Vec::new();
    let mut artists: Vec<ShelfItem> = Vec::new();
    let mut playlists: Vec<ShelfItem> = Vec::new();
    let mut seen_track_ids = HashSet::new();
    let mut seen_browse_ids = HashSet::new();

    walk_value(root, &mut |node| {
        if top_result.is_none() {
            if let Some(card) = node.get("musicCardShelfRenderer") {
                let title = card.get("title").map(join_runs).unwrap_or_default();
                if !title.is_empty() {
                    let subtitle = card.get("subtitle").map(join_runs).unwrap_or_default();
                    let thumbnail_url = card.get("thumbnail").and_then(best_thumbnail);
                    let on_tap = card.get("onTap").unwrap_or(&Value::Null);
                    let video_id = on_tap
                        .pointer("/watchEndpoint/videoId")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    let browse_id = on_tap
                        .pointer("/browseEndpoint/browseId")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    let page_type = page_type_of_nav(on_tap);
                    let browse_type = if video_id.is_some() && browse_id.is_none() {
                        "track"
                    } else {
                        classify_browse_type(browse_id.as_deref(), page_type)
                    };
                    top_result = Some(ShelfItem {
                        title,
                        subtitle,
                        thumbnail_url,
                        video_id,
                        browse_id,
                        browse_type: browse_type.to_string(),
                        is_video: matches!(
                            video_type_of_watch(on_tap),
                            Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
                        ),
                        is_explicit: has_explicit_badge(card),
                        duration_ms: 0,
                        duration_text: None,
                        artist_id: None,
                        album_id: None,
                    });
                }
            }
        }

        if let Some(resp) = node.get("musicResponsiveListItemRenderer") {
            if let Some((item, maybe_track)) =
                parse_responsive_list_item(resp, None, None, None, None)
            {
                match item.browse_type.as_str() {
                    "track" => {
                        if let Some(t) = maybe_track {
                            if seen_track_ids.insert(t.video_id.clone()) {
                                tracks.push(t);
                            }
                        }
                    }
                    "album" => {
                        if let Some(ref bid) = item.browse_id {
                            if seen_browse_ids.insert(bid.clone()) {
                                albums.push(item);
                            }
                        }
                    }
                    "artist" => {
                        if let Some(ref bid) = item.browse_id {
                            if seen_browse_ids.insert(bid.clone()) {
                                artists.push(item);
                            }
                        }
                    }
                    "playlist" => {
                        if let Some(ref bid) = item.browse_id {
                            if seen_browse_ids.insert(bid.clone()) {
                                playlists.push(item);
                            }
                        }
                    }
                    _ => {
                        if let Some(t) = maybe_track {
                            if seen_track_ids.insert(t.video_id.clone()) {
                                tracks.push(t);
                            }
                        }
                    }
                }
            }
        }
    });

    SearchResponse {
        query: query.to_string(),
        filter: filter.as_str().to_string(),
        top_result,
        tracks,
        albums,
        artists,
        playlists,
        continuation: extract_continuation(root),
    }
}

pub fn parse_search_suggestions(root: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    walk_value(root, &mut |node| {
        if let Some(sug) = node.get("searchSuggestionRenderer") {
            let text = sug
                .pointer("/navigationEndpoint/searchEndpoint/query")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| sug.get("suggestion").map(join_runs).unwrap_or_default());
            if !text.is_empty() && seen.insert(text.to_ascii_lowercase()) {
                out.push(text);
            }
        }
    });

    out.truncate(12);
    out
}

pub fn parse_browse(root: &Value, browse_id: &str) -> BrowseResponse {
    let browse_type = if browse_id.starts_with("UC") {
        "artist"
    } else if browse_id.starts_with("MPREb") || browse_id.starts_with("OLAK") {
        "album"
    } else if browse_id.starts_with("VL") || browse_id.starts_with("PL") || browse_id.starts_with("RDCLAK") {
        "playlist"
    } else if browse_id.starts_with("FEmusic_") {
        "mood"
    } else {
        "other"
    };

    let mut title = String::new();
    let mut subtitle = String::new();
    let mut description: Option<String> = None;
    let mut thumbnail_url: Option<String> = None;
    let mut subscriber_count: Option<String> = None;
    let mut monthly_listeners: Option<String> = None;

    // Extract header across all YouTube Music header renderer variants
    let header_candidates = [
        root.pointer("/header/musicImmersiveHeaderRenderer"),
        root.pointer("/header/musicVisualHeaderRenderer"),
        root.pointer("/header/musicDetailHeaderRenderer"),
        root.pointer("/header/musicHeaderRenderer"),
        root.pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer"),
        root.pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicEditablePlaylistDetailHeaderRenderer/header/musicResponsiveHeaderRenderer"),
    ];

    for h in header_candidates.into_iter().flatten() {
        if title.is_empty() {
            title = h.get("title").map(join_runs).unwrap_or_default();
        }
        if subtitle.is_empty() {
            let strap = h.get("straplineTextOne").map(join_runs).unwrap_or_default();
            let sub = h.get("subtitle").map(join_runs).unwrap_or_default();
            subtitle = match (strap.is_empty(), sub.is_empty()) {
                (false, false) => format!("{strap} • {sub}"),
                (false, true) => strap,
                (true, false) => sub,
                (true, true) => String::new(),
            };
        }
        if description.is_none() {
            let d = h
                .pointer("/description/musicDescriptionShelfRenderer/description")
                .or_else(|| h.get("description"))
                .map(join_runs)
                .filter(|s| !s.is_empty());
            description = d;
        }
        if thumbnail_url.is_none() {
            thumbnail_url = h
                .get("thumbnail")
                .and_then(best_thumbnail)
                .or_else(|| h.get("foregroundThumbnail").and_then(best_thumbnail));
        }
        if subscriber_count.is_none() {
            subscriber_count = h
                .pointer("/subscriptionButton/subscribeButtonRenderer/subscriberCountWithSubscribeText")
                .or_else(|| h.pointer("/subscriptionButton/subscribeButtonRenderer/longSubscriberCountText"))
                .map(join_runs)
                .filter(|s| !s.is_empty());
        }
        if monthly_listeners.is_none() {
            monthly_listeners = h
                .get("monthlyListenerCount")
                .map(join_runs)
                .filter(|s| !s.is_empty());
        }
    }

    // Fallback: deep search for musicResponsiveHeaderRenderer if nested
    if title.is_empty() {
        walk_value(root, &mut |node| {
            if title.is_empty() {
                if let Some(h) = node.get("musicResponsiveHeaderRenderer") {
                    title = h.get("title").map(join_runs).unwrap_or_default();
                    if subtitle.is_empty() {
                        subtitle = h.get("straplineTextOne").map(join_runs).unwrap_or_default();
                    }
                    if thumbnail_url.is_none() {
                        thumbnail_url = h.get("thumbnail").and_then(best_thumbnail);
                    }
                    if description.is_none() {
                        description = h
                            .pointer("/description/musicDescriptionShelfRenderer/description")
                            .map(join_runs)
                            .filter(|s| !s.is_empty());
                    }
                }
            }
        });
    }

    if title.is_empty() {
        title = browse_id.to_string();
    }

    let fallback_artist = if browse_type == "artist" {
        Some(title.as_str())
    } else if browse_type == "album" {
        subtitle
            .split('•')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let fallback_album = if browse_type == "album" {
        Some(title.as_str())
    } else {
        None
    };
    let fallback_album_id = if browse_type == "album" {
        Some(browse_id)
    } else {
        None
    };

    let mut tracks = Vec::new();
    let mut seen_tracks = HashSet::new();
    let mut shelves = Vec::new();
    let mut shelf_idx = 0usize;

    walk_value(root, &mut |node| {
        // Playlists: musicPlaylistShelfRenderer (skip suggestion shelves)
        if let Some(pl_shelf) = node.get("musicPlaylistShelfRenderer") {
            if let Some(contents) = pl_shelf.get("contents").and_then(|v| v.as_array()) {
                for item in contents {
                    if let Some(resp) = item.get("musicResponsiveListItemRenderer") {
                        if let Some((_, Some(t))) = parse_responsive_list_item(
                            resp,
                            fallback_artist,
                            fallback_album,
                            fallback_album_id,
                            thumbnail_url.as_deref(),
                        ) {
                            if seen_tracks.insert(t.video_id.clone()) {
                                tracks.push(t);
                            }
                        }
                    }
                }
            }
        }

        // Albums & Artist top songs: musicShelfRenderer
        if let Some(m_shelf) = node.get("musicShelfRenderer") {
            let shelf_title = m_shelf
                .get("title")
                .map(join_runs)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if shelf_title.contains("suggestion") {
                return;
            }
            if let Some(contents) = m_shelf.get("contents").and_then(|v| v.as_array()) {
                for item in contents {
                    if let Some(resp) = item.get("musicResponsiveListItemRenderer") {
                        if let Some((_, Some(t))) = parse_responsive_list_item(
                            resp,
                            fallback_artist,
                            fallback_album,
                            fallback_album_id,
                            thumbnail_url.as_deref(),
                        ) {
                            if seen_tracks.insert(t.video_id.clone()) {
                                tracks.push(t);
                            }
                        }
                    }
                }
            }
        }

        // Related / discography carousels & mood grids
        if node.get("musicCarouselShelfRenderer").is_some() || node.get("gridRenderer").is_some() {
            if let Some(shelf) = parse_shelf_renderer(node, shelf_idx) {
                shelf_idx += 1;
                shelves.push(shelf);
            }
        }
    });

    BrowseResponse {
        browse_id: browse_id.to_string(),
        browse_type: browse_type.to_string(),
        title,
        subtitle,
        description,
        thumbnail_url,
        subscriber_count,
        monthly_listeners,
        tracks,
        shelves,
        continuation: extract_continuation(root),
    }
}

pub fn parse_next_radio(root: &Value, seed_video_id: &str) -> Vec<Track> {
    let mut tracks = Vec::new();
    let mut seen = HashSet::from([seed_video_id.to_string()]);
    collect_radio_tracks(root, &mut seen, &mut tracks);
    tracks
}

/// Unlike `walk_value`, does not descend into a wrapper: it holds two versions of one song.
fn collect_radio_tracks(node: &Value, seen: &mut HashSet<String>, tracks: &mut Vec<Track>) {
    if let Some(wrapper) = node.get("playlistPanelVideoWrapperRenderer") {
        let primary = wrapper
            .pointer("/primaryRenderer/playlistPanelVideoRenderer")
            .and_then(parse_playlist_panel_video);
        let counterpart_panel =
            wrapper.pointer("/counterpart/0/counterpartRenderer/playlistPanelVideoRenderer");
        let counterpart = counterpart_panel.and_then(parse_playlist_panel_video);
        // Prefer the audio-only version.
        let counterpart_is_audio = counterpart_panel
            .and_then(|panel| panel.get("navigationEndpoint"))
            .and_then(video_type_of_watch)
            == Some("MUSIC_VIDEO_TYPE_ATV");

        let ids: Vec<String> = [&primary, &counterpart]
            .into_iter()
            .flatten()
            .map(|t| t.video_id.clone())
            .collect();
        if !ids.iter().any(|id| seen.contains(id)) {
            tracks.extend(if counterpart_is_audio {
                counterpart.or(primary)
            } else {
                primary.or(counterpart)
            });
        }
        seen.extend(ids);
        return;
    }

    if let Some(panel) = node.get("playlistPanelVideoRenderer") {
        if let Some(t) = parse_playlist_panel_video(panel) {
            if seen.insert(t.video_id.clone()) {
                tracks.push(t);
            }
        }
        return;
    }

    match node {
        Value::Object(map) => map
            .values()
            .for_each(|v| collect_radio_tracks(v, seen, tracks)),
        Value::Array(items) => items
            .iter()
            .for_each(|v| collect_radio_tracks(v, seen, tracks)),
        _ => {}
    }
}

fn parse_playlist_panel_video(panel: &Value) -> Option<Track> {
    let video_id = panel
        .get("videoId")
        .and_then(|v| v.as_str())
        .or_else(|| panel.pointer("/navigationEndpoint/watchEndpoint/videoId").and_then(|v| v.as_str()))?
        .to_string();
    let title = panel.get("title").map(join_runs).unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let length_text = panel
        .get("lengthText")
        .map(join_runs)
        .filter(|s| !s.is_empty());
    let duration_ms = length_text
        .as_deref()
        .map(parse_duration_text)
        .unwrap_or(0);

    let mut artists = Vec::new();
    let mut album = None;
    let mut album_id = None;
    if let Some(runs) = panel
        .pointer("/longBylineText/runs")
        .or_else(|| panel.pointer("/shortBylineText/runs"))
        .and_then(|v| v.as_array())
    {
        for run in runs {
            let text = run.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
            if text.is_empty() || text == "•" || text == "·" || text == "&" || text == "," {
                continue;
            }
            if let Some(rnav) = run.get("navigationEndpoint") {
                let pt = page_type_of_nav(rnav).unwrap_or("");
                let bid = rnav
                    .pointer("/browseEndpoint/browseId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                if pt.contains("ARTIST") || pt.contains("USER_CHANNEL") {
                    artists.push(ArtistRef {
                        name: text.to_string(),
                        browse_id: bid,
                    });
                } else if pt.contains("ALBUM") {
                    album = Some(text.to_string());
                    album_id = bid;
                }
            } else if artists.is_empty() {
                artists.push(ArtistRef {
                    name: text.to_string(),
                    browse_id: None,
                });
            }
        }
    }

    let artist = if artists.is_empty() {
        "Unknown Artist".to_string()
    } else {
        artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let thumbnail_url = panel.get("thumbnail").and_then(best_thumbnail);
    let is_video = matches!(
        video_type_of_watch(panel.get("navigationEndpoint").unwrap_or(&Value::Null)),
        Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
    );

    Some(Track {
        video_id,
        title,
        artist,
        artists,
        album,
        album_id,
        duration_ms,
        duration_text: length_text.or_else(|| {
            if duration_ms > 0 {
                Some(format_duration_ms(duration_ms))
            } else {
                None
            }
        }),
        thumbnail_url,
        is_explicit: has_explicit_badge(panel),
        is_video,
        source: "youtube".to_string(),
        local_id: None,
        bitrate_kbps: None,
        format: None,
    })
}

/// Extracts `Track` metadata from a `player` API response's `videoDetails`.
pub fn parse_track_from_player(root: &Value, video_id: &str) -> Option<Track> {
    let vd = root.get("videoDetails")?;
    let title = vd
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let author = vd
        .get("author")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .trim()
        .trim_end_matches(" - Topic")
        .to_string();
    let channel_id = vd
        .get("channelId")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let length_secs = vd
        .get("lengthSeconds")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| vd.get("lengthSeconds").and_then(|v| v.as_u64()))
        .unwrap_or(0);
    let duration_ms = length_secs * 1000;
    let thumbnail_url = vd
        .get("thumbnail")
        .and_then(best_thumbnail)
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));

    Some(Track {
        video_id: video_id.to_string(),
        title,
        artist: author.clone(),
        artists: vec![ArtistRef {
            name: author,
            browse_id: channel_id,
        }],
        album: None,
        album_id: None,
        duration_ms,
        duration_text: if duration_ms > 0 {
            Some(format_duration_ms(duration_ms))
        } else {
            None
        },
        thumbnail_url,
        is_explicit: false,
        is_video: false,
        source: "youtube".to_string(),
        local_id: None,
        bitrate_kbps: None,
        format: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn panel(video_id: &str, video_type: &str) -> Value {
        json!({ "playlistPanelVideoRenderer": {
            "videoId": video_id,
            "title": { "runs": [{ "text": "Song" }] },
            "longBylineText": { "runs": [{ "text": "Artist" }] },
            "lengthText": { "runs": [{ "text": "3:30" }] },
            "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": {
                "watchEndpointMusicConfig": { "musicVideoType": video_type }
            } } }
        } })
    }

    fn radio_ids(contents: Value) -> Vec<String> {
        let root = json!({ "contents": { "playlistPanelRenderer": { "contents": contents } } });
        parse_next_radio(&root, "seedseedsee")
            .into_iter()
            .map(|t| t.video_id)
            .collect()
    }

    #[test]
    fn radio_lists_a_song_with_a_music_video_once() {
        let wrapper = json!({ "playlistPanelVideoWrapperRenderer": {
            "primaryRenderer": panel("omvomvomvom", "MUSIC_VIDEO_TYPE_OMV"),
            "counterpart": [{ "counterpartRenderer": panel("atvatvatvat", "MUSIC_VIDEO_TYPE_ATV") }]
        } });
        let ids = radio_ids(json!([
            panel("seedseedsee", "MUSIC_VIDEO_TYPE_ATV"),
            wrapper,
            panel("plainplainp", "MUSIC_VIDEO_TYPE_ATV"),
        ]));
        assert_eq!(ids, ["atvatvatvat", "plainplainp"]);
    }

    #[test]
    fn radio_skips_the_other_version_of_the_seed() {
        let wrapper = json!({ "playlistPanelVideoWrapperRenderer": {
            "primaryRenderer": panel("seedseedsee", "MUSIC_VIDEO_TYPE_OMV"),
            "counterpart": [{ "counterpartRenderer": panel("atvatvatvat", "MUSIC_VIDEO_TYPE_ATV") }]
        } });
        assert!(radio_ids(json!([wrapper])).is_empty());
    }
}
