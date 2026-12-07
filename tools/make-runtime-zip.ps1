# Makes larp-runtime.zip: the runtime DLLs a package needs beside larp.exe (Agility SDK, DLSS, FidelityFX,
# SDL3, MSVC runtime), taken from an existing install and checked against package\runtime.sha256. Upload it
# once to this repository's release named "runtime" (push-to-github.cmd does it); the GitHub Actions build
# then takes the DLLs from there.
#
#   powershell -File tools\make-runtime-zip.ps1 -From "E:\Grand Theft Auto VI\larp-amd-fix-4.5" [-Out larp-runtime.zip]
#
# To move to newer DLLs: put them in an install, write their hashes into package\runtime.sha256
# (Get-FileHash -Algorithm SHA256), make the zip again and upload it in place of the old one.
param(
    [Parameter(Mandatory = $true)][string]$From,
    [string]$Out = 'larp-runtime.zip'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$stage = Join-Path ([IO.Path]::GetTempPath()) ("larp-runtime-" + [guid]::NewGuid().ToString('n'))
try {
    foreach ($line in Get-Content (Join-Path $root 'package\runtime.sha256')) {
        if ($line -notmatch '^([0-9a-f]{64})\s+(\S+)$') { continue }
        $want = $Matches[1]; $rel = $Matches[2] -replace '/', '\'
        $src = Join-Path $From $rel
        if (-not (Test-Path -LiteralPath $src)) { throw "no $src" }
        $got = (Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($got -ne $want) { throw "$src is not the file package\runtime.sha256 names (sha256 $got): update the list for a newer DLL" }
        $to = Join-Path $stage $rel
        New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
        Copy-Item -LiteralPath $src -Destination $to
    }
    if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out -Force }
    Compress-Archive -Path (Join-Path $stage 'bin') -DestinationPath $Out
    Write-Host "made $Out"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
