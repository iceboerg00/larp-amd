# The game's own settings file, data\7952987A\settings.ini, which the F10 menu reads and writes: shared by
# the launcher (its In-game tab, the video memory limit) and launch.ps1 (options moved there from
# options.ini). The game writes the file at its first start, each option with two comment lines above it:
#   ; Label. What it does.
#   ; Values: default, a, b. When a change takes effect.
#   key = value
# These functions read those rows and change single `key = value` lines, keeping everything else.

function Get-GameSettingsPath([string]$root) { Join-Path $root 'data\7952987A\settings.ini' }

# The file's options as objects: Section, Key, Value, Label, About, Items (the values listed), When.
function Read-GameSettings([string]$path) {
    $rows = [System.Collections.Generic.List[object]]::new()
    if (-not (Test-Path -LiteralPath $path)) { return , $rows }
    $lines = [IO.File]::ReadAllLines($path)
    $section = ''
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $l = $lines[$i].Trim()
        if ($l -match '^\[(.+)\]$') { $section = $Matches[1]; continue }
        if ($l -notmatch '^([a-z0-9_]+)\s*=\s*(.*?)\s*$') { continue }
        $key = $Matches[1]; $value = $Matches[2]
        $label = $key; $about = ''; $items = @(); $when = ''
        $first = if ($i -ge 2) { $lines[$i - 2].Trim() } else { '' }
        $second = if ($i -ge 1) { $lines[$i - 1].Trim() } else { '' }
        if ($second -match '^;\s*Values:\s*(.+?)\.\s+(.*)$') {
            $items = @($Matches[1] -split ',\s*'); $when = $Matches[2]
            if ($first -match '^;\s*(.+?)\.\s+(.*)$') { $label = $Matches[1]; $about = $Matches[2] }
            elseif ($first -match '^;\s*(.+?)\.?$') { $label = $Matches[1] }
        }
        $rows.Add([pscustomobject]@{ Section = $section; Key = $key; Value = $value; Label = $label; About = $about; Items = $items; When = $when })
    }
    , $rows
}

# Sets `key = value` for each entry of $values (an ordered dictionary) in place of the key's line, or under
# [picture] for a key the file has no line for (the game adds its comments at its next start).
function Write-GameSettings([string]$path, $values) {
    $lines = [System.Collections.Generic.List[string]]::new()
    if (Test-Path -LiteralPath $path) { foreach ($l in [IO.File]::ReadAllLines($path)) { $lines.Add($l) } }
    $changed = $false
    foreach ($k in $values.Keys) {
        $line = "$k = $($values[$k])"
        $at = -1
        for ($i = $lines.Count - 1; $i -ge 0; $i--) { if ($lines[$i] -match "^\s*$([regex]::Escape($k))\s*=") { $at = $i; break } }
        if ($at -ge 0) {
            if ($lines[$at] -ne $line) { $lines[$at] = $line; $changed = $true }
            continue
        }
        $head = $lines.IndexOf('[picture]')
        if ($head -lt 0) { $lines.Add('[picture]'); $head = $lines.Count - 1 }
        $lines.Insert($head + 1, $line)
        $changed = $true
    }
    if (-not $changed) { return }
    New-Item -ItemType Directory -Force (Split-Path -Parent $path) | Out-Null
    [IO.File]::WriteAllLines($path, $lines)
}

# Options earlier launchers kept in options.ini that the game's settings file (and F10) now own: a value
# other than "leave it to the game" is moved into settings.ini once and options.ini's line set back, so
# F10 can change it again. Returns what was moved, as text.
$MovedToGame = [ordered]@{
    # options.ini key = @(the value that leaves it to the game, settings.ini key, map from options.ini's value)
    frame_rate     = @('menu', 'frame_rate', { param($v) $v })
    antilag2       = @('menu', 'antilag2', { param($v) $v })
    borderless     = @('menu', 'borderless', { param($v) $v })
    vehicle_camera = @('menu', 'vehicle_camera', { param($v) $v })
    vram_limit     = @('menu', 'vram_limit', { param($v) if ($v -eq 'off') { 'off' } else { "$v%" } })
}
$GameSizes = @('3840x2160', '2560x1440', '1920x1080', '1664x936', '1280x720', '2560x1080', '3440x1440', '3840x1600',
    '5120x2160', '3840x1080', '5120x1440', '7680x2160', '1920x1200', '2560x1600', '2880x1800', '3840x2400')
function Move-OptionsToGame([string]$optionsIni, [string]$gameIni) {
    if (-not (Test-Path -LiteralPath $optionsIni)) { return @() }
    $lines = [System.Collections.Generic.List[string]]::new()
    foreach ($l in [IO.File]::ReadAllLines($optionsIni)) { $lines.Add($l) }
    $toGame = [ordered]@{}
    $moved = @()
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $t = ($lines[$i] -replace '[;#].*$', '').Trim()
        if ($t -notmatch '^([a-z0-9_]+)\s*=\s*(.+)$') { continue }
        $k = $Matches[1].ToLowerInvariant(); $v = $Matches[2].Trim().ToLowerInvariant()
        $leave = $null
        if ($MovedToGame.Contains($k)) {
            $m = $MovedToGame[$k]; $leave = $m[0]
            if ($v -ne $leave) { $toGame[$m[1]] = & $m[2] $v }
        } elseif ($k -eq 'resolution' -and $v -in $GameSizes) {
            $leave = 'default'; $toGame['resolution'] = $v
        }
        if ($null -ne $leave -and $v -ne $leave -and $toGame.Count -gt $moved.Count) {
            $lines[$i] = "$k = $leave"
            $moved += "$k = $v"
        }
    }
    if ($moved.Count -gt 0) {
        Write-GameSettings $gameIni $toGame
        [IO.File]::WriteAllLines($optionsIni, $lines)
    }
    $moved
}
