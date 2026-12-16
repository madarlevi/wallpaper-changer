# Builds dist\wallpaper-changer-v<version>-setup.exe from target\release\wallpaper-changer.exe.
# Usage: cargo build --release; pwsh installer/build.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

$version = (cargo metadata --no-deps --format-version 1 --manifest-path "$root/Cargo.toml" | ConvertFrom-Json).packages[0].version
if (-not (Test-Path "$root/target/release/wallpaper-changer.exe")) {
    throw 'target/release/wallpaper-changer.exe is missing, run `cargo build --release` first'
}

$iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
if (-not $iscc) { $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path $iscc)) {
    Write-Host 'Inno Setup not found, installing with Chocolatey...'
    choco install innosetup -y --no-progress | Out-Host
    $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
}

& $iscc /Qp "/DAppVersion=$version" "$PSScriptRoot/wallpaper-changer.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
Get-Item "$root/dist/wallpaper-changer-v$version-setup.exe"
