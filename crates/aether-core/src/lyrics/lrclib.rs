use once_cell::sync::Lazy;
use regex::Regex;
use serde::Deserialize;

use crate::error::Result;
use crate::models::{LyricLine, LyricWord, LyricsResponse};

static NOISE_PARENS_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\s*[\(\[](?:official\s*(?:music\s*)?(?:video|audio|lyric(?:s)?\s*video|visualizer|mv)|lyrics?|audio|hd|hq|4k|mv|remastered(?:\s*\d{4})?|from\s+[^)\]]+|feat\.?[^)\]]+|ft\.?[^)\]]+)[\)\]]")
        .expect("valid noise regex")
});
static PIPE_SUFFIX_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\s*\|.*$").expect("valid pipe suffix regex"));
static LRC_TIME_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\[(\d{1,3}):(\d{2})(?:[.:](\d{1,3}))?\]").expect("valid lrc regex"));
static WORD_TIME_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"<(\d{1,3}):(\d{2})(?:[.:](\d{1,3}))?>").expect("valid word regex"));

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibItem {
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    duration: Option<f64>,
}

/// Cleans YouTube noise tags like `(Official Video)`, `[Lyrics]`, `| Topic` before querying LRCLIB.
pub fn clean_track_query(raw: &str) -> String {
    let no_pipe = PIPE_SUFFIX_RE.replace(raw, "");
    let no_noise = NOISE_PARENS_RE.replace_all(&no_pipe, "");
    let collapsed = no_noise
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.is_empty() {
        raw.trim().to_string()
    } else {
        collapsed
    }
}

pub fn clean_artist_query(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_end_matches(" - Topic")
        .trim_end_matches("VEVO")
        .trim();
    // Primary artist before `, ` or ` & ` or ` x ` if very long
    trimmed.to_string()
}

pub async fn fetch_from_lrclib(
    http: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<f64>,
) -> Result<LyricsResponse> {
    let clean_title = clean_track_query(title);
    let clean_artist = clean_artist_query(artist);
    let dur_int = duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| d.round() as u64);

    // 1. Try exact match `/api/get`
    let mut get_params: Vec<(&str, String)> = vec![
        ("track_name", clean_title.clone()),
        ("artist_name", clean_artist.clone()),
    ];
    if let Some(alb) = album.map(str::trim).filter(|a| !a.is_empty()) {
        get_params.push(("album_name", alb.to_string()));
    }
    if let Some(d) = dur_int {
        get_params.push(("duration", d.to_string()));
    }

    if let Ok(resp) = http
        .get("https://lrclib.net/api/get")
        .query(&get_params)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(item) = resp.json::<LrcLibItem>().await {
                let built = build_response_from_item(item);
                if built.found || built.instrumental {
                    return Ok(built);
                }
            }
        }
    }

    // 2. Fallback to `/api/search` selecting closest duration preferring non-empty `syncedLyrics`
    let search_params = [
        ("track_name", clean_title.as_str()),
        ("artist_name", clean_artist.as_str()),
    ];
    if let Ok(resp) = http
        .get("https://lrclib.net/api/search")
        .query(&search_params)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(items) = resp.json::<Vec<LrcLibItem>>().await {
                if let Some(best) = select_best_lrclib_item(items, duration_secs) {
                    return Ok(build_response_from_item(best));
                }
            }
        }
    }

    // 3. Broad query fallback (`q = "<title> <artist>"`) if track/artist split didn't match
    let combined = format!("{clean_title} {clean_artist}");
    if let Ok(resp) = http
        .get("https://lrclib.net/api/search")
        .query(&[("q", combined.as_str())])
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(items) = resp.json::<Vec<LrcLibItem>>().await {
                if let Some(best) = select_best_lrclib_item(items, duration_secs) {
                    return Ok(build_response_from_item(best));
                }
            }
        }
    }

    Ok(LyricsResponse {
        found: false,
        synced: false,
        instrumental: false,
        provider: None,
        lines: Vec::new(),
        plain_lyrics: None,
    })
}

fn select_best_lrclib_item(items: Vec<LrcLibItem>, target_duration: Option<f64>) -> Option<LrcLibItem> {
    let mut best: Option<(i32, f64, LrcLibItem)> = None;
    for item in items {
        let has_synced = item
            .synced_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_plain = item
            .plain_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_synced && !has_plain && !item.instrumental {
            continue;
        }
        let tier = if has_synced {
            3
        } else if has_plain {
            2
        } else {
            1
        };
        let dur_diff = match (target_duration, item.duration) {
            (Some(t), Some(d)) if t > 0.0 && d > 0.0 => (t - d).abs(),
            _ => 15.0,
        };
        // Reject wildly different duration matches (> 45s off) if we have a target duration
        if target_duration.is_some() && dur_diff > 45.0 {
            continue;
        }
        let replace = match &best {
            None => true,
            Some((best_tier, best_diff, _)) => {
                tier > *best_tier || (tier == *best_tier && dur_diff < *best_diff)
            }
        };
        if replace {
            best = Some((tier, dur_diff, item));
        }
    }
    best.map(|(_, _, item)| item)
}

fn build_response_from_item(item: LrcLibItem) -> LyricsResponse {
    if item.instrumental {
        return LyricsResponse {
            found: true,
            synced: false,
            instrumental: true,
            provider: Some("lrclib".to_string()),
            lines: Vec::new(),
            plain_lyrics: None,
        };
    }

    let plain = item
        .plain_lyrics
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(synced_raw) = item.synced_lyrics.filter(|s| !s.trim().is_empty()) {
        let lines = parse_lrc(&synced_raw);
        if !lines.is_empty() {
            let plain_fallback = plain.or_else(|| {
                Some(
                    lines
                        .iter()
                        .filter(|l| !l.is_gap)
                        .map(|l| l.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            });
            return LyricsResponse {
                found: true,
                synced: true,
                instrumental: false,
                provider: Some("lrclib".to_string()),
                lines,
                plain_lyrics: plain_fallback,
            };
        }
    }

    if let Some(plain_text) = plain {
        let lines: Vec<LyricLine> = plain_text
            .lines()
            .map(|line| LyricLine {
                time_ms: 0,
                end_time_ms: None,
                text: line.trim().to_string(),
                words: None,
                alignment: "start".to_string(),
                is_gap: false,
            })
            .filter(|l| !l.text.is_empty())
            .collect();
        return LyricsResponse {
            found: !lines.is_empty(),
            synced: false,
            instrumental: false,
            provider: Some("lrclib".to_string()),
            lines,
            plain_lyrics: Some(plain_text),
        };
    }

    LyricsResponse {
        found: false,
        synced: false,
        instrumental: false,
        provider: None,
        lines: Vec::new(),
        plain_lyrics: None,
    }
}

fn parse_timestamp_ms(min_str: &str, sec_str: &str, frac_str: Option<&str>) -> Option<u64> {
    let mins: u64 = min_str.parse().ok()?;
    let secs: u64 = sec_str.parse().ok()?;
    let millis: u64 = match frac_str {
        None => 0,
        Some(f) if f.len() == 1 => f.parse::<u64>().ok()? * 100,
        Some(f) if f.len() == 2 => f.parse::<u64>().ok()? * 10,
        Some(f) => f[..3.min(f.len())].parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1_000 + millis)
}

/// Parses standard LRC `[mm:ss.xx]` (including multi-tag lines) and enhanced LRC `<mm:ss.xx>` word timings.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut raw_entries: Vec<(u64, String, Option<Vec<LyricWord>>, String)> = Vec::new();

    for raw_line in lrc.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut timestamps = Vec::new();
        let mut last_end = 0usize;
        for cap in LRC_TIME_RE.captures_iter(trimmed) {
            let full = cap.get(0).unwrap();
            if let Some(ms) = parse_timestamp_ms(
                cap.get(1).unwrap().as_str(),
                cap.get(2).unwrap().as_str(),
                cap.get(3).map(|m| m.as_str()),
            ) {
                timestamps.push(ms);
                last_end = full.end();
            }
        }
        if timestamps.is_empty() {
            continue;
        }

        let mut body = trimmed[last_end..].trim().to_string();
        let mut alignment = "start".to_string();
        if let Some(rest) = body.strip_prefix("v2:") {
            alignment = "end".to_string();
            body = rest.trim().to_string();
        } else if let Some(rest) = body.strip_prefix("v1:") {
            body = rest.trim().to_string();
        }

        // Parse enhanced word timings `<mm:ss.xx>word` if present
        let (clean_text, words) = if WORD_TIME_RE.is_match(&body) {
            parse_enhanced_words(&body)
        } else {
            (body, None)
        };

        for ts in timestamps {
            raw_entries.push((ts, clean_text.clone(), words.clone(), alignment.clone()));
        }
    }

    raw_entries.sort_by_key(|(ts, _, _, _)| *ts);

    let mut lines: Vec<LyricLine> = Vec::with_capacity(raw_entries.len());
    for i in 0..raw_entries.len() {
        let (time_ms, text, mut words, alignment) = raw_entries[i].clone();
        let next_ts = raw_entries.get(i + 1).map(|e| e.0);
        let end_time_ms = next_ts.map(|n| n.max(time_ms));

        if let Some(ref mut ws) = words {
            if let Some(last) = ws.last_mut() {
                if last.end_ms <= last.start_ms {
                    last.end_ms = end_time_ms.unwrap_or(last.start_ms + 600);
                }
            }
        }

        let is_empty = text.trim().is_empty() || text.trim() == "♪";
        lines.push(LyricLine {
            time_ms,
            end_time_ms,
            text: if is_empty { String::new() } else { text },
            words,
            alignment,
            is_gap: is_empty,
        });
    }

    // Remove trailing pure-gap markers
    while lines.last().map(|l| l.is_gap).unwrap_or(false) {
        lines.pop();
    }

    lines
}

fn parse_enhanced_words(body: &str) -> (String, Option<Vec<LyricWord>>) {
    let matches: Vec<(usize, usize, u64)> = WORD_TIME_RE
        .captures_iter(body)
        .filter_map(|cap| {
            let m = cap.get(0)?;
            let ms = parse_timestamp_ms(
                cap.get(1)?.as_str(),
                cap.get(2)?.as_str(),
                cap.get(3).map(|f| f.as_str()),
            )?;
            Some((m.start(), m.end(), ms))
        })
        .collect();

    if matches.is_empty() {
        return (body.to_string(), None);
    }

    let mut words = Vec::with_capacity(matches.len());
    let mut joined = String::new();
    for i in 0..matches.len() {
        let (_, end_pos, start_ms) = matches[i];
        let next_start_pos = matches.get(i + 1).map(|m| m.0).unwrap_or(body.len());
        let next_ms = matches
            .get(i + 1)
            .map(|m| m.2)
            .unwrap_or(start_ms.saturating_add(500));
        let token = body[end_pos..next_start_pos].trim();
        if !token.is_empty() {
            if !joined.is_empty() {
                joined.push(' ');
            }
            joined.push_str(token);
            words.push(LyricWord {
                start_ms,
                end_ms: next_ms.max(start_ms),
                text: token.to_string(),
            });
        }
    }

    if words.is_empty() {
        (body.to_string(), None)
    } else {
        (joined, Some(words))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_noise_tags() {
        assert_eq!(
            clean_track_query("Never Gonna Give You Up (Official Music Video)"),
            "Never Gonna Give You Up"
        );
        assert_eq!(
            clean_track_query("Blinding Lights [Official Audio] | The Weeknd"),
            "Blinding Lights"
        );
    }

    #[test]
    fn parses_standard_and_enhanced_lrc() {
        let lrc = "\
[ar:Test Artist]
[00:12.50]Hello world
[00:16.00][01:02.25]Chorus line
[00:20.00]v2:<00:20.00>Sing <00:20.50>with <00:21.10>me
";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].time_ms, 12_500);
        assert_eq!(lines[0].text, "Hello world");
        assert_eq!(lines[1].time_ms, 16_000);
        assert_eq!(lines[1].text, "Chorus line");
        assert_eq!(lines[2].time_ms, 20_000);
        assert_eq!(lines[2].alignment, "end");
        assert_eq!(lines[2].text, "Sing with me");
        let words = lines[2].words.as_ref().unwrap();
        assert_eq!(words.len(), 3);
        assert_eq!(words[1].start_ms, 20_500);
        assert_eq!(words[1].text, "with");
        assert_eq!(lines[3].time_ms, 62_250);
    }
}
