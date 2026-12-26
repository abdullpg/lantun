<#
.SYNOPSIS
  Everything CI checks, on this machine: format, UI types and self-checks, Rust tests.
  Usage: scripts\windows\check.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path (Join-Path $repo '.libmpv\mpv.lib'))) { throw 'libmpv is missing: run scripts\windows\setup.ps1 first' }

function Step($name, [scriptblock]$run) {
    Write-Host "== $name" -ForegroundColor Cyan
    & $run
    if ($LASTEXITCODE -ne 0) { throw "$name failed" }
}

Set-Location $repo
Step 'rustfmt' { cargo fmt --all --check }
Set-Location (Join-Path $repo 'ui')
Step 'install' { pnpm install --frozen-lockfile }
Step 'svelte-check' { pnpm check }
Step 'UI self-checks' { pnpm test }
# The app embeds ui/build, so it has to exist before the Rust tests compile.
Step 'UI build' { pnpm build }
Set-Location $repo
$env:RUSTFLAGS = "-L native=$repo\.libmpv"
# The test binaries load libmpv-2.dll when they start.
$env:PATH = "$repo\.libmpv;$env:PATH"
Step 'cargo test' { cargo test --workspace }
Write-Host 'All checks passed.' -ForegroundColor Green
