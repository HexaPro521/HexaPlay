# Builds the server for each kind of Android processor into -Out. release.ps1 calls this. Needs cargo-ndk and the Android NDK.
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
$env:ANDROID_NDK_HOME = (Get-ChildItem "$sdk\ndk" -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
$env:CARGO_TARGET_DIR = "$(Split-Path $PSScriptRoot)\target\server"
if (Test-Path $Out) { Remove-Item $Out -Recurse -Force }
Push-Location $PSScriptRoot
try {
    cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -t x86 -P 26 -o $Out build --release --locked
    if ($LASTEXITCODE) { throw 'The server for Android could not be built' }
} finally { Pop-Location }
