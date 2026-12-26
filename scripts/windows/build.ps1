<#
.SYNOPSIS
  Builds the Lantun installers (.exe and .msi). Run setup.ps1 once first.
  Usage: scripts\windows\build.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path (Join-Path $repo '.libmpv\mpv.lib'))) { throw 'libmpv is missing: run scripts\windows\setup.ps1 first' }

Set-Location (Join-Path $repo 'ui')
pnpm install --frozen-lockfile
if ($LASTEXITCODE -ne 0) { throw 'pnpm install failed' }

Set-Location $repo
# Spell this the same way every time: cargo rebuilds everything when RUSTFLAGS changes.
$env:RUSTFLAGS = "-L native=$repo\.libmpv"
cargo tauri build
if ($LASTEXITCODE -ne 0) { throw 'build failed' }

Get-ChildItem (Join-Path $repo 'target\release\bundle') -Recurse -Include *-setup.exe, *.msi |
    Sort-Object LastWriteTime -Descending | Select-Object -First 2 -ExpandProperty FullName
