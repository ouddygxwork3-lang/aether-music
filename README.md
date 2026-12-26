# Rinoto (ริโนโตะ)

<p align="center">
  <img src="docs/assets/rinoto-banner.png" alt="Rinoto — Liquid Glass Hi-Fi. Pure Resonance." width="100%" />
</p>

> **Liquid Glass Hi-Fi. Pure Resonance.** · *เสียงใสระดับ Hi-Fi ดั่งแก้วกังวาน*

**Rinoto** (formerly *Aether*, Android package `app.aethermusic.player`) is a clean-room, open-source, cross-platform music streaming & local Hi-Fi audio player featuring a **Rust** streaming/DSP core, **WebAssembly** EQ-curve, spectrum & perceptual OKLCH palette engine, a **Celadon Aurora** Liquid Glass Web UI (Thai & English), and a **standalone signed Android APK** with an embedded Rust loopback server.

> **Upgrade & CLI Continuity:** The Android package ID (`app.aethermusic.player`), Rust workspace crates (`aether-*`), `aether-server` binary, `AETHER_*` environment variables, CI signing secrets (`AETHER_KEYSTORE_*`), and release APK artifact naming (`Aether-v<version>-arm64-v8a.apk`) are intentionally preserved so existing installs upgrade seamlessly in place and CI/CD pipelines remain uninterrupted.

---

## Architecture Overview

| Layer | Technology | Role |
|---|---|---|
| **Audio & API Core** (`crates/aether-core`) | Rust, `reqwest` (`rustls` + `webpki-roots`), `rusqlite` (bundled WAL), `lofty` | InnerTube music discovery (`Home`, `Explore`, `Charts`, `Moods`, `Search`, `Browse`, `Radio`), resilient multi-tier audio stream waterfall (`IOS_PRODUCER` → `VISIONOS` → `ANDROID_VR` → `IOS` → `ANDROID` → `ANDROID_MUSIC` → `WEB_REMIX` → Piped/Invidious fallback) with full-track EOF probing & bounded chunked HTTP `206` Range proxy, SSRF-hardened `/api/artwork`, LRCLIB synced lyrics + batched translation, SQLite persistent library/playlists/replay, and local audio uploads (`MP3`/`FLAC`/`WAV`/`OGG`/`M4A`/`OPUS`). |
| **DSP & Color Engine** (`crates/aether-dsp`, `crates/aether-wasm`) | Pure Rust → WebAssembly (`wasm-pack`) | In use during playback: the EQ response curve, auto-preamp, `realfft` spectrum analyzer, and deterministic OKLCH k-means++ swirl palette extraction. The audio itself is processed by Web Audio nodes (10 `BiquadFilterNode` bands from `32 Hz` to `16 kHz`, `StereoPannerNode` balance, `DynamicsCompressorNode` limiter) set to the same band frequencies and preamp. The Rust SVF equalizer and transition filters (`WasmEqualizer`, `WasmTransitionFilter`) are tested but not connected to the audio path yet. |
| **HTTP Server** (`crates/aether-server`) | Axum 0.8 + Tokio | Serves `/api/*`, compiled SPA (`web/dist`), and the Android APK Distribution Hub (`/api/apk/info`, `/api/apk/download` with live SHA-256). Reused identically on Desktop & Android. |
| **Web & PWA Frontend** (`web/`) | React 19, TypeScript, Vite 6, Tailwind v4, WebGL2 | True OLED Dark / Light / System themes, 9 accents (default **Celadon Aurora**), Liquid Glass surfaces, 100% open-source GLSL ES 3.00 WebGL2 fluid Artwork Swirl with TPDF dithering, dual-deck Automix crossfade, synced lyrics + shareable PNG cards, Replay stories, offline QR APK hub, and instant **ไทย (`th`) / English (`en`)** i18n. |
| **Android Standalone App** (`crates/aether-android-ffi`, `android/`) | Rust JNI (`libaether_android.so`) + Kotlin WebView + Foreground `MediaSession` | Runs the exact same Rust Axum engine locally on `127.0.0.1:0` (zero external server required), with lock-screen, notification and headset controls, background playback, backup files saved through the system picker, and optional Remote Server URL override. |

---

## Install on Android

You need Android 8.0 or newer on a 64-bit ARM phone (`arm64-v8a`), which covers most phones. No server is needed: the app runs its own.

1. On the phone, open the [latest release](https://github.com/ouddygxwork3-lang/Rinoto-music/releases/latest) and download `Aether-v<version>-arm64-v8a.apk` (the Rinoto APK keeps the legacy filename & `app.aethermusic.player` package ID for smooth in-place upgrades).
2. Open the file. If Android asks, allow your browser or file manager to install apps.
3. Open **Rinoto** and tap **Allow** if Android asks about notifications.

If you already have an earlier Aether / Rinoto install, read [Updating to v1.0.2 on Android](#updating-to-v102-on-android) first.

### Backing up and restoring

From v1.0.2 on, **Export Full Backup JSON** in **Settings** saves a file where you choose, and **Restore Backup JSON** reads it back (supporting both Rinoto backups and legacy Aether backup JSON files).

- **In the backup:** settings, likes and playlists.
- **Not in the backup:** uploaded audio files, listening history and the translation API key. Clearing the app's data or uninstalling it deletes these for good.

### Updating to v1.0.2 on Android

**From v1.0.0:** install the new APK over the old app. Nothing is lost.

**From v1.0.1:** that APK was signed with a different key, so Android refuses to install the new one over it. Uninstalling deletes the library, and the export button in v1.0.1 does not save a file inside the app, so back up through a browser first:

1. In the app, open **Settings** and note the **Endpoint** (`127.0.0.1:<port>`). Leave the app open in the background.
2. Open `http://127.0.0.1:<port>/settings` in Chrome on the same phone, tap **Export Full Backup JSON** and check that the file is in Downloads.
3. Uninstall v1.0.1 and install the new release.
4. In **Rinoto**, open **Settings**, tap **Restore Backup JSON** and pick the file.

This is needed once: later versions install over v1.0.2.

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
- `dist/apk/Aether-v<version>-arm64-v8a.apk`
- `dist/apk/Aether-v<version>-arm64-v8a.apk.sha256`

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

`.github/workflows/build.yml` automatically builds and verifies the Rust WASM DSP bundle, Web SPA, Linux server binary, `aarch64-linux-android` JNI shared library, and signed Android APK on every push to `main` and every pull request into it. The web, Rust and Android tests run in the same job, and a failing test stops the build. Finished APKs are under **Artifacts** on the run's page.

### 5. Run the Tests

```bash
# Rust (offline tests only)
cargo test -p aether-dsp -p aether-core -p aether-server -- --skip live_innertube

# Web (needs the WASM bundle)
wasm-pack build crates/aether-wasm --target web --release --out-dir ../../web/src/wasm
(cd web && npm ci && npm test && npm run typecheck)

# Android (JDK 17 and Android SDK 35)
(cd android && ./gradlew testReleaseUnitTest)
```

---

## Password & LAN

A server that listens on `0.0.0.0` (the default for `start-web.ps1` and Docker) lets anyone on the network use and change your library. Set `AETHER_PASSWORD` to require a login:

```powershell
.\scripts\start-web.ps1 -Password "<password>"
```

```bash
docker run -d --name aether -p 8765:8765 -v aether_data:/data -e AETHER_PASSWORD="<password>" aether-music
```

- Updating an existing copy? Rebuild before relying on the password: run `docker build` again, or let `start-web.ps1` do it (it rebuilds when it finds a build without login support).
- `/download`, the APK itself and `/api/health` stay public so a phone can still install the app from the QR code.
- Sessions last 30 days and are kept in memory: restarting the server signs everyone out.
- Plain HTTP on a LAN is not encrypted. To reach the server from the internet, put it behind an HTTPS reverse proxy that keeps the original `Host` header (nginx: `proxy_set_header Host $http_host;`).
- The Android app's Remote Server URL must be HTTPS; the app blocks plain HTTP to anything except the phone itself.

---

## Releasing

1. Bump `version` in `Cargo.toml`. The web UI, APK `versionName`/`versionCode`, file names and CI all read it from there.
2. Set the repository secrets `AETHER_KEYSTORE_BASE64` and `AETHER_KEYSTORE_PASSWORD` (plus `AETHER_KEY_ALIAS` and `AETHER_KEY_PASSWORD` if they differ from the defaults). Without the keystore, CI still builds an APK but names it `…-testkey`, and it cannot be released.
3. Merge to `main` and wait for its build to pass.
4. Run `.github/workflows/release.yml` with that build's run ID and the tag. It refuses an APK whose version does not match the tag or whose certificate does not match [`android/signing-cert.sha256`](android/signing-cert.sha256).

---

## Changelog

### v1.1.2 (versionCode 10102) — Honest Replay & Settings That Stay

**Playback**
- **Replay counts the time you really listened.** Before, any song played for 12 seconds counted at its full length. Plays from older versions keep the time they were saved with.
- **The playback speed and the limiter switch are remembered** after a restart, and the speed no longer goes back to 1x at every new song.
- **The quality badge shows the right song after a crossfade.**
- **Radio no longer lists a song twice**, once as audio and once as its music video.
- With shuffle on, the end of a song no longer looks up a new random song four times a second.

**Search & Library**
- **Recent searches survive a restart** of the Android app.
- Search has a **Load more** button, and a single song can be removed from the history through its menu.
- Replay shows the hour of the day you listen most.
- The file pickers offer `.opus` files, which the server already accepted.
- A cover that failed to load no longer leaves the next song without one.

**Android**
- **A remote server address must start with `https://`.** Android always blocked `http://` addresses outside the phone, but the app saved them anyway. One saved before is ignored, and the app uses its own engine.
- The notification loads covers only from your own server and the same hosts that the server allows.
- **Updating:** install over v1.0.0 or v1.0.2 to v1.1.1; nothing is lost. From v1.0.1, follow [Updating to v1.0.2 on Android](#updating-to-v102-on-android) first.

### v1.1.1 (versionCode 10101) — Readable Buttons on Bright Accents

- **Button text on the amber, emerald and cyan accents is now dark instead of white.** White had a contrast of only about 2:1 there; it is now at least 7:1 in the dark and light themes. The other accents look the same as before.
- **The check mark on the selected color** in **Settings** is readable on those accents too.
- **Updating:** install over v1.0.0, v1.0.2 or v1.1.0; nothing is lost. From v1.0.1, follow [Updating to v1.0.2 on Android](#updating-to-v102-on-android) first.

### v1.1.0 (versionCode 10100) — Rinoto (ริโนโตะ) Rebrand, Celadon Aurora Theme & Hybrid Logo Kit

**Brand & Theme**
- **Rebranded to Rinoto (`ริโนโตะ`)** — *"Liquid Glass Hi-Fi. Pure Resonance."* / *"เสียงใสระดับ Hi-Fi ดั่งแก้วกังวาน"*.
- **New `Celadon Aurora` default theme (`celadon` / `ศิลาดล`):** Luminous Aqua-Jade (`#0EE0C2` dark / `#007D6B` light) and Sunlit Champagne Gold (`#FFC857`) on Abyssal Petrol (`#061416`), with full WCAG contrast (`--on-accent`) across all accent buttons and updated default OKLCH Swirl palette. All 8 legacy accent presets remain available in Settings.
- **4-Tier Hybrid Logo Kit:** New **Rinoto-chan** Chibi Mascot icons across Web Sidebar/Header, PWA (`any` + `maskable`), Apple Touch (`180×180`), and Android Adaptive launcher layers (`mipmap-mdpi`..`xxxhdpi`), paired with the crisp **Liquid Glass Bell-Note Emblem** for micro favicons (`16/32/48px`, `favicon.ico`) and Android 13–16 Material You `<monochrome>` themed icons.

**Compatibility & Release**
- **Seamless upgrade from Aether v1.0.2:** Android keeps the same package ID (`app.aethermusic.player`) and permanent signing certificate so v1.1.0 installs right over v1.0.2 with zero data loss.
- **Backward-compatible backups & imports:** Restores both `rinoto-backup-v1` and legacy `aether-backup-v1` JSON backups, accepts `rinoto://track/` and `aether://track/` M3U URIs, and preserves all `AETHER_*` server environment variables.
- **Full Rebrand & Release Record:** See [`docs/RINOTO_V1.1.0_SUMMARY.md`](docs/RINOTO_V1.1.0_SUMMARY.md) for the complete brand design tokens, 4-tier logo QA metrics, modified-file breakdown, CI runs, and verified [GitHub Release `v1.1.0`](https://github.com/ouddygxwork3-lang/Rinoto-music/releases/tag/v1.1.0) APK checksum.

### v1.0.2 (versionCode 10002) — Working Media Buttons, Real Backups & LAN Password

> **Updating from v1.0.1 on Android?** Back up first: that version has to be uninstalled once. See [Updating to v1.0.2 on Android](#updating-to-v102-on-android).

**Android**
- **Lock screen, notification and headset buttons keep working.** Play, pause, previous, next and seek went dead a while after the app was opened. With shuffle on, Next is also offered on the last song of the queue.
- **Exports save a real file.** Library backups, playlists, lyric cards and Replay posters open the system "save as" picker. Before, the app reported success and saved nothing. No new permission is needed.
- **Backups can be restored inside the app.** The file picker accepts `.json`, and the app says when a file is not an Aether backup or when some items could not be restored.
- **Album art on the lock screen** also loads from a password-protected remote server.

**Playback**
- Skipping a song while it was still loading no longer leaves that song stuck when it is played again.

**Security**
- **Optional password for LAN servers** (`AETHER_PASSWORD`) with a login page. See [Password & LAN](#password--lan).
- Other websites can no longer call the API of a running Aether server.
- Backup files no longer contain the translation API key. Files exported by older versions may still hold it, so take care when sharing them.

**Releases**
- The APK is signed with the permanent key again, and a release is refused if the certificate does not match.
- The project now has an [MIT license](LICENSE).

### v1.0.1 (versionCode 2) — Android Background Track-Transition Audio Fix
- **Kept WebView audio pipeline alive across background track switches:** Added `AetherWebView` to retain `View.VISIBLE` internally while playing, transitioning, or inside the pause grace period, while pausing WebGL2 Swirl and SpectrumVisualizer drawing via `window.__aetherAppVisibility(false)` to save GPU/battery.
- **Prevented Foreground Service & lock drops between tracks:** Added explicit `isTransitioning` bridge state, a **60-second grace period** on user pause, refreshed `PARTIAL_WAKE_LOCK`, and `PendingIntent.getForegroundService` for active media controls (`Prev` / `Play-Pause` / `Next`).
- **Hardened Dual-Deck Web Audio engine:** Added a sub-audible (`-120 dBFS`) keepalive bridge across track gaps while keeping `AudioContext` active, non-blocking `ctx.resume()` with auto-resume watchdog, clean deck handover before pausing the outgoing deck, and **Web Audio `setValueCurveAtTime` + `setTimeout`** equal-power crossfade (no `requestAnimationFrame` freeze in background).
- **Single MediaSession & AudioFocus ownership:** Suppressed duplicate `navigator.mediaSession` on Android while keeping Chromium WebView as the sole AudioFocus owner (no competing focus request in `PlaybackService`).
- **Stream reliability & OEM battery guidance:** Added next-track pre-resolution (~15s before track end), retry/auto-skip recovery watchdog (1 retry, max 3 consecutive skips), and an Android-only Battery Optimization shortcut in Settings (zero new manifest permissions).

---

## Security & Privacy

1. **Zero Telemetry & Zero Analytics:** No background presence pings, install UUID reporting, or third-party analytics SDKs. All listening history, likes, playlists, and Replay stats stay 100% local in SQLite.
2. **No Forced Update Lockouts:** The app never locks you out for skipping an update and does not request `REQUEST_INSTALL_PACKAGES`. Users install updates manually whenever they choose via `/download`.
3. **100% Open-Source Stack:** The artwork Swirl is an open-source Rust/WASM OKLCH extractor + WebGL2 fluid shader, and the fonts are the open-source `Plus Jakarta Sans` + `Noto Sans Thai`.
4. **No Credential Scraping or Arbitrary Plugin Runtimes:** No Discord token scraping, Spotify cookie harvesting, obfuscated secrets, or unverified JS plugin execution.
5. **Hardened Server & Android Boundaries:**
   - **SSRF Protection (`/api/artwork`):** Strict HTTPS-only allowlisted image hostnames + DNS resolution rejecting loopback/private/link-local/CGNAT/ULA IPs + re-validated redirects + 10 MiB body cap.
   - **Upload & Path-Traversal Hardening (`/api/local/*`):** Validates audio magic bytes, enforces 150 MiB limit, validates UUIDs strictly, and stores files exclusively as `<data_dir>/local_audio/<uuid>.<ext>`.
   - **Android Isolation:** Minimal 5-permission manifest (`INTERNET`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `POST_NOTIFICATIONS`, `WAKE_LOCK`), `android:allowBackup="false"`, `usesCleartextTraffic="false"` (loopback `127.0.0.1`/`localhost` exception only), and per-call origin verification on `window.AetherNative`.

---

## License

[MIT](LICENSE)
