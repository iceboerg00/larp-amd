#requires -Version 5.1
<#
.SYNOPSIS
  Builds the runtime with the Tracy client and captures a profile of one run.

.DESCRIPTION
  The `tracy` feature is off in the release and diag builds, so this builds
  `--profile tracy -p larp --features tracy`, starts `tracy-capture.exe`,
  and then launches the title through `larp run <exe> --execute`.

  The capture ends when `larp.exe` exits (the client disconnects); if it
  does not, the script stops the capture after `-CloseWait` seconds.

  `tracy-capture.exe` is not installed by this script. Download the Tracy
  release matching the `tracy-client` version in `Cargo.lock`, or pass
  `-TracyCapture <path>`.

.PARAMETER Title
  Path to the title executable to run (the argument to `larp run`).

.PARAMETER Out
  Output `.tracy` file. Defaults to `capture-<timestamp>.tracy` beside the
  repository root.

.PARAMETER Seconds
  Optional capture time limit, in seconds. Zero (the default) captures
  until the client disconnects.

.PARAMETER SkipBuild
  Use the existing `target\tracy\larp.exe` instead of rebuilding.

.PARAMETER TitleArgs
  Extra arguments passed to the title after `--`.

.EXAMPLE
  .\scripts\tracy-capture.ps1 -Title 'D:\Games\Title\default.xbe' -Out .\menu.tracy -Seconds 30

.EXAMPLE
  .\scripts\tracy-capture.ps1 -Title .\game.exe -SkipBuild -TitleArgs '-windowed'
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Title,

    [string]$Out = "capture-$(Get-Date -Format 'yyyyMMdd-HHmmss').tracy",

    [int]$Seconds = 0,

    [string]$TracyCapture = "",

    [int]$CloseWait = 15,

    [switch]$SkipBuild,

    [string[]]$TitleArgs = @()
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
$capture = $null
try {
    if (-not $SkipBuild) {
        Write-Host "Building target\tracy\larp.exe with the tracy feature..."
        cargo build --profile tracy -p larp --features tracy
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    }

    $larp = Join-Path $root "target\tracy\larp.exe"
    if (-not (Test-Path $larp)) {
        throw "$larp not found; run without -SkipBuild first"
    }

    if (-not $TracyCapture) {
        $found = Get-Command tracy-capture.exe -ErrorAction SilentlyContinue
        if ($found) {
            $TracyCapture = $found.Source
        }
    }
    if (-not $TracyCapture -or -not (Test-Path $TracyCapture)) {
        throw "tracy-capture.exe not found. Put it on PATH or pass -TracyCapture <path>. Use the Tracy release that matches tracy-client in Cargo.lock."
    }

    $outPath = [IO.Path]::GetFullPath($Out)
    $outDir = Split-Path -Parent $outPath
    if ($outDir) {
        New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    }

    $captureArgs = @("-o", $outPath, "-f")
    if ($Seconds -gt 0) {
        $captureArgs += @("-s", "$Seconds")
    }

    Write-Host "Capture: $TracyCapture $($captureArgs -join ' ')"
    $capture = Start-Process -FilePath $TracyCapture -ArgumentList $captureArgs -PassThru -NoNewWindow

    # Let the capture bind its port before the client starts connecting.
    Start-Sleep -Milliseconds 750

    $titlePath = [IO.Path]::GetFullPath($Title)
    Write-Host "Run: $larp run $titlePath --execute"
    & $larp run $titlePath --execute @TitleArgs
    $code = $LASTEXITCODE

    if (-not $capture.HasExited) {
        Write-Host "Waiting up to $CloseWait s for the capture to finish..."
        if (-not $capture.WaitForExit($CloseWait * 1000)) {
            Write-Warning "Capture still running; stopping it."
            Stop-Process -Id $capture.Id -Force
        }
    }

    if (-not (Test-Path $outPath)) {
        throw "no capture written to $outPath"
    }
    Write-Host "Wrote $outPath ($((Get-Item $outPath).Length) bytes)"
    exit $code
}
finally {
    if ($capture -and -not $capture.HasExited) {
        Stop-Process -Id $capture.Id -Force -ErrorAction SilentlyContinue
    }
    Pop-Location
}
