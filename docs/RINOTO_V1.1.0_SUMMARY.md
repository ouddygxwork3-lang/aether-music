# Rinoto (`ริโนโตะ`) v1.1.0 — สรุปการรีแบรนด์ ออกแบบโลโก้ และเผยแพร่ Release

<p align="center">
  <img src="assets/rinoto-banner.png" alt="Rinoto — Liquid Glass Hi-Fi. Pure Resonance." width="100%" />
</p>

เอกสารนี้บันทึกสรุปทุกขั้นตอนที่ดำเนินการในการรีแบรนด์โปรเจกต์จาก **Aether** เป็น **`Rinoto` (ริโนโตะ)** พร้อมระบบสี **Celadon Aurora**, ชุดโลโก้ **4-Tier Hybrid**, การอัปเดตโค้ดทั้งระบบ, การทดสอบอัตโนมัติ และการปล่อย **GitHub Release `v1.1.0` (`versionCode 10100`)**

---

## 1. ภาพรวมการดำเนินงาน (Execution Summary)

| ขั้นตอน | สิ่งที่ดำเนินการ | ผลลัพธ์ / หลักฐาน |
| :--- | :--- | :--- |
| **1. ตั้งชื่อแบรนด์ใหม่** | คิดชื่อและตรวจความซ้ำในตลาด (App Store, Play Store, GitHub, แอปเพลง และเกมดัง) มากกว่า 35 ชื่อ คัดเหลือ Top 5 และเลือก **`Rinoto` (`ริโนโตะ`)** เป็นชื่อหลัก | ไม่ซ้ำกับแอปเพลง/เกมใด ๆ ออกเสียงง่ายทั้งไทย-อังกฤษ |
| **2. ออกแบบโทนสีใหม่** | ออกแบบระบบสี **`Celadon Aurora`** ฉีกจากโทนแดง-ม่วงเดิม โดยคำนวณค่า OKLCH และ WCAG Contrast ทั้ง Dark OLED และ Light Mode | `celadon` (`#0EE0C2` / `#007D6B`) + `#FFC857` บน `#061416` |
| **3. สร้างชุดโลโก้ 4-Tier Hybrid** | ออกแบบมาสคอตจิบิ **Rinoto-chan** คู่กับ **Liquid Glass Bell-Note Emblem**, แบนเนอร์ `1280×640` และเวกเตอร์ Android Monochrome พร้อมตรวจ Visual QA | ผ่านเกณฑ์ Safe Zone Android `61.1%` / PWA `80%` / `16px` |
| **4. รีแบรนด์โค้ดทั้ง Repo** | อัปเดต `web/`, `android/`, `crates/`, `README.md` และปรับคอนทราสต์ปุ่ม `--on-accent` ครบ 15 คอมโพเนนต์ โดยคงความเข้ากันได้ของอัปเกรดและ CI เดิมทั้งหมด | Commit [`cca2782`](https://github.com/ouddygxwork3-lang/aether-music/commit/cca2782d36b2055b39bb33d6533bd2efd625587a) (82 ไฟล์) |
| **5. อัปเวอร์ชันและปล่อย Release** | ปรับเวอร์ชันเป็น `1.1.0` (`versionCode 10100`) ใน `Cargo.toml` / `Cargo.lock` / `README.md`, ตรวจผ่าน CI ทั้งระบบ และรัน `release.yml` เผยแพร่ APK ที่เซ็นด้วย Permanent Keystore | Commit [`163f5fa`](https://github.com/ouddygxwork3-lang/aether-music/commit/163f5fa07fd4b8828ed8907275e3c17c405590c2) · Release [`v1.1.0`](https://github.com/ouddygxwork3-lang/aether-music/releases/tag/v1.1.0) |

---

## 2. แบรนด์ใหม่: `Rinoto` (`ริโนโตะ`)

- **ที่มาและความหมาย:** ผสานคำว่า **Rin (鈴)** *กระดิ่งแก้วใสกังวาน* + **Oto (音)** *เสียงบริสุทธิ์* + **Note** *โน้ตดนตรี*
- **สโลแกน:**
  - EN: *"Liquid Glass Hi-Fi. Pure Resonance."*
  - TH: *"เสียงใสระดับ Hi-Fi ดั่งแก้วกังวาน"*
- **ชื่อสำรองที่ผ่านการตรวจความซ้ำไว้ในรอบคัดเลือก:** `Solfia` (`ซอลเฟีย`), `Marim` (`มาริม`), `Olari` (`โอลาริ`), `Liriva` (`ลิริว่า`)

---

## 3. ระบบสี `Celadon Aurora` (OKLCH & WCAG Verified)

| บทบาทสี | ค่าสี Hex | การใช้งาน | คอนทราสต์ |
| :--- | :---: | :--- | :--- |
| **Abyssal Petrol** (OLED Anchor) | `#061416` | พื้นหลังไอคอน, Android Splash/Dark BG, ตัวอักษรบนปุ่ม Dark Accent (`--on-accent`) | `18.8:1` เทียบ `#FFFFFF` |
| **Luminous Aqua-Jade** (Primary Dark) | `#0EE0C2` | สีหลัก `--accent` ในโหมดมืด, WebGL2 Swirl, แสงแก้วกระดิ่ง | `12.1:1` เทียบ `#050508` · `11.7:1` เทียบ `#061416` |
| **Sunlit Champagne Gold** (Harmonic) | `#FFC857` | แสงสะท้อนทองแชมเปญ, โน้ตดนตรีเรืองแสง, ไฮไลต์ Replay & Swirl | `13.2:1` เทียบ `#050508` |
| **Opal Mist** (Glass Specular Rim) | `#ECFFFC` | ขอบแสงสะท้อน Liquid Glass และข้อความโทนอ่อน | `19.7:1` เทียบ `#050508` |
| **Refined Deep Jade** (Primary Light) | `#007D6B` | สีหลัก `--accent` ในโหมดสว่าง (จับคู่ `--on-accent: #FFFFFF`) | `5.07:1` WCAG AA บน `#FFFFFF` |

- **Default WebGL2 Swirl Palette:** `['#0B2C2D', '#0EE0C2', '#FFC857', '#061416']` (ซิงก์ตรงกันทั้งใน `web/src/lib/wasmDsp.ts` และ `crates/aether-dsp/src/palette.rs`)
- **WCAG Contrast Fix:** เปลี่ยนปุ่ม `bg-[var(--accent)] text-white` เป็น `text-[var(--on-accent)]` ครบทุกคอมโพเนนต์ (15 ไฟล์ฝั่งเว็บ) และปรับ `retryButton` ใน `activity_main.xml` เป็น `@color/aether_bg_dark` เพื่อให้ปุ่มสี `#0EE0C2` อ่านคมชัดระดับ WCAG AAA (`11.7:1`)

---

## 4. ระบบโลโก้ 4-Tier Hybrid (`Rinoto-chan` + `Liquid Glass Bell-Note`)

<p align="center">
  <img src="assets/rinoto-chibi-icon.png" alt="Rinoto-chan Chibi Mascot App Icon (512x512)" width="42%" />
  &nbsp;&nbsp;
  <img src="assets/rinoto-emblem-icon.png" alt="Rinoto Liquid Glass Bell-Note Emblem (512x512)" width="42%" />
</p>

| Tier | รูปแบบที่ใช้ | ตำแหน่งใช้งาน | ผลวัด QA Safe-Zone |
| :--- | :--- | :--- | :--- |
| **Tier 1: Hero Banner** | Rinoto-chan + `Plus Jakarta Sans` ExtraBold | `docs/assets/rinoto-banner.png` (`1280×640`), `README.md` | จัดวางฝั่งซ้าย 44% พื้นที่ข้อความขวาคมชัด |
| **Tier 2: App Icon & Launcher** | Rinoto-chan Chibi Mascot (`rinoto-icon-*`, `rinoto-sidebar-72`, Android Adaptive) | Sidebar (`36px`), Mobile Header (`32px`), Login/Download, PWA (`192`/`512`), Apple Touch (`180px`), Android `mipmap-mdpi`..`xxxhdpi` | Android FG **`58.1%`** (`<= 61.1%` Safe), Parallax `±6%` สูงสุด **`65.9%`** (`<= 66.7%` Viewport), PWA Maskable **`75.1%`** (`<= 80%`) |
| **Tier 3: Micro Favicon** | Liquid Glass Bell-Note Emblem (ซูม 84% + `UnsharpMask`) | `web/public/favicon.ico` (`16/32/48px`), `favicon-{16,32,48}.png` | อ่านเป็นกระดิ่งเขียวมรกต + โน้ตทองชัดเจนแม้ขนาด `16×16px` บน Dark/Mid/Light |
| **Tier 4: Material You Monochrome** | เวกเตอร์ Bell-Dome + โน้ต `♪` + ริบบิ้น (`evenOdd`) | `android/app/src/main/res/drawable/ic_launcher_monochrome.xml` | ทุกจุดอยู่ภายในรัศมี **`<= 30.74dp`** (`66dp` Safe Circle) |

![Rinoto Chibi Mascot vs. Liquid Glass Emblem 4-Row Visual QA Gate](assets/rinoto-qa-sheet.png)

---

## 5. รายการเปลี่ยนแปลงในโค้ดและขอบเขตความเข้ากันได้

### ไฟล์ที่ปรับปรุงและเพิ่มเติม
- **Web & PWA (`web/`):**
  - ลบไอคอน SVG เก่า (`aether-icon.svg`, `aether-maskable.svg`) และติดตั้งชุดไอคอนใหม่ 10 ไฟล์ (`web/public/favicon.ico`, `web/public/icons/{favicon-16,favicon-32,favicon-48,apple-touch-icon-180,rinoto-sidebar-72,rinoto-icon-192,rinoto-icon-512,rinoto-maskable-192,rinoto-maskable-512}.png`)
  - อัปเดต `web/index.html`, `web/public/manifest.webmanifest` (แยก `purpose: "any"` และ `"maskable"`), `web/public/sw.js` (`CACHE_NAME = 'rinoto-shell-v1'`)
  - อัปเดตธีมและตัวแปรสี: `styles/index.css`, `types/api.ts`, `store/SettingsContext.tsx`, `lib/wasmDsp.ts`, `components/SpectrumVisualizer.tsx`
  - อัปเดตข้อความสองภาษา (TH/EN), โลโก้ UI, การ์ดเนื้อเพลง, Replay Poster และการสำรองข้อมูล: `i18n/{en,th}.ts`, `components/{AppShell,DownloadHubContent,LyricCardModal,EqualizerPanel,LyricsPanel,NowPlayingOverlay,ShelfCarousel}.tsx`, `pages/{LoginPage,ReplayPage,SettingsPage,LibraryPage,HomePage,BrowsePage,SearchPage,PlaylistDetailPage,LocalMusicPage}.tsx`, `store/PlayerContext.tsx`, `bridge/android.ts`
  - อัปเดตชุดเทสต์ `LyricCardModal.test.tsx` และ `SettingsPage.test.tsx` (รวมเทสต์ยืนยันการกู้คืนไฟล์สำรองทั้ง `rinoto-backup-v1` และ `aether-backup-v1` เดิม)
- **Android (`android/`):**
  - ติดตั้งไอคอน PNG ครบ 20 ไฟล์ใน `mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/` (`ic_launcher`, `ic_launcher_round`, `ic_launcher_background`, `ic_launcher_foreground`)
  - อัปเดต `mipmap-anydpi-v26/ic_launcher{,_round}.xml`, `drawable/ic_launcher_monochrome.xml`, `layout/activity_main.xml`, `values/colors.xml`, `values/strings.xml`, `values-th/strings.xml`, `AetherJsBridge.kt`, `MainActivity.kt` และลบ XML ไอคอนชุดเก่า (`drawable/ic_launcher_{background,foreground}.xml`)
- **Rust Backend & DSP (`crates/`):**
  - `crates/aether-core/src/models.rs` — ตั้งค่าเริ่มต้น `accent: "celadon"` และรองรับ `"celadon"` ใน `apply_patch`
  - `crates/aether-dsp/src/palette.rs` — อัปเดต `default_palette()` เป็น Celadon Aurora
  - `crates/aether-core/src/{innertube/parser.rs,lyrics/mod.rs,db.rs}` — ปรับสี fallback `#0EE0C2`, User-Agent `Rinoto/`, และรองรับการนำเข้า M3U ทั้ง `rinoto://track/` และ `aether://track/`
  - `crates/aether-server/src/{main.rs,lib.rs}` — ปรับข้อความฝั่งเซิร์ฟเวอร์เป็น `Rinoto Music Server`
- **Versioning & Docs:**
  - `Cargo.toml` & `Cargo.lock` — ปรับเวอร์ชันจาก `1.0.2` → `1.1.0` (`versionCode 10100`)
  - `README.md` & `docs/assets/` — ติดตั้งแบนเนอร์ใหม่ อัปเดตเนื้อหาแบรนด์และ Changelog `v1.1.0`

### สิ่งที่จงใจคงไว้เพื่อความเข้ากันได้ (Compatibility Guardrails)
เพื่อไม่ให้กระทบการอัปเกรดแอปบนเครื่องผู้ใช้เดิม ฐานข้อมูล และระบบ CI/CD:
- **Android Package & Signing:** คง `applicationId` (`app.aethermusic.player`), JNI symbols (`Java_app_aethermusic_player_NativeBridge_*`), `libaether_android.so`, `window.AetherNative`, `ic_stat_aether.xml` และ Permanent Keystore (`android/signing-cert.sha256`) ทำให้ `v1.1.0` ติดตั้งทับ `v1.0.2` ได้ทันทีโดยข้อมูลไม่หาย
- **Rust & CI Contracts:** คงชื่อ crate (`aether-*`), ไบนารี `aether-server`, ตัวแปรสภาพแวดล้อม (`AETHER_*`), Secrets (`AETHER_KEYSTORE_*`), ชื่อไฟล์ฐานข้อมูล `aether.db`, `localStorage` key `aether.settings.v1`, `/api/health` (`"app": "aether"`), และชื่อไฟล์ APK (`Aether-v1.1.0-arm64-v8a.apk`)

---

## 6. ผลการตรวจสอบ CI และ Release `v1.1.0`

- **Web Unit Tests & Build:** `vitest` ผ่าน **36/36 tests** (9 ไฟล์), `tsc --noEmit` ผ่าน 0 error, `vite build` สำเร็จ
- **Rust Unit & Integration Tests:** `cargo test` ผ่าน **46/46 tests** (`aether-core` 16, `aether-dsp` 22, `aether-server` 8), `cargo build --release` สำเร็จ
- **Android Build & Tests:** `aapt2 compile` (SDK 35) และ `./gradlew testReleaseUnitTest` + `assembleRelease` ผ่านครบใน GitHub Actions
- **Live Browser Verification:** ตรวจสอบหน้า `/`, `/download`, `/settings`, `/manifest.webmanifest` และ `/favicon.ico` บนเซิร์ฟเวอร์จริง แสดงชื่อ **Rinoto**, โลโก้จิบิ, โทนสี **Celadon (`ศิลาดล`)** และปุ่มคอนทราสต์คมชัด ไม่มีข้อผิดพลาดในคอนโซล
- **GitHub Actions & Release Records:**
  - Rebrand CI Build: [Run #51524195803](https://github.com/ouddygxwork3-lang/aether-music/actions/runs/51524195803) (`success`, 5m28s)
  - Release `v1.1.0` CI Build: [Run #51525957648](https://github.com/ouddygxwork3-lang/aether-music/actions/runs/51525957648) (`success`, 5m38s)
  - Publish Release Workflow: [Run #51526945849](https://github.com/ouddygxwork3-lang/aether-music/actions/runs/51526945849) (`success`)
  - **Published GitHub Release:** [Rinoto v1.1.0 — Celadon Aurora Theme & Hybrid Logo Kit](https://github.com/ouddygxwork3-lang/aether-music/releases/tag/v1.1.0)
    - `Aether-v1.1.0-arm64-v8a.apk` (`12,070,722` bytes · SHA-256: `98074deda11f1006b7ddc5a905ab4cb29179354d52b7cace797a2d495a8dc106`)
    - `Aether-v1.1.0-arm64-v8a.apk.sha256`
