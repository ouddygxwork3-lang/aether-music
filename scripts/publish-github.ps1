<#
.SYNOPSIS
    One-click script to create a GitHub repository for Aether, push `main`, and trigger GitHub Actions CI.
.EXAMPLE
    .\scripts\publish-github.ps1 -RepoName aether-music -Visibility public
#>

param(
    [string]$RepoName = "aether-music",
    [ValidateSet("public", "private")]
    [string]$Visibility = "public"
)

$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot  = (Resolve-Path (Join-Path $ScriptDir "..")).Path
. (Join-Path $ScriptDir "env.ps1")

Push-Location $RepoRoot
try {
    & gh auth status 2>$null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "==> Signing in to GitHub CLI (browser prompt)..." -ForegroundColor Cyan
        & gh auth login --web --git-protocol https
        if ($LASTEXITCODE -ne 0) { throw "gh auth login failed" }
    }

    $existingOrigin = (& git remote 2>$null) -contains "origin"
    if (-not $existingOrigin) {
        Write-Host "==> Creating GitHub repo '$RepoName' ($Visibility) and pushing main..." -ForegroundColor Cyan
        & gh repo create $RepoName --$Visibility --source=. --remote=origin --push
        if ($LASTEXITCODE -ne 0) { throw "gh repo create failed" }
    } else {
        Write-Host "==> Pushing main to existing origin..." -ForegroundColor Cyan
        & git push -u origin main
        if ($LASTEXITCODE -ne 0) { throw "git push failed" }
    }

    Write-Host "==> Done! Opening GitHub Actions workflow status..." -ForegroundColor Green
    & gh repo view --web
} finally {
    Pop-Location
}
