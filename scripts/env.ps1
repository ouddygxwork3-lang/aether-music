# Aether local development toolchain environment setup (Windows PowerShell 5.1+)
# Usage: . C:\Users\tonoa\.gemini\antigravity\scratch\aether\scripts\env.ps1

$DevToolsRoot = "C:\Users\tonoa\dev-tools"
$AndroidSdk   = "C:\Users\tonoa\AppData\Local\Android\Sdk"
$NdkVersion   = "27.3.13750724"
$NdkRoot      = "$AndroidSdk\ndk\$NdkVersion"
$NdkLlvmBin   = "$NdkRoot\toolchains\llvm\prebuilt\windows-x86_64\bin"

# Core toolchain environment variables
$env:CARGO_HOME       = "C:\Users\tonoa\.cargo"
$env:RUSTUP_HOME      = "C:\Users\tonoa\.rustup"
$env:JAVA_HOME        = "$DevToolsRoot\jdk17"
$env:GRADLE_HOME      = "$DevToolsRoot\gradle"
$env:ANDROID_HOME     = $AndroidSdk
$env:ANDROID_SDK_ROOT = $AndroidSdk
$env:ANDROID_NDK_HOME = $NdkRoot
$env:ANDROID_NDK_ROOT = $NdkRoot
$env:ANDROID_AVD_HOME = Join-Path $env:USERPROFILE ".android\avd"

# Rust Android (aarch64-linux-android & x86_64-linux-android, API 24+) cross-compilation toolchain
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$NdkLlvmBin\aarch64-linux-android24-clang.cmd"
$env:CC_aarch64_linux_android                  = "$NdkLlvmBin\aarch64-linux-android24-clang.cmd"
$env:CXX_aarch64_linux_android                 = "$NdkLlvmBin\aarch64-linux-android24-clang++.cmd"
$env:AR_aarch64_linux_android                  = "$NdkLlvmBin\llvm-ar.exe"
$env:RANLIB_aarch64_linux_android              = "$NdkLlvmBin\llvm-ranlib.exe"

$env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER  = "$NdkLlvmBin\x86_64-linux-android24-clang.cmd"
$env:CC_x86_64_linux_android                   = "$NdkLlvmBin\x86_64-linux-android24-clang.cmd"
$env:CXX_x86_64_linux_android                  = "$NdkLlvmBin\x86_64-linux-android24-clang++.cmd"
$env:AR_x86_64_linux_android                   = "$NdkLlvmBin\llvm-ar.exe"
$env:RANLIB_x86_64_linux_android               = "$NdkLlvmBin\llvm-ranlib.exe"

# Core bin directories to prepend to PATH (deduplicated)
$CoreBins = @(
    "$env:CARGO_HOME\bin",
    "$DevToolsRoot\bin",
    "$DevToolsRoot\git\cmd",
    "$DevToolsRoot\gh\bin",
    "$DevToolsRoot\mingw64\bin",
    "$DevToolsRoot\node",
    "$env:JAVA_HOME\bin",
    "$env:GRADLE_HOME\bin",
    "$AndroidSdk\cmdline-tools\latest\bin",
    "$AndroidSdk\platform-tools",
    "$AndroidSdk\emulator",
    "$AndroidSdk\build-tools\35.0.0"
)

function Merge-PathEntries {
    param(
        [string[]]$PrependEntries,
        [string]$ExistingPath
    )
    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    $result = New-Object 'System.Collections.Generic.List[string]'
    foreach ($entry in $PrependEntries) {
        $trimmed = $entry.Trim().TrimEnd('\')
        if ($trimmed -and $seen.Add($trimmed)) {
            $result.Add($trimmed)
        }
    }
    if ($ExistingPath) {
        foreach ($entry in ($ExistingPath -split ';')) {
            $trimmed = $entry.Trim().TrimEnd('\')
            if ($trimmed -and $seen.Add($trimmed)) {
                $result.Add($trimmed)
            }
        }
    }
    return ($result -join ';')
}

$env:PATH = Merge-PathEntries -PrependEntries $CoreBins -ExistingPath $env:PATH

# Persist core bins and toolchain roots to Windows User environment (idempotent)
$currentUserPath = [Environment]::GetEnvironmentVariable("PATH", "User")
$desiredUserPath = Merge-PathEntries -PrependEntries $CoreBins -ExistingPath $currentUserPath
if ($desiredUserPath -ne $currentUserPath) {
    [Environment]::SetEnvironmentVariable("PATH", $desiredUserPath, "User")
}

$userVars = @{
    "CARGO_HOME"       = $env:CARGO_HOME
    "RUSTUP_HOME"      = $env:RUSTUP_HOME
    "JAVA_HOME"        = $env:JAVA_HOME
    "GRADLE_HOME"      = $env:GRADLE_HOME
    "ANDROID_HOME"     = $env:ANDROID_HOME
    "ANDROID_SDK_ROOT" = $env:ANDROID_SDK_ROOT
    "ANDROID_NDK_HOME" = $env:ANDROID_NDK_HOME
    "ANDROID_NDK_ROOT" = $env:ANDROID_NDK_ROOT
    "ANDROID_AVD_HOME" = $env:ANDROID_AVD_HOME
}
foreach ($kv in $userVars.GetEnumerator()) {
    $existingVal = [Environment]::GetEnvironmentVariable($kv.Key, "User")
    if ($existingVal -ne $kv.Value) {
        [Environment]::SetEnvironmentVariable($kv.Key, $kv.Value, "User")
    }
}
