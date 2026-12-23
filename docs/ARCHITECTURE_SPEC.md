# Aether Music Player — Reverse-Engineering Specification & Clean-Room Architecture Contract

> **Document Status:** Authoritative Integration Contract (Phase 1 Output → Phase 2 Implementation Baseline)
> **Application Identity:** **Aether** (`app.aethermusic.player`)
> **Target Consumers:** `rust-dsp-wasm`, `rust-core-server`, `web-ui`, `android-apk`
> **Source Inspection Discipline:** Read-only static inspection of `Zenith-main` (v16.3.5). No Zenith code was executed, and no private XOR-masked `BuildConfig` secrets were extracted or decoded. Every section below explicitly separates **Observed Zenith Behavior** (static source/binary evidence) from **Aether Clean-Room Design**.

---

## Table of Contents

1. [Reverse-Engineering Findings (Observed Zenith Behavior vs. Inferences & Unknowns)](#1-reverse-engineering-findings-observed-zenith-behavior-vs-inferences--unknowns)
2. [Aether Clean-Room System Architecture & Cargo Workspace Layout](#2-aether-clean-room-system-architecture--cargo-workspace-layout)
3. [InnerTube Protocol, Parser Rules & Resilient Audio Stream Resolution](#3-innertube-protocol-parser-rules--resilient-audio-stream-resolution)
4. [REST API Contract (`aether-server` ↔ `web-ui` / `android-apk`)](#4-rest-api-contract-aether-server--web-ui--android-apk)
5. [Rust DSP & `aether-wasm` Exported JS/TS API Contract](#5-rust-dsp--aether-wasm-exported-jsts-api-contract)
6. [100% Open-Source WebGL2 Artwork Swirl & OKLCH Palette Specification](#6-100-open-source-webgl2-artwork-swirl--oklch-palette-specification)
7. [Android Native Architecture, JNI Signature & WebView JS Bridge Contract](#7-android-native-architecture-jni-signature--webview-js-bridge-contract)
8. [Liquid Glass Design Tokens, Layout Flows & Thai/English (`th`/`en`) i18n Specification](#8-liquid-glass-design-tokens-layout-flows--thaienglish-then-i18n-specification)
9. [Security, Privacy & Clean-Room Hardening Checklist](#9-security-privacy--clean-room-hardening-checklist)
10. [Cross-Worker Integration Matrix](#10-cross-worker-integration-matrix)

---

## 1. Reverse-Engineering Findings (Observed Zenith Behavior vs. Inferences & Unknowns)

### 1.1 Observed Zenith UI & Visual Behavior

| Area | Observed Zenith Implementation (Static Source Evidence) | Aether Clean-Room Decision |
|---|---|---|
| **Color System & Accent** | `app/.../ui/theme/Theme.kt:35-94` defines pure OLED black (`#000000`) dark mode, `#0D0D0F` surface, `#1C1C1E` surfaceVariant, `#FA243C` (`AppleRed`) default primary, plus Light theme (`#FFFFFF` bg, `#F7F7F9` surface, `#F2F2F7` surfaceVariant). `AppSettings.kt:452-463` defines 10 `AccentColor` presets (`RED`, `ORANGE`, `YELLOW`, `GREEN`, `TEAL`, `BLUE`, `INDIGO`, `PURPLE`, `PINK`, `GRAY`) with distinct dark/light hexes and `onAccent`. | Adopt pure OLED dark (`#000000`) + crisp light (`#FFFFFF`) surface hierarchy with **8 curated accents** (`crimson`, `amber`, `emerald`, `cyan`, `azure`, `indigo`, `violet`, `rose`) exposed as CSS custom properties and persisted in `/api/settings`. |
| **Typography & Shapes** | `Theme.kt:102-193` uses continuous squircle shapes (`8, 12, 16, 20, 28.dp`) and bundles 5 proprietary Apple **SF Pro Display** `.otf` fonts (~11.07 MiB raw in shipped APK) shifted down by one weight step (`W800→Bold`, `W700→Semibold`, `W600→Medium`, `W500/W400→Regular`), disabling Material ripple (`LocalRippleConfiguration provides null`). | Retain continuous squircle radii (`8/12/16/20/28px`, full pills `9999px`) and crisp scale (`34/30/22/20/16/14/12/11px`), but replace proprietary SF Pro OTFs with **100% open-source** typography (`Plus Jakarta Sans` / `Inter` + `Noto Sans Thai` + system fallback). |
| **Liquid Glass & Rim Shaders** | `app/.../ui/components/LiquidGlass.kt:88-472` vendors Kyant0/backdrop (Apache-2.0): blur radius `10.dp`, light saturation `2.1`, dark saturation `1.4`, light body `#87F8F8F8`, dark body `#1FFFFFFF` over `0.18` black shade, indicator opacity `0.30` dark / `0.65` light. `backdrop/GlassRim.kt:30-267` runs AGSL SDF rounded-rect directional rim specular (`core = exp(-inset/1.5)`, `tail = exp(-inset/5.5..8.0)`) + outer contact hairline (`0.5.dp`). | Recreate Liquid Glass natively in CSS + SVG/WebGL2: `backdrop-filter: blur(24px) saturate(140%..180%)`, top/bottom specular inset borders, `0.5px` contact hairline, adaptive light/dark glass bodies, and full `reduceMotion` / solid fallback mode. |
| **Floating Nav & MiniPlayer** | `FloatingBottomBar.kt:28-104` uses pill nav bar (`62dp` height, `10sp` labels, `0.72` damping / `320` stiffness spring). `MiniPlayer.kt:64-320` implements dual-axis gestures: horizontal swipe (`72dp` threshold) with rubber-band "jelly squish" (`JELLY_STRETCH_X = 0.12`, `JELLY_SQUASH_Y = 0.10`, `tanh` follow) for next/previous track, and upward pull (`PULL_BIAS = 1.5`) morphing into `NowPlayingScreen` via `PlayerDock.kt:38-340`. | Implement floating Liquid Glass bottom pill nav (mobile) + glass sidebar (desktop `>= 1024px`) + floating MiniPlayer pill with horizontal swipe-to-skip, spring-press micro-interactions, and smooth morph/expand transition into full-screen Now Playing. |
| **Main Screens** | `HomeScreen.kt`: Speed Dial `3x3` grid, Listen Again / Quick Picks (`4`-row horizontal columns), horizontal square/editorial card carousels. `ExploreScreen.kt`: Editorial release banner, Latest Songs list, Regional/Global Charts shelves, New Releases / Charts / Moods shortcuts, duotone Mood/Genre cards (`MoodGenreSleeve`). `LibraryScreen.kt`: Pinned grid, device/local links, Replay card row, Playlists/Albums/Artists shelves. `SearchScreen.kt`: Typeahead suggestions + live media cards, category filter pills (`All`, `Songs`, `Videos`, `Albums`, `Artists`, `Playlists`), mood/genre browse grid when empty, local/online source switcher. | Implement all 4 core tabs (**Home**, **Explore**, **Search**, **Library**) plus **Local Music**, **Replay**, **Equalizer**, **Settings**, and **Download APK Hub (`/download`)**, supporting responsive desktop & mobile layouts. |
| **Now Playing, Lyrics & Backdrop** | `NowPlayingScreen.kt` + `PlayerLyrics.kt`: Full-bleed artwork with smooth fade dissolve, synchronized lyrics (`UNSUNG_ALPHA = 0.45`, `GLOW_ALPHA = 0.32`, `WORD_RISE = 2dp`, backing vocals `23sp / 0.72 alpha`, sub-lyric translation/romanization `20sp / 0.85 alpha`, duet left/right lane alignment, instrumental gap indicators). `ArtworkPalette.kt` samples 128px image, computes dominant + vibrant (`saturation * sqrt(population)`), bottom-edge wash (`18%` band), top-band WCAG linear luminance (`10%` band) for adaptive status scrim (`0.16..0.65`), and 4-corner lifted rim colors. `ArtworkMeshBackdrop.kt:190-200` delegates animated swirl to closed-source `:applemusicblur` (`libzenith_swirl.so`). | Implement full-screen Now Playing with synced lyrics + tap-to-seek + live translation toggle + queue drawer + **100% open-source WebGL2 fluid Artwork Swirl** driven by **Rust/WASM OKLCH dominant palette extraction** and real-time audio energy. |

### 1.2 Observed Zenith InnerTube & Stream Pipeline

- **Endpoints (`shared/.../innertube/Innertube.kt:85-106, 637-850`):**
  - Primary Music API base: `https://music.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false&hl={hl}`
  - Plain Web `next` (anonymous): `https://www.youtube.com/youtubei/v1/next?prettyPrint=false`
  - Anonymous Visitor ID bootstrap: `GET https://www.youtube.com/sw.js_data` (strip leading anti-hijacking prefix line `)]}'\n`, recursively match regex `Cg[A-Za-z0-9_%-]{40,}`).
  - Clients observed in `Innertube.kt` and `PlayerClient.kt:46-112`:
    - `WEB_REMIX` (`X-YouTube-Client-Name: 67`, version scraped from `music.youtube.com` shell or fallback `1.20260707.12.00`, `Origin: https://music.youtube.com`)
    - `ANDROID_MUSIC` (`X-YouTube-Client-Name: 21`, version `7.21.50` for timed lyrics / `8.39.42` for media)
    - `ANDROID_VR` (`clientVersion: 1.65.10` / `1.43.32`, Oculus Quest UA, no `Origin`/`Referer`)
    - `IOS` (`clientVersion: 21.26.4` / `21.29.1`, iPhone16,2 iOS 18 UA, no `Origin`/`Referer`)
    - `ANDROID` (`clientVersion: 21.26.364`, Pixel 9 Pro Android 15 UA)
    - `TVHTML5` (`clientVersion: 7.20260707.07.00`, Tizen Smart-TV UA, `Origin: https://www.youtube.com`)
    - `WEB` (`X-YouTube-Client-Name: 1`, `2.20260708.00.00`, `Origin: https://www.youtube.com`)
- **Browse IDs & Search Filter Params (`YtMusicRepository.kt`, `Models.kt:507-514`):**
  - Home: `FEmusic_home`
  - Explore: `FEmusic_explore`
  - New Releases: `FEmusic_new_releases`
  - Charts: `FEmusic_charts` (with `formData: { selectedValues: [countryCode] }`, `"ZZ"` = Global, `"TH"` = Thailand)
  - Moods & Genres: `FEmusic_moods_and_genres`
  - Search Suggestions: `POST music/get_search_suggestions` `{ "input": "<query>" }`
  - Search Filter `params` (`Models.kt:509-513`):
    - `all`: `null`
    - `songs`: `"EgWKAQIIAWoKEAkQChAFEAMQBA=="`
    - `videos`: `"EgWKAQIQAWoKEAkQChAFEAMQBA=="`
    - `albums`: `"EgWKAQIYAWoKEAkQChAFEAMQBA=="`
    - `artists`: `"EgWKAQIgAWoKEAkQChAFEAMQBA=="`
    - `playlists`: `"EgWKAQIoAWoKEAkQChAFEAMQBA=="`
  - Radio / Watch Queue: `POST next` `{ "videoId": id, "playlistId": "RDAMVM" + id, "isAudioOnly": true }`
- **Chunked Range Streaming & Probe (`PlayerClient.kt:145-158`, `ChunkedDataSource.kt:15-160`, `StreamResolver.kt:950-1085`):**
  - Unbounded `GET` to `googlevideo.com` is throttled to ~15.5 kB/s; bounded `Range` requests run at line rate (~5.7 MB/s).
  - Chunk caps: `512 KiB` (`524_288 B`) for `c=ANDROID_VR` or `c=TVHTML5_SIMPLY*`; `1 MiB` (`1_048_576 B`) for all other `googlevideo.com` clients.
  - Probe rule: test at `AUTH_BOUNDARY_BYTES = 1_048_576` (when `clen > 1_048_576 + 16_384`) and verify HTTP 2xx, `Content-Type: audio/*`, and at least `16 KiB` body arrives within 6s.
  - Media request MUST replay the exact `User-Agent` (and `Origin`/`Referer` only for browser clients) matching the `c=`/`cver=` query parameter baked into the `googlevideo.com` URL.
- **Lyrics & Translation (`LrcLib.kt:23-246`, `LyricsTranslation.kt:67-490`):**
  - LRCLIB: `GET https://lrclib.net/api/get?track_name=&artist_name=&duration=` (exact seconds) → fallback `GET https://lrclib.net/api/search?track_name=&artist_name=` selecting closest `duration` with non-blank `syncedLyrics`. Strip noise tags (`(Official Video)`, `(From ...)`, `[...]`, `| ...`) before query.
  - Google Translate free batch endpoint: `POST https://translate.googleapis.com/translate_a/single` form-encoded (`client` fallback sequence `gtx` → `dict-chrome-ex` → `webapp`, `sl=auto`, `tl=<target>`, `dt=t`, `q=<payload>`), batching lines up to `3500` chars separated by private-use marker `\uE0000001\uE001`, falling back to newline split if markers are reordered.

### 1.3 Observed Zenith Rust DSP (`native/zenith_dsp/src/`)

- **Equalizer (`equalizer.rs:1-374`, `EqualizerCurve.kt:1-221`, `PeakLimiter.kt:1-55`):**
  - Cytomic / Andrew Simper **trapezoidal 2-integrator State-Variable Filter (SVF)**, 10 slots, Float32:
    - `A = 10^(gainDb / 40)`, `base = tan(PI * clamp(hz, 10, 0.45 * sr) / sr)`.
    - **Bell:** `g = base`, `k = 1/(Q * A)`, `mix = (1, k*(A^2 - 1), 0)`.
    - **LowShelf:** `g = base / sqrt(A)`, `k = 1/Q`, `mix = (1, k*(A - 1), A^2 - 1)`.
    - **HighShelf:** `g = base * sqrt(A)`, `k = 1/Q`, `mix = (A^2, k*(1 - A)*A, 1 - A^2)`.
    - Integrator coefficients: `a1 = 1 / (1 + g*(g + k))`, `a2 = g * a1`, `a3 = g * a2`.
    - Per-sample step: `v3 = in - ic2`, `v1 = a1*ic1 + a2*v3`, `v2 = ic2 + a2*ic1 + a3*v3`, `ic1 = 2*v1 - ic1`, `ic2 = 2*v2 - ic2`, `out = mix_in*in + mix_band*v1 + mix_low*v2`.
  - Parameter gliding every `64` frames (`GLIDE_RATE = 0.08`, linear for dB/balance, geometric `exp(ln)` for Q); denormal flush `< 1e-12`; flat bypass threshold `|gain| < 0.01 dB`, `|balance| < 0.0005`.
  - Auto-preamp makeup: sample summed analog magnitude response over 96 log-spaced points (`20 Hz..20 kHz`), set `preampDb = -0.5 * peakBoostDb`.
  - Peak limiter (`PeakLimiter.kt`): instant attack (`wanted = CEILING / peak` when `peak > 0.985`), exponential release (`RELEASE_SECONDS = 0.1`, `releaseCoef = 1 - exp(-1/(0.1 * sr))`).
  - Balance (stereo): `L = preamp * min(1, 1 - balance)`, `R = preamp * min(1, 1 + balance)`.
- **Transition Filter (`transition.rs:1-413`):**
  - 24 dB/octave 2-stage Butterworth SVF low-pass (`OPEN_HZ = 20_000`) & high-pass (`OFF_HZ = 20`) with stage Qs `BUTTERWORTH_Q = [0.54120, 1.30656]`, geometric cutoff glide (`GLIDE_RATE = 0.05` per 64 frames), integrator clear when parked.
- **PCM / Resampler / Aligner (`pcm.rs`, `resample.rs`, `align.rs`):**
  - `pcm.rs`: i16 LE interleaved → Float32 `[-1, 1]` (`/ 32768.0`).
  - `resample.rs`: polyphase windowed-sinc f64 resampler (4-lane unrolled dot product).
  - `align.rs`: RMS envelope + `realfft` cross-correlation for track alignment.

### 1.4 Observed Zenith Security / Privacy / Distribution Deficits (Fixed in Aether)

1. **Unconditional Telemetry Ping (`Presence.kt:37-116`):** Posts `{ id: UUID, platform, open }` every 300s to `https://api.bitchord.kushagrasingh.in/api/presence`.
2. **48-Hour Mandatory Update Lockout (`AppUpdateChecker.kt:48-56`):** Blocks dismissal once a GitHub Release is `>= 2 days` old (`FORCE_AFTER_MILLIS`), and requests `REQUEST_INSTALL_PACKAGES` (`AndroidManifest.xml:48`).
3. **Cloud Backup Enabled (`AndroidManifest.xml:75`):** `android:allowBackup="true"`.
4. **Closed-Source Binary Blob (`:applemusicblur` / `libzenith_swirl.so`, 287 KB):** Proprietary build-gated native module absent from public source.
5. **Proprietary Font Redistribution & ToS Risk Integrations:** Bundles Apple SF Pro Display OTFs; scrapes Discord user tokens (`DiscordLoginScreen.kt`) and Spotify `sp_dc` cookies; executes third-party QuickJS plugins.

### 1.5 Inferences & Unknowns

- **Inference:** YouTube's gradual rollout of SABR-only and PO-Token-gated progressive clients means any YouTube-only resolver relying exclusively on direct `WEB_REMIX` or unauthenticated `ANDROID` clients will intermittently return HTTP 403 / `LOGIN_REQUIRED`. Therefore, Aether MUST layer direct multi-client InnerTube (`ANDROID_VR` → `IOS` → `ANDROID_MUSIC` → `WEB_REMIX`) with a resilient **Piped / Invidious public API fallback** pool and strict per-client probe + chunked proxy streaming.
- **Unknowns:** Exact internal coefficient tables inside Zenith's closed-source `libzenith_swirl.so` and JitPack `innertubex-android:v0.14.0` were not decompiled instruction-by-instruction; Aether does not depend on either and uses clean-room open-source designs throughout.

---

## 2. Aether Clean-Room System Architecture & Cargo Workspace Layout

### 2.1 High-Level Architecture

```
┌────────────────────────────────────────────────────────────────────────────┐
│                       Aether Web UI (web/)                                 │
│  React 19 + TypeScript + Vite + Tailwind v4 + WebGL2 Swirl + Audio Engine  │
│  ┌──────────────────────────────┐  ┌─────────────────────────────────────┐ │
│  │ aether-wasm (Rust -> WASM)   │  │ Window Bridge (Android Mode Only)   │ │
│  │ • 10-band SVF EQ & curve     │  │ • window.AetherNative.*             │ │
│  │ • FFT Spectrum & Band Energy │  │ • window.__aetherMediaAction(...)   │ │
│  │ • OKLCH Swirl Palette        │  └──────────────────┬──────────────────┘ │
│  └──────────────────────────────┘                     │                    │
└───────────────────────────────┬───────────────────────┼────────────────────┘
                                │ Same-Origin REST/HTTP │ (Android WebView)
                                ▼                       ▼
┌─────────────────────────────────────────┐ ┌───────────────────────────────┐
│   aether-server (Axum HTTP Backend)     │ │ Android Shell (android/)      │
│   Desktop: 127.0.0.1:8787 (or --bind)   │ │ • MainActivity + WebView      │
│   Android: 127.0.0.1:<ephemeral> via    │ │ • AetherMediaService (FGS +   │
│            libaether_android.so (JNI)   │ │   MediaSession + Notification)│
│   • Serves compiled web/dist SPA        │ │ • NativeBridge.startServer()  │
│   • Serves /api/* & /api/apk/download   │ │ • Optional Remote Server URL  │
└────────────────────┬────────────────────┘ └───────────────┬───────────────┘
                     │                                      │ JNI
                     ▼                                      ▼
┌────────────────────────────────────────────────────────────────────────────┐
│   aether-core (Rust)                          aether-android-ffi (cdylib)  │
│   • InnerTube Client & Parser (reqwest+rustls)                             │
│   • Resilient Stream Resolver (InnerTube -> Piped -> Invidious) + Chunker  │
│   • LRCLIB + Translate Engine                                              │
│   • SQLite Library/History/Playlists/Settings (rusqlite bundled)           │
│   • Local Audio Manager (lofty tags/art + safe UUID storage)               │
│   • SSRF & Path-Traversal Guards                                           │
└────────────────────────────────────────────────────────────────────────────┘
```

### 2.2 Exact Directory & Cargo Workspace Structure

Root directory: `C:\Users\tonoa\.gemini\antigravity\scratch\aether`

```
aether/
├── Cargo.toml                         # Workspace manifest (resolver = "2")
├── .gitignore
├── scripts/
│   └── env.ps1                        # Owned by toolchain-ops
├── docs/
│   └── ARCHITECTURE_SPEC.md           # This file (owned by rea-spec)
├── crates/
│   ├── aether-dsp/                    # Pure Rust DSP + OKLCH palette (no_std-friendly/WASM-clean)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── equalizer.rs           # 10-band trapezoidal SVF + preamp + tone pad + presets
│   │       ├── limiter.rs             # Peak limiter (ceiling 0.985, 100ms release)
│   │       ├── transition.rs          # 24 dB/oct 2-stage Butterworth SVF + equal-power xfade
│   │       ├── spectrum.rs            # realfft Hann-windowed spectrum + 5-band energy
│   │       └── palette.rs             # OKLCH color extraction + dominant/accent/wash/rim
│   ├── aether-wasm/                   # wasm-bindgen bindings -> web/src/wasm/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   ├── aether-core/                   # InnerTube, StreamResolver, Lyrics, SQLite, Local Audio
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── error.rs               # Unified AppError -> HTTP status & JSON envelope
│   │       ├── models.rs              # Shared serde DTOs (camelCase JSON)
│   │       ├── security.rs            # SSRF allowlist validator, ID regex, path guard
│   │       ├── db.rs                  # SQLite schema & queries (rusqlite bundled)
│   │       ├── innertube/
│   │       │   ├── mod.rs
│   │       │   ├── client.rs          # WEB_REMIX, ANDROID_VR, IOS, ANDROID_MUSIC, visitorData
│   │       │   └── parser.rs          # Home, Explore, Charts, Moods, Search, Browse, Radio
│   │       ├── stream/
│   │       │   ├── mod.rs
│   │       │   ├── resolver.rs        # Multi-client InnerTube -> Piped -> Invidious + probe
│   │       │   └── chunked.rs         # Chunked upstream Range reader (512KiB / 1MiB)
│   │       ├── lyrics/
│   │       │   ├── mod.rs
│   │       │   ├── lrclib.rs          # LRCLIB get/search + LRC/A2 parser
│   │       │   └── translate.rs       # Batched translate_a/single + SQLite/mem cache
│   │       └── local.rs               # Multipart upload validation + lofty tag/art extraction
│   ├── aether-server/                 # Axum router library + desktop CLI binary
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs                 # ServerConfig, ServerHandle, build_router(), start_server()
│   │       ├── main.rs                # Desktop binary entry point (--port 8787, --bind, --web-dir, --apk-dir)
│   │       └── routes/
│   │           ├── mod.rs
│   │           ├── browse.rs          # /api/home, /explore, /charts, /moods, /search, /browse
│   │           ├── media.rs           # /api/track, /stream, /artwork
│   │           ├── lyrics.rs          # /api/lyrics, /api/lyrics/translate
│   │           ├── library.rs         # /api/library/{likes,playlists,history,replay}
│   │           ├── local.rs           # /api/local/*
│   │           └── system.rs          # /api/health, /api/settings, /api/apk/{info,download}
│   └── aether-android-ffi/            # cdylib -> libaether_android.so (aarch64-linux-android)
│       ├── Cargo.toml
│       └── src/lib.rs                 # JNI_OnLoad + NativeBridge.{startServer,stopServer,getServerPort}
├── web/                               # React 19 + TS + Vite 6 + Tailwind v4 SPA
│   ├── package.json
│   ├── vite.config.ts
│   ├── index.html
│   └── src/
│       ├── wasm/                      # Generated by wasm-pack from crates/aether-wasm
│       ├── api/client.ts              # Typed REST client + Android base URL resolution
│       ├── bridge/android.ts          # window.AetherNative & __aetherMediaAction adapter
│       ├── audio/                     # Web Audio graph + crossfade engine (WASM: EQ curve, spectrum)
│       ├── visual/                    # WebGL2 Artwork Swirl shader + canvas fallback
│       ├── i18n/                      # th.ts & en.ts dictionaries
│       ├── store/                     # Player, Queue, Library, Settings state
│       └── pages/                     # Home, Explore, Search, Library, Browse, Local, Equalizer, Replay, Settings, Download
└── android/                           # Standalone Gradle/Kotlin Android app (app.aethermusic.player)
    ├── settings.gradle.kts
    ├── build.gradle.kts
    └── app/
        ├── build.gradle.kts
        └── src/main/
            ├── AndroidManifest.xml
            ├── res/xml/network_security_config.xml
            ├── assets/web/            # Copied from web/dist at APK build time
            ├── jniLibs/arm64-v8a/libaether_android.so
            └── java/app/aethermusic/player/
                ├── NativeBridge.kt
                ├── MainActivity.kt
                ├── AetherJsBridge.kt
                └── AetherMediaService.kt
```

### 2.3 Root `Cargo.toml` & Cross-Platform Dependency Rules

```toml
[workspace]
resolver = "2"
members = [
    "crates/aether-dsp",
    "crates/aether-wasm",
    "crates/aether-core",
    "crates/aether-server",
    "crates/aether-android-ffi",
]

[workspace.package]
version = "1.0.0"
edition = "2021"
license = "MIT"
```

**Mandatory Cross-Compilation Rules (Windows GNU + WASM + Android aarch64 NDK 27):**
1. **TLS:** ALL HTTP clients (`reqwest`) MUST use `default-features = false, features = ["json", "stream", "gzip", "rustls-tls", "rustls-tls-webpki-roots"]` (NO `native-tls` / OpenSSL!). Use `rustls-tls-webpki-roots` so Android NDK never fails locating system CA bundles.
2. **SQLite:** `rusqlite = { version = "0.32", features = ["bundled"] }` (compiles SQLite amalgamation with MinGW GCC on Windows and NDK clang on Android without external `.dll`/`.so`).
3. **Pure DSP Crate:** `aether-dsp` MUST depend ONLY on pure-Rust crates (`realfft = "3"`, `serde = { version = "1", features = ["derive"], optional = true }`) with ZERO `tokio`, `jni`, or OS dependencies so it builds cleanly on all 3 targets.
4. **Metadata Extraction:** `lofty = "0.22"` (pure Rust, parses ID3v1/v2, FLAC Vorbis/PICTURE, OGG, WAV, MP4/M4A atoms with zero FFmpeg/C dependencies).
5. **Android JNI Library Naming:** `crates/aether-android-ffi/Cargo.toml` MUST set:
   ```toml
   [lib]
   name = "aether_android"
   crate-type = ["cdylib"]
   ```
   producing `target/aarch64-linux-android/release/libaether_android.so`.
6. **Release Profile Optimization:** `[profile.release] opt-level = 3; lto = "thin"; codegen-units = 1; strip = "symbols"`.

---

## 3. InnerTube Protocol, Parser Rules & Resilient Audio Stream Resolution

### 3.1 InnerTube Client Profiles (Clean-Room Rust Implementation)

| Profile | `clientName` | `clientVersion` | `X-YouTube-Client-Name` | `User-Agent` | `Origin` / `Referer` | Primary Use |
|---|---|---|---|---|---|---|
| `WEB_REMIX` | `"WEB_REMIX"` | `"1.20260301.01.00"` (or dynamically refreshed from `music.youtube.com/` `INNERTUBE_CLIENT_VERSION`) | `"67"` | `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36` | `https://music.youtube.com` / `https://music.youtube.com/` | Home, Explore, Charts, Moods, Search, Suggestions, Browse, Radio (`next`) |
| `ANDROID_VR` | `"ANDROID_VR"` | `"1.65.10"` | `"28"` | `com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip` | *Omit* | **Tier 1 Stream Resolution** (`POST https://www.youtube.com/youtubei/v1/player` — typically returns direct non-ciphered progressive audio streams without PO token!) |
| `IOS` | `"IOS"` | `"21.26.4"` | `"5"` | `com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)` | *Omit* | **Tier 2 Stream Resolution** (`client.deviceMake="Apple"`, `deviceModel="iPhone16,2"`, `osName="iPhone"`, `osVersion="18.3.2.22D82"`) |
| `ANDROID_MUSIC` | `"ANDROID_MUSIC"` | `"7.21.50"` | `"21"` | `com.google.android.apps.youtube.music/7.21.50 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip` | *Omit* | **Tier 3 Stream Resolution** + optional YouTube timed lyrics (`browseMobile`) |
| `WEB_REMIX` (player) | `"WEB_REMIX"` | live or `"1.20260301.01.00"` | `"67"` | Same Chrome UA | `https://music.youtube.com` | **Tier 4 Stream Resolution** (metadata & fallback direct URLs when un-ciphered) |

**Common Request Body Envelope (`POST /youtubei/v1/{endpoint}?prettyPrint=false`):**
```json
{
  "context": {
    "client": {
      "clientName": "WEB_REMIX",
      "clientVersion": "1.20260301.01.00",
      "hl": "en",
      "gl": "TH",
      "visitorData": "<minted-from-sw.js_data>"
    },
    "user": { "lockedSafetyMode": false },
    "request": { "useSsl": true }
  }
}
```
- **Visitor Data Minting:** On first call (or after bot/403 refusal), `GET https://www.youtube.com/sw.js_data` with Chrome UA, strip first line (`)]}'`), recursively find string matching `^Cg[A-Za-z0-9_%-]{40,}$`, cache in memory (TTL 6 hours), and send both in `context.client.visitorData` and header `X-Goog-Visitor-Id`.
- **Locale Mapping:** For `language = "th"`, send `hl = "th"`, `gl = "TH"`, `Accept-Language: th,en-US;q=0.8,en;q=0.7` (except Charts which uses explicit `?country=`). For `language = "en"`, send `hl = "en"`, `gl = "US"` (or omit `gl` on Search so YouTube uses natural regional relevance, matching Zenith's `LocaleTags.ytSearchGl`).

### 3.2 Exact InnerTube Browse & Parser Paths

1. **Home (`POST browse`, `browseId: "FEmusic_home"`):**
   - Root path: `contents.singleColumnBrowseResultsRenderer.tabs[0].tabRenderer.content.sectionListRenderer.contents[]`
   - Continuations: `POST browse?ctoken=<tok>&continuation=<tok>&type=next` with body `{ "continuation": "<tok>" }`; recursively walk for `musicCarouselShelfRenderer` and `musicShelfRenderer`.
   - Shelf header: `header.musicCarouselShelfBasicHeaderRenderer.{title.runs, strapline.runs}`.
   - Shelf item renderers:
     - `musicTwoRowItemRenderer`: `title.runs`, `subtitle.runs`, `thumbnailRenderer.musicThumbnailRenderer.thumbnail.thumbnails` (pick last/largest), `navigationEndpoint.{browseEndpoint.browseId, watchEndpoint.videoId}`. Note: `browseId` starting with `MPED` maps to `videoId = browseId.strip_prefix("MPED")`.
     - `musicResponsiveListItemRenderer`: `playlistItemData.videoId` or `overlay.musicItemThumbnailOverlayRenderer.content.musicPlayButtonRenderer.playNavigationEndpoint.watchEndpoint.videoId`; `flexColumns[0..1].musicResponsiveListItemFlexColumnRenderer.text.runs`; duration from last bullet segment matching `\d+:\d{2}` or `fixedColumns[].musicResponsiveListItemFixedColumnRenderer.text.runs`; artist/album `browseId`s from runs whose `navigationEndpoint.browseEndpoint.browseEndpointContextSupportedConfigs.browseEndpointContextMusicConfig.pageType` contains `"ARTIST"` or `"ALBUM"`.
   - Layout classification: `"list"` when rows came from `musicResponsiveListItemRenderer` or title is `"Listen again"`/`"Quick picks"`; `"video"` when >50% items have `isVideo = true`; otherwise `"cards"`.
2. **Explore (`FEmusic_explore` + `FEmusic_new_releases` + `FEmusic_charts`):**
   - Fetch in parallel, deduplicate shelves by lowercase title, keep `FEmusic_new_releases` + `FEmusic_explore` + regional charts.
3. **Charts (`POST browse`, `browseId: "FEmusic_charts"`, `formData: { selectedValues: [country] }`):**
   - Default `country = "TH"`, `"ZZ"` = Global. Retain video chart cards and artist-only chart rows (`navigationEndpoint.browseEndpoint` with `ARTIST` pageType).
4. **Moods & Genres (`POST browse`, `browseId: "FEmusic_moods_and_genres"`):**
   - Walk `sectionListRenderer.contents[].gridRenderer`: `header.gridHeaderRenderer.title.runs` + `items[].musicNavigationButtonRenderer` → `{ title: buttonText.runs, browseId: clickCommand.browseEndpoint.browseId, params: clickCommand.browseEndpoint.params, colorHex: solid.leftStripeColor }`.
5. **Search (`POST search`, `query`, optional `params`):**
   - Filter params: `all=None`, `songs="EgWKAQIIAWoKEAkQChAFEAMQBA=="`, `videos="EgWKAQIQAWoKEAkQChAFEAMQBA=="`, `albums="EgWKAQIYAWoKEAkQChAFEAMQBA=="`, `artists="EgWKAQIgAWoKEAkQChAFEAMQBA=="`, `playlists="EgWKAQIoAWoKEAkQChAFEAMQBA=="`.
   - Top card: `musicCardShelfRenderer` (`onTap.watchEndpoint.videoId` or `onTap.browseEndpoint.browseId`).
   - Standard rows: `musicResponsiveListItemRenderer` — check `navigationEndpoint.browseEndpoint` FIRST (albums/artists/playlists) before track `videoId` so albums with play overlays are not misclassified as tracks.
6. **Search Suggestions (`POST music/get_search_suggestions`, `{ "input": q }`):**
   - Collect `searchSuggestionRenderer`: prefer `navigationEndpoint.searchEndpoint.query`, fallback `suggestion.runs`.
7. **Browse Detail (`POST browse`, `browseId`, optional `params`):**
   - **Artist (`UC*`):** `header.{musicImmersiveHeaderRenderer | musicVisualHeaderRenderer}` (title, thumbnail, description, `subscriberCountWithSubscribeText`/`monthlyListenerCount`), top songs (`musicShelfRenderer`), discography carousels (`musicCarouselShelfRenderer`).
   - **Album (`MPREb*`) / Playlist (`VL*`, `PL*`, `OLAK*`):** Header from `musicResponsiveHeaderRenderer` or `musicDetailHeaderRenderer` (`title`, `straplineTextOne`, `subtitle`, cover thumbnail, `musicDescriptionShelfRenderer.description`). Tracks from `musicPlaylistShelfRenderer` (playlists, excluding `"Suggestions"` shelf) or deep walk `musicResponsiveListItemRenderer` (albums, inheriting album header artist/cover as fallback credit!). Related carousels from `musicCarouselShelfRenderer`.
8. **Continuation Token Extraction (both formats):**
   - `continuationItemRenderer.continuationEndpoint.{continuationCommand.token | commandExecutorCommand.commands[].continuationCommand.token}` OR legacy `nextContinuationData.continuation`.
9. **Radio / Up Next (`POST next`, `{ videoId, playlistId: "RDAMVM" + videoId, isAudioOnly: true }`):**
   - Walk `playlistPanelVideoRenderer` (handling `playlistPanelVideoWrapperRenderer` preferring `MUSIC_VIDEO_TYPE_ATV` audio counterpart when present).

### 3.3 Resilient Multi-Tier Audio Stream Resolution & Chunked Proxy

YouTube stream endpoints rotate cipher/PO-token enforcement aggressively. `aether-core/src/stream/resolver.rs` MUST implement this **5-tier resilient waterfall** with **single-flight request coalescing** (concurrent requests for the same `videoId` await one resolution), **20-minute positive cache** (max 64 entries), and **5-minute negative cache** for permanent errors (private/deleted/geo-blocked):

```
1. Direct InnerTube `ANDROID_VR`  (POST https://www.youtube.com/youtubei/v1/player)
     └── Parse `streamingData.adaptiveFormats[]` where `mimeType` starts with `"audio/"`
         and direct `url` is present (skip `signatureCipher`-only entries).
         Score & select best format under quality ceiling:
           • low: <= 64 kbps | standard: <= 128 kbps | high/auto: best Opus (itag 251/250) or M4A (itag 140/141)
2. Direct InnerTube `IOS`         (POST https://www.youtube.com/youtubei/v1/player)
     └── Same adaptive audio selection (often returns direct M4A/Opus URLs with `url` field).
3. Direct InnerTube `ANDROID_MUSIC` (POST https://music.youtube.com/youtubei/v1/player)
4. Piped API Fallback Pool (when InnerTube yields no usable/probe-passing URL or requires PO token):
     └── GET `{piped_instance}/streams/{videoId}` (6s timeout per instance, health-ranked pool):
         Default curated public instances (configurable via env `AETHER_PIPED_INSTANCES`):
           • `https://pipedapi.kavin.rocks`
           • `https://pipedapi.adminforge.de`
           • `https://api.piped.private.coffee`
           • `https://pipedapi.drgns.space`
         Parse `audioStreams[]` `{ url, mimeType, bitrate, codec, contentLength }` -> select best within quality ceiling.
5. Invidious API Fallback Pool (last-resort public mirror):
     └── GET `{invidious_instance}/api/v1/videos/{videoId}?fields=adaptiveFormats,title,author,lengthSeconds`
         Default curated public instances (configurable via env `AETHER_INVIDIOUS_INSTANCES`):
           • `https://inv.nadeko.net`
           • `https://yewtu.be`
           • `https://invidious.nerdvpn.de`
         Parse `adaptiveFormats[]` where `type` starts with `"audio/"` -> select best within quality ceiling.
```

**Mandatory Stream Probe (Before Caching or Returning):**
- For direct `googlevideo.com` URLs, inspect `clen` query param (or format `contentLength`).
- Send a `GET` with `Range: bytes=<start>-<end>` where `start = 1_048_576` if `clen > 1_064_960` else `0`, and `end = min(start + chunk_cap, clen) - 1`, carrying the exact `User-Agent` (and `Origin`/`Referer` if browser client) of the profile that minted the URL.
- Require HTTP `200`/`206`, `Content-Type` starting with `audio/` (or `application/octet-stream` for Piped proxies), and `>= 8 KiB` readable within 6 seconds. If `403`/`404`/`410`, mark that tier failed for this `videoId` and immediately advance to the next tier!

**Chunked Upstream Proxy (`/api/stream/:videoId`):**
- Client (`<audio>` / Web Audio) requests `GET /api/stream/:videoId` with optional `Range: bytes=A-B` header.
- Server resolves `ResolvedStream { url, mime_type, content_length, bitrate_kbps, headers, chunk_size, source_tier }`:
  - `chunk_size = 524_288` (`512 KiB`) if `googlevideo.com` URL has `c=ANDROID_VR` or `c=TVHTML5_SIMPLY*`;
  - `chunk_size = 1_048_576` (`1 MiB`) for other `googlevideo.com` URLs;
  - `chunk_size = 2_097_152` (`2 MiB`) or passthrough for Piped/Invidious proxy URLs.
- Server parses client `Range` (supporting `bytes=start-end`, `bytes=start-`, `bytes=-suffix`; returning `416 Range Not Satisfiable` with `Content-Range: bytes */<total>` if invalid).
- Server streams the requested byte window back using an async `futures::stream` that sequentially fetches bounded `chunk_size` slices from upstream with matching `headers`, retrying a truncated/dropped chunk once (and if upstream returns `403` mid-stream, invalidating the cache entry!).
- Response headers:
  - `Status`: `206 Partial Content` (when `Range` header present and total length known) or `200 OK`
  - `Content-Type`: exact audio MIME (e.g., `audio/webm` or `audio/mp4`, stripped of problematic quotes if needed)
  - `Content-Length`: exact length of served range (or total length for `200`)
  - `Content-Range`: `bytes <start>-<end>/<total>` (for `206`)
  - `Accept-Ranges`: `bytes`
  - `X-Aether-Stream-Source`: `"android_vr" | "ios" | "android_music" | "piped" | "invidious"`
  - `X-Aether-Bitrate-Kbps`: `"128"` (etc.)

---

## 4. REST API Contract (`aether-server` ↔ `web-ui` / `android-apk`)

### 4.1 Global Conventions

- **JSON Casing:** ALL JSON keys use `camelCase` (`#[serde(rename_all = "camelCase")]`).
- **Timestamps:** ISO-8601 UTC strings (`"2026-12-23T10:00:00Z"`) for dates (`createdAt`, `playedAt`, `builtAt`); integer milliseconds (`durationMs`, `timeMs`, `positionMs`) for media durations/timings.
- **Canonical Error Envelope (4xx / 5xx):**
  ```json
  {
    "error": {
      "code": "STREAM_UNAVAILABLE",
      "message": "Unable to resolve playable audio stream",
      "retryable": true
    }
  }
  ```
  Standard codes: `BAD_REQUEST` (400), `UNAUTHORIZED` (401, a password is set and the request has no valid session), `FORBIDDEN` (403, a write sent by another website), `FORBIDDEN_HOST` (403), `NOT_FOUND` (404), `PAYLOAD_TOO_LARGE` (413), `RANGE_NOT_SATISFIABLE` (416), `RATE_LIMITED` (429), `UPSTREAM_ERROR` (502), `STREAM_UNAVAILABLE` (503), `INTERNAL_ERROR` (500).
- **Artwork URL Normalization:** All external artwork URLs returned by API endpoints are raw upstream HTTPS URLs (e.g. `https://lh3.googleusercontent.com/...`). Whenever `web-ui` needs CORS-clean pixels (WebGL2 Swirl texture upload or Canvas color extraction), it fetches `GET /api/artwork?url=${encodeURIComponent(rawUrl)}`. Local tracks use `/api/local/${id}/art`.

### 4.2 Core Shared TypeScript / Rust DTOs

```ts
export interface ArtistRef {
  name: string;
  browseId: string | null;
}

export interface Track {
  videoId: string;           // YouTube 11-char ID OR "local:<uuid>" for local uploads
  title: string;
  artist: string;
  artists: ArtistRef[];
  album: string | null;
  albumId: string | null;
  durationMs: number;        // 0 if unknown
  durationText: string | null;
  thumbnailUrl: string | null;
  isExplicit: boolean;
  isVideo: boolean;
  source: "youtube" | "local";
  localId?: string | null;   // UUID when source === "local"
  bitrateKbps?: number | null;
  format?: string | null;    // e.g. "OPUS", "AAC", "FLAC", "MP3", "WAV"
}

export interface ShelfItem {
  title: string;
  subtitle: string;
  thumbnailUrl: string | null;
  videoId: string | null;
  browseId: string | null;
  browseType: "track" | "album" | "artist" | "playlist" | "other";
  isVideo: boolean;
  isExplicit: boolean;
  durationMs: number;
  durationText: string | null;
  artistId: string | null;
  albumId: string | null;
}

export interface Shelf {
  id: string;
  title: string;
  subtitle: string | null;
  layout: "cards" | "list" | "video" | "speedDial";
  items: ShelfItem[];
  moreBrowseId: string | null;
  moreParams: string | null;
}

export interface MoodCategory {
  title: string;
  browseId: string;
  params: string | null;
  colorHex: string;          // e.g. "#FA243C" (derived from leftStripeColor or curated fallback)
  thumbnailUrl: string | null;
}

export interface MoodSection {
  title: string;
  items: MoodCategory[];
}
```

### 4.3 Complete Endpoint Specification

#### A. Health & Discovery Feeds

| Method & Path | Query / Body Params | Exact JSON Response (`200 OK`) |
|---|---|---|
| `GET /api/health` | — | `{ "status": "ok", "app": "aether", "version": "1.0.0", "uptimeSeconds": 124, "platform": "desktop" \| "android", "capabilities": { "innertube": true, "pipedFallback": true, "localAudio": true, "apkHub": true } }` |
| `POST /api/auth/login` | `{ "password": string }` | `{ "ok": true }` + `Set-Cookie: aether_session=…; Path=/; HttpOnly; SameSite=Strict; Max-Age=2592000`; wrong password → `401 UNAUTHORIZED`. When `AETHER_PASSWORD` is set, every other `/api/*` path except `/api/health`, `/api/apk/info` and `/api/apk/download` needs this cookie. |
| `GET /api/home` | `continuation?: string`, `lang?: "th" \| "en"` | `{ "shelves": Shelf[], "continuation": string \| null }` |
| `GET /api/explore` | `country?: string` (default `"TH"`) | `{ "editorial": Shelf \| null, "shelves": Shelf[], "moods": MoodCategory[] }` |
| `GET /api/charts` | `country?: string` (default `"TH"`, `"ZZ"` = Global) | `{ "country": "TH", "countries": [{ "code": "TH", "name": "Thailand" }, { "code": "ZZ", "name": "Global" }, { "code": "US", "name": "United States" }, { "code": "JP", "name": "Japan" }, { "code": "KR", "name": "South Korea" }, { "code": "GB", "name": "United Kingdom" }], "shelves": Shelf[] }` |
| `GET /api/moods` | — | `{ "sections": MoodSection[] }` |
| `GET /api/search` | `q: string` (required), `filter?: "all" \| "songs" \| "videos" \| "albums" \| "artists" \| "playlists"` (default `"all"`), `continuation?: string` | `{ "query": string, "filter": string, "topResult": ShelfItem \| null, "tracks": Track[], "albums": ShelfItem[], "artists": ShelfItem[], "playlists": ShelfItem[], "continuation": string \| null }` |
| `GET /api/search/suggestions` | `q: string` (required, 1..200 chars) | `{ "query": string, "suggestions": string[] }` |
| `GET /api/browse/:browseId` | `params?: string`, `continuation?: string` | `{ "browseId": string, "type": "album" \| "artist" \| "playlist" \| "mood" \| "other", "title": string, "subtitle": string, "description": string \| null, "thumbnailUrl": string \| null, "subscriberCount": string \| null, "monthlyListeners": string \| null, "tracks": Track[], "shelves": Shelf[], "continuation": string \| null }` |

#### B. Track Resolution, Audio Proxy & Artwork Proxy

| Method & Path | Query / Body Params | Exact Response |
|---|---|---|
| `GET /api/track/:videoId` | `includeRadio?: boolean` (default `true`) | `200 OK` JSON: `{ "track": Track, "stream": { "url": "/api/stream/<videoId>", "mimeType": string, "bitrateKbps": number, "contentLength": number \| null, "loudnessDb": number \| null, "sourceTier": "android_vr" \| "ios" \| "android_music" \| "piped" \| "invidious" }, "radio": Track[] }` |
| `GET /api/stream/:videoId` | Query: `quality?: "auto" \| "low" \| "standard" \| "high"`<br>Header: `Range?: bytes=start-end` | `206 Partial Content` or `200 OK` binary audio stream with `Content-Type`, `Content-Length`, `Content-Range`, `Accept-Ranges: bytes`, `X-Aether-Stream-Source`, `X-Aether-Bitrate-Kbps`. |
| `GET /api/artwork` | `url: string` (required, HTTPS URL on allowlisted host only; see §9), `size?: number` (optional px hint `160 \| 480 \| 720 \| 1200`) | `200 OK` binary image (`image/jpeg`, `image/webp`, `image/png`) with `Content-Type`, `Cache-Control: public, max-age=86400`, `Access-Control-Allow-Origin: *`, `X-Content-Type-Options: nosniff`. Returns `403 FORBIDDEN_HOST` for any non-allowlisted host/IP/scheme. |

#### C. Lyrics & Translation

| Method & Path | Query / Body Params | Exact JSON Response (`200 OK`) |
|---|---|---|
| `GET /api/lyrics` | `title: string` (required), `artist: string` (required), `album?: string`, `duration?: number` (seconds, float or int), `videoId?: string` | `{ "found": boolean, "synced": boolean, "instrumental": boolean, "provider": "lrclib" \| "youtube" \| "embedded" \| null, "lines": [{ "timeMs": number, "endTimeMs": number \| null, "text": string, "words"?: [{ "startMs": number, "endMs": number, "text": string }], "alignment": "start" \| "end", "isGap": boolean }], "plainLyrics": string \| null }` |
| `POST /api/lyrics/translate` | JSON Body: `{ "lines": string[], "targetLang": string, "sourceLang"?: string }` (max 500 lines, 40 KB total) | `{ "translatedLines": string[], "sourceLang": string, "targetLang": string, "fromCache": boolean }` (Note: `translatedLines.length === lines.length` is guaranteed; empty input lines stay `""`.) |

#### D. Persistent Library, Playlists, History & Replay (SQLite-Backed)

| Method & Path | Query / Body Params | Exact JSON Response |
|---|---|---|
| `GET /api/library/likes` | — | `200 OK`: `{ "tracks": Track[], "likedIds": string[] }` (newest liked first) |
| `POST /api/library/likes` | JSON Body: `{ "track": Track }` | `200 OK`: `{ "liked": true, "videoId": string }` (idempotent upsert) |
| `DELETE /api/library/likes/:videoId` | — | `200 OK`: `{ "liked": false, "videoId": string }` |
| `GET /api/library/playlists` | — | `200 OK`: `{ "playlists": [{ "id": string, "name": string, "description": string, "coverUrl": string \| null, "trackCount": number, "totalDurationMs": number, "createdAt": string, "updatedAt": string }] }` |
| `POST /api/library/playlists` | JSON Body: `{ "name": string, "description"?: string, "tracks"?: Track[] }` | `201 Created`: `{ "playlist": PlaylistDetail }` |
| `GET /api/library/playlists/:id` | — | `200 OK`: `{ "playlist": { "id": string, "name": string, "description": string, "coverUrl": string \| null, "trackCount": number, "totalDurationMs": number, "createdAt": string, "updatedAt": string, "tracks": [{ "entryId": string, "position": number, "addedAt": string, "track": Track }] } }` |
| `PUT /api/library/playlists/:id` | JSON Body: `{ "name"?: string, "description"?: string }` | `200 OK`: `{ "playlist": PlaylistDetail }` |
| `DELETE /api/library/playlists/:id` | — | `200 OK`: `{ "deleted": true, "id": string }` |
| `POST /api/library/playlists/:id/tracks` | JSON Body: `{ "tracks": Track[] }` (also accepts single `{ "track": Track }`) | `200 OK`: `{ "playlist": PlaylistDetail }` |
| `DELETE /api/library/playlists/:id/tracks/:entryId` | Path param matches `entryId` (or falls back to `videoId`) | `200 OK`: `{ "playlist": PlaylistDetail }` |
| `PUT /api/library/playlists/:id/tracks/reorder` | JSON Body: `{ "orderedEntryIds": string[] }` | `200 OK`: `{ "playlist": PlaylistDetail }` |
| `GET /api/library/playlists/:id/export` | `format?: "json" \| "m3u8"` (default `"json"`) | `format=json`: `application/json` (`Content-Disposition: attachment; filename="<safe>.aether.json"`), `{ "format": "aether-playlist-v1", "exportedAt": string, "name": string, "description": string, "tracks": Track[] }`.<br>`format=m3u8`: `audio/x-mpegurl; charset=utf-8` (`#EXTM3U`, `#PLAYLIST:<name>`, `#EXTINF:<secs>,<artist> - <title>`, `aether://track/<videoId>`). |
| `POST /api/library/playlists/import` | JSON Body: `{ "format": "json" \| "m3u8", "name"?: string, "content": string }` (or direct `aether-playlist-v1` JSON object) | `201 Created`: `{ "playlist": PlaylistDetail, "importedCount": number, "skippedCount": number }` |
| `GET /api/library/history` | `limit?: number` (default `100`, max `500`) | `200 OK`: `{ "entries": [{ "id": number, "playedAt": string, "playedMs": number, "track": Track }] }` |
| `POST /api/library/history` | JSON Body: `{ "track": Track, "playedMs": number }` | `201 Created`: `{ "id": number, "playedAt": string }` |
| `DELETE /api/library/history/:id` | — | `200 OK`: `{ "deleted": true }` |
| `DELETE /api/library/history` | — | `200 OK`: `{ "cleared": true }` |
| `GET /api/library/replay` | `period?: "all" \| "month" \| "year"` (default `"all"`) | `200 OK`: `{ "period": string, "totalPlays": number, "totalListeningMs": number, "uniqueTracks": number, "uniqueArtists": number, "streakDays": number, "topTracks": [{ "track": Track, "playCount": number, "totalMs": number }], "topArtists": [{ "artist": string, "artistId": string \| null, "thumbnailUrl": string \| null, "playCount": number, "totalMs": number }], "recentMonths": [{ "month": "2026-12", "plays": number, "listeningMs": number }] }` |

#### E. Local Audio Uploads & Streaming (`lofty`)

| Method & Path | Query / Body Params | Exact Response |
|---|---|---|
| `POST /api/local/upload` | `multipart/form-data` field `file` (supports multiple `file` parts). Allowed extensions: `.mp3`, `.flac`, `.wav`, `.ogg`, `.m4a`. Max 150 MiB/file. | `201 Created`: `{ "tracks": LocalTrackRecord[] }`<br>`LocalTrackRecord`: `{ "id": string, "fileName": string, "fileSizeBytes": number, "mimeType": string, "format": "MP3" \| "FLAC" \| "WAV" \| "OGG" \| "M4A", "sampleRate": number \| null, "channels": number \| null, "bitrateKbps": number \| null, "hasArt": boolean, "addedAt": string, "track": Track }` (where `track.videoId = "local:" + id`, `track.source = "local"`, `track.thumbnailUrl = hasArt ? "/api/local/" + id + "/art" : null`). |
| `GET /api/local/tracks` | — | `200 OK`: `{ "tracks": LocalTrackRecord[] }` |
| `GET /api/local/:id/stream` | Header: `Range?: bytes=start-end` | `206 Partial Content` or `200 OK` audio bytes with `Content-Type`, `Content-Length`, `Content-Range`, `Accept-Ranges: bytes`. |
| `GET /api/local/:id/art` | — | `200 OK` embedded artwork (`image/jpeg` or `image/png`) with `Cache-Control: public, max-age=86400`, `Access-Control-Allow-Origin: *`, or `404 NOT_FOUND`. |
| `DELETE /api/local/:id` | — | `200 OK`: `{ "deleted": true, "id": string }` (removes DB row, audio file, and extracted art file). |

#### F. Settings & Android APK Distribution Hub

| Method & Path | Query / Body Params | Exact Response |
|---|---|---|
| `GET /api/settings` | — | `200 OK`: `AppSettings` JSON (exact schema below). |
| `PUT /api/settings` | Partial or full `AppSettings` JSON (validated & clamped server-side) | `200 OK`: updated `AppSettings` JSON. |
| `GET /api/apk/info` | — | `200 OK`: `{ "available": boolean, "version": string, "versionCode": number, "fileName": string \| null, "sizeBytes": number \| null, "sha256": string \| null, "builtAt": string \| null, "minSdk": 26, "targetSdk": 35, "abis": ["arm64-v8a"], "downloadUrl": "/api/apk/download" }` |
| `GET /api/apk/download` | — | `200 OK` binary stream (`Content-Type: application/vnd.android.package-archive`, `Content-Disposition: attachment; filename="Aether-v1.0.0-arm64-v8a.apk"`, `Content-Length`, `X-Content-Type-Options: nosniff`) or `404 NOT_FOUND` JSON if no APK is present in `apk_dir`. |

**Exact `AppSettings` JSON Schema & Defaults:**
```json
{
  "theme": "dark",
  "accent": "crimson",
  "language": "th",
  "eqEnabled": false,
  "eqMode": "manual",
  "eqPreset": "flat",
  "eqBands": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "eqToneX": 0,
  "eqToneY": 0,
  "eqFocused": false,
  "eqBalance": 0.0,
  "crossfadeSeconds": 0,
  "audioQuality": "auto",
  "liquidGlass": true,
  "reduceMotion": false,
  "lyricsTranslationLang": "th"
}
```
Validation rules:
- `theme`: `"dark" | "light" | "system"`
- `accent`: `"crimson" | "amber" | "emerald" | "cyan" | "azure" | "indigo" | "violet" | "rose"`
- `language`: `"th" | "en"`
- `eqMode`: `"manual" | "tone"`
- `eqBands`: exactly 10 floats, each clamped to `[-12.0, 12.0]`
- `eqToneX`, `eqToneY`: integers clamped to `[-5, 5]`
- `eqBalance`: float clamped to `[-1.0, 1.0]`
- `crossfadeSeconds`: integer clamped to `[0, 12]`
- `audioQuality`: `"auto" | "low" | "standard" | "high"`

### 4.4 SQLite Schema (`crates/aether-core/src/db.rs`)

Enable `PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;`. Core tables stored in `<dataDir>/aether.db`:
- `likes(video_id TEXT PRIMARY KEY, track_json TEXT NOT NULL, liked_at TEXT NOT NULL)`
- `playlists(id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL)`
- `playlist_tracks(entry_id TEXT PRIMARY KEY, playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE, position INTEGER NOT NULL, video_id TEXT NOT NULL, track_json TEXT NOT NULL, added_at TEXT NOT NULL)`
- `history(id INTEGER PRIMARY KEY AUTOINCREMENT, video_id TEXT NOT NULL, artist TEXT NOT NULL, track_json TEXT NOT NULL, played_ms INTEGER NOT NULL, played_at TEXT NOT NULL)`
- `local_tracks(id TEXT PRIMARY KEY, file_name TEXT NOT NULL, stored_name TEXT NOT NULL, art_name TEXT, file_size_bytes INTEGER NOT NULL, mime_type TEXT NOT NULL, format TEXT NOT NULL, sample_rate INTEGER, channels INTEGER, bitrate_kbps INTEGER, duration_ms INTEGER NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL, album TEXT, added_at TEXT NOT NULL)`
- `settings(key TEXT PRIMARY KEY, value_json TEXT NOT NULL)`
- `lyrics_translation_cache(cache_key TEXT PRIMARY KEY, source_lang TEXT NOT NULL, target_lang TEXT NOT NULL, translated_json TEXT NOT NULL, cached_at TEXT NOT NULL)`

---

## 5. Rust DSP & `aether-wasm` Exported JS/TS API Contract

### 5.1 Aether 10-Band Parametric SVF Layout (`crates/aether-dsp`)

Upgrading Zenith's 7-band manual layout to a full **10-band audiophile graphic EQ** while keeping Zenith's proven trapezoidal Cytomic SVF math, 64-frame parameter gliding, auto-preamp makeup, and 100ms release peak limiter:

| Slot | Center Freq (Hz) | Filter Kind | Default Q | Notes |
|---|---|---|---|---|
| 0 | `32.0` | `LowShelf` | `0.80` | Sub-bass shelf (lifts everything below 32 Hz smoothly) |
| 1 | `64.0` | `Bell` | `1.20` | Bass punch |
| 2 | `125.0` | `Bell` | `1.20` | Upper bass / warmth |
| 3 | `250.0` | `Bell` | `1.20` | Low-mids / body |
| 4 | `500.0` | `Bell` | `1.20` | Midrange core |
| 5 | `1000.0` | `Bell` | `1.20` | Vocal fundamental |
| 6 | `2000.0` | `Bell` | `1.20` | Vocal presence |
| 7 | `4000.0` | `Bell` | `1.20` | Clarity / attack |
| 8 | `8000.0` | `Bell` | `1.20` | Brilliance / detail |
| 9 | `16000.0` | `HighShelf` | `0.80` | Air / top-end shelf |

**Built-in 10-Band Presets (`eq_preset_bands`):**
- `flat`: `[0, 0, 0, 0, 0, 0, 0, 0, 0, 0]`
- `bass_boost`: `[6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]`
- `vocal`: `[-3.0, -2.0, -0.5, 1.0, 2.5, 3.5, 3.0, 1.5, 0.0, -1.0]`
- `electronic`: `[5.5, 4.5, 2.0, -0.5, -1.5, 0.0, 1.5, 3.0, 4.0, 4.5]`
- `rock`: `[4.5, 3.5, 1.5, -1.0, -1.5, -0.5, 1.5, 3.0, 3.5, 3.5]`
- `hip_hop`: `[6.0, 5.0, 3.0, 0.5, -1.0, -0.5, 1.0, 2.0, 2.5, 2.0]`
- `jazz`: `[3.0, 2.0, 1.0, 0.5, 0.0, 1.0, 1.5, 2.0, 2.5, 2.0]`
- `classical`: `[3.5, 2.5, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.5]`
- `acoustic`: `[3.0, 2.0, 1.0, 0.5, 1.0, 1.5, 2.5, 2.0, 1.5, 1.0]`
- `loudness`: `[6.0, 4.5, 2.0, 0.0, -1.5, -1.5, 0.0, 2.0, 4.5, 5.5]`
- `late_night`: `[3.0, 2.0, 1.0, 0.5, 1.0, 1.5, 1.0, -0.5, -2.0, -3.5]`
- `treble_boost`: `[0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 4.5, 5.5]`

**Dynamic Tone Pad Mapping (`eq_tone_to_bands(x, y, focused)`):**
- Inputs: `x ∈ [-5, 5]` (tilt: warm ↔ bright), `y ∈ [-5, 5]` (mid contour: scooped ↔ forward), `focused: bool`.
- Maps smoothly onto the 10 bands: `tilt = x * 1.2`, `contour = y * 1.2`. Low bands `[0..2]` receive `-tilt * [1.0, 0.8, 0.45]`, high bands `[7..9]` receive `+tilt * [0.45, 0.8, 1.0]`, mid bands `[3..6]` receive `+contour * (focused ? [0.25, 0.85, 1.0, 0.55] : [0.6, 0.9, 1.0, 0.75])`, all clamped to `[-12, 12]`.

**DSP Constants:**
- `GLIDE_FRAMES = 64`, `GLIDE_RATE = 0.08`, `DENORMAL_FLOOR = 1e-12`, `SETTLED_DB = 0.01`, `SETTLED_BALANCE = 0.0005`.
- Auto-preamp: `preamp_db = -0.5 * max(0, max_response_db_over_96_log_points)`.
- Peak limiter: `CEILING = 0.985`, `RELEASE_SECONDS = 0.10`, `release_coef = 1 - exp(-1 / (0.10 * sample_rate))`.
- Transition filter: 2-stage 24 dB/oct Butterworth SVF (`Q = [0.54120, 1.30656]`), geometric cutoff glide `GLIDE_RATE = 0.05` per 64 frames, equal-power crossfade gain helper `equal_power_gains(t: f32) -> (cos(t * PI/2), sin(t * PI/2))`.

### 5.2 Exact `aether-wasm` Exported TypeScript API

Built via:
```powershell
wasm-pack build crates/aether-wasm --target web --release --out-dir ../../web/src/wasm
```

Exact exported symbols & TypeScript contract (`web/src/wasm/aether_wasm.d.ts`):

```ts
export default function init(module_or_path?: RequestInfo | URL | Response | BufferSource | WebAssembly.Module): Promise<InitOutput>;

/** Returns the 10 canonical band center frequencies in Hz: [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] */
export function eq_band_frequencies(): Float32Array;

/** Returns `num_points` log-spaced frequencies from 20 Hz to 20,000 Hz (e.g., num_points = 128). */
export function eq_frequency_grid(num_points: number): Float32Array;

/**
 * Evaluates exact summed 10-band SVF magnitude response in dB at `num_points` log-spaced frequencies (20 Hz..20 kHz).
 * `gains_db`: Float32Array(10), `qs`: Float32Array(10) (pass empty array to use default Qs), `sample_rate`: number.
 * Returns Float32Array(num_points) of dB values (excluding preamp, for visual plotting).
 */
export function eq_frequency_response(
  gains_db: Float32Array,
  qs: Float32Array,
  sample_rate: number,
  num_points: number
): Float32Array;

/** Returns recommended auto-preamp attenuation in dB (<= 0.0) for the given 10-band gains. */
export function eq_compute_preamp_db(gains_db: Float32Array, qs: Float32Array): number;

/** Returns Float32Array(10) gains for a named preset ("flat", "bass_boost", "vocal", etc.). */
export function eq_preset_bands(preset_name: string): Float32Array;

/** Maps Tone Pad coordinates (x in -5..5, y in -5..5, focused) into Float32Array(10) gains. */
export function eq_tone_to_bands(x: number, y: number, focused: boolean): Float32Array;

/** Stateful real-time 10-band SVF Equalizer + Peak Limiter (usable in AudioWorklet or offline PCM). */
export class WasmEqualizer {
  constructor(sample_rate: number, channels: number);
  /** Updates target gains (len 10), optional qs (len 0 or 10), stereo balance (-1..1), and enabled flag. */
  set_parameters(gains_db: Float32Array, qs: Float32Array, balance: number, enabled: boolean): void;
  set_limiter_enabled(enabled: boolean): void;
  preamp_db(): number;
  /** Processes interleaved Float32 samples in place. Returns true if audio was shaped (false = flat bypass). */
  process_interleaved(samples: Float32Array): boolean;
  /** Processes planar stereo Float32 slices in place (matches Web Audio AudioWorklet 128-sample blocks). */
  process_planar_stereo(left: Float32Array, right: Float32Array): boolean;
  flush(): void;
  free(): void;
}

/** Stateful 24 dB/oct Butterworth SVF Transition Filter for DJ-style crossfade sweeps. */
export class WasmTransitionFilter {
  constructor(sample_rate: number, channels: number);
  process_planar_stereo(left: Float32Array, right: Float32Array, low_hz: number, high_hz: number): void;
  flush(low_hz: number, high_hz: number): void;
  free(): void;
}

/** Real-FFT spectrum & energy extractor for visualizers and audio-reactive Swirl. */
export class WasmSpectrumAnalyzer {
  constructor(fft_size: number); // power of 2, e.g., 1024 or 2048
  /**
   * Takes time-domain mono Float32 samples (length >= fft_size), applies Hann window + realfft,
   * returns `num_bars` log-spaced normalized bar heights in [0.0, 1.0] (-72 dB..0 dB).
   */
  compute_bars(time_domain: Float32Array, num_bars: number): Float32Array;
  /**
   * Returns Float32Array(5): [subBass (20-80Hz), bass (80-250Hz), mid (250-2kHz), treble (2k-16kHz), rms]
   * each normalized to [0.0, 1.0].
   */
  compute_band_energies(time_domain: Float32Array): Float32Array;
  free(): void;
}

export interface SwirlPalette {
  /** 4 harmonious vibrant/dominant hex colors for the 4 WebGL2 Swirl blobs, ordered primary -> deep shadow */
  swirlColors: [string, string, string, string];
  /** Flat 12-float RGB array [r0,g0,b0, r1,g1,b1, r2,g2,b2, r3,g3,b3] in linear/sRGB [0..1] ready for gl.uniform3fv */
  swirlRgb: number[];
  /** Contrast-checked accent color for dark and light surfaces */
  accentDark: string;
  accentLight: string;
  /** Tinted page background & bottom-edge blur wash */
  backgroundDark: string;
  backgroundLight: string;
  washDark: string;
  washLight: string;
  /** Pale artwork-tinted secondary text color for Now Playing (or "#FFFFFF" for neutral covers) */
  playerTextTint: string;
  /** Top 10% band WCAG linear relative luminance in [0.0, 1.0] for status bar scrim */
  topLuminance: number;
  /** Lifted corner rim highlight colors for cover frame */
  rim: { topLeft: string; middle: string; bottomRight: string };
}

/**
 * Extracts perceptual OKLCH SwirlPalette from raw RGBA8 pixels (e.g. 64x64 or 128x128 Canvas ImageData.data).
 */
export function extract_swirl_palette(rgba: Uint8Array, width: number, height: number): SwirlPalette;
```

**Web Audio Integration Note for `web-ui`:**
- Primary playback runs `<audio crossOrigin="anonymous" src="/api/stream/:id">` routed into `AudioContext` (`MediaElementAudioSourceNode`) → 10-band EQ (a 10-node `BiquadFilterNode` + `StereoPannerNode` + `DynamicsCompressorNode` chain configured with the exact same `eq_band_frequencies()` and `eq_compute_preamp_db()` as `aether-dsp`; `WasmEqualizer` and `WasmTransitionFilter` are tested but not connected to the audio path) → `AnalyserNode` (feeding `WasmSpectrumAnalyzer` via `getFloatTimeDomainData`) → `GainNode` → `destination`.
- Crossfade uses dual `<audio>` decks (Deck A / Deck B) with equal-power gain curves `cos(t * π/2)` / `sin(t * π/2)` over `settings.crossfadeSeconds`.

---

## 6. 100% Open-Source WebGL2 Artwork Swirl & OKLCH Palette Specification

Replaces Zenith's closed-source `:applemusicblur` / `libzenith_swirl.so` with a **100% clean-room open-source** pipeline combining Rust/WASM OKLCH color science + WebGL2 fluid fragment shader.

### 6.1 OKLCH Palette Extraction (`crates/aether-dsp/src/palette.rs`)

1. **Input:** Downscaled RGBA8 artwork (`64x64` or `128x128` drawn on an offscreen canvas from `/api/artwork?url=...` or `/api/local/:id/art`).
2. **Perceptual Color Space Conversion:** Convert every pixel sRGB `[0..1]` → Linear RGB → Björn Ottosson's **OKLab** `(L, a, b)` → **OKLCH** `(L, C, h)`.
3. **Quantization:** Deterministic 8-cluster k-means++ (seeded deterministically from pixel histogram, 8 iterations — < 0.8 ms in WASM on 64×64) in OKLab space, tracking cluster centroid `(L, a, b)` and population weight `w`.
4. **4 Swirl Color Selection (`swirlColors[0..4]`):**
   - `c0` (Dominant Atmosphere): highest-population cluster, lightness clamped to `L ∈ [0.22, 0.52]`, chroma preserved (neutral covers with `C < 0.03` stay clean charcoal/silver — never inventing fake red/maroon!).
   - `c1` (Vibrant Focal): highest score `C * sqrt(w)`, lightness `L ∈ [0.42, 0.68]`, chroma boosted modestly (`min(C * 1.25, 0.24)`) only if `C >= 0.04`.
   - `c2` (Secondary Harmonic): cluster maximizing `(0.6 * angular_hue_dist(h, c1.h) + 0.4 * C) * sqrt(w)`, lightness `L ∈ [0.30, 0.58]`.
   - `c3` (Deep Anchor): darkest non-degenerate cluster (or `c0` with `L = 0.14`), anchoring contrast behind white lyrics & player controls.
5. **UI Surface Derivatives:**
   - `topLuminance`: mean linear WCAG luminance (`0.2126 R + 0.7152 G + 0.0722 B`) of top 10% rows.
   - `washDark` / `washLight`: bottom 18% band mean in OKLCH clamped to `L ∈ [0.20, 0.30]` (dark) / `[0.84, 0.92]` (light).
   - `rim`: 28% corner averages (`topLeft`, `bottomRight`, average of `topRight`+`bottomLeft` as `middle`), lifted to `L ∈ [0.74, 0.90]`.
   - `accentDark` / `accentLight`: `c1` adjusted in OKLCH lightness until WCAG contrast ratio `>= 4.5:1` against `#0D0D0F` / `#FFFFFF`.

### 6.2 Clean-Room WebGL2 Fluid Swirl Fragment Shader (`web/src/visual/SwirlBackdrop.tsx`)

- **Full-screen triangle** (3 vertices, zero vertex buffer overhead) rendered at `0.5x` viewport resolution (`devicePixelRatio` capped at `1.0` for ultra-low GPU power draw, upscaled smoothly via hardware bilinear filtering).
- **Uniforms:**
  - `uniform float uTime;` (monotonic seconds; paused when `reduceMotion` is true or tab hidden; advances subtly faster with `uEnergy`)
  - `uniform vec2 uResolution;`
  - `uniform vec3 uColorsA[4];` (previous track's 4 swirl RGB colors)
  - `uniform vec3 uColorsB[4];` (current track's 4 swirl RGB colors)
  - `uniform float uMorph;` (`0.0 -> 1.0` over `900ms` cubic-bezier `(0.0, 0.0, 0.3, 1.0)` on track change)
  - `uniform float uEnergy;` (smoothed bass/RMS energy `[0.0, 1.0]` from `WasmSpectrumAnalyzer.compute_band_energies`)
  - `uniform float uDarkMode;` (`1.0` dark / `0.0` light)
- **Clean-Room Algorithm (GLSL ES 3.00):**
  1. Interpolate `c[i] = mix(uColorsA[i], uColorsB[i], uMorph)` for `i = 0..3`.
  2. Aspect-correct UV into `[-1, 1]`. Apply gentle rotational domain warp using 2-octave trigonometric curl/simplex field (`p += 0.28 * vec2(sin(p.y * 1.9 + t * 0.35), cos(p.x * 1.7 - t * 0.28))`).
  3. Compute 4 orbiting soft radial metaball fields at irrational/coprime angular velocities (`0.23`, `-0.31`, `0.19`, `-0.17` rad/s) so motion never visibly snaps or loops; modulate orbit radius subtly by `1.0 + 0.06 * uEnergy`.
  4. Softmax-blend the 4 colors by inverse-distance weights `w_i = exp(-dist_i * 2.2)` over deep anchor `c[3]`.
  5. Apply subtle dark readability vignette (`mix(0.18, 0.42, uv.y)`) so white lyrics and controls always exceed WCAG AA contrast.
  6. Apply **triangular probability-density (TPDF) 1-LSB dithering** (`(fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0`) to completely eliminate 8-bit color banding on OLED screens!
- **Graceful Fallback:** If WebGL2 context creation fails, render a lightweight 2D Canvas radial-gradient mesh using the exact same `SwirlPalette.swirlColors`.

---

## 7. Android Native Architecture, JNI Signature & WebView JS Bridge Contract

### 7.1 Application Identity & Manifest Requirements

- **Application ID / Package:** `app.aethermusic.player`
- **`minSdk`:** `26` (Android 8.0), **`targetSdk`:** `35` (Android 15), **`compileSdk`:** `35`
- **ABI:** `arm64-v8a` (bundling `jniLibs/arm64-v8a/libaether_android.so`)
- **Required Permissions (Minimal):**
  - `android.permission.INTERNET`
  - `android.permission.ACCESS_NETWORK_STATE`
  - `android.permission.FOREGROUND_SERVICE`
  - `android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK`
  - `android.permission.POST_NOTIFICATIONS` (Android 13+ runtime optional for media notification)
  - `android.permission.WAKE_LOCK`
  - **Explicitly OMITTED:** `REQUEST_INSTALL_PACKAGES`, `READ_PHONE_STATE`, `WRITE_EXTERNAL_STORAGE`, GMS Cast/Analytics.
- **Manifest Hardening:**
  - `android:allowBackup="false"`
  - `android:usesCleartextTraffic="false"`
  - `android:networkSecurityConfig="@xml/network_security_config"` (permits cleartext ONLY to `127.0.0.1` and `localhost` so the WebView talks to the embedded loopback Rust server; optionally allows user-configured LAN HTTP only if explicitly opted in via debug/LAN config, or recommends HTTPS for remote servers).
  - `android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboardHidden"` on `MainActivity` so screen rotation never kills the WebView or stops audio!

### 7.2 Exact JNI Contract (`crates/aether-android-ffi` ↔ `NativeBridge.kt`)

**Kotlin Declaration (`android/app/src/main/java/app/aethermusic/player/NativeBridge.kt`):**
```kotlin
package app.aethermusic.player

object NativeBridge {
    init {
        System.loadLibrary("aether_android")
    }

    /**
     * Starts the embedded Axum server bound strictly to 127.0.0.1:0 (ephemeral loopback port).
     * Idempotent: if already running, returns the existing bound port.
     * @param dataDir Absolute path to app-private data dir (Context.filesDir/data) for SQLite + local audio.
     * @param webDir  Absolute path to extracted static SPA directory (Context.filesDir/web).
     * @return Bound TCP port (1024..65535) on success, or negative error code on failure:
     *         -1 = invalid JNI strings, -2 = runtime init failed, -3 = bind/start failed.
     */
    external fun startServer(dataDir: String, webDir: String): Int

    /** Gracefully shuts down the embedded server (no-op if not running). */
    external fun stopServer()

    /** Returns the currently bound loopback port, or 0 if not running. */
    external fun getServerPort(): Int
}
```

**Rust `#[no_mangle]` Symbols (`crates/aether-android-ffi/src/lib.rs`):**
- `Java_app_aethermusic_player_NativeBridge_startServer(env, class, data_dir: JString, web_dir: JString) -> jint`
- `Java_app_aethermusic_player_NativeBridge_stopServer(env, class)`
- `Java_app_aethermusic_player_NativeBridge_getServerPort(env, class) -> jint`

**Startup Lifecycle:**
1. On app launch, `MainActivity` copies bundled `assets/web/` → `filesDir/web/` whenever `versionCode` (or asset hash marker) changes.
2. Calls `NativeBridge.startServer(File(filesDir, "data").absolutePath, File(filesDir, "web").absolutePath)` on a background thread.
3. Receives bound `port` (e.g. `41823`). If user has NOT configured a Remote Server URL, WebView loads `http://127.0.0.1:$port/`. If user configured a Remote Server URL override (e.g. `http://192.168.1.50:8787`), WebView loads the remote URL (with one-tap "Revert to Local Engine" recovery banner on load error!).

### 7.3 Exact Android WebView ↔ JavaScript Bridge Contract

**WebView Configuration:**
- `javaScriptEnabled = true`, `domStorageEnabled = true`, `mediaPlaybackRequiresUserGesture = false` (essential for queue auto-advance & MediaSession next/prev!).
- `allowFileAccess = false`, `allowContentAccess = false`, `allowUniversalAccessFromFileURLs = false`.
- `addJavascriptInterface(AetherJsBridge(...), "AetherNative")`.
- Security guard: Every `@JavascriptInterface` method verifies the WebView's current origin matches `http://127.0.0.1:<localPort>` or the user-saved Remote Server origin before acting.

**Exposed `window.AetherNative` Interface (TypeScript):**
```ts
export interface AetherNativeBridge {
  /** Updates Android MediaSession metadata & foreground media notification. */
  updateMetadata(metadataJson: string): void;
  /** Updates MediaSession PlaybackState (playing/paused, position, duration, speed). */
  updatePlaybackState(isPlaying: boolean, positionMs: number, durationMs: number, playbackSpeed: number): void;
  /** Keeps Foreground Service, WakeLock/WifiLock, and AetherWebView awake during track handover/buffering. */
  setTransitioning?(transitioning: boolean): void;
  /** Opens Android battery optimization settings (or app details fallback); zero extra permissions required. */
  openBatteryOptimizationSettings?(): void;
  /** Returns whether the app is currently unrestricted under Doze / battery optimizations. */
  isIgnoringBatteryOptimizations?(): boolean;
  /** Returns active API base URL ("" for same-origin local loopback, or remote URL). */
  getServerBaseUrl(): string;
  /** Returns user-configured remote server override URL, or "" if using embedded Rust server. */
  getRemoteServerUrl(): string;
  /** Saves remote server URL ("" clears override and restores embedded 127.0.0.1 server). Returns true if valid. */
  setRemoteServerUrl(url: string): boolean;
  /** Triggers native Android haptic feedback: "tick" | "select" | "toggle" | "heavy". */
  haptic(kind: "tick" | "select" | "toggle" | "heavy"): void;
  /** Updates Android status/navigation bar icon brightness (true = dark icons for light theme). */
  setSystemBarStyle(darkIcons: boolean): void;
  /** Opens native Android share sheet for a track. */
  shareTrack(title: string, artist: string, url: string): void;
  /**
   * Saves a file where the user chooses (`ACTION_CREATE_DOCUMENT`; zero extra permissions required), because the WebView
   * drops `<a download>` clicks. The outcome arrives in `window.__aetherFileSaveResult`; false means refused, no outcome follows.
   */
  saveFile?(requestId: string, fileName: string, mimeType: string, base64Data: string): boolean;
  /** Returns JSON string: { platform: "android", versionName, versionCode, localPort, remoteServerUrl } */
  getAppInfo(): string;
}

export interface NativeMetadataPayload {
  videoId: string;
  title: string;
  artist: string;
  album: string;
  artworkUrl: string | null;  // Absolute URL reachable by Android (e.g. http://127.0.0.1:<port>/api/artwork?url=...)
  durationMs: number;
  positionMs: number;
  isPlaying: boolean;
  isLiked: boolean;
  canSkipPrev: boolean;
  canSkipNext: boolean;
}

export type AetherMediaAction =
  | { type: "play" }
  | { type: "pause" }
  | { type: "toggle" }
  | { type: "next" }
  | { type: "previous" }
  | { type: "stop" }
  | { type: "seek"; positionMs: number }
  | { type: "toggleLike" };

declare global {
  interface Window {
    AetherNative?: AetherNativeBridge;
    __aetherMediaAction?: (action: AetherMediaAction) => void;
    __aetherAppVisibility?: (visible: boolean) => void;
    __aetherFileSaveResult?: (result: { requestId: string; status: "saved" | "cancelled" | "failed" }) => void;
  }
}
```

**Native Foreground Service (`PlaybackService.kt`) & `AetherWebView` Hardening (v1.0.1):**
- `android:foregroundServiceType="mediaPlayback"`.
- Owns `MediaSessionCompat` (web `navigator.mediaSession` is suppressed when `isAndroidNative()` is true to eliminate duplicate sessions) + `ACTION_AUDIO_BECOMING_NOISY` broadcast receiver (sends `{ "type": "pause" }` on headphone disconnect).
- **Single AudioFocus owner:** Chromium WebView owns `AudioFocus` for `<audio>` / Web Audio. `PlaybackService` MUST NOT request a competing `AudioFocusRequest`, which would steal focus from the app's own WebView and trigger immediate pause at ~0:01.
- **Transition Continuity & 60s Pause Grace Period:** `isTransitioning` keeps the Foreground Service (`STATE_BUFFERING`), refreshed `PARTIAL_WAKE_LOCK`, `WifiLock`, and `AetherWebView` (`View.VISIBLE` spoof) active across track transitions. Genuine user Pause starts a **60-second grace timer** before demoting foreground / releasing locks / letting `AetherWebView` sleep.
- **Background-Safe Controls:** Active notification buttons (`ACTION_PREV`, `ACTION_PLAY_PAUSE`, `ACTION_NEXT`) use `PendingIntent.getForegroundService(...)` and immediately call `promoteToForegroundForUserAction()` if not currently in foreground. `ACTION_TOGGLE_LIKE` and `ACTION_STOP` (`deleteIntent`) remain `PendingIntent.getService(...)`.
- **Background GPU/Canvas Pause:** `MainActivity.onStart()/onStop()` invokes `window.__aetherAppVisibility(true/false)` so WebGL2 `ArtworkSwirlCanvas` and `SpectrumVisualizer` suspend `requestAnimationFrame` loops while backgrounded without pausing WebView audio.
- Renders rich `NotificationCompat.MediaStyle` notification with album artwork bitmap (loaded async from local loopback `/api/artwork`), Previous / Play-Pause / Next / Like actions, and lockscreen scrubber (`onSeekTo(pos)` → dispatches `{ "type": "seek", "positionMs": pos }` to `window.__aetherMediaAction`).
- Keeps WebView audio alive when app is backgrounded or screen locks (no `webView.onPause()` / `pauseTimers()` during active playback!).

---

## 8. Liquid Glass Design Tokens, Layout Flows & Thai/English (`th`/`en`) i18n Specification

### 8.1 Surface & Theme Tokens

| Token (CSS Variable) | OLED Dark (`[data-theme="dark"]`) | Crisp Light (`[data-theme="light"]`) | Role |
|---|---|---|---|
| `--bg-canvas` | `#000000` | `#FFFFFF` | True OLED black / pure white root canvas |
| `--bg-surface` | `#0D0D0F` | `#F7F7F9` | Primary cards & elevated panes |
| `--bg-surface-2` | `#1C1C1E` | `#F2F2F7` | Secondary containers, inputs, chips |
| `--bg-surface-3` | `#2C2C2E` | `#E5E5EA` | Hover states, pressed surfaces |
| `--text-primary` | `#FFFFFF` | `#000000` | Primary titles & labels |
| `--text-secondary` | `#98989F` | `#6E6E73` | Subtitles, artist names, metadata |
| `--text-muted` | `#636366` | `#8E8E93` | Timestamps, placeholders |
| `--border-subtle` | `rgba(255, 255, 255, 0.09)` | `rgba(0, 0, 0, 0.08)` | Hairline dividers |
| `--glass-bg` | `rgba(24, 24, 28, 0.56)` | `rgba(248, 248, 250, 0.72)` | Liquid Glass translucent body |
| `--glass-bg-elevated` | `rgba(38, 38, 44, 0.64)` | `rgba(255, 255, 255, 0.82)` | Floating pills, MiniPlayer, modals |
| `--glass-blur` | `24px` | `24px` | `backdrop-filter` blur radius |
| `--glass-saturate` | `150%` | `190%` | `backdrop-filter` vibrancy boost |
| `--glass-rim-top` | `rgba(255, 255, 255, 0.24)` | `rgba(255, 255, 255, 0.85)` | Top specular rim inset |
| `--glass-rim-bottom` | `rgba(255, 255, 255, 0.08)` | `rgba(255, 255, 255, 0.40)` | Bottom bounce rim inset |
| `--glass-contact` | `rgba(0, 0, 0, 0.45)` | `rgba(0, 0, 0, 0.14)` | Outer `0.5px` contact hairline |
| `--glass-pill-active` | `rgba(255, 255, 255, 0.18)` | `rgba(255, 255, 255, 0.78)` | Selected tab glass pill indicator |
| `--error` | `#FF453A` | `#FF3B30` | Destructive / error states |

### 8.2 Eight Accent Presets

| Accent Key | Label (EN / TH) | Dark Hex (`--accent`) | Light Hex (`--accent`) | On-Accent (`--on-accent`) |
|---|---|---|---|---|
| `crimson` | Crimson / แดงทับทิม *(default)* | `#FA243C` | `#FA243C` | `#FFFFFF` |
| `amber` | Amber / อำพัน | `#FF9F0A` | `#FF9500` | `#FFFFFF` |
| `emerald` | Emerald / มรกต | `#30D158` | `#34C759` | `#FFFFFF` |
| `cyan` | Cyan / ฟ้าคราม | `#40C8E0` | `#30B0C7` | `#FFFFFF` |
| `azure` | Azure / น้ำเงินสด | `#0A84FF` | `#007AFF` | `#FFFFFF` |
| `indigo` | Indigo / ครามเข้ม | `#5E5CE6` | `#5856D6` | `#FFFFFF` |
| `violet` | Violet / ม่วงอเมทิสต์ | `#BF5AF2` | `#AF52DE` | `#FFFFFF` |
| `rose` | Rose / กุหลาบ | `#FF375F` | `#FF2D55` | `#FFFFFF` |

### 8.3 Squircle Radii, Typography & Motion Tokens

- **Radii:** `--radius-xs: 8px` (track row art), `--radius-sm: 12px` (cards, buttons), `--radius-md: 16px` (shelves, glass panels), `--radius-lg: 20px` (dialogs, album hero), `--radius-xl: 28px` (sheets, player dock), `--radius-pill: 9999px` (floating nav bar, MiniPlayer, chips).
- **Font Stack (100% Open Source):** `'Plus Jakarta Sans', 'Inter', 'Noto Sans Thai', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif`.
- **Type Scale:** Display `34px/800/-0.02em`, Headline `28px/700/-0.015em`, Section Title `22px/700/-0.01em`, Card Title `16px/600`, Body `15px/400`, Meta `13px/400`, Nav Label `10px/600/+0.04em`.
- **Motion Physics:**
  - Glass spring curve: `cubic-bezier(0.22, 1, 0.36, 1)` (approx. damping 0.72, stiffness 320, `320ms`).
  - Swirl crossfade: `900ms cubic-bezier(0.0, 0.0, 0.3, 1.0)`.
  - Press scale: `scale(0.95)` on cards, `scale(0.84)` on play/skip glyphs.
  - When `settings.reduceMotion === true` or `@media (prefers-reduced-motion: reduce)`: disable swirl animation loop (render static OKLCH gradient), replace springs with `0ms`/`120ms` fades.

### 8.4 Canonical Routes & Navigation Architecture

| Route | Tab / Location | Description |
|---|---|---|
| `/` | **Home** | Listen Now feed: Speed Dial, Quick Picks / Listen Again 4-row lists, carousels, infinite continuation |
| `/explore` | **Explore** | Editorial release showcase, Regional/Global Charts (`TH` default + country switcher), Moods & Genres duotone grid |
| `/search` | **Search** | Instant debounced suggestions (`250ms`), category filters (`All/Songs/Videos/Albums/Artists/Playlists`), Online vs. Local search toggle, Moods grid when empty |
| `/library` | **Library** | Liked Songs, Playlists (create/rename/reorder/export JSON & M3U8/import JSON & M3U8), History, Replay stats shortcut, Local Music shortcut |
| `/browse/:browseId` | Detail view | Album / Playlist / Artist / Mood detail page dynamically tinted with OKLCH `ArtworkPalette` |
| `/local` | Sub-page | Drag-and-drop & file-picker local audio uploader (MP3/FLAC/WAV/OGG/M4A) with metadata/art preview, playback, delete |
| `/equalizer` | Sub-page | 10-Band interactive SVF Equalizer with real-time `aether-wasm` frequency-response curve canvas, 12 presets, Dynamic Tone Pad mode, stereo balance, live FFT visualizer |
| `/replay` | Sub-page | Listening stats & animated Replay story cards (`totalListeningMs`, top tracks, top artists, streak, monthly chart) |
| `/settings` | Sub-page | Theme, 8 Accents, Language (`th`/`en`), Audio Quality, Crossfade (`0–12s`), Liquid Glass & Reduce Motion toggles, Lyrics Translation language, Android Remote Server override (when in Android shell) |
| `/download` | **Download APK Hub** | Dedicated Android APK distribution page reading `GET /api/apk/info`: version, size, SHA-256 checksum, one-click `GET /api/apk/download`, QR code for phone sideloading, step-by-step EN/TH install guide, and architectural overview |

### 8.5 Thai (`th`) & English (`en`) i18n Key Contract

All UI strings MUST use these canonical keys (`web/src/i18n/en.ts` & `web/src/i18n/th.ts`):

| Key | English (`en`) | Thai (`th`) |
|---|---|---|
| `nav.home` | Home | หน้าแรก |
| `nav.explore` | Explore | สำรวจ |
| `nav.search` | Search | ค้นหา |
| `nav.library` | Library | คลังเพลง |
| `nav.local` | Local Files | เพลงในเครื่อง |
| `nav.equalizer` | Equalizer | อีควอไลเซอร์ |
| `nav.replay` | Replay | สรุปการฟัง |
| `nav.settings` | Settings | ตั้งค่า |
| `nav.download` | Android App | แอป Android |
| `home.title` | Listen Now | ฟังตอนนี้ |
| `home.speedDial` | Speed Dial | ฟังด่วน |
| `home.quickPicks` | Quick Picks | เลือกให้คุณ |
| `home.loadMore` | Load more | โหลดเพิ่มเติม |
| `explore.title` | Explore | สำรวจ |
| `explore.charts` | Charts | ชาร์ตเพลง |
| `explore.moods` | Moods & Genres | อารมณ์และแนวเพลง |
| `explore.country` | Country | ประเทศ |
| `search.placeholder` | Songs, artists, albums, playlists… | ค้นหาเพลง ศิลปิน อัลบั้ม เพลย์ลิสต์… |
| `search.filter.all` | All | ทั้งหมด |
| `search.filter.songs` | Songs | เพลง |
| `search.filter.videos` | Videos | วิดีโอ |
| `search.filter.albums` | Albums | อัลบั้ม |
| `search.filter.artists` | Artists | ศิลปิน |
| `search.filter.playlists` | Playlists | เพลย์ลิสต์ |
| `search.source.online` | Online | ออนไลน์ |
| `search.source.local` | Local | ในเครื่อง |
| `library.title` | Library | คลังเพลง |
| `library.likes` | Liked Songs | เพลงที่ถูกใจ |
| `library.playlists` | Playlists | เพลย์ลิสต์ |
| `library.history` | Listening History | ประวัติการฟัง |
| `library.newPlaylist` | New Playlist | สร้างเพลย์ลิสต์ใหม่ |
| `library.import` | Import Playlist | นำเข้าเพลย์ลิสต์ |
| `library.exportJson` | Export JSON | ส่งออก JSON |
| `library.exportM3u8` | Export M3U8 | ส่งออก M3U8 |
| `player.nowPlaying` | Now Playing | กำลังเล่น |
| `player.queue` | Up Next | คิวถัดไป |
| `player.lyrics` | Lyrics | เนื้อเพลง |
| `player.translateLyrics` | Translate | แปลเนื้อเพลง |
| `player.noLyrics` | No lyrics available for this track | ไม่พบเนื้อเพลงสำหรับเพลงนี้ |
| `player.addToPlaylist` | Add to Playlist | เพิ่มลงเพลย์ลิสต์ |
| `player.playNext` | Play Next | เล่นถัดไป |
| `player.startRadio` | Start Radio | เปิดวิทยุจากเพลงนี้ |
| `eq.title` | Equalizer | อีควอไลเซอร์ |
| `eq.enabled` | Enable Equalizer | เปิดใช้อีควอไลเซอร์ |
| `eq.mode.manual` | 10-Band Manual | ปรับเอง 10 ย่าน |
| `eq.mode.tone` | Dynamic Tone Pad | แผ่นปรับโทนเสียง |
| `eq.preset` | Preset | พรีเซ็ต |
| `eq.balance` | Stereo Balance | สมดุลซ้าย-ขวา |
| `eq.preamp` | Auto Preamp | ชดเชยเกนอัตโนมัติ |
| `eq.reset` | Reset to Flat | รีเซ็ตเป็นค่าปกติ |
| `local.title` | Local Music | เพลงในเครื่อง |
| `local.uploadPrompt` | Drop MP3, FLAC, WAV, OGG, or M4A files here | ลากไฟล์ MP3, FLAC, WAV, OGG หรือ M4A มาวางที่นี่ |
| `local.selectFiles` | Choose Audio Files | เลือกไฟล์เสียง |
| `settings.title` | Settings | ตั้งค่า |
| `settings.appearance` | Appearance | รูปลักษณ์ |
| `settings.theme` | Theme | ธีม |
| `settings.theme.dark` | OLED Dark | มืดสนิท (OLED) |
| `settings.theme.light` | Light | สว่าง |
| `settings.theme.system` | System | ตามระบบ |
| `settings.accent` | Accent Color | สีหลัก |
| `settings.language` | Language | ภาษา |
| `settings.liquidGlass` | Liquid Glass Effects | เอฟเฟกต์กระจกเหลว |
| `settings.reduceMotion` | Reduce Motion | ลดการเคลื่อนไหว |
| `settings.audio` | Audio & Playback | เสียงและการเล่น |
| `settings.quality` | Streaming Quality | คุณภาพเสียง |
| `settings.crossfade` | Crossfade | เฟดข้ามเพลง |
| `settings.remoteServer` | Remote Server URL | เซิร์ฟเวอร์ระยะไกล |
| `download.title` | Get Aether for Android | ดาวน์โหลด Aether สำหรับ Android |
| `download.button` | Download APK | ดาวน์โหลดไฟล์ APK |
| `download.unavailable` | APK build not found yet | ยังไม่พบไฟล์ APK ที่สร้างไว้ |
| `download.sha256` | SHA-256 Checksum | ค่าตรวจสอบ SHA-256 |
| `common.retry` | Retry | ลองใหม่ |
| `common.cancel` | Cancel | ยกเลิก |
| `common.save` | Save | บันทึก |
| `common.delete` | Delete | ลบ |
| `common.loading` | Loading… | กำลังโหลด… |

---

## 9. Security, Privacy & Clean-Room Hardening Checklist

Every security, privacy, and licensing issue observed in Zenith is explicitly eliminated in Aether:

| # | Observed Zenith Issue (Evidence) | Aether Clean-Room Fix & Verification Rule | Owner |
|---|---|---|---|
| 1 | **Unconditional presence telemetry** (`Presence.kt:109` → `api.bitchord.kushagrasingh.in/api/presence`) | **Zero telemetry / zero analytics / zero presence pings.** No background heartbeats or install UUIDs transmitted anywhere. | All |
| 2 | **48-hour forced update lockout & `REQUEST_INSTALL_PACKAGES`** (`AppUpdateChecker.kt:55`, `AndroidManifest.xml:48`) | **No auto-updater, no lockout timer, no `REQUEST_INSTALL_PACKAGES`.** Users manually download updates from `/download` whenever they choose. | `android-apk`, `web-ui` |
| 3 | **`android:allowBackup="true"`** (`AndroidManifest.xml:75`) | Set **`android:allowBackup="false"`** and `android:fullBackupContent="false"` in `AndroidManifest.xml`. | `android-apk` |
| 4 | **Closed-source `:applemusicblur` / `libzenith_swirl.so`** (`ArtworkMeshBackdrop.kt:190-200`) | **100% open-source** Rust/WASM OKLCH palette (`aether-dsp/src/palette.rs`) + WebGL2 fluid Swirl fragment shader (`web/src/visual/SwirlBackdrop.tsx`). | `rust-dsp-wasm`, `web-ui` |
| 5 | **Proprietary Apple SF Pro Display OTF redistribution** (`Theme.kt:140`) | **100% open-source fonts** (`Plus Jakarta Sans` / `Inter` / `Noto Sans Thai` + system fallback). Zero Apple font binaries. | `web-ui`, `android-apk` |
| 6 | **Discord user-token scraping, Spotify `sp_dc` harvesting & QuickJS arbitrary plugin execution** | **Completely omitted.** No third-party account credential scraping, no embedded JS plugin runtime, no XOR-obfuscated `BuildConfig` secrets. | All |
| 7 | **SSRF risk on `/api/artwork?url=`** (New Web/Server attack surface) | Strict validator in `aether-core/src/security.rs`: (a) scheme MUST be `https`; (b) no embedded `username:password@` in URL; (c) host MUST match allowlist (`lh3.googleusercontent.com`, `*.googleusercontent.com`, `i.ytimg.com`, `*.ytimg.com`, `yt3.ggpht.com`, `*.ggpht.com`, `img.youtube.com`); (d) resolve DNS and reject loopback/private/link-local/ULA/multicast IPs; (e) HTTP redirects disabled (`reqwest::redirect::Policy::none()`) or re-validated; (f) response `Content-Type` MUST start with `image/`; (g) max 10 MiB body, 10s timeout. | `rust-core-server` |
| 8 | **Path traversal & malicious upload on `/api/local/*`** | Never construct paths from user-supplied filenames. Store files strictly as `<dataDir>/local/<uuid>.<ext>` where `<uuid>` is server-generated `Uuid::new_v4()` and `<ext>` is from allowlist `{mp3, flac, wav, ogg, m4a}`. Validate magic bytes (`ID3`/`0xFF 0xE0` mask, `fLaC`, `RIFF`+`WAVE`, `OggS`, `ftyp`), cap upload size at 150 MiB, and validate `:id` path params strictly as UUID (`Uuid::parse_str`). | `rust-core-server` |
| 9 | **Input injection on `:videoId` / `:browseId` / `country`** | Validate `videoId` with `^[A-Za-z0-9_-]{11}$`, `browseId` with `^[A-Za-z0-9_-]{2,128}$`, `country` with `^[A-Z]{2}$`. Reject invalid inputs with `400 BAD_REQUEST`. | `rust-core-server` |
| 10 | **Loopback / Android WebView isolation** | Android `libaether_android.so` binds strictly to `127.0.0.1:0` (unreachable from network). Desktop server defaults to `127.0.0.1:8787` (`--bind` opt-in). WebView disables `allowFileAccess`, `allowContentAccess`, `allowUniversalAccessFromFileURLs`; `AetherJsBridge` verifies current WebView URL origin before executing any bridge method. `network_security_config.xml` sets base `cleartextTrafficPermitted="false"` with explicit domain exception ONLY for `127.0.0.1` and `localhost`. | `rust-core-server`, `android-apk` |

---

## 10. Cross-Worker Integration Matrix

To guarantee zero integration friction across parallel Phase 2 workers:

| Producer → Consumer | Exact Shared Interface / Artifact | Verification Gate |
|---|---|---|
| `rust-dsp-wasm` → `web-ui` | `web/src/wasm/aether_wasm.js` + `.d.ts` + `_bg.wasm` built by `wasm-pack build crates/aether-wasm --target web --release --out-dir ../../web/src/wasm` matching §5.2 verbatim. | `cargo test -p aether-dsp` passes + `wasm-pack` emits all 11 exported functions/classes matching §5.2. |
| `rust-core-server` → `web-ui` | Exact REST routes & `camelCase` JSON shapes in §4.3; serves static `web/dist` with SPA fallback (`index.html` for non-`/api/*` GETs). | `cargo test -p aether-core -p aether-server` passes (SSRF, path-traversal, SQLite CRUD, LRC parser, playlist M3U8/JSON roundtrip) + live smoke test on `/api/health`, `/api/settings`, `/api/library/*`, `/api/artwork` SSRF rejection. |
| `rust-core-server` → `android-apk` | `crates/aether-android-ffi` cross-compiled to `android/app/src/main/jniLibs/arm64-v8a/libaether_android.so` exporting exact JNI symbols in §7.2 (`app.aethermusic.player.NativeBridge`). | `cargo build -p aether-android-ffi --target aarch64-linux-android --release` succeeds + `nm`/`llvm-nm` confirms `Java_app_aethermusic_player_NativeBridge_startServer`. |
| `web-ui` → `android-apk` | Compiled static bundle `web/dist/` copied into `android/app/src/main/assets/web/`; calls `window.AetherNative` (§7.3) only when defined and registers `window.__aetherMediaAction`. | `npm run build` succeeds with zero TypeScript errors + `web/dist/index.html` runs cleanly both on desktop `http://127.0.0.1:8787` and Android loopback WebView. |
| `android-apk` → `rust-core-server` & `web-ui` | Signed APK placed in configured `--apk-dir` (default `./dist/apk/Aether-v1.0.0-arm64-v8a.apk`) so `GET /api/apk/info` returns `available: true` with real SHA-256 and `/download` serves the real installable APK. | `gradle assembleRelease` (or debug-signed release APK) passes + `/api/apk/info` & `/api/apk/download` return exact matching SHA-256 and valid ZIP/APK magic bytes. |
