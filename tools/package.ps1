# Makes the release package from a build: package\ (launcher, scripts, options), bin\larp.exe and
# bin\shader-replace\ of the same build, and the runtime DLLs of larp-runtime.zip (checked against
# package\runtime.sha256). Used by the GitHub Actions workflow and runnable by hand after
# `cargo build --release --locked -p larp`:
#
#   powershell -File tools\package.ps1 -Runtime larp-runtime.zip [-Version v2026.12.06-amd-4.5-plus1] [-Out dist]
#
# Writes <Out>\larp-frontier-<version>.zip, <Out>\larp-frontier-<version>-source.zip (git archive of HEAD)
# and <Out>\SHA256SUMS.txt. Without -Runtime (or with a missing file) the package is made without the
# runtime DLLs and named ...-no-runtime.zip: copy bin\D3D12, bin\dlss, bin\fsr, SDL3.dll and the MSVC
# DLLs from an earlier package into it.
param(
    [string]$Runtime = '',
    [string]$Version = '',
    [string]$Out = 'dist'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
    $Version = (git describe --tags --always 2>$null)
    if (-not $Version) { $Version = 'dev' }
}
$Version = $Version.Trim()
$exe = Join-Path $root 'target\release\larp.exe'
$replace = Join-Path $root 'target\shader-replace'
if (-not (Test-Path -LiteralPath $exe)) { throw "no $exe: build first (cargo build --release --locked -p larp)" }
if (-not (Test-Path -LiteralPath $replace)) { throw "no $replace: the build compiles it (dxc from the Windows SDK, or DXC=path\dxc.exe)" }

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$name = "larp-frontier-$Version"
$stage = Join-Path ([IO.Path]::GetTempPath()) ("larp-package-" + [guid]::NewGuid().ToString('n'))
$dir = Join-Path $stage $name
New-Item -ItemType Directory -Force $dir | Out-Null
try {
    # The package's own files (not the notes for packagers or the runtime list).
    Copy-Item -Path (Join-Path $root 'package\*') -Destination $dir -Recurse -Force
    foreach ($f in 'PACKAGING.txt', 'RELEASE-NOTES.md', 'runtime.sha256') { Remove-Item -LiteralPath (Join-Path $dir $f) -Force -ErrorAction SilentlyContinue }
    $bin = Join-Path $dir 'bin'
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item -LiteralPath $exe -Destination $bin -Force
    Copy-Item -LiteralPath $replace -Destination (Join-Path $bin 'shader-replace') -Recurse -Force

    # The runtime DLLs, each checked against package\runtime.sha256.
    $withRuntime = $false
    if ($Runtime -and (Test-Path -LiteralPath $Runtime)) {
        $tmp = Join-Path $stage 'runtime'
        Expand-Archive -LiteralPath $Runtime -DestinationPath $tmp -Force
        foreach ($line in Get-Content (Join-Path $root 'package\runtime.sha256')) {
            if ($line -notmatch '^([0-9a-f]{64})\s+(\S+)$') { continue }
            $want = $Matches[1]; $rel = $Matches[2] -replace '/', '\'
            $from = Join-Path $tmp $rel
            if (-not (Test-Path -LiteralPath $from)) { throw "larp-runtime.zip has no $rel" }
            $got = (Get-FileHash -LiteralPath $from -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($got -ne $want) { throw "larp-runtime.zip: $rel is not the expected file (sha256 $got, expected $want)" }
            $to = Join-Path $dir $rel
            New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
            Copy-Item -LiteralPath $from -Destination $to -Force
        }
        $withRuntime = $true
    } else {
        Write-Warning 'no runtime zip: the package is made without bin\D3D12, bin\dlss, bin\fsr, SDL3.dll and the MSVC DLLs'
        $name = "$name-no-runtime"
    }

    # Intel XeSS frame generation: Intel's own SDK release, pinned by its SHA-256 (as launch.ps1 fetches it),
    # its two DLLs and its licence into bin\xess.
    $xessUrl = 'https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip'
    $xessSha = '88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990'
    $xessZip = Join-Path $stage 'xess.zip'
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest $xessUrl -OutFile $xessZip -UseBasicParsing -TimeoutSec 900
        $got = (Get-FileHash -LiteralPath $xessZip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($got -ne $xessSha) { throw "the XeSS download is not Intel's file (sha256 $got)" }
        $x = Join-Path $stage 'xess'
        Expand-Archive -LiteralPath $xessZip -DestinationPath $x -Force
        $xdir = Join-Path $bin 'xess'
        New-Item -ItemType Directory -Force $xdir | Out-Null
        foreach ($f in 'libxess_fg.dll', 'libxell.dll') { Copy-Item -LiteralPath (Join-Path $x "bin\$f") $xdir -Force }
        Copy-Item -LiteralPath (Join-Path $x 'LICENSE.txt') (Join-Path $xdir 'LICENSE-XeSS.txt') -Force
        $withXess = $true
    } catch {
        Write-Warning "Intel XeSS not added ($($_.Exception.Message)): the launcher downloads it at the first start with XeSS on"
        $withXess = $false
    }

    $commit = (git rev-parse --short HEAD 2>$null)
    Set-Content -LiteralPath (Join-Path $dir 'BUILD.txt') -Encoding ascii -Value @(
        "larp-frontier $Version, commit $commit, built $(Get-Date -Format 'yyyy-MM-dd HH:mm') UTC$(if ($env:GITHUB_ACTIONS) { ' by GitHub Actions' })",
        "bin\larp.exe and bin\shader-replace from the same build; runtime DLLs: $(if ($withRuntime) { 'larp-runtime.zip (package\runtime.sha256)' } else { 'not included' }); Intel XeSS: $(if ($withXess) { 'SDK 3.0.2' } else { 'not included' })",
        'Third-party software and its licences: THIRD-PARTY.txt'
    )

    $zip = Join-Path $Out "$name.zip"
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
    Compress-Archive -Path (Join-Path $stage "larp-frontier-$Version") -DestinationPath $zip
    $src = Join-Path $Out "larp-frontier-$Version-source.zip"
    git archive --format=zip --prefix="larp-frontier-$Version/" -o $src HEAD
    if ($LASTEXITCODE -ne 0) { throw 'git archive failed' }

    $sums = foreach ($f in Get-ChildItem -LiteralPath $Out -Filter *.zip | Sort-Object Name) {
        "$((Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($f.Name)"
    }
    Set-Content -LiteralPath (Join-Path $Out 'SHA256SUMS.txt') -Value $sums -Encoding ascii
    Write-Host "made $zip"
    Write-Host "made $src"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
