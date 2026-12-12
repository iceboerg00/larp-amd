# Run from the folder containing launcher.cmd with the theme folder beside it.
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
$content = [IO.File]::ReadAllText($file)
$palette = @{
    '101214'='171124'; '0B0C0E'='100C1D'; '16191C'='211933'; '1C1F23'='402450'
    '23262B'='382849'; '2B2F35'='463754'; 'E9E7E2'='FFF5F6'; '36A3E0'='FF76AC'
    '8B9097'='B6A6C9'; 'A3A8AE'='C5B7D6'; 'B4B8BD'='DACAE7'; 'C9CCD0'='EADDF5'
    '4FB4F0'='62EBDD'; '33383F'='56416B'; '6B7078'='9784AC'
}
foreach ($key in $palette.Keys) {
    $content = $content.Replace("#$key", ("#" + $palette[$key]))
}
$content = $content.Replace('Text="larp-amd" FontFamily="Cascadia Mono, Consolas" FontSize="18" FontWeight="Medium"', 'Text="LARP AMD" FontFamily="Arial Black" FontStyle="Italic" Foreground="#FF94BB" FontSize="19"')
$marker = '    # the head: what a start would run with'
$banner = Get-Content (Join-Path $PSScriptRoot 'banner.txt') -Raw
$content = $content.Replace($marker, $banner + [Environment]::NewLine + $marker)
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
