<#
.SYNOPSIS
  Builds the Lantun installers (.exe and .msi). Run setup.ps1 once first.
  Usage: scripts\windows\build.ps1
#>
param([string]$Bundles)   # "nsis" or "msi"; empty builds everything the config asks for
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path (Join-Path $repo '.libmpv\mpv.lib'))) { throw 'libmpv is missing: run scripts\windows\setup.ps1 first' }

Set-Location (Join-Path $repo 'ui')
pnpm install --frozen-lockfile
if ($LASTEXITCODE -ne 0) { throw 'pnpm install failed' }

Set-Location $repo
# Spell this the same way every time: cargo rebuilds everything when RUSTFLAGS changes.
$env:RUSTFLAGS = "-L native=$repo\.libmpv"
# Link the Visual C++ runtime into the exe. Tauri CLI 2.12 stopped setting this by itself, and without
# it the app will not start on a Windows that lacks the VC++ Redistributable.
$env:STATIC_VCRUNTIME = 'true'
if ($Bundles) { cargo tauri build --bundles $Bundles } else { cargo tauri build }
if ($LASTEXITCODE -ne 0) { throw 'build failed' }
# Fails if the exe needs a DLL that a clean Windows does not have.
& (Join-Path $PSScriptRoot 'check-imports.ps1') -Exe (Join-Path $repo 'target\release\lantun.exe')

Get-ChildItem (Join-Path $repo 'target\release\bundle') -Recurse -Include *-setup.exe, *.msi |
    Sort-Object LastWriteTime -Descending | Select-Object -First 2 -ExpandProperty FullName
