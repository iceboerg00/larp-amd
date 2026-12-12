# Keep vice-city next to launcher.cmd. Close the launcher before installing or restoring.
param([switch]$Restore)
$ErrorActionPreference = 'Stop'
$bin = Join-Path (Split-Path $PSScriptRoot) 'bin'
$file = Join-Path $bin 'launcher2.ps1'
$backup = "$file.vice-original"
$stock = 'C96E773347E96945BBDEA53145B75A24B032D2CBBE69CDAA525E144DCACBF978'
$current = (Get-FileHash $file).Hash
if ($Restore) {
    if ((Get-FileHash $backup).Hash -ne $stock -or $current -ne (Get-Content "$backup.hash" -Raw).Trim()) {
        throw 'Launcher changed. Restore the matching version manually.'
    }
    $previous = "$file.$([guid]::NewGuid()).tmp"
    [IO.File]::Replace($backup, $file, $previous)
    Remove-Item -LiteralPath $previous
    Remove-Item -LiteralPath "$backup.hash"
    Write-Output 'Original launcher restored.'
    return
}
if ($current -ne $stock) { throw 'Requires the unmodified Windows AMD 4.7 launcher.' }
if ((Test-Path $backup) -and (Get-FileHash $backup).Hash -ne $stock) { throw 'Unexpected backup file.' }
$content = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'launcher2.ps1'))
foreach ($asset in 'vice-logo.png','vice-sunset.png') {
    if (!(Test-Path (Join-Path $PSScriptRoot $asset))) { throw "Missing $asset" }
}
$temp = "$file.$([guid]::NewGuid()).tmp"
try {
    [IO.File]::WriteAllText($temp, $content, [Text.UTF8Encoding]::new($true))
    Set-Content "$backup.hash" (Get-FileHash $temp).Hash -Encoding ASCII
    [IO.File]::Replace($temp, $file, $backup)
} finally {
    if (Test-Path $temp) { Remove-Item -LiteralPath $temp }
}
Write-Output 'Vice City theme installed. Open launcher.cmd.'

