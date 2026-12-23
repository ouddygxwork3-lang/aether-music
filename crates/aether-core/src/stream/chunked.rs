use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures_util::Stream;
use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};

use crate::error::{AppError, Result};
use crate::stream::resolver::{ResolvedStream, StreamQuality, StreamResolver};

pub type ByteStream = Pin<Box<dyn Stream<Item = std::result::Result<Bytes, std::io::Error>> + Send>>;

/// Parses a single HTTP `Range: bytes=...` header against a known `total` byte length.
/// Returns inclusive `(start, end)` bounds, or `AppError::RangeNotSatisfiable`.
pub fn parse_range_header(header: &str, total: u64) -> Result<(u64, u64)> {
    if total == 0 {
        return Err(AppError::RangeNotSatisfiable { total: 0 });
    }
    let trimmed = header.trim();
    let spec = trimmed
        .strip_prefix("bytes=")
        .ok_or(AppError::RangeNotSatisfiable { total })?;
    // Support first range if comma-separated multi-range is sent
    let first = spec.split(',').next().unwrap_or("").trim();
    let (start_s, end_s) = first
        .split_once('-')
        .ok_or(AppError::RangeNotSatisfiable { total })?;

    let start_s = start_s.trim();
    let end_s = end_s.trim();

    if start_s.is_empty() {
        // Suffix range: bytes=-500
        let suffix: u64 = end_s
            .parse()
            .map_err(|_| AppError::RangeNotSatisfiable { total })?;
        if suffix == 0 {
            return Err(AppError::RangeNotSatisfiable { total });
        }
        let start = total.saturating_sub(suffix);
        return Ok((start, total - 1));
    }

    let start: u64 = start_s
        .parse()
        .map_err(|_| AppError::RangeNotSatisfiable { total })?;
    if start >= total {
        return Err(AppError::RangeNotSatisfiable { total });
    }

    let end = if end_s.is_empty() {
        total - 1
    } else {
        let parsed_end: u64 = end_s
            .parse()
            .map_err(|_| AppError::RangeNotSatisfiable { total })?;
        if parsed_end < start {
            return Err(AppError::RangeNotSatisfiable { total });
        }
        parsed_end.min(total - 1)
    };

    Ok((start, end))
}

/// Opens the first bounded upstream Range slice with 1 retry; returns `Err(PermissionDenied)`
/// on 403/410 so the caller can invalidate the cache and re-resolve BEFORE sending HTTP 206 headers.
pub async fn open_upstream_slice(
    http: &reqwest::Client,
    stream: &ResolvedStream,
    slice_start: u64,
    slice_end: u64,
) -> std::result::Result<reqwest::Response, (u16, String)> {
    let range_val = format!("bytes={slice_start}-{slice_end}");
    let mut last_status = 0u16;
    let mut last_msg = String::new();

    for attempt in 0..2 {
        let mut req = http
            .get(&stream.url)
            .header("Range", &range_val)
            .header("Accept-Encoding", "identity")
            .timeout(Duration::from_secs(20));
        for (k, v) in &stream.headers {
            req = req.header(k.as_str(), v.as_str());
        }

        match req.send().await {
            Ok(r) if r.status().is_success() => return Ok(r),
            Ok(r) => {
                let code = r.status().as_u16();
                last_status = code;
                last_msg = format!("Upstream audio returned HTTP {code}");
                if code == 403 || code == 410 || code == 404 {
                    return Err((code, last_msg));
                }
                if attempt == 0 {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            }
            Err(e) => {
                last_msg = format!("Upstream chunk request error: {e}");
                if attempt == 0 {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            }
        }
    }

    Err((last_status, last_msg))
}

/// Streams `[start..=end]` from an upstream audio URL using bounded `chunk_size` range requests
/// (`512 KiB` / `1 MiB` for googlevideo throttling defeat) with retry & 403 cache invalidation.
/// Optionally accepts an already-opened `initial_resp` for the first slice `[start..=initial_slice_end]`.
#[allow(clippy::too_many_arguments)]
pub fn create_chunked_stream(
    http: reqwest::Client,
    resolver: Arc<StreamResolver>,
    video_id: String,
    quality: StreamQuality,
    stream: ResolvedStream,
    start: u64,
    end_inclusive: u64,
    initial_resp: Option<(reqwest::Response, u64)>,
) -> ByteStream {
    let chunk_size = stream.chunk_size.max(65_536);
    let (active_resp, active_slice_end) = match initial_resp {
        Some((r, end)) => (Some(r), end),
        None => (None, 0),
    };

    let async_stream = futures_util::stream::unfold(
        ChunkedState {
            http,
            resolver,
            video_id,
            quality,
            stream,
            cursor: start,
            end_inclusive,
            chunk_size,
            active_resp,
            active_slice_end,
            slice_bytes_read: 0,
        },
        |mut state| async move {
            loop {
                if state.cursor > state.end_inclusive {
                    return None;
                }

                // Read next piece from currently open upstream chunk response
                if let Some(ref mut resp) = state.active_resp {
                    match resp.chunk().await {
                        Ok(Some(bytes)) if !bytes.is_empty() => {
                            let remaining_total =
                                (state.end_inclusive - state.cursor).saturating_add(1);
                            let take_len = (bytes.len() as u64).min(remaining_total) as usize;
                            let out = if take_len < bytes.len() {
                                bytes.slice(..take_len)
                            } else {
                                bytes
                            };
                            state.cursor += out.len() as u64;
                            state.slice_bytes_read += out.len() as u64;
                            if state.cursor > state.active_slice_end {
                                state.active_resp = None;
                            }
                            return Some((Ok(out), state));
                        }
                        Ok(Some(_)) => continue,
                        Ok(None) => {
                            // Upstream ended this slice cleanly (or early)
                            state.active_resp = None;
                            if state.cursor > state.end_inclusive {
                                return None;
                            }
                            if state.slice_bytes_read == 0 {
                                return Some((
                                    Err(std::io::Error::new(
                                        std::io::ErrorKind::UnexpectedEof,
                                        "Upstream audio slice returned 0 bytes",
                                    )),
                                    finish_state(state),
                                ));
                            }
                            // Loop to open next slice starting at state.cursor
                            continue;
                        }
                        Err(e) => {
                            state.active_resp = None;
                            tracing::warn!(
                                video_id = %state.video_id,
                                cursor = state.cursor,
                                "Upstream chunk read interrupted: {e}"
                            );
                            // Retry from current cursor if we haven't stalled
                            if state.slice_bytes_read > 0 {
                                state.slice_bytes_read = 0;
                                continue;
                            }
                            return Some((
                                Err(std::io::Error::new(
                                    std::io::ErrorKind::ConnectionReset,
                                    format!("Upstream chunk failed: {e}"),
                                )),
                                finish_state(state),
                            ));
                        }
                    }
                }

                // Open next bounded upstream Range slice
                let slice_start = state.cursor;
                let slice_end = (slice_start + state.chunk_size - 1).min(state.end_inclusive);
                let range_val = format!("bytes={slice_start}-{slice_end}");

                let mut opened: Option<reqwest::Response> = None;
                let mut last_err: Option<std::io::Error> = None;

                for attempt in 0..2 {
                    let mut req = state
                        .http
                        .get(&state.stream.url)
                        .header("Range", &range_val)
                        .header("Accept-Encoding", "identity")
                        .timeout(Duration::from_secs(20));
                    for (k, v) in &state.stream.headers {
                        req = req.header(k.as_str(), v.as_str());
                    }

                    match req.send().await {
                        Ok(r) if r.status().is_success() => {
                            opened = Some(r);
                            break;
                        }
                        Ok(r) if r.status().as_u16() == 403 || r.status().as_u16() == 410 => {
                            tracing::warn!(
                                video_id = %state.video_id,
                                status = %r.status(),
                                "Upstream audio returned {} mid-stream; invalidating stream cache",
                                r.status()
                            );
                            state
                                .resolver
                                .invalidate(&state.video_id, state.quality)
                                .await;
                            last_err = Some(std::io::Error::new(
                                std::io::ErrorKind::PermissionDenied,
                                format!("Upstream returned HTTP {}", r.status()),
                            ));
                            break;
                        }
                        Ok(r) => {
                            last_err = Some(std::io::Error::other(format!(
                                "Upstream chunk returned HTTP {}",
                                r.status()
                            )));
                            if attempt == 0 {
                                tokio::time::sleep(Duration::from_millis(150)).await;
                            }
                        }
                        Err(e) => {
                            last_err = Some(std::io::Error::new(
                                std::io::ErrorKind::ConnectionReset,
                                format!("Upstream chunk request error: {e}"),
                            ));
                            if attempt == 0 {
                                tokio::time::sleep(Duration::from_millis(150)).await;
                            }
                        }
                    }
                }

                match opened {
                    Some(resp) => {
                        state.active_resp = Some(resp);
                        state.active_slice_end = slice_end;
                        state.slice_bytes_read = 0;
                    }
                    None => {
                        return Some((
                            Err(last_err.unwrap_or_else(|| {
                                std::io::Error::other("Upstream chunk fetch failed")
                            })),
                            finish_state(state),
                        ));
                    }
                }
            }
        },
    );

    Box::pin(async_stream)
}

/// Streams a byte range `[start..=end_inclusive]` directly from a local audio file.
pub async fn open_local_range_stream(
    path: PathBuf,
    start: u64,
    end_inclusive: u64,
) -> Result<ByteStream> {
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(SeekFrom::Start(start)).await?;
    let remaining = end_inclusive.saturating_sub(start).saturating_add(1);

    let stream = futures_util::stream::unfold(
        (file, remaining),
        |(mut file, mut rem)| async move {
            if rem == 0 {
                return None;
            }
            let to_read = (rem as usize).min(64 * 1024);
            let mut buf = vec![0u8; to_read];
            match file.read(&mut buf).await {
                Ok(0) => None,
                Ok(n) => {
                    buf.truncate(n);
                    rem = rem.saturating_sub(n as u64);
                    Some((Ok(Bytes::from(buf)), (file, rem)))
                }
                Err(e) => Some((Err(e), (file, 0))),
            }
        },
    );

    Ok(Box::pin(stream))
}

struct ChunkedState {
    http: reqwest::Client,
    resolver: Arc<StreamResolver>,
    video_id: String,
    quality: StreamQuality,
    stream: ResolvedStream,
    cursor: u64,
    end_inclusive: u64,
    chunk_size: u64,
    active_resp: Option<reqwest::Response>,
    active_slice_end: u64,
    slice_bytes_read: u64,
}

fn finish_state(mut state: ChunkedState) -> ChunkedState {
    state.cursor = state.end_inclusive.saturating_add(1);
    state.active_resp = None;
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_ranges_strictly() {
        assert_eq!(parse_range_header("bytes=0-1023", 10_000).unwrap(), (0, 1023));
        assert_eq!(parse_range_header("bytes=500-", 10_000).unwrap(), (500, 9999));
        assert_eq!(parse_range_header("bytes=-500", 10_000).unwrap(), (9500, 9999));
        assert_eq!(parse_range_header("bytes=0-99999", 10_000).unwrap(), (0, 9999));
        assert!(parse_range_header("bytes=10000-", 10_000).is_err());
        assert!(parse_range_header("bytes=500-100", 10_000).is_err());
        assert!(parse_range_header("items=0-10", 10_000).is_err());
        assert!(parse_range_header("bytes=-0", 10_000).is_err());
    }
}
