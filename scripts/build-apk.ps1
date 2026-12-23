<#
.SYNOPSIS
    One-shot release APK build pipeline for Aether Music Player (arm64-v8a).

.DESCRIPTION
    1. Sources scripts/env.ps1 for Rust, NDK, Node, JDK 17, Gradle, and Android SDK.
    2. Cross-compiles `aether-android-ffi` (`libaether_android.so`) for `aarch64-linux-android`.
    3. Stages `libaether_android.so` into `android/app/src/main/jniLibs/arm64-v8a/`.
    4. Builds `web/dist` (if missing or `-RebuildWeb` specified) and stages it into `android/app/src/main/assets/web/`.
    5. Generates a local release signing keystore (`android/keystore/aether-release.jks`, gitignored) if absent.
    6. Runs `android/gradlew.bat assembleRelease` with R8 minification & v2+v3 APK signing.
    7. Copies the signed APK to `dist/apk/Aether-v<version>-arm64-v8a.apk` and writes `.sha256`.
#>

param(
    [switch]$RebuildWeb,
    [switch]$SkipCargo,
    [switch]$Arm64Only
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot  = (Resolve-Path (Join-Path $ScriptDir "..")).Path

# Dot-source local toolchain environment
$EnvScript = Join-Path $ScriptDir "env.ps1"
if (Test-Path $EnvScript) {
    . $EnvScript
}

$AndroidDir  = Join-Path $RepoRoot "android"
$WebDir      = Join-Path $RepoRoot "web"
$WebDistDir  = Join-Path $WebDir "dist"
$DistApkDir  = Join-Path $RepoRoot "dist\apk"
$Version     = [regex]::Match((Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $Version) {
    throw "No workspace version found in Cargo.toml"
}
$ApkName     = if ($Arm64Only) { "Aether-v$Version-arm64-v8a.apk" } else { "Aether-v$Version-universal.apk" }
$TargetRoot  = if ($env:CARGO_TARGET_DIR -and $env:CARGO_TARGET_DIR.Trim().Length -gt 0) {
    $env:CARGO_TARGET_DIR.Trim()
} else {
    Join-Path $RepoRoot "target"
}

Write-Host "==> [Aether APK] Repo root: $RepoRoot" -ForegroundColor Cyan

# Step (a): Cross-compile Rust Android JNI cdylib
if (-not $SkipCargo) {
    Write-Host "==> [1/5] Building libaether_android.so (aarch64-linux-android, release)..." -ForegroundColor Cyan
    Push-Location $RepoRoot
    try {
        & cargo build --release -p aether-android-ffi --target aarch64-linux-android
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build (aarch64) failed with exit code $LASTEXITCODE"
        }
        if (-not $Arm64Only) {
            Write-Host "==> [1/5] Building libaether_android.so (x86_64-linux-android, release)..." -ForegroundColor Cyan
            & cargo build --release -p aether-android-ffi --target x86_64-linux-android
            if ($LASTEXITCODE -ne 0) {
                throw "cargo build (x86_64) failed with exit code $LASTEXITCODE"
            }
        }
    } finally {
        Pop-Location
    }
}

# Step (b): Stage libaether_android.so into jniLibs/
$JniBaseDir = Join-Path $AndroidDir "app\src\main\jniLibs"
if (Test-Path $JniBaseDir) {
    Remove-Item -Path $JniBaseDir -Recurse -Force
}

$SoSource = Join-Path $TargetRoot "aarch64-linux-android\release\libaether_android.so"
if (-not (Test-Path $SoSource)) {
    throw "Native library not found at: $SoSource"
}
$JniDestDir = Join-Path $JniBaseDir "arm64-v8a"
New-Item -ItemType Directory -Force -Path $JniDestDir | Out-Null
$SoDest = Join-Path $JniDestDir "libaether_android.so"
Copy-Item -Path $SoSource -Destination $SoDest -Force
$soSizeMb = [Math]::Round((Get-Item $SoDest).Length / 1MB, 2)
Write-Host "==> [2/5] Staged arm64-v8a/libaether_android.so ($soSizeMb MiB) -> $SoDest" -ForegroundColor Green

if (-not $Arm64Only) {
    $SoSourceX64 = Join-Path $TargetRoot "x86_64-linux-android\release\libaether_android.so"
    if (-not (Test-Path $SoSourceX64)) {
        throw "Native library not found at: $SoSourceX64"
    }
    $JniDestDirX64 = Join-Path $JniBaseDir "x86_64"
    New-Item -ItemType Directory -Force -Path $JniDestDirX64 | Out-Null
    $SoDestX64 = Join-Path $JniDestDirX64 "libaether_android.so"
    Copy-Item -Path $SoSourceX64 -Destination $SoDestX64 -Force
    $soX64SizeMb = [Math]::Round((Get-Item $SoDestX64).Length / 1MB, 2)
    Write-Host "==> [2/5] Staged x86_64/libaether_android.so ($soX64SizeMb MiB) -> $SoDestX64" -ForegroundColor Green
}

# Step (c): Build web/dist if missing, then stage into assets/web/
$WebIndex = Join-Path $WebDistDir "index.html"
if ($RebuildWeb -or (-not (Test-Path $WebIndex))) {
    Write-Host "==> [3/5] Building web UI bundle in $WebDir..." -ForegroundColor Cyan
    Push-Location $WebDir
    try {
        if (-not (Test-Path (Join-Path $WebDir "node_modules"))) {
            & npm ci
            if ($LASTEXITCODE -ne 0) {
                throw "npm ci failed with exit code $LASTEXITCODE"
            }
        }
        & npm run build
        if ($LASTEXITCODE -ne 0) {
            throw "npm run build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $WebIndex)) {
    throw "Web bundle index.html missing after build at: $WebIndex"
}

$AssetsWebDir = Join-Path $AndroidDir "app\src\main\assets\web"
if (Test-Path $AssetsWebDir) {
    Remove-Item -Path $AssetsWebDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $AssetsWebDir | Out-Null
Copy-Item -Path (Join-Path $WebDistDir "*") -Destination $AssetsWebDir -Recurse -Force
$webCount = (Get-ChildItem -Path $AssetsWebDir -Recurse -File).Count
Write-Host "==> [3/5] Staged $webCount web asset files -> $AssetsWebDir" -ForegroundColor Green

# Step (d): Ensure release signing keystore exists and assembleRelease via Gradle wrapper
$KeystoreDir = Join-Path $AndroidDir "keystore"
$KeystorePath = if ($env:AETHER_KEYSTORE_PATH -and $env:AETHER_KEYSTORE_PATH.Trim().Length -gt 0) {
    $env:AETHER_KEYSTORE_PATH.Trim()
} else {
    Join-Path $KeystoreDir "aether-release.jks"
}
$KeystorePassword = if ($env:AETHER_KEYSTORE_PASSWORD -and $env:AETHER_KEYSTORE_PASSWORD.Trim().Length -gt 0) {
    $env:AETHER_KEYSTORE_PASSWORD
} else {
    "aether-dev-release-keystore"
}
$KeyAlias = if ($env:AETHER_KEY_ALIAS -and $env:AETHER_KEY_ALIAS.Trim().Length -gt 0) {
    $env:AETHER_KEY_ALIAS
} else {
    "aether-release"
}
$KeyPassword = if ($env:AETHER_KEY_PASSWORD -and $env:AETHER_KEY_PASSWORD.Trim().Length -gt 0) {
    $env:AETHER_KEY_PASSWORD
} else {
    $KeystorePassword
}

if (-not (Test-Path $KeystorePath)) {
    Write-Host "==> [4/5] Generating local release signing keystore at $KeystorePath..." -ForegroundColor Cyan
    $ksParent = Split-Path -Parent $KeystorePath
    if ($ksParent) {
        New-Item -ItemType Directory -Force -Path $ksParent | Out-Null
    }
    $KeytoolExe = if ($env:JAVA_HOME) {
        Join-Path $env:JAVA_HOME "bin\keytool.exe"
    } else {
        "keytool"
    }
    & $KeytoolExe -genkeypair `
        -keystore $KeystorePath `
        -storetype PKCS12 `
        -storepass $KeystorePassword `
        -alias $KeyAlias `
        -keypass $KeyPassword `
        -keyalg RSA `
        -keysize 2048 `
        -validity 10000 `
        -dname "CN=Aether Music Player, OU=Android, O=Aether, C=US" `
        -noprompt
    if ($LASTEXITCODE -ne 0) {
        throw "keytool failed to generate release keystore (exit code $LASTEXITCODE)"
    }
}

$env:AETHER_KEYSTORE_PATH     = $KeystorePath
$env:AETHER_KEYSTORE_PASSWORD = $KeystorePassword
$env:AETHER_KEY_ALIAS         = $KeyAlias
$env:AETHER_KEY_PASSWORD      = $KeyPassword

$GradlewBat = Join-Path $AndroidDir "gradlew.bat"
if (-not (Test-Path $GradlewBat)) {
    Write-Host "==> Generating Gradle 8.11.1 wrapper..." -ForegroundColor Cyan
    Push-Location $AndroidDir
    try {
        & gradle wrapper --gradle-version 8.11.1
        if ($LASTEXITCODE -ne 0) {
            throw "gradle wrapper generation failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

Write-Host "==> [4/5] Running Gradle assembleRelease (R8 minify + v2/v3 signing)..." -ForegroundColor Cyan
Push-Location $AndroidDir
try {
    & $GradlewBat assembleRelease --no-daemon
    if ($LASTEXITCODE -ne 0) {
        throw "gradlew assembleRelease failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

$BuiltApk = Join-Path $AndroidDir "app\build\outputs\apk\release\app-release.apk"
if (-not (Test-Path $BuiltApk)) {
    throw "Signed release APK not found at expected path: $BuiltApk"
}

# Step (e): Copy to dist/apk/ and generate SHA-256 checksum
New-Item -ItemType Directory -Force -Path $DistApkDir | Out-Null
$FinalApk = Join-Path $DistApkDir $ApkName
$ShaFile  = "$FinalApk.sha256"

Copy-Item -Path $BuiltApk -Destination $FinalApk -Force
$HashHex = (Get-FileHash -Path $FinalApk -Algorithm SHA256).Hash.ToLowerInvariant()
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($ShaFile, "$HashHex  $ApkName`n", $Utf8NoBom)

$FinalSize = (Get-Item $FinalApk).Length
$FinalSizeMb = [Math]::Round($FinalSize / 1MB, 2)

Write-Host "==> [5/5] Release APK published:" -ForegroundColor Green
Write-Host "    APK:    $FinalApk ($FinalSize bytes / $FinalSizeMb MiB)"
Write-Host "    SHA256: $HashHex"
Write-Host "    Digest: $ShaFile"
