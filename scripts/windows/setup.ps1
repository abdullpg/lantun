<#
.SYNOPSIS
  Prepares a Windows machine to build Lantun: checks the tools, fetches libmpv and stages the
  Visual C++ runtime. Safe to run again.
.DESCRIPTION
  Does the same as the libmpv and vcruntime steps of .github\workflows\lantun-release.yml.
  It installs nothing system-wide; a missing tool is reported with the command that installs it.
  Usage: scripts\windows\setup.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$mpvDir = Join-Path $repo '.libmpv'
# Keep the two lines below in step with .github\workflows\windows-release.yml.
$mpvUrl = 'https://github.com/SimoHypers/limusic/releases/download/deps/libmpv-2-x86_64-20260610-git-304426c.7z'
$mpvSha = 'af708edcdf6ed12ac7b2bb31b4cbeba0bf7d4eef345a715ef5de782c0ddd6671'

$missing = @()
foreach ($tool in @(
        @{ Name = 'cargo'; Get = 'https://rustup.rs' },
        @{ Name = 'node'; Get = 'winget install OpenJS.NodeJS.LTS' },
        @{ Name = 'pnpm'; Get = 'npm install -g pnpm@10' })) {
    if (-not (Get-Command $tool.Name -ErrorAction SilentlyContinue)) { $missing += "$($tool.Name)  ->  $($tool.Get)" }
}
if ((Get-Command cargo -ErrorAction SilentlyContinue) -and -not (Get-Command cargo-tauri -ErrorAction SilentlyContinue)) {
    $missing += 'cargo-tauri  ->  cargo install tauri-cli'
}
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = if (Test-Path $vswhere) {
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
if (-not $vs) { $missing += 'Visual Studio Build Tools, "Desktop development with C++"' }
if ($missing) {
    Write-Host 'Install these first:' -ForegroundColor Yellow
    $missing | ForEach-Object { Write-Host "  $_" }
    exit 1
}

New-Item -ItemType Directory -Force -Path $mpvDir | Out-Null
if (-not (Test-Path (Join-Path $mpvDir 'libmpv-2.dll'))) {
    $archive = Join-Path $mpvDir 'mpv-dev.7z'
    Write-Host 'Downloading libmpv (about 30 MB)...'
    curl.exe -fsSL -o $archive $mpvUrl
    if ($LASTEXITCODE -ne 0) { throw 'download failed' }
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $mpvSha) {
        Remove-Item $archive
        throw 'libmpv archive does not match the pinned SHA-256; not using it.'
    }
    # The tar that ships with Windows reads 7z.
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $mpvDir
    if ($LASTEXITCODE -ne 0) { throw 'could not extract the archive; install 7-Zip and extract it by hand into .libmpv' }
}

Import-Module (Join-Path $vs 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll')
Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' | Out-Null

# MSVC cannot link the MinGW import library in the archive, so make one from the DLL's exports.
if (-not (Test-Path (Join-Path $mpvDir 'mpv.lib'))) {
    $names = & dumpbin /exports (Join-Path $mpvDir 'libmpv-2.dll') |
        Select-String -Pattern '^\s+\d+\s+[0-9A-Fa-f]+\s+[0-9A-Fa-f]+\s+(\w+)' |
        ForEach-Object { $_.Matches[0].Groups[1].Value }
    if ($names.Count -lt 50) { throw "parsed only $($names.Count) exports from libmpv-2.dll" }
    $def = Join-Path $mpvDir 'mpv.def'
    @('EXPORTS') + ($names | ForEach-Object { "    $_" }) | Set-Content -Path $def -Encoding ascii
    & lib /nologo "/def:$def" /name:libmpv-2.dll "/out:$(Join-Path $mpvDir 'mpv.lib')" /machine:x64
    if ($LASTEXITCODE -ne 0) { throw 'lib.exe did not produce mpv.lib' }
}
Copy-Item (Join-Path $mpvDir 'libmpv-2.dll') (Join-Path $repo 'src-tauri\libmpv-2.dll') -Force

# The installer carries these for karaoke (tauri.windows.conf.json, resource "vcruntime").
$runtime = Join-Path $repo 'src-tauri\vcruntime'
New-Item -ItemType Directory -Force -Path $runtime | Out-Null
$crt = Get-ChildItem (Join-Path $vs 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT') -Directory |
    Sort-Object FullName | Select-Object -Last 1
if (-not $crt) { throw 'no Visual C++ redistributable folder in this Visual Studio install' }
foreach ($dll in 'vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll', 'msvcp140_1.dll') {
    Copy-Item (Join-Path $crt.FullName $dll) $runtime -Force
}

Write-Host 'Ready. Build with scripts\windows\build.ps1' -ForegroundColor Green
