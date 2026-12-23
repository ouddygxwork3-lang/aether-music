use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::error::{AppError, Result};
use crate::models::{AppSettings, LyricsTranslateResponse};
use crate::security::validate_byok_https_url;

const MAX_LINES: usize = 500;
const MAX_TOTAL_BYTES: usize = 40 * 1024;
const GOOGLE_BATCH_CHARS: usize = 3500;
const GOOGLE_CLIENTS: [&str; 3] = ["gtx", "dict-chrome-ex", "webapp"];

/// Translates lyric lines with SQLite caching.
/// Uses optional user BYOK OpenAI-compatible API if configured in Settings, otherwise
/// Google Translate's public `translate.googleapis.com/translate_a/single` batched endpoint.
pub async fn translate_lines(
    http: &reqwest::Client,
    db: &Database,
    lines: &[String],
    target_lang: &str,
    source_lang: Option<&str>,
    settings: &AppSettings,
) -> Result<LyricsTranslateResponse> {
    if lines.len() > MAX_LINES {
        return Err(AppError::BadRequest(format!(
            "Too many lyric lines (max {MAX_LINES})"
        )));
    }
    let total_bytes: usize = lines.iter().map(|l| l.len()).sum();
    if total_bytes > MAX_TOTAL_BYTES {
        return Err(AppError::PayloadTooLarge(
            "Lyrics translation payload exceeds 40 KiB limit".into(),
        ));
    }

    let tgt = normalize_lang(target_lang)?;
    let src = match source_lang {
        Some(s) if !s.trim().is_empty() => normalize_lang(s)?,
        _ => "auto".to_string(),
    };

    if lines.is_empty() {
        return Ok(LyricsTranslateResponse {
            translated_lines: Vec::new(),
            source_lang: src,
            target_lang: tgt,
            from_cache: false,
        });
    }

    let cache_key = build_translation_cache_key(&src, &tgt, lines);
    if let Ok(Some((cached_src, cached_tgt, cached_lines))) = db.get_cached_translation(&cache_key) {
        if cached_lines.len() == lines.len() {
            return Ok(LyricsTranslateResponse {
                translated_lines: cached_lines,
                source_lang: cached_src,
                target_lang: cached_tgt,
                from_cache: true,
            });
        }
    }

    // Track non-empty line indices so blank lines always remain ""
    let non_empty_indices: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| if l.trim().is_empty() { None } else { Some(i) })
        .collect();

    if non_empty_indices.is_empty() {
        return Ok(LyricsTranslateResponse {
            translated_lines: vec![String::new(); lines.len()],
            source_lang: src,
            target_lang: tgt,
            from_cache: false,
        });
    }

    let non_empty_texts: Vec<&str> = non_empty_indices
        .iter()
        .map(|&i| lines[i].as_str())
        .collect();

    let (detected_src, translated_non_empty) = if let (Some(api_url), Some(api_key)) = (
        settings.translate_api_url.as_deref(),
        settings.translate_api_key.as_deref(),
    ) {
        match translate_via_byok_openai(
            http,
            api_url,
            api_key,
            settings.translate_api_model.as_deref(),
            &non_empty_texts,
            &tgt,
        )
        .await
        {
            Ok(res) if res.len() == non_empty_texts.len() => (src.clone(), res),
            _ => translate_via_google(http, &non_empty_texts, &src, &tgt).await?,
        }
    } else {
        translate_via_google(http, &non_empty_texts, &src, &tgt).await?
    };

    let mut final_lines = vec![String::new(); lines.len()];
    for (idx_pos, &orig_idx) in non_empty_indices.iter().enumerate() {
        if let Some(t) = translated_non_empty.get(idx_pos) {
            final_lines[orig_idx] = t.clone();
        } else {
            final_lines[orig_idx] = lines[orig_idx].clone();
        }
    }

    let _ = db.put_cached_translation(&cache_key, &detected_src, &tgt, &final_lines);

    Ok(LyricsTranslateResponse {
        translated_lines: final_lines,
        source_lang: detected_src,
        target_lang: tgt,
        from_cache: false,
    })
}

async fn translate_via_google(
    http: &reqwest::Client,
    lines: &[&str],
    source_lang: &str,
    target_lang: &str,
) -> Result<(String, Vec<String>)> {
    // Partition into batches of <= GOOGLE_BATCH_CHARS
    let mut batches: Vec<Vec<&str>> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut cur_len = 0usize;
    for &line in lines {
        let est = line.len() + 16;
        if !cur.is_empty() && cur_len + est > GOOGLE_BATCH_CHARS {
            batches.push(cur);
            cur = Vec::new();
            cur_len = 0;
        }
        cur.push(line);
        cur_len += est;
    }
    if !cur.is_empty() {
        batches.push(cur);
    }

    let mut all_out = Vec::with_capacity(lines.len());
    let mut detected_source = source_lang.to_string();

    for batch in batches {
        let (det, translated_batch) =
            translate_google_batch(http, &batch, source_lang, target_lang).await?;
        if detected_source == "auto" && !det.is_empty() {
            detected_source = det;
        }
        all_out.extend(translated_batch);
    }

    Ok((detected_source, all_out))
}

async fn translate_google_batch(
    http: &reqwest::Client,
    batch: &[&str],
    source_lang: &str,
    target_lang: &str,
) -> Result<(String, Vec<String>)> {
    // Use private-use markers `\u{E000}0001\u{E001}` so multi-line alignment survives translation.
    let mut payload = String::new();
    for (i, line) in batch.iter().enumerate() {
        if i > 0 {
            payload.push('\n');
        }
        payload.push_str(&format!("\u{E000}{:04}\u{E001} {}", i, line));
    }

    let mut last_err: Option<AppError> = None;
    for client in GOOGLE_CLIENTS {
        let resp = http
            .post("https://translate.googleapis.com/translate_a/single")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36",
            )
            .form(&[
                ("client", client),
                ("sl", source_lang),
                ("tl", target_lang),
                ("dt", "t"),
                ("q", payload.as_str()),
            ])
            .send()
            .await;

        let resp = match resp {
            Ok(r) if r.status().is_success() => r,
            Ok(r) if r.status().as_u16() == 429 => {
                last_err = Some(AppError::RateLimited(
                    "Translation service temporarily rate-limited".into(),
                ));
                continue;
            }
            Ok(r) => {
                last_err = Some(AppError::UpstreamError(format!(
                    "Translation service returned HTTP {}",
                    r.status()
                )));
                continue;
            }
            Err(e) => {
                last_err = Some(AppError::UpstreamError(format!(
                    "Translation network error: {e}"
                )));
                continue;
            }
        };

        let val: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(AppError::UpstreamError(format!(
                    "Invalid translation JSON: {e}"
                )));
                continue;
            }
        };

        let detected = val
            .get(2)
            .and_then(|v| v.as_str())
            .unwrap_or(source_lang)
            .to_string();

        let mut combined = String::new();
        if let Some(arr) = val.get(0).and_then(|v| v.as_array()) {
            for seg in arr {
                if let Some(piece) = seg.get(0).and_then(|v| v.as_str()) {
                    combined.push_str(piece);
                }
            }
        }

        if combined.is_empty() {
            continue;
        }

        let parsed = unpack_marked_translation(&combined, batch.len());
        if parsed.len() == batch.len() {
            return Ok((detected, parsed));
        }

        // Plain newline fallback without markers if marker parsing didn't align cleanly
        let fallback_payload = batch.join("\n");
        if let Ok(r2) = http
            .post("https://translate.googleapis.com/translate_a/single")
            .form(&[
                ("client", client),
                ("sl", source_lang),
                ("tl", target_lang),
                ("dt", "t"),
                ("q", fallback_payload.as_str()),
            ])
            .send()
            .await
        {
            if let Ok(v2) = r2.json::<serde_json::Value>().await {
                let mut text2 = String::new();
                if let Some(arr) = v2.get(0).and_then(|v| v.as_array()) {
                    for seg in arr {
                        if let Some(piece) = seg.get(0).and_then(|v| v.as_str()) {
                            text2.push_str(piece);
                        }
                    }
                }
                let mut split: Vec<String> = text2.lines().map(|s| s.trim().to_string()).collect();
                split.resize_with(batch.len(), String::new);
                return Ok((detected, split));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| {
        AppError::UpstreamError("Failed to translate lyrics across all providers".into())
    }))
}

fn unpack_marked_translation(combined: &str, expected: usize) -> Vec<String> {
    let mut results = vec![None::<String>; expected];
    let mut parts = combined.split('\u{E000}');
    let _ = parts.next(); // text before first marker

    for part in parts {
        if let Some((idx_str, rest)) = part.split_once('\u{E001}') {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                if idx < expected {
                    results[idx] = Some(rest.trim().to_string());
                }
            }
        }
    }

    if results.iter().all(|r| r.is_some()) {
        results.into_iter().map(|r| r.unwrap_or_default()).collect()
    } else {
        // Fallback: strip markers and split by newline
        let cleaned = combined
            .split('\u{E000}')
            .map(|seg| {
                seg.split_once('\u{E001}')
                    .map(|(_, r)| r)
                    .unwrap_or(seg)
            })
            .collect::<String>();
        let lines: Vec<String> = cleaned
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() == expected {
            lines
        } else {
            Vec::new()
        }
    }
}

async fn translate_via_byok_openai(
    http: &reqwest::Client,
    api_url: &str,
    api_key: &str,
    model: Option<&str>,
    lines: &[&str],
    target_lang: &str,
) -> Result<Vec<String>> {
    let base_url = validate_byok_https_url(api_url).await?;
    let endpoint = if base_url.as_str().ends_with("/chat/completions") {
        base_url.to_string()
    } else {
        format!("{}/chat/completions", base_url.as_str().trim_end_matches('/'))
    };

    let numbered_json = serde_json::to_string(lines)?;
    let body = serde_json::json!({
        "model": model.unwrap_or("gpt-4o-mini"),
        "temperature": 0.2,
        "messages": [
            {
                "role": "system",
                "content": format!(
                    "Translate each song lyric line in the provided JSON array into language '{target_lang}'. Return ONLY a valid JSON array of strings of the exact same length."
                )
            },
            {
                "role": "user",
                "content": numbered_json
            }
        ]
    });

    let resp = http
        .post(endpoint)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::UpstreamError(format!(
            "BYOK translation API returned HTTP {}",
            resp.status()
        )));
    }
    let val: serde_json::Value = resp.json().await?;
    let content = val
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::UpstreamError("Missing BYOK translation content".into()))?;
    let trimmed = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let parsed: Vec<String> = serde_json::from_str(trimmed)?;
    Ok(parsed)
}

fn normalize_lang(raw: &str) -> Result<String> {
    let cleaned = raw.trim().to_ascii_lowercase();
    if cleaned.len() < 2
        || cleaned.len() > 12
        || !cleaned
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(AppError::BadRequest(format!(
            "Invalid language code '{raw}'"
        )));
    }
    Ok(cleaned)
}

fn build_translation_cache_key(src: &str, tgt: &str, lines: &[String]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(src.as_bytes());
    hasher.update(b"->");
    hasher.update(tgt.as_bytes());
    hasher.update(b"|");
    for line in lines {
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
    }
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_marked_translations_accurately() {
        let sample = "\u{E000}0000\u{E001} สวัสดีชาวโลก\n\u{E000}0001\u{E001} ราตรีสวัสดิ์";
        let unpacked = unpack_marked_translation(sample, 2);
        assert_eq!(unpacked, vec!["สวัสดีชาวโลก", "ราตรีสวัสดิ์"]);
    }
}
