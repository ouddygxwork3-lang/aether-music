# Aether Hardening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** แก้บั๊กเพลงค้างหลังกดข้าม และปิดช่องโหว่ 6 จุดที่พบตอนตรวจ repo (คีย์เซ็น APK, API ที่ใครก็เรียกได้, เอกสารไม่ตรงโค้ด, ไม่มี LICENSE, ไม่มีเทสต์ฝั่งเว็บ/Android, เลขเวอร์ชันกระจาย)

**Architecture:** แต่ละ task แก้ปัญหาเดียวและ merge แยกกันได้ ฝั่งเซิร์ฟเวอร์เพิ่ม middleware 2 ตัวครอบ `/api/*` (กัน cross-site และตรวจ session) โดยไม่แตะ handler เดิม ฝั่ง release ใช้ fingerprint ที่ commit ไว้เป็นด่านก่อนเผยแพร่ เลขเวอร์ชันอ่านจาก `Cargo.toml` ที่เดียว

**Tech Stack:** Rust (Axum 0.8, Tokio), React 19 + Vite 6 + Vitest 3, Kotlin/Gradle, GitHub Actions

**Spec:** ไม่มีไฟล์ spec แยก ใช้ตาราง "ปัญหาที่แก้" ด้านล่างเป็น spec

## ปัญหาที่แก้

| # | ปัญหา | หลักฐาน | Task |
|---|---|---|---|
| 0 | กดข้ามเพลงระหว่างหา stream แล้วเพลงนั้นเล่นไม่ได้อีกจนกว่าจะรีสตาร์ต | `resolver.rs` ลบ key ใน `inflight` เฉพาะเมื่อ resolve จบ ถ้า client ตัดการเชื่อมต่อ key จะค้าง ทดลองแล้ว: ครั้งที่สองรอ 40 วินาทีไม่จบ เทียบกับเพลงอื่นที่จบใน 5 วินาที | 1 |
| 1 | CI สร้างคีย์เซ็น APK ใหม่ทุกครั้ง ผู้ใช้อัปเดตทับไม่ได้ | v1.0.0 เซ็นด้วย `dcb0e85d…` (คีย์บนเครื่องผู้พัฒนา) v1.0.1 เซ็นด้วย `56a59a65…` (คีย์ชั่วคราวของ CI ที่หายไปแล้ว) | 2 |
| 2 | API ไม่มีรหัสผ่าน และ CORS เปิดให้ทุกเว็บอ่าน/เขียน | `CorsLayer … allow_origin(Any)` ใน `lib.rs` | 5, 6, 7 |
| 3 | README บอกว่า EQ/limiter ที่ใช้เล่นเป็น WASM แต่ของจริงเป็น Web Audio | `engine.ts` ใช้ `createBiquadFilter`; ไม่มีใครเรียก `WasmEqualizer` | 9 |
| 4 | ไม่มีไฟล์ LICENSE | `Cargo.toml` ระบุ MIT | 9 |
| 5 | เว็บและ Android ไม่มีเทสต์ | ไม่มีไฟล์เทสต์ใน `web/`, `android/` | 3, 8 |
| 6 | เลข `1.0.1` / `versionCode 2` เขียนตายตัวกว่า 20 จุด | `grep -rn "1\.0\.1"` | 4 |

## การตัดสินใจที่ขอให้ยืนยัน

1. **รหัสผ่านเป็นทางเลือก** ถ้าไม่ตั้ง `AETHER_PASSWORD` ใช้งานได้เหมือนเดิม แต่ log เตือนเมื่อ bind ออกนอกเครื่อง (ไม่บังคับ เพื่อไม่ให้ `start-web.ps1` และ Docker ของคนที่ใช้อยู่พัง)
2. **ข้อ 3 แก้เอกสารให้ตรงโค้ด ไม่ต่อ WASM EQ เข้ากับเสียง** เพราะการต่อ `AudioWorklet` เป็นฟีเจอร์ใหม่ที่เสี่ยงทำให้เสียงบน Android หลุดอีก ถ้าต้องการควรแยกแผน
3. **ใช้คีย์ของ v1.0.0 เป็นคีย์ถาวร** ผู้ใช้ v1.0.0 จะอัปเดตทับได้ ส่วนผู้ใช้ v1.0.1 ต้องถอนแล้วลงใหม่หนึ่งครั้ง (เลี่ยงไม่ได้ เพราะคีย์ของ v1.0.1 ไม่เหลือแล้ว)
4. **LICENSE ใช้ชื่อ** `Copyright (c) 2026 Aether Music contributors`

## สิ่งที่เจ้าของ repo ต้องทำเอง (ก่อนออก v1.0.2)

ทำบนเครื่อง Windows ที่ build v1.0.0 ไฟล์คีย์อยู่ที่ `android\keystore\aether-release.jks`

1. ตรวจว่าเป็นคีย์เดิม ต้องเห็น SHA256 ขึ้นต้น `DC:B0:E8:5D:A5:09:60:35`
   ```powershell
   keytool -list -v -keystore android\keystore\aether-release.jks -storepass aether-dev-release-keystore
   ```
2. ตั้ง secret **ทั้งสองตัว** เพราะรหัสสำรองใน CI (`aether-ci-release-keystore`) ไม่ตรงกับรหัสของไฟล์นี้
   ```powershell
   gh secret set AETHER_KEYSTORE_BASE64 --body ([Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\android\keystore\aether-release.jks")))
   ```
   ```powershell
   gh secret set AETHER_KEYSTORE_PASSWORD --body "aether-dev-release-keystore"
   ```
   (ถ้าเคยตั้ง `AETHER_KEYSTORE_PASSWORD` หรือ `AETHER_KEY_ALIAS` เองตอน build v1.0.0 ให้ใช้ค่านั้นแทน)
3. สำรองไฟล์ `.jks` ไว้นอกเครื่อง ถ้าหายจะอัปเดตแอปเดิมไม่ได้อีก

ถ้าไฟล์คีย์หายแล้ว: สร้างใหม่ แล้วแก้ค่าใน `android/signing-cert.sha256` (Task 2) ให้ตรง ผู้ใช้ทุกคนจะต้องลงใหม่หนึ่งครั้ง

## Global Constraints

- ห้าม commit keystore, รหัสผ่าน หรือ token ใด ๆ
- fingerprint ที่ปักไว้: `dcb0e85da50960356bfd66271b67c8fc17fabae423cb152d30d325f869c0df09`
- `versionCode = major*10000 + minor*100 + patch` (1.0.1 → 10001; มากกว่า 2 ที่ปล่อยไปแล้ว จึงอัปเดตทับได้)
- Android ยังคงมี permission 5 ตัวเดิม, minSdk 26, JDK 17
- ข้อความใน UI ต้องมีทั้ง `web/src/i18n/th.ts` และ `en.ts`
- error ของ API ใช้ envelope เดิม `{ "error": { "code", "message", "retryable" } }`
- เทสต์ใหม่ต้องไม่ต่อเน็ตจริง คำสั่งเทสต์ Rust มาตรฐาน: `cargo test -p aether-dsp -p aether-core -p aether-server -- --skip live_innertube`
- ห้ามแก้ `versionName` ในแผนนี้ การขึ้น v1.0.2 เป็นขั้นตอน release แยก

## Review Focus

1. `AETHER_PASSWORD=""` (ตัวแปรว่างใน docker-compose) ต้องหมายถึง "ไม่ตั้งรหัส" ไม่ใช่รหัสผ่านว่าง → Task 6
2. รหัสผ่านภาษาไทยต้องเข้าสู่ระบบได้ → Task 6
3. เปิดผ่าน `http://192.168.x.x` เบราว์เซอร์ไม่ส่ง `Sec-Fetch-Site` การกดไลก์/อัปโหลดต้องยังทำงาน → Task 5
4. เซิร์ฟเวอร์ตั้งรหัสไว้ คนที่สแกน QR ไป `/download` ต้องโหลด APK ได้โดยไม่ถูกเด้งไปหน้า login → Task 6, 7
5. PR จาก fork ไม่มี secret: build ต้องผ่าน แต่ APK นั้นต้องเผยแพร่ไม่ได้ → Task 2

---

### Task 1: ข้ามเพลงแล้วเพลงต้องไม่ค้าง

**Files:**
- Create: `crates/aether-core/src/stream/keyed_lock.rs`
- Modify: `crates/aether-core/src/stream/mod.rs` (เพิ่ม `mod keyed_lock;`), `crates/aether-core/src/stream/resolver.rs`

**Interfaces:**
- Produces: `pub(crate) struct KeyedLocks<K>` มี `fn new() -> Self` และ `async fn lock(&self, key: K) -> tokio::sync::OwnedMutexGuard<()>` (`K: Eq + Hash`)

- [ ] **Step 1: เขียนเทสต์ใน `keyed_lock.rs`** (`SOON = 200ms`, `timeout = tokio::time::timeout`)

```rust
#[tokio::test]
async fn dropped_holder_releases_the_key() {
    let locks = KeyedLocks::new();
    let _ = timeout(Duration::from_millis(1), async {
        let _guard = locks.lock("a").await;
        std::future::pending::<()>().await;
    }).await;
    assert!(timeout(SOON, locks.lock("a")).await.is_ok());
}

#[tokio::test]
async fn same_key_waits_but_other_keys_do_not() {
    let locks = KeyedLocks::new();
    let _a = locks.lock("a").await;
    assert!(timeout(SOON, locks.lock("a")).await.is_err());
    assert!(timeout(SOON, locks.lock("b")).await.is_ok());
}

#[tokio::test]
async fn idle_keys_are_pruned() {
    let locks = KeyedLocks::new();
    for i in 0..100 { drop(locks.lock(i).await); }
    assert_eq!(locks.locks.lock().unwrap().len(), 1);
}
```

และใน `mod tests` ของ `resolver.rs`:

```rust
#[tokio::test]
async fn cancelled_resolve_releases_the_track() {
    let r = StreamResolver::new(InnerTubeClient::new().unwrap()).unwrap();
    let key = ("dQw4w9WgXcQ".to_string(), StreamQuality::Auto);
    let first = tokio::time::timeout(Duration::from_millis(1), r.resolve(&key.0, key.1)).await;
    assert!(first.is_err(), "resolve must still be running when cancelled");
    assert!(tokio::time::timeout(Duration::from_millis(200), r.inflight.lock(key)).await.is_ok());
}
```

- [ ] **Step 2: รันให้เห็นว่าไม่ผ่าน** — `cargo test -p aether-core stream` → compile error (`KeyedLocks` ยังไม่มี)

- [ ] **Step 3: เขียน `KeyedLocks`** เก็บ `locks: std::sync::Mutex<HashMap<K, Arc<tokio::sync::Mutex<()>>>>`; ใน `lock()` ให้ `retain` เฉพาะตัวที่ `Arc::strong_count > 1` แล้ว `entry(key).or_default().clone()` ปล่อย std lock ก่อน `lock_owned().await`

- [ ] **Step 4: เปลี่ยน `StreamResolver`** ให้ `inflight: KeyedLocks<(String, StreamQuality)>` ใน `resolve()` ถือ `let _flight = self.inflight.lock(key.clone()).await;` ก่อนเช็ก cache แล้วลบ `loop`, `Notify` และโค้ดปลุก waiter ทั้งหมด (คนที่รอจะได้ผลจาก positive cache เมื่อถึงคิว)

- [ ] **Step 5: รันให้ผ่าน** — `cargo test -p aether-core stream` → `7 passed`

- [ ] **Step 6: Commit** — `fix(stream): release single-flight slot when a client disconnects mid-resolve`

---

### Task 2: เผยแพร่ได้เฉพาะ APK ที่เซ็นด้วยคีย์ถาวร

**Files:**
- Create: `android/signing-cert.sha256`, `scripts/verify-apk-cert.sh` (executable)
- Modify: `.github/workflows/build.yml` (step "Prepare Android release signing keystore", "Verify APK signature…", "Upload Android release APK artifact"), `.github/workflows/release.yml`

**Interfaces:**
- Produces: `scripts/verify-apk-cert.sh <apk>` → exit 0 ตรง, 1 ไม่ตรง/เซ็นไม่ถูกต้อง, 2 หา `apksigner` ไม่เจอ

- [ ] **Step 1: เตรียม APK จริงสำหรับทดสอบ** — `apt-get install -y apksigner` แล้วดาวน์โหลด `Aether-v1.0.0-arm64-v8a.apk` และ `Aether-v1.0.1-arm64-v8a.apk` จาก GitHub Releases ไปไว้นอก repo

- [ ] **Step 2: สร้าง `android/signing-cert.sha256`** มีบรรทัดเดียวคือ fingerprint จาก Global Constraints

- [ ] **Step 3: เขียนสคริปต์**

```bash
#!/usr/bin/env bash
# Usage: verify-apk-cert.sh <apk>. Fails unless the APK is signed by the pinned release certificate.
set -euo pipefail
apk="${1:?usage: verify-apk-cert.sh <apk>}"
expected="$(tr -d '[:space:]' < "$(dirname "$0")/../android/signing-cert.sha256")"
apksigner="$(command -v apksigner || ls "${ANDROID_HOME:-/nonexistent}"/build-tools/*/apksigner 2>/dev/null | sort -V | tail -n1 || true)"
[ -n "$apksigner" ] || { echo "apksigner not found (PATH or ANDROID_HOME/build-tools)" >&2; exit 2; }
actual="$("$apksigner" verify --print-certs "$apk" 2>/dev/null | sed -n 's/.*certificate SHA-256 digest: //p' || true)"
if [ "$actual" != "$expected" ]; then
  echo "APK signing certificate mismatch: expected $expected, got ${actual:-none}" >&2
  exit 1
fi
echo "APK signing certificate OK: $actual"
```

- [ ] **Step 4: ทดสอบสามกรณี** — v1.0.0 → `OK`, exit 0; v1.0.1 → `mismatch … got 56a59a65…`, exit 1; ไฟล์ขยะ → `got none`, exit 1

- [ ] **Step 5: แก้ `build.yml`** ใน step keystore เขียน `APK_ARTIFACT` ลง `$GITHUB_ENV`: มี `AETHER_KEYSTORE_BASE64` → `aether-android-arm64-v8a-apk`; ไม่มี → `aether-android-arm64-v8a-apk-testkey` พร้อม `echo "::warning::AETHER_KEYSTORE_BASE64 is not set; this APK is signed with a throwaway key and cannot be released."` ใช้ `name: ${{ env.APK_ARTIFACT }}` ตอนอัปโหลด และใน step verify เรียก `scripts/verify-apk-cert.sh "${APK_OUT}"` เฉพาะเมื่อ `APK_ARTIFACT` ไม่ลงท้าย `-testkey`

- [ ] **Step 6: แก้ `release.yml`** เพิ่ม `actions/checkout@v4` เป็น step แรก และเรียก `scripts/verify-apk-cert.sh release-assets/*.apk` ต่อจาก `sha256sum -c` ก่อนคำสั่ง `gh release` (ใช้ `ANDROID_HOME` ที่มีบน runner อยู่แล้ว)

- [ ] **Step 7: ตรวจ YAML** — `python3 -c "import yaml,glob; [yaml.safe_load(open(f)) for f in glob.glob('.github/workflows/*.yml')]"` → ไม่มี error

- [ ] **Step 8: Commit** — `ci(android): refuse to release APKs not signed by the pinned certificate`

---

### Task 3: เทสต์ audio engine ฝั่งเว็บ

**Files:**
- Create: `web/src/test/fakeAudio.ts`, `web/src/audio/engine.test.ts`
- Modify: `web/package.json` (script `"test": "vitest run"`; devDeps `vitest@^3`, `jsdom@^26`), `web/package-lock.json`, `web/vite.config.ts` (`defineConfig` จาก `vitest/config`, `test: { environment: 'jsdom' }`), `.github/workflows/build.yml` (`npm test` หลัง `npm run typecheck`)

**Interfaces:**
- Produces: คำสั่ง `npm test` ใน `web/` ที่ Task 4 และ 7 ใช้ต่อ

- [ ] **Step 1: ติดตั้งและตั้งค่า Vitest** ตามรายการด้านบน

- [ ] **Step 2: เขียน `fakeAudio.ts`** export สามคลาส
  - `FakeNode`: มี `FakeParam` (method เป็น `vi.fn()`) ชื่อ `gain, frequency, Q, pan, threshold, knee, ratio, attack, release` และ `connect/disconnect/start/stop` เป็น `vi.fn()`
  - `FakeAudioContext`: `state = 'running'`, ตัวสร้าง node ทุกตัวที่ `ensureAudioGraph` เรียก, เก็บ `static gains`, `static oscillators`
  - `FakeAudio extends EventTarget`: `static instances`; `play()` ตั้ง `paused = false` แล้วส่ง event `play` และ `playing`; `pause()` ส่ง event `pause` เฉพาะเมื่อกำลังเล่น; `removeAttribute('src')` ล้าง `src`

- [ ] **Step 3: เขียนเทสต์** `beforeEach`: `vi.useFakeTimers()`, `vi.resetModules()`, ล้าง static, `vi.stubGlobal` ให้ `Audio`, `AudioContext` และ `requestAnimationFrame` (เป็น `vi.fn()` ที่ไม่ยิง callback เหมือน WebView เบื้องหลัง) แล้ว `await import('./engine')` ใหม่ helper: `deck(src)` หา `FakeAudio` ตาม `src`; `nearEnd(d)` ตั้ง `duration = 200, currentTime = 197` แล้วส่ง `timeupdate`

```ts
test('switching tracks never reports a user pause', async () => {
  const states: boolean[] = [];
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onPlayStateChange: (p) => states.push(p) });
  await engine.loadAndPlay('/b');
  expect(states).toEqual([true]);
  expect(engine.isPlaying()).toBe(true);
});

test('keepalive oscillator survives a track switch and stops on user pause', async () => {
  await engine.loadAndPlay('/a');
  await engine.loadAndPlay('/b');
  expect(FakeAudioContext.oscillators).toHaveLength(1);
  expect(FakeAudioContext.oscillators[0].stop).not.toHaveBeenCalled();
  engine.pause();
  expect(FakeAudioContext.oscillators[0].stop).toHaveBeenCalledTimes(1);
});

test('crossfade completes without requestAnimationFrame', async () => {
  const commit = vi.fn();
  engine.setCrossfadeSeconds(6);
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onCrossfadeRequest: () => ({ url: '/b', commit }) });
  const a = deck('/a');
  nearEnd(a);
  await vi.advanceTimersByTimeAsync(0);
  expect(commit).toHaveBeenCalledTimes(1);
  expect(engine.isCrossfading()).toBe(true);
  expect(FakeAudioContext.gains.filter((g) => g.gain.setValueCurveAtTime.mock.calls.length === 1)).toHaveLength(2);
  await vi.advanceTimersByTimeAsync(6120);
  expect(engine.isCrossfading()).toBe(false);
  expect(a.src).toBe('');
  expect(deck('/b').paused).toBe(false);
  expect(raf).not.toHaveBeenCalled();
});

test('failed crossfade keeps the current track playing', async () => {
  const commit = vi.fn();
  engine.setCrossfadeSeconds(6);
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onCrossfadeRequest: () => ({ url: '/b', commit }) });
  const a = deck('/a');
  FakeAudio.instances.find((d) => d !== a)!.play = async () => { throw new Error('403'); };
  nearEnd(a);
  await vi.advanceTimersByTimeAsync(0);
  expect(commit).not.toHaveBeenCalled();
  expect(engine.isPlaying()).toBe(true);
  expect(engine.isCrossfading()).toBe(false);
});

test('reports a stall after 12s without progress', async () => {
  const onStall = vi.fn();
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onStall });
  deck('/a').dispatchEvent(new Event('waiting'));
  await vi.advanceTimersByTimeAsync(11_999);
  expect(onStall).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(onStall).toHaveBeenCalledTimes(1);
});
```

- [ ] **Step 4: รัน** — `npm test` → `5 passed`; `npm run typecheck` → ไม่มี error

- [ ] **Step 5: พิสูจน์ว่าเทสต์จับบั๊กได้** แก้ listener `pause` ใน `engine.ts` ชั่วคราวให้เหลือ `if (el.ended) return;` → สองเทสต์แรกต้องไม่ผ่าน แล้วคืนโค้ดเดิม (`git diff web/src/audio/engine.ts` ต้องว่าง)

- [ ] **Step 6: Commit** — `test(web): cover background track transitions in the audio engine`

---

### Task 4: เลขเวอร์ชันจาก `Cargo.toml` ที่เดียว

**Files:**
- Create: `web/src/lib/version.ts`, `web/src/lib/version.test.ts`
- Modify: `web/vite.config.ts`, `web/package.json` + lock (`"version": "0.0.0"`), `web/src/bridge/android.ts`, `web/src/components/{AppShell,DownloadHubContent}.tsx`, `web/src/pages/SettingsPage.tsx`, `crates/aether-server/src/routes/system.rs`, `crates/aether-server/tests/integration_tests.rs`, `crates/aether-core/src/lyrics/mod.rs`, `android/app/build.gradle.kts`, `Dockerfile`, `.github/workflows/{build,release}.yml`, `scripts/build-apk.ps1`

**Interfaces:**
- Produces: TS `APP_VERSION: string`, `versionCodeOf(version: string): number`; Rust `fn version_code_of(version: &str) -> Option<u32>` ใน `system.rs`

- [ ] **Step 1: เขียนเทสต์**

```ts
test('app version comes from Cargo.toml', () => {
  const cargo = readFileSync(resolve(process.cwd(), '../Cargo.toml'), 'utf8');
  expect(cargo).toContain(`version = "${APP_VERSION}"`);
});
test('version code', () => {
  expect(versionCodeOf('1.0.1')).toBe(10001);
  expect(versionCodeOf('2.13.4')).toBe(21304);
});
```

```rust
// system.rs
assert_eq!(version_code_of("1.0.1"), Some(10001));
assert_eq!(version_code_of("2.13.4"), Some(21304));
assert_eq!(version_code_of("1.0"), None);
// integration_tests.rs ต่อจาก assert ของ version เดิม
assert_eq!(apk_info["versionCode"], 10001);
```

- [ ] **Step 2: รันให้เห็นว่าไม่ผ่าน** — `npm test` และ `cargo test -p aether-server -- --skip live_innertube`

- [ ] **Step 3: เว็บ** `vite.config.ts` อ่าน `../Cargo.toml` ด้วย `/^version\s*=\s*"(\d+\.\d+\.\d+)"/m` (หาไม่เจอให้ `throw`) แล้ว `define: { __APP_VERSION__: JSON.stringify(version) }`; `version.ts` ประกาศ global นี้และ export ตาม Interfaces; แทน `'1.0.1'` และ `versionCode` 2 ทุกจุดในไฟล์เว็บข้างต้น ชื่อไฟล์สำรองเป็น `` `Aether-v${APP_VERSION}-arm64-v8a.apk` ``

- [ ] **Step 4: Rust** ใน `system.rs` ใช้ `concat!("Aether-v", env!("CARGO_PKG_VERSION"), "-arm64-v8a")` แทนชื่อไฟล์ตายตัว; `version_code` คำนวณจาก `version` ของไฟล์ ถ้าได้ `None` ใช้ค่าจาก `CARGO_PKG_VERSION`; User-Agent ใน `lyrics/mod.rs` เป็น `concat!("AetherMusic/", env!("CARGO_PKG_VERSION"), " (https://github.com/ouddygxwork3-lang/aether-music)")`

- [ ] **Step 5: Android และเครื่องมือ build**
  - `build.gradle.kts`: อ่าน `rootProject.file("../Cargo.toml")` ด้วย regex `(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"` (หาไม่เจอให้ `error(...)`) แล้วตั้ง `versionName`, `versionCode` ตามสูตร
  - `Dockerfile`: ใน stage `web-builder` เพิ่ม `COPY Cargo.toml /src/Cargo.toml` ก่อน `npm run build`
  - `build.yml`: step แรกหลัง checkout เขียน `APK_NAME=Aether-v$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)-arm64-v8a.apk` ลง `$GITHUB_ENV` แล้วใช้แทนชื่อตายตัวทุกจุด
  - `release.yml`: ก่อนเผยแพร่ `test -f "release-assets/Aether-${TAG}-arm64-v8a.apk"` ไม่เจอให้ขึ้น error ว่า tag ไม่ตรงกับ APK
  - `build-apk.ps1`: `$Version = [regex]::Match((Get-Content "$RepoRoot\Cargo.toml" -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value`

- [ ] **Step 6: ตรวจว่าไม่เหลือเลขตายตัว** — `git grep -nE "1\.0\.1" -- ':!Cargo.lock' ':!*package-lock.json' ':!README.md' ':!docs' ':!*test*'` → เหลือเฉพาะ `Cargo.toml` และตัวอย่างใน `description` ของ `release.yml`

- [ ] **Step 7: รันให้ผ่าน** — `npm test && npm run typecheck && npm run build`, เทสต์ Rust มาตรฐาน, และ `docker build --target web-builder .` ถ้าเครือข่ายอนุญาต (ถ้าไม่ได้ให้รายงานว่าข้าม)

- [ ] **Step 8: Commit** — `build: derive every version string from Cargo.toml`

---

### Task 5: กันเว็บอื่นเรียก API

**Files:**
- Create: `crates/aether-server/src/guard.rs`, `crates/aether-server/tests/guard_tests.rs`, `crates/aether-server/tests/common/mod.rs`
- Modify: `crates/aether-server/src/lib.rs` (ลบ `CorsLayer`), `crates/aether-core/src/error.rs`, `crates/aether-server/src/routes/{local,media}.rs` (ลบ header `ACCESS_CONTROL_ALLOW_ORIGIN`), `Cargo.toml` (ลบ feature `cors` ของ `tower-http`)

**Interfaces:**
- Produces: `AppError::Forbidden(String)` → 403 `"FORBIDDEN"`; `pub async fn reject_cross_site(req: Request, next: Next) -> Response`; helper เทสต์ `common::spawn() -> TestServer { base: String, .. }` (async) ซึ่งสร้าง web dir ที่มี `index.html` ข้อความ `Aether SPA` และลบ temp dir ตอน drop

- [ ] **Step 1: เขียนเทสต์** ยิง `PUT {base}/api/settings` body `{"theme":"light"}`

```rust
#[tokio::test]
async fn cross_site_writes_are_rejected() {
    let s = spawn().await;
    let same = s.base.clone();
    for (header, value, expected) in [
        ("sec-fetch-site", "cross-site", 403),
        ("sec-fetch-site", "same-site", 403),
        ("sec-fetch-site", "same-origin", 200),
        ("sec-fetch-site", "none", 200),
        ("origin", "http://evil.example", 403),
        ("origin", "null", 403),
        ("origin", same.as_str(), 200),   // http://<LAN IP>: เบราว์เซอร์ส่งแค่ Origin
        ("x-no-browser", "1", 200),       // curl และแอป native
    ] {
        assert_eq!(put_settings(&s, header, value).await.status(), expected, "{header}: {value}");
    }
}

#[tokio::test]
async fn api_sends_no_cors_headers() {
    let s = spawn().await;
    let r = client().get(format!("{}/api/library/likes", s.base))
        .header("origin", "http://evil.example").send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers().get("access-control-allow-origin").is_none());
}
```

- [ ] **Step 2: รันให้เห็นว่าไม่ผ่าน** — `cargo test -p aether-server --test guard_tests` → ได้ 200 แทน 403 และยังมี CORS header

- [ ] **Step 3: เขียน `reject_cross_site`** ลำดับเดียวกับ `http.CrossOriginProtection` ของ Go:
  1. `GET`/`HEAD`/`OPTIONS` → ผ่าน
  2. มี `Sec-Fetch-Site`: `same-origin` หรือ `none` → ผ่าน; ค่าอื่น → 403
  3. ไม่มี `Origin` → ผ่าน
  4. `host[:port]` ของ `Origin` เท่ากับ header `Host` → ผ่าน; ไม่เท่า → 403

- [ ] **Step 4: ต่อเข้า router** แทน `.layer(cors)` ด้วย `.layer(middleware::from_fn(guard::reject_cross_site))` แล้วลบ header CORS ในสอง route

- [ ] **Step 5: รันให้ผ่าน** — เทสต์ Rust มาตรฐานผ่านทั้งหมด และ `git grep -nE "CorsLayer|ACCESS_CONTROL|\"cors\"" -- crates Cargo.toml` ไม่เจออะไร

- [ ] **Step 6: Commit** — `fix(server): block cross-site access to the API`

---

### Task 6: รหัสผ่านสำหรับเซิร์ฟเวอร์ที่เปิดบน LAN

**Files:**
- Create: `crates/aether-server/src/auth.rs`, `crates/aether-server/tests/auth_tests.rs`
- Modify: `crates/aether-server/src/{lib,main}.rs`, `crates/aether-server/Cargo.toml` (ย้าย `uuid` ไป `[dependencies]`), `crates/aether-core/src/error.rs`, `crates/aether-android-ffi/src/lib.rs` (`password: None`), `crates/aether-server/src/routes/local.rs` (artwork: `Cache-Control: private, max-age=86400`), `crates/aether-server/tests/integration_tests.rs`, `scripts/start-web.ps1`
- เพิ่ม `common::spawn_with(password: Option<&str>) -> TestServer` แล้วให้ `spawn()` เรียก `spawn_with(None)`

**Interfaces:**
- Consumes: `common::spawn`, `guard::reject_cross_site` จาก Task 5
- Produces: `ServerConfig.password: Option<String>`; `AppState.auth: Arc<Auth>`; `POST /api/auth/login` body `{"password": string}` → 200 `{"ok":true}` + cookie, ผิด → 401 `UNAUTHORIZED`; `AppError::Unauthorized(String)` → 401

- [ ] **Step 1: เขียนเทสต์** (`login(&s, pw)` คืน response; `cookie_of(&r)` คืนส่วน `name=value` ของ `Set-Cookie`)

```rust
#[tokio::test]
async fn blank_password_means_no_password() {
    for pw in [None, Some(""), Some("   ")] {
        assert_eq!(get(&spawn_with(pw).await, "/api/library/likes", None).await.status(), 200);
    }
}

#[tokio::test]
async fn password_protects_everything_but_the_public_endpoints() {
    let s = spawn_with(Some("รหัสลับ-42")).await;
    for path in ["/api/library/likes", "/api/settings", "/api/local/tracks",
                 "/api/stream/dQw4w9WgXcQ", "/api/artwork?url=x", "/api/nope"] {
        assert_eq!(get(&s, path, None).await.status(), 401, "{path}");
    }
    for path in ["/", "/download", "/login", "/api/health", "/api/apk/info"] {
        assert_eq!(get(&s, path, None).await.status(), 200, "{path}");
    }
    assert_eq!(get(&s, "/api/apk/download", None).await.status(), 404); // ไม่มี APK แต่ไม่ใช่ 401
}

#[tokio::test]
async fn login_issues_a_working_session() {
    let s = spawn_with(Some("รหัสลับ-42")).await;
    assert_eq!(login(&s, "wrong").await.status(), 401);
    let r = login(&s, "รหัสลับ-42").await;
    assert_eq!(r.status(), 200);
    let raw = r.headers()["set-cookie"].to_str().unwrap().to_string();
    for attr in ["HttpOnly", "SameSite=Strict", "Path=/", "Max-Age=2592000"] {
        assert!(raw.contains(attr), "{raw}");
    }
    let cookie = cookie_of(&r);
    assert_eq!(get(&s, "/api/library/likes", Some(&format!("a=1; {cookie}; b=2"))).await.status(), 200);
    assert_eq!(get(&s, "/api/library/likes", Some("aether_session=forged")).await.status(), 401);
}
```

- [ ] **Step 2: รันให้เห็นว่าไม่ผ่าน** — `cargo test -p aether-server --test auth_tests`

- [ ] **Step 3: เขียน `auth.rs`**
  - `pub struct Auth { password_sha256: Option<[u8; 32]>, sessions: std::sync::RwLock<HashSet<String>>, login_gate: tokio::sync::Mutex<()> }`, `Auth::new(password: Option<&str>)` ถือว่าค่าที่ `trim()` แล้วว่างคือ `None` (รหัสจริงไม่ถูก trim)
  - `login`: ถือ `login_gate` ตลอดการตรวจ เทียบ SHA-256 ทั้งสองฝั่ง ถ้าผิด `sleep(500ms)` ก่อนตอบ (จำกัดการเดารหัสไว้ราว 2 ครั้ง/วินาที) ถ้าถูกออก `Uuid::new_v4()` เก็บใน `sessions` cookie ชื่อ `aether_session` ไม่ใส่ `Secure` เพราะ LAN เป็น HTTP
  - `require_session`: ผ่านเมื่อไม่ได้ตั้งรหัส, path เป็น `/api/health`, `/api/apk/info`, `/api/apk/download`, `/api/auth/login`, หรือ cookie อยู่ใน `sessions`
  - session อยู่ใน memory: รีสตาร์ตเซิร์ฟเวอร์แล้วต้อง login ใหม่ (ตั้งใจ)

- [ ] **Step 4: ต่อเข้าระบบ** ให้ `reject_cross_site` ทำงานก่อน `require_session`; `main.rs` เพิ่ม `#[arg(long, env = "AETHER_PASSWORD", hide_env_values = true)] password: Option<String>` และเมื่อ bind ไม่ใช่ loopback โดยไม่มีรหัส ให้ `tracing::warn!("Listening on {addr} without a password: anyone who can reach this port can change your library. Set AETHER_PASSWORD to require a login.")`; `start-web.ps1` เพิ่ม `[string]$Password = ""` ส่งเป็น `$env:AETHER_PASSWORD` เฉพาะเมื่อไม่ว่าง

- [ ] **Step 5: รันให้ผ่าน** — เทสต์ Rust มาตรฐาน และ `cargo check -p aether-android-ffi`; รัน `cargo run -p aether-server -- --bind 0.0.0.0` ต้องเห็นคำเตือน และ `AETHER_PASSWORD=x cargo run -p aether-server -- --help` ต้องไม่แสดง `x`

- [ ] **Step 6: Commit** — `feat(server): optional password for LAN deployments`

---

### Task 7: หน้า login และรูปปกบนหน้าจอล็อก

**Files:**
- Create: `web/src/pages/LoginPage.tsx`, `web/src/api/client.test.ts`
- Modify: `web/src/api/client.ts`, `web/src/App.tsx`, `web/src/i18n/{en,th}.ts`, `android/app/src/main/java/app/aethermusic/player/PlaybackService.kt`

**Interfaces:**
- Consumes: `POST /api/auth/login` จาก Task 6
- Produces: `api.login(password: string): Promise<{ ok: true }>`, `needsLogin(status: number, pathname: string): boolean`

- [ ] **Step 1: เขียนเทสต์**

```ts
test('401 sends the user to the login page except where login is not needed', () => {
  expect(needsLogin(401, '/')).toBe(true);
  expect(needsLogin(401, '/library')).toBe(true);
  expect(needsLogin(401, '/login')).toBe(false);
  expect(needsLogin(401, '/download')).toBe(false);
  expect(needsLogin(403, '/')).toBe(false);
});
test('login posts the password as JSON', async () => {
  const fetchMock = vi.fn(async () => new Response('{"ok":true}', { status: 200 }));
  vi.stubGlobal('fetch', fetchMock);
  await api.login('รหัสลับ');
  const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
  expect(url).toBe('/api/auth/login');
  expect(init.method).toBe('POST');
  expect(init.body).toBe('{"password":"รหัสลับ"}');
});
```

- [ ] **Step 2: รันให้เห็นว่าไม่ผ่าน** — `npm test`

- [ ] **Step 3: แก้ `client.ts`** เพิ่มสองฟังก์ชันข้างต้น และใน `request()` ถ้า `needsLogin(res.status, window.location.pathname)` ให้ `window.location.assign('/login')` ก่อน `throw` ตามเดิม

- [ ] **Step 4: หน้า login** ใน `App.tsx` ให้ `/login` อยู่นอก `LibraryProvider`/`PlayerProvider`/`AppShell` (ห่อแค่ `SettingsProvider`) route อื่นอยู่ใต้ `path="*"` เหมือนเดิม `LoginPage` เป็น form ช่อง `type="password" autoComplete="current-password"` สำเร็จแล้ว `window.location.assign('/')`; status 401 แสดง `login.wrong` กรณีอื่นแสดง `login.failed`

| key | th | en |
|---|---|---|
| `login.title` | เข้าสู่ระบบ Aether | Sign in to Aether |
| `login.password` | รหัสผ่านของเซิร์ฟเวอร์ | Server password |
| `login.submit` | เข้าสู่ระบบ | Sign in |
| `login.wrong` | รหัสผ่านไม่ถูกต้อง | Incorrect password |
| `login.failed` | เชื่อมต่อเซิร์ฟเวอร์ไม่ได้ ลองอีกครั้ง | Could not reach the server. Try again. |

- [ ] **Step 5: Android** ใน `downloadArtworkBitmap` ถ้า `ServerPrefs.extractOrigin(rawUrl) == PlaybackBridge.activeRemoteOrigin` (และไม่เป็น null) ให้ใส่ header `Cookie` จาก `CookieManager.getInstance().getCookie(rawUrl)` เมื่อมีค่า ห้ามส่งไป origin อื่น

- [ ] **Step 6: ทดสอบของจริงด้วย Playwright** build เว็บแล้วรันเซิร์ฟเวอร์ด้วย `AETHER_PASSWORD=ทดสอบ` ตรวจ: เปิด `/` → ไป `/login`; รหัสผิด → เห็น "รหัสผ่านไม่ถูกต้อง"; รหัสถูก → กลับ `/` และสร้างเพลย์ลิสต์ได้; เปิด `/download` ด้วย context ใหม่ → ไม่ถูกเด้ง; รันซ้ำแบบไม่ตั้งรหัส → ไม่เจอหน้า login เลย

- [ ] **Step 7: รันให้ผ่าน** — `npm test && npm run typecheck && npm run build`

- [ ] **Step 8: Commit** — `feat(web): login page for password-protected servers`

---

### Task 8: เทสต์ฝั่ง Android

เครื่อง cloud ที่ใช้ทำแผนนี้ไม่มี Android SDK จึงยืนยันผลได้จาก CI เท่านั้น

**Files:**
- Create: `android/app/src/test/java/app/aethermusic/player/{PlaybackBridgeTest,ServerPrefsTest}.kt`
- Modify: `android/app/build.gradle.kts` (`testImplementation("junit:junit:4.13.2")`, `testImplementation("org.robolectric:robolectric:4.14.1")`), `.github/workflows/build.yml` (`./gradlew testReleaseUnitTest --no-daemon` ก่อน `assembleRelease`)

- [ ] **Step 1: `PlaybackBridgeTest`** (JUnit ล้วน คืนค่า `PlaybackBridge` ใน `@Before`)

```kotlin
@Test fun webViewStaysAwakeWhilePlayingTransitioningOrInGracePeriod() {
    assertFalse(PlaybackBridge.shouldKeepWebViewAwake())
    PlaybackBridge.latestPlaybackState = PlaybackSnapshot(isPlaying = true)
    assertTrue(PlaybackBridge.shouldKeepWebViewAwake())
    PlaybackBridge.latestPlaybackState = PlaybackSnapshot(isTransitioning = true)
    assertTrue(PlaybackBridge.shouldKeepWebViewAwake())
    PlaybackBridge.latestPlaybackState = PlaybackSnapshot()
    PlaybackBridge.isInPauseGracePeriod = true
    assertTrue(PlaybackBridge.shouldKeepWebViewAwake())
}
```

- [ ] **Step 2: `ServerPrefsTest`** (`@RunWith(RobolectricTestRunner::class)`, `@Config(sdk = [34])` เพราะ SDK 35 ต้องใช้ Java 21)

```kotlin
@Test fun normalizesRemoteUrls() {
    assertEquals("https://music.example.com", ServerPrefs.normalizeAndValidateUrl(" HTTPS://Music.Example.com:443/ "))
    assertEquals("http://192.168.1.5:8765", ServerPrefs.normalizeAndValidateUrl("http://192.168.1.5:8765/"))
}
@Test fun rejectsUnsafeRemoteUrls() {
    for (bad in listOf("", "ftp://x", "javascript:alert(1)", "https://user:pw@host", "https://a b", "https://")) {
        assertNull(bad, ServerPrefs.normalizeAndValidateUrl(bad))
    }
}
@Test fun originIncludesTheEffectivePort() {
    assertEquals("https://music.example.com:443", ServerPrefs.extractOrigin("https://music.example.com/a?b"))
    assertEquals("http://127.0.0.1:4000", ServerPrefs.extractOrigin("http://127.0.0.1:4000/"))
    assertNotEquals(ServerPrefs.extractOrigin("https://a.com"), ServerPrefs.extractOrigin("https://a.com.evil.com"))
}
```

- [ ] **Step 3: ตรวจใน CI** `build.yml` ทำงานกับ PR เข้า `main` และ `workflow_dispatch` เท่านั้น เปิด PR ได้ต่อเมื่อเจ้าของ repo อนุญาต ดู log ว่า `testReleaseUnitTest` รัน 4 เทสต์และผ่าน และ `versionCode='10001'` ในผล `aapt2 dump badging` (ยืนยัน Task 4)

- [ ] **Step 4: Commit** — `test(android): cover keep-awake rules and remote URL validation`

---

### Task 9: LICENSE และเอกสารให้ตรงกับโค้ด

**Files:**
- Create: `LICENSE` (ข้อความ MIT มาตรฐาน, `Copyright (c) 2026 Aether Music contributors`)
- Modify: `README.md`, `docs/ARCHITECTURE_SPEC.md`

- [ ] **Step 1: README ตาราง Architecture แถว DSP** ระบุว่าใช้ตอนเล่นจริง: WASM ทำเส้นกราฟ EQ, auto-preamp, spectrum และสีจากปก ส่วน EQ 10 แบนด์, balance และ limiter ที่ประมวลผลเสียงเป็น node ของ Web Audio (`BiquadFilterNode`, `StereoPannerNode`, `DynamicsCompressorNode`) ใช้ความถี่และ preamp ชุดเดียวกับ `aether-dsp`; `WasmEqualizer`/`WasmTransitionFilter` มีเทสต์แต่ยังไม่ต่อกับเสียง

- [ ] **Step 2: `ARCHITECTURE_SPEC.md`** แก้บรรทัด "Primary playback runs …" (§5.2) และคำอธิบาย `audio/` ในผังไฟล์ให้ตรงกับข้อเท็จจริงเดียวกัน แล้วเพิ่ม `POST /api/auth/login` กับ 401/403 ในตาราง endpoint

- [ ] **Step 3: README เพิ่มสามหัวข้อ**
  - **Password & LAN**: `AETHER_PASSWORD`, `start-web.ps1 -Password`, `docker run -e AETHER_PASSWORD=…`; HTTP บน LAN ไม่เข้ารหัส ถ้าเปิดออกอินเทอร์เน็ตต้องอยู่หลัง HTTPS reverse proxy ที่ส่ง `Host` เดิม (`proxy_set_header Host $http_host;`)
  - **Releasing**: ขึ้นเวอร์ชันที่ `Cargo.toml` ที่เดียว, secret ที่ต้องมี, ผู้ใช้ v1.0.1 ต้อง Export Backup → ถอน → ลงใหม่ → Restore หนึ่งครั้ง
  - **License**: MIT ลิงก์ไป `LICENSE`

- [ ] **Step 4: ตรวจ** — ลิงก์ใน README ที่ชี้ไฟล์ใน repo มีอยู่จริง และ `git grep -n "audiophile equalizer" README.md` ไม่เจอ

- [ ] **Step 5: Commit** — `docs: add MIT license and describe the real audio path`

---

## นอกขอบเขต

- ต่อ WASM EQ เข้า `AudioWorklet` (การตัดสินใจข้อ 2)
- แอปอื่นบนโทรศัพท์เครื่องเดียวกันยังเรียกเซิร์ฟเวอร์ `127.0.0.1` ที่ฝังในแอปได้
- `scripts/env.ps1` ผูกกับ path ของเครื่องผู้พัฒนา คนอื่น build ด้วยสคริปต์นี้ไม่ได้
