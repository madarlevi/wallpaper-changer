# Silently installs, checks and uninstalls the setup built by build.ps1. Used by CI.
param([string]$Setup)
$ErrorActionPreference = 'Stop'
$dir = "$env:LOCALAPPDATA\Programs\WallpaperChanger"
$exe = "$dir\wallpaper-changer.exe"

$p = Start-Process $Setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "setup exit code $($p.ExitCode)" }
if (-not (Test-Path $exe)) { throw "not installed: $exe" }
$shortcut = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Filter '*.lnk' |
    Where-Object Name -like 'H*ttérkép váltó*'
if (-not $shortcut) { throw 'start menu shortcut missing' }
Write-Host "installed: $exe, shortcuts: $($shortcut.Name -join ', ')"

# The uninstaller re-launches itself from %TEMP%, so wait for the files to disappear.
Start-Process "$dir\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
for ($i = 0; $i -lt 30 -and (Test-Path $exe); $i++) { Start-Sleep 1 }
if (Test-Path $exe) { throw 'uninstall did not remove the exe' }
Write-Host 'uninstalled'
