# Aether Music Player

**Aether** (`app.aethermusic.player`) is a clean-room, open-source, cross-platform music streaming & local Hi-Fi audio player featuring a **Rust** streaming/DSP core, **WebAssembly** audiophile equalizer & perceptual OKLCH palette engine, a **Liquid Glass** Web UI (Thai & English), and a **standalone signed Android APK** with an embedded Rust loopback server.

---

## Architecture Overview

| Layer | Technology | Role |
|---|---|---|
| **Audio & API Core** (`crates/aether-core`) | Rust, `reqwest` (`rustls` + `webpki-roots`), `rusqlite` (bundled WAL), `lofty` | InnerTube music discovery (`Home`, `Explore`, `Charts`, `Moods`, `Search`, `Browse`, `Radio`), resilient multi-tier audio stream waterfall (`IOS_PRODUCER` → `VISIONOS` → `ANDROID_VR` → `IOS` → `ANDROID` → `ANDROID_MUSIC` → `WEB_REMIX` → Piped/Invidious fallback) with full-track EOF probing & bounded chunked HTTP `206` Range proxy, SSRF-hardened `/api/artwork`, LRCLIB synced lyrics + batched translation, SQLite persistent library/playlists/replay, and local audio uploads (`MP3`/`FLAC`/`WAV`/`OGG`/`M4A`/`OPUS`). |
| **DSP & Color Engine** (`crates/aether-dsp`, `crates/aether-wasm`) | Pure Rust → WebAssembly (`wasm-pack`) | 10-band Cytomic trapezoidal SVF parametric EQ (`32 Hz..16 kHz`) with 64-frame glide, auto-preamp, 100ms-release peak limiter (`0.985`), 24 dB/oct Butterworth crossfade transition filters, `realfft` spectrum analyzer, and deterministic OKLCH k-means++ swirl palette extraction. |
| **HTTP Server** (`crates/aether-server`) | Axum 0.8 + Tokio | Serves `/api/*`, compiled SPA (`web/dist`), and the Android APK Distribution Hub (`/api/apk/info`, `/api/apk/download` with live SHA-256). Reused identically on Desktop & Android. |
| **Web & PWA Frontend** (`web/`) | React 19, TypeScript, Vite 6, Tailwind v4, WebGL2 | True OLED Dark / Light / System themes, 8 accents, Liquid Glass surfaces, 100% open-source GLSL ES 3.00 WebGL2 fluid Artwork Swirl with TPDF dithering, dual-deck Automix crossfade, synced lyrics + shareable PNG cards, Replay stories, offline QR APK hub, and instant **ไทย (`th`) / English (`en`)** i18n. |
| **Android Standalone App** (`crates/aether-android-ffi`, `android/`) | Rust JNI (`libaether_android.so`) + Kotlin WebView + Foreground `MediaSession` | Runs the exact same Rust Axum engine locally on `127.0.0.1:0` (zero external server required), with lock-screen controls, background playback, and optional Remote Server URL override. |

---

## Quick Start

### 1. Run Locally on Windows (Web & LAN)

```powershell
# Launches target\release\aether-server.exe on 0.0.0.0:8765 (auto-builds if missing)
.\scripts\start-web.ps1 -OpenBrowser
```

- **Local Web UI:** `http://127.0.0.1:8765/`
- **Android APK Download & QR Code Hub:** `http://<your-lan-ip>:8765/download`
- **Custom Port:** `.\scripts\start-web.ps1 -Port 8787`

### 2. Build the Signed Standalone Android APK (`arm64-v8a`)

```powershell
. .\scripts\env.ps1
.\scripts\build-apk.ps1
```

Outputs a v2+v3 signed APK and checksum ready for sideloading or serving via `/download`:
- `dist/apk/Aether-v1.0.1-arm64-v8a.apk`
- `dist/apk/Aether-v1.0.1-arm64-v8a.apk.sha256`

### 3. Run with Docker

```bash
docker build -t aether-music .
docker run -d --name aether \
  -p 8765:8765 \
  -v aether_data:/data \
  -v "$(pwd)/dist/apk:/app/dist/apk:ro" \
  aether-music
```

Open `http://localhost:8765/` (SQLite library & uploaded local audio persist in `/data`).

### 4. GitHub Actions CI

`.github/workflows/build.yml` automatically builds and verifies the Rust WASM DSP bundle, Web SPA, Linux server binary, `aarch64-linux-android` JNI shared library, and signed Android APK on every push/PR.

---

## Changelog

### v1.0.1 (versionCode 2) — Android Background Track-Transition Audio Fix
- **Kept WebView audio pipeline alive across background track switches:** Added `AetherWebView` to retain `View.VISIBLE` internally while playing, transitioning, or inside the pause grace period, while pausing WebGL2 Swirl and SpectrumVisualizer drawing via `window.__aetherAppVisibility(false)` to save GPU/battery.
- **Prevented Foreground Service & lock drops between tracks:** Added explicit `isTransitioning` bridge state, a **60-second grace period** on user pause, refreshed `PARTIAL_WAKE_LOCK`, and `PendingIntent.getForegroundService` for active media controls (`Prev` / `Play-Pause` / `Next`).
- **Hardened Dual-Deck Web Audio engine:** Added a sub-audible (`-120 dBFS`) keepalive bridge across track gaps while keeping `AudioContext` active, non-blocking `ctx.resume()` with auto-resume watchdog, clean deck handover before pausing the outgoing deck, and **Web Audio `setValueCurveAtTime` + `setTimeout`** equal-power crossfade (no `requestAnimationFrame` freeze in background).
- **Single MediaSession & AudioFocus ownership:** Suppressed duplicate `navigator.mediaSession` on Android while keeping Chromium WebView as the sole AudioFocus owner (no competing focus request in `PlaybackService`).
- **Stream reliability & OEM battery guidance:** Added next-track pre-resolution (~15s before track end), retry/auto-skip recovery watchdog (1 retry, max 3 consecutive skips), and an Android-only Battery Optimization shortcut in Settings (zero new manifest permissions).

---

## Security & Privacy Improvements Over Zenith

Aether was designed clean-room to eliminate every telemetry, privacy, licensing, and lock-in issue identified during static analysis:

1. **Zero Telemetry & Zero Analytics:** Completely removes background presence pings, install UUID reporting, and third-party analytics SDKs. All listening history, likes, playlists, and Replay stats stay 100% local in SQLite.
2. **No Forced Update Lockouts:** Removes mandatory 48-hour update lockout gates and omits `REQUEST_INSTALL_PACKAGES`. Users install updates manually whenever they choose via `/download`.
3. **100% Open-Source Stack:** Replaces closed-source native blur binaries (`libzenith_swirl.so`) with an open-source Rust/WASM OKLCH extractor + WebGL2 fluid Swirl shader, and replaces proprietary Apple SF Pro fonts with open-source `Plus Jakarta Sans` + `Noto Sans Thai`.
4. **No Credential Scraping or Arbitrary Plugin Runtimes:** Omits Discord token scraping, Spotify cookie harvesting, obfuscated secrets, and unverified JS plugin execution.
5. **Hardened Server & Android Boundaries:**
   - **SSRF Protection (`/api/artwork`):** Strict HTTPS-only allowlisted image hostnames + DNS resolution rejecting loopback/private/link-local/CGNAT/ULA IPs + re-validated redirects + 10 MiB body cap.
   - **Upload & Path-Traversal Hardening (`/api/local/*`):** Validates audio magic bytes, enforces 150 MiB limit, validates UUIDs strictly, and stores files exclusively as `<data_dir>/local_audio/<uuid>.<ext>`.
   - **Android Isolation:** Minimal 5-permission manifest (`INTERNET`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `POST_NOTIFICATIONS`, `WAKE_LOCK`), `android:allowBackup="false"`, `usesCleartextTraffic="false"` (loopback `127.0.0.1`/`localhost` exception only), and per-call origin verification on `window.AetherNative`.
