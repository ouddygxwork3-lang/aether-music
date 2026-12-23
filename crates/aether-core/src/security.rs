use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use once_cell::sync::Lazy;
use regex::Regex;
use url::{Host, Url};
use uuid::Uuid;

use crate::error::{AppError, Result};

static YT_VIDEO_ID_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Za-z0-9_-]{11}$").expect("valid videoId regex"));
static BROWSE_ID_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Za-z0-9_-]{2,128}$").expect("valid browseId regex"));
static COUNTRY_CODE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Z]{2}$").expect("valid country regex"));

pub const MAX_LOCAL_UPLOAD_BYTES: usize = 150 * 1024 * 1024; // 150 MiB
pub const MAX_ARTWORK_BYTES: usize = 10 * 1024 * 1024; // 10 MiB

/// Validates a YouTube 11-character videoId (`^[A-Za-z0-9_-]{11}$`).
pub fn validate_youtube_video_id(id: &str) -> Result<&str> {
    if YT_VIDEO_ID_RE.is_match(id) {
        Ok(id)
    } else {
        Err(AppError::BadRequest(format!(
            "Invalid videoId '{id}': expected 11-character YouTube identifier"
        )))
    }
}

/// Validates either a YouTube 11-character videoId or a local track ID (`local:<uuid>`).
pub fn validate_track_id(id: &str) -> Result<&str> {
    if YT_VIDEO_ID_RE.is_match(id) {
        return Ok(id);
    }
    if let Some(rest) = id.strip_prefix("local:") {
        if Uuid::parse_str(rest).is_ok() {
            return Ok(id);
        }
    }
    Err(AppError::BadRequest(format!(
        "Invalid track videoId '{id}'"
    )))
}

/// Validates a YouTube Music browseId (`^[A-Za-z0-9_-]{2,128}$`).
pub fn validate_browse_id(id: &str) -> Result<&str> {
    if BROWSE_ID_RE.is_match(id) {
        Ok(id)
    } else {
        Err(AppError::BadRequest(format!(
            "Invalid browseId '{id}': must match ^[A-Za-z0-9_-]{{2,128}}$"
        )))
    }
}

/// Validates and normalizes an ISO-3166-1 alpha-2 country code (accepts "GLOBAL" -> "ZZ").
pub fn validate_country_code(code: &str) -> Result<String> {
    let upper = code.trim().to_ascii_uppercase();
    if upper == "GLOBAL" {
        return Ok("ZZ".to_string());
    }
    if COUNTRY_CODE_RE.is_match(&upper) {
        Ok(upper)
    } else {
        Err(AppError::BadRequest(format!(
            "Invalid country code '{code}': expected 2-letter uppercase code or GLOBAL"
        )))
    }
}

/// Validates a UUID path parameter (prevents any path traversal).
pub fn validate_uuid(id: &str) -> Result<Uuid> {
    Uuid::parse_str(id).map_err(|_| AppError::BadRequest(format!("Invalid UUID '{id}'")))
}

/// Returns true iff `host` is in the strict artwork image hostname allowlist (§9).
pub fn is_allowed_artwork_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() {
        return false;
    }

    // Exact match allowlist
    if matches!(
        h.as_str(),
        "lh3.googleusercontent.com"
            | "yt3.googleusercontent.com"
            | "i.ytimg.com"
            | "yt3.ggpht.com"
            | "img.youtube.com"
            | "music.youtube.com"
            | "is1-ssl.mzstatic.com"
            | "is2-ssl.mzstatic.com"
            | "is3-ssl.mzstatic.com"
            | "is4-ssl.mzstatic.com"
            | "is5-ssl.mzstatic.com"
    ) {
        return true;
    }

    // Subdomain allowlist for Google / YouTube CDN hosts
    if h.ends_with(".googleusercontent.com")
        || h.ends_with(".ytimg.com")
        || h.ends_with(".ggpht.com")
    {
        return true;
    }

    false
}

/// Returns true iff an IP address is globally routable (rejects loopback, RFC1918 private,
/// link-local, CGNAT, multicast, unspecified, ULA, and IPv4-mapped private IPv6).
pub fn is_globally_routable_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_globally_routable_v4(v4),
        IpAddr::V6(v6) => is_globally_routable_v6(v6),
    }
}

fn is_globally_routable_v4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    if ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_unspecified()
        || ip.is_documentation()
    {
        return false;
    }
    // 0.0.0.0/8 ("This host on this network")
    if octets[0] == 0 {
        return false;
    }
    // 100.64.0.0/10 (Carrier-grade NAT / shared address space)
    if octets[0] == 100 && (octets[1] & 0b1100_0000) == 64 {
        return false;
    }
    // 192.0.0.0/24 (IETF protocol assignments)
    if octets[0] == 192 && octets[1] == 0 && octets[2] == 0 {
        return false;
    }
    // 198.18.0.0/15 (Benchmarking)
    if octets[0] == 198 && (octets[1] == 18 || octets[1] == 19) {
        return false;
    }
    // 240.0.0.0/4 (Reserved for future use)
    if octets[0] >= 240 {
        return false;
    }
    true
}

fn is_globally_routable_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_globally_routable_v4(mapped);
    }
    let segments = ip.segments();
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    // Unique local address fc00::/7
    if (segments[0] & 0xfe00) == 0xfc00 {
        return false;
    }
    // Link-local fe80::/10
    if (segments[0] & 0xffc0) == 0xfe80 {
        return false;
    }
    // Site-local deprecated fec0::/10
    if (segments[0] & 0xffc0) == 0xfec0 {
        return false;
    }
    // Documentation 2001:db8::/32
    if segments[0] == 0x2001 && segments[1] == 0x0db8 {
        return false;
    }
    true
}

/// Validates artwork URL syntax, HTTPS scheme, absence of userinfo, standard port, and host allowlist.
pub fn validate_artwork_url(raw: &str) -> Result<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err(AppError::BadRequest("Invalid artwork URL".into()));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::ForbiddenHost("Malformed artwork URL".into()))?;

    if parsed.scheme() != "https" {
        return Err(AppError::ForbiddenHost(
            "Only HTTPS artwork URLs are permitted".into(),
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::ForbiddenHost(
            "Credentials in artwork URL are forbidden".into(),
        ));
    }

    if let Some(port) = parsed.port() {
        if port != 443 {
            return Err(AppError::ForbiddenHost(
                "Non-standard port in artwork URL is forbidden".into(),
            ));
        }
    }

    match parsed.host() {
        Some(Host::Domain(domain)) if is_allowed_artwork_host(domain) => Ok(parsed),
        _ => Err(AppError::ForbiddenHost(
            "Artwork host is not in the allowlist".into(),
        )),
    }
}

/// Validates artwork URL AND resolves DNS to guarantee every resolved IP is globally routable.
pub async fn validate_artwork_url_with_dns(raw: &str) -> Result<(Url, Vec<SocketAddr>)> {
    let url = validate_artwork_url(raw)?;
    let host = url
        .host_str()
        .ok_or_else(|| AppError::ForbiddenHost("Missing artwork host".into()))?;

    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, 443))
        .await
        .map_err(|e| AppError::UpstreamError(format!("Failed to resolve artwork host: {e}")))?
        .collect();

    if addrs.is_empty() {
        return Err(AppError::ForbiddenHost(
            "Artwork host resolved to no IP addresses".into(),
        ));
    }

    for addr in &addrs {
        if !is_globally_routable_ip(addr.ip()) {
            return Err(AppError::ForbiddenHost(
                "Artwork host resolved to a non-public IP address".into(),
            ));
        }
    }

    Ok((url, addrs))
}

/// Validates a user-configured BYOK OpenAI-compatible URL (HTTPS + globally routable DNS).
pub async fn validate_byok_https_url(raw: &str) -> Result<Url> {
    let parsed = Url::parse(raw.trim())
        .map_err(|_| AppError::BadRequest("Invalid translation API URL".into()))?;
    if parsed.scheme() != "https" {
        return Err(AppError::ForbiddenHost(
            "Translation API URL must use HTTPS".into(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::ForbiddenHost(
            "Credentials in URL are not allowed".into(),
        ));
    }
    let host = match parsed.host() {
        Some(Host::Domain(d)) => d.to_string(),
        _ => {
            return Err(AppError::ForbiddenHost(
                "Translation API URL must use a public domain name".into(),
            ))
        }
    };
    let port = parsed.port_or_known_default().unwrap_or(443);
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|e| AppError::UpstreamError(format!("Failed to resolve translation host: {e}")))?
        .collect();
    if addrs.is_empty() || !addrs.iter().all(|a| is_globally_routable_ip(a.ip())) {
        return Err(AppError::ForbiddenHost(
            "Translation API host resolved to a non-public IP".into(),
        ));
    }
    Ok(parsed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormatInfo {
    pub ext: &'static str,
    pub format: &'static str,
    pub mime_type: &'static str,
}

/// Validates uploaded audio extension and magic bytes (§9 item 8).
pub fn validate_audio_magic(original_filename: &str, bytes: &[u8]) -> Result<AudioFormatInfo> {
    if bytes.is_empty() {
        return Err(AppError::BadRequest("Uploaded file is empty".into()));
    }
    if bytes.len() > MAX_LOCAL_UPLOAD_BYTES {
        return Err(AppError::PayloadTooLarge(
            "Uploaded audio file exceeds 150 MiB limit".into(),
        ));
    }

    // Extract extension safely without trusting directory separators.
    let base_name = original_filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(original_filename);
    let ext = base_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "mp3" => {
            let valid = (bytes.len() >= 3 && &bytes[0..3] == b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0);
            if !valid {
                return Err(AppError::BadRequest(
                    "File does not have valid MP3 magic bytes".into(),
                ));
            }
            Ok(AudioFormatInfo {
                ext: "mp3",
                format: "MP3",
                mime_type: "audio/mpeg",
            })
        }
        "flac" => {
            if bytes.len() < 4 || &bytes[0..4] != b"fLaC" {
                return Err(AppError::BadRequest(
                    "File does not have valid FLAC magic bytes".into(),
                ));
            }
            Ok(AudioFormatInfo {
                ext: "flac",
                format: "FLAC",
                mime_type: "audio/flac",
            })
        }
        "wav" => {
            if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
                return Err(AppError::BadRequest(
                    "File does not have valid WAV magic bytes".into(),
                ));
            }
            Ok(AudioFormatInfo {
                ext: "wav",
                format: "WAV",
                mime_type: "audio/wav",
            })
        }
        "ogg" => {
            if bytes.len() < 4 || &bytes[0..4] != b"OggS" {
                return Err(AppError::BadRequest(
                    "File does not have valid OGG magic bytes".into(),
                ));
            }
            Ok(AudioFormatInfo {
                ext: "ogg",
                format: "OGG",
                mime_type: "audio/ogg",
            })
        }
        "opus" => {
            if bytes.len() < 4 || &bytes[0..4] != b"OggS" {
                return Err(AppError::BadRequest(
                    "File does not have valid Ogg Opus magic bytes".into(),
                ));
            }
            Ok(AudioFormatInfo {
                ext: "opus",
                format: "OPUS",
                mime_type: "audio/ogg",
            })
        }
        "m4a" => {
            if bytes.len() < 12 || &bytes[4..8] != b"ftyp" {
                return Err(AppError::BadRequest(
                    "File does not have valid M4A/MP4 magic bytes".into(),
                ));
            }
            Ok(AudioFormatInfo {
                ext: "m4a",
                format: "M4A",
                mime_type: "audio/mp4",
            })
        }
        _ => Err(AppError::BadRequest(format!(
            "Unsupported audio extension '.{ext}'. Allowed: mp3, flac, wav, ogg, opus, m4a"
        ))),
    }
}

/// Sanitizes a display name for safe HTTP Content-Disposition filenames.
pub fn sanitize_download_filename(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join("_");
    let truncated: String = collapsed.chars().take(64).collect();
    if truncated.is_empty() {
        fallback.to_string()
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_video_and_browse_ids() {
        assert!(validate_youtube_video_id("dQw4w9WgXcQ").is_ok());
        assert!(validate_youtube_video_id("short").is_err());
        assert!(validate_youtube_video_id("../../etc/p").is_err());
        assert!(validate_browse_id("FEmusic_home").is_ok());
        assert!(validate_browse_id("MPREb_abc123").is_ok());
        assert!(validate_browse_id("../secret").is_err());
        assert_eq!(validate_country_code("global").unwrap(), "ZZ");
        assert_eq!(validate_country_code("th").unwrap(), "TH");
        assert!(validate_country_code("THA").is_err());
    }

    #[test]
    fn blocks_ssrf_artwork_urls() {
        assert!(validate_artwork_url("https://lh3.googleusercontent.com/abc=w480").is_ok());
        assert!(validate_artwork_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg").is_ok());
        assert!(validate_artwork_url("https://yt3.ggpht.com/abc").is_ok());
        assert!(validate_artwork_url("https://is1-ssl.mzstatic.com/image/thumb/1.jpg").is_ok());

        // Must reject HTTP, localhost, private IPs, userinfo, non-allowlisted domains, non-443 ports
        assert!(validate_artwork_url("http://lh3.googleusercontent.com/abc").is_err());
        assert!(validate_artwork_url("https://127.0.0.1/secret").is_err());
        assert!(validate_artwork_url("https://[::1]/secret").is_err());
        assert!(validate_artwork_url("https://169.254.169.254/latest/meta-data/").is_err());
        assert!(validate_artwork_url("https://evil.example.com/img.png").is_err());
        assert!(validate_artwork_url("https://lh3.googleusercontent.com.evil.com/img.png").is_err());
        assert!(validate_artwork_url("https://user:pass@lh3.googleusercontent.com/img.png").is_err());
        assert!(validate_artwork_url("https://lh3.googleusercontent.com:8443/img.png").is_err());
        assert!(validate_artwork_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn checks_ip_routability() {
        assert!(!is_globally_routable_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_globally_routable_ip("10.0.0.1".parse().unwrap()));
        assert!(!is_globally_routable_ip("172.16.0.1".parse().unwrap()));
        assert!(!is_globally_routable_ip("192.168.1.1".parse().unwrap()));
        assert!(!is_globally_routable_ip("169.254.169.254".parse().unwrap()));
        assert!(!is_globally_routable_ip("100.64.0.1".parse().unwrap()));
        assert!(!is_globally_routable_ip("::1".parse().unwrap()));
        assert!(!is_globally_routable_ip("fe80::1".parse().unwrap()));
        assert!(!is_globally_routable_ip("fc00::1".parse().unwrap()));
        assert!(!is_globally_routable_ip("::ffff:127.0.0.1".parse().unwrap()));
        assert!(is_globally_routable_ip("142.250.190.46".parse().unwrap()));
        assert!(is_globally_routable_ip("2607:f8b0:4005:80b::200e".parse().unwrap()));
    }

    #[test]
    fn validates_audio_magic_bytes() {
        assert_eq!(
            validate_audio_magic("../../evil.mp3", b"ID3\x04\x00\x00").unwrap().format,
            "MP3"
        );
        assert_eq!(
            validate_audio_magic("track.flac", b"fLaC\x00\x00\x00\x22").unwrap().format,
            "FLAC"
        );
        assert_eq!(
            validate_audio_magic("clip.wav", b"RIFF\x24\x00\x00\x00WAVEfmt ").unwrap().format,
            "WAV"
        );
        assert_eq!(
            validate_audio_magic("song.ogg", b"OggS\x00\x02").unwrap().format,
            "OGG"
        );
        assert_eq!(
            validate_audio_magic("song.m4a", b"\x00\x00\x00\x20ftypM4A ").unwrap().format,
            "M4A"
        );
        assert!(validate_audio_magic("shell.mp3", b"#!/bin/sh\nrm -rf /").is_err());
        assert!(validate_audio_magic("script.exe", b"MZ\x90\x00").is_err());
    }
}
