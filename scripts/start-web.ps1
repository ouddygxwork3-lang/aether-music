# Aether Music Player — One-Click Windows Web & LAN Launcher (PowerShell 5.1+)
# Usage: .\scripts\start-web.ps1 [-Port 8765] [-HostAddr 0.0.0.0] [-Password <pw>] [-OpenBrowser]

param(
    [int]$Port = 8765,
    [string]$HostAddr = "0.0.0.0",
    [string]$DataDir = "",
    [string]$Password = "",
    [switch]$OpenBrowser
)

$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ServerExe   = Join-Path $ProjectRoot "target\release\aether-server.exe"
$WebDistDir  = Join-Path $ProjectRoot "web\dist"
$WebIndex    = Join-Path $WebDistDir "index.html"
$ApkDir      = Join-Path $ProjectRoot "dist\apk"
$EnvScript   = Join-Path $PSScriptRoot "env.ps1"

if ([string]::IsNullOrWhiteSpace($DataDir)) {
    $DataDir = Join-Path $ProjectRoot "data"
}

if ($Password) {
    $env:AETHER_PASSWORD = $Password
}
# Builds made before the login feature ignore the password and would start an open server.
$NeedsLogin  = -not [string]::IsNullOrWhiteSpace($env:AETHER_PASSWORD)
$BuildServer = -not (Test-Path $ServerExe)
if ($NeedsLogin -and -not $BuildServer) {
    $BuildServer = -not ((& $ServerExe --help) -match "AETHER_PASSWORD")
}
$BuildWeb = -not (Test-Path $WebIndex)
if ($NeedsLogin -and -not $BuildWeb) {
    $BuildWeb = -not (Select-String -Path (Join-Path $WebDistDir "assets\*.js") -Pattern "/api/auth/login" -SimpleMatch -Quiet)
}

if ($BuildServer) {
    Write-Host "[Aether] Release server is missing or too old: $ServerExe" -ForegroundColor Yellow
    if (Test-Path $EnvScript) {
        . $EnvScript
    }
    Write-Host "[Aether] Building aether-server (--release)..." -ForegroundColor Cyan
    Push-Location $ProjectRoot
    try {
        cargo build --release -p aether-server
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release -p aether-server failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

if ($BuildWeb) {
    Write-Host "[Aether] Compiled Web UI is missing or too old: $WebDistDir" -ForegroundColor Yellow
    if (Test-Path $EnvScript) {
        . $EnvScript
    }
    Write-Host "[Aether] Building web/dist (npm run build)..." -ForegroundColor Cyan
    Push-Location (Join-Path $ProjectRoot "web")
    try {
        if (-not (Test-Path "node_modules")) {
            npm install
            if ($LASTEXITCODE -ne 0) { throw "npm install failed with exit code $LASTEXITCODE" }
        }
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "npm run build failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $DataDir)) {
    New-Item -ItemType Directory -Path $DataDir -Force | Out-Null
}

# Detect primary LAN IPv4 address for phone QR scanning (no external packets sent)
$LanIp = $null
try {
    $sock = New-Object System.Net.Sockets.UdpClient
    $sock.Connect("1.1.1.1", 80)
    $localIp = ([System.Net.IPEndPoint]$sock.Client.LocalEndPoint).Address.ToString()
    $sock.Close()
    if ($localIp -and $localIp -ne "127.0.0.1" -and $localIp -ne "0.0.0.0") {
        $LanIp = $localIp
    }
} catch {
    $LanIp = $null
}

$env:AETHER_HOST     = $HostAddr
$env:AETHER_PORT     = "$Port"
$env:AETHER_WEB_DIR  = $WebDistDir
$env:AETHER_DATA_DIR = $DataDir
$env:AETHER_APK_DIR  = $ApkDir
if (-not $env:RUST_LOG) {
    $env:RUST_LOG = "aether_server=info,aether_core=info"
}

$LocalUrl = "http://127.0.0.1:$Port"
Write-Host ""
Write-Host "============================================================" -ForegroundColor DarkGray
Write-Host "  Aether Music Player (Rust + WASM + Liquid Glass Web UI)" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor DarkGray
Write-Host "  Local Web UI   : $LocalUrl/" -ForegroundColor Green
if ($LanIp -and $HostAddr -eq "0.0.0.0") {
    Write-Host "  LAN Web UI     : http://${LanIp}:$Port/" -ForegroundColor Green
    Write-Host "  Android APK Hub: http://${LanIp}:$Port/download  (QR Code)" -ForegroundColor Magenta
} else {
    Write-Host "  Android APK Hub: $LocalUrl/download" -ForegroundColor Magenta
}
Write-Host "  Data Directory : $DataDir" -ForegroundColor Gray
Write-Host "  APK Directory  : $ApkDir" -ForegroundColor Gray
Write-Host "  Press Ctrl+C to stop." -ForegroundColor DarkGray
Write-Host "============================================================" -ForegroundColor DarkGray
Write-Host ""

if ($OpenBrowser) {
    Start-Process "$LocalUrl/"
}

& $ServerExe
exit $LASTEXITCODE
