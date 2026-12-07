# The launcher: setup (game folder, NVIDIA Streamline, NVIDIA driver settings), every option of
# options.ini as choices, the mouse and keyboard keys of bindings.ini beside the controller's layout,
# then starts the game as series-x.cmd or series-s.cmd would. Started by launcher.cmd.
# Everything it changes is written to options.ini (its comments are kept) and bindings.ini, so the .cmd
# files and the window always agree.
param([string]$Root = (Split-Path -Parent $PSScriptRoot), [switch]$NoStart, [switch]$KeepConsole)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
# The console this runs in is hidden here, not by `-WindowStyle Hidden` in launcher.cmd: Windows
# hands that "hidden" to the first window the process shows, which could be this window.
Add-Type -Namespace LarpLauncher -Name Native -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern System.IntPtr GetConsoleWindow();
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr window, int show);
'@
if (-not $KeepConsole) { [void][LarpLauncher.Native]::ShowWindow([LarpLauncher.Native]::GetConsoleWindow(), 0) }
[System.Windows.Forms.Application]::EnableVisualStyles()
. (Join-Path $PSScriptRoot 'setup.ps1')
. (Join-Path $PSScriptRoot 'gamesettings.ps1')

$ini = Join-Path $Root 'options.ini'
$state = Join-Path $Root 'launcher.ini'
$bindFile = Join-Path $Root 'bindings.ini'
$presetDir = Join-Path $PSScriptRoot 'presets'

# --- options.ini: read and write single `key = value` lines, keeping everything else ---
function Read-Options {
    $o = @{}
    if (Test-Path $ini) {
        foreach ($line in Get-Content $ini) {
            $t = ($line -replace '[;#].*$', '').Trim()
            if (-not $t) { continue }
            $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
            if ($null -ne $v) { $o[$k] = $v }
        }
    }
    $o
}
function Write-Options($values) {
    # (A list made inside `if` comes out as a fixed-size array: made here, then filled.)
    $lines = [System.Collections.Generic.List[string]]::new()
    if (Test-Path $ini) { foreach ($l in @(Get-Content $ini)) { $lines.Add([string]$l) } }
    foreach ($k in $values.Keys) {
        $set = "$k = $($values[$k])"
        $at = -1
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match "^\s*$([regex]::Escape($k))\s*=") { $at = $i; break }
        }
        if ($at -ge 0) { $lines[$at] = $set } else { $lines.Add($set) }
    }
    # Options earlier packages wrote that no longer do anything.
    $kept = @($lines | Where-Object { $_ -notmatch '^\s*opt_null_skip\s*=' })
    Set-Content -Path $ini -Value $kept -Encoding utf8
}

# --- this PC ---
$card = try {
    # The card the game runs on: a dedicated one before a CPU's built-in graphics.
    $all = @(Get-Gpus)
    $builtIn = '^(AMD )?Radeon\(TM\) Graphics$|^AMD Radeon Graphics$|Radeon(\(TM\))? [0-9]+M|Vega [0-9]+ Graphics|Intel\(R\) (UHD|HD|Iris|Arc\(TM\) Graphics$)|^Intel\(R\) Graphics'
    $dedicated = @($all | Where-Object { $_.Name -notmatch $builtIn })
    if ($dedicated.Count -gt 0) { $dedicated | Select-Object -First 1 } else { $all | Select-Object -First 1 }
} catch { $null }
$gpu = if ($card) { $card.Name } else { 'unknown' }
$driver = if ($card) { $card.DriverVersion } else { '' }
$isNvidia = $gpu -match 'NVIDIA'
$isAmd = $gpu -match 'AMD|Radeon'
$isIntel = $gpu -match 'Intel'
# The primary monitor in real pixels, and its refresh (for the frame cap's "auto").
# (From the driver, in real pixels: this window is not DPI-aware, so Windows scales it as a whole.)
$shown = try { @(Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentHorizontalResolution -gt 0 }) } catch { @() }
$main = if ($card -and $card.CurrentHorizontalResolution) { $card } else { $shown | Select-Object -First 1 }
$monitor = if ($main) { "$($main.CurrentHorizontalResolution)x$($main.CurrentVerticalResolution)" } else { 'unknown' }
$refresh = if ($main) { [int]$main.CurrentRefreshRate } else { 0 }
$autoCap = if ($refresh -gt 0) { [Math]::Round($refresh - $refresh * ($refresh / 3600.0), 1) } else { 0 }

# Options the game's settings (F10) now own, moved there from options.ini once.
$gameIni = Get-GameSettingsPath $Root
try { Move-OptionsToGame $ini $gameIni | Out-Null } catch { }
$opt = Read-Options
function Get-Opt([string]$k, [string]$fallback) { if ($opt.ContainsKey($k)) { $opt[$k] } else { $fallback } }
$console = 'x'
if (Test-Path $state) {
    $saved = (Get-Content $state -TotalCount 1).Trim()
    if ($saved -in 'x', 's') { $console = $saved }
}

# --- the window ---
$W = 1180
$form = New-Object System.Windows.Forms.Form
$form.Text = 'larp frontier'
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.Font = New-Object System.Drawing.Font('Segoe UI', 9)
$form.AutoScaleMode = 'Dpi'

$tabs = New-Object System.Windows.Forms.TabControl
$tabs.Location = New-Object System.Drawing.Point(8, 8)
$tabs.Size = New-Object System.Drawing.Size(($W - 16), 600)
$form.Controls.Add($tabs)
function New-Page([string]$text) {
    $p = New-Object System.Windows.Forms.TabPage
    $p.Text = $text
    $p.AutoScroll = $true
    [void]$tabs.TabPages.Add($p)
    $p
}
$script:page = $null
$techStatus = $null
$script:y = 12
$script:col = 0      # left position of the current column of choices
$choices = [ordered]@{}   # options.ini key -> its ComboBox (items in .Tag)

function Add-Label([string]$text, [int]$top, [int]$left = 10, [int]$width = 1100, [bool]$dim = $false, [int]$height = 18) {
    $l = New-Object System.Windows.Forms.Label
    $l.Text = $text
    $l.Location = New-Object System.Drawing.Point($left, $top)
    $l.Size = New-Object System.Drawing.Size($width, $height)
    if ($dim) { $l.ForeColor = [System.Drawing.Color]::DimGray }
    $script:page.Controls.Add($l)
    $l
}
function Add-Heading([string]$text) {
    $l = Add-Label $text $script:y ($script:col + 10) 540
    $l.Font = New-Object System.Drawing.Font('Segoe UI', 9.5, [System.Drawing.FontStyle]::Bold)
    $script:y += 26
}
# A choice for options.ini's `key`: items are @(label, value). A value in options.ini that is not among
# them (shader hashes, a number) is kept as a "Custom" item.
# A choice for options.ini's `key`: items are @(label, value). A value in options.ini that is not among
# them (shader hashes, a number) is kept as a "Custom" item. (Each maker's options are on its own tab.)
function Add-Choice([string]$key, [string]$label, [object[]]$items, [string]$fallback, [string]$hint) {
    $value = Get-Opt $key $fallback
    $list = [System.Collections.Generic.List[object]]::new()
    foreach ($i in $items) { $list.Add($i) }
    $at = -1
    for ($i = 0; $i -lt $list.Count; $i++) { if ($list[$i][1] -eq $value) { $at = $i; break } }
    if ($at -lt 0 -and $value) { $list.Add(@("Custom: $value", $value)); $at = $list.Count - 1 }
    Add-Label $label ($script:y + 3) ($script:col + 10) 180 | Out-Null
    $c = New-Object System.Windows.Forms.ComboBox
    $c.DropDownStyle = 'DropDownList'
    $c.Location = New-Object System.Drawing.Point(($script:col + 195), $script:y)
    $c.Size = New-Object System.Drawing.Size(340, 24)
    foreach ($i in $list) { [void]$c.Items.Add($i[0]) }
    $c.SelectedIndex = [Math]::Max(0, $at)
    $c.Tag = $list
    $script:page.Controls.Add($c)
    if ($hint) {
        Add-Label $hint ($script:y + 27) ($script:col + 10) 525 $true 46 | Out-Null
        $script:y += 76
    } else { $script:y += 32 }
    $choices[$key] = $c
    $c
}
function Get-Choice([string]$key) { $c = $choices[$key]; $c.Tag[$c.SelectedIndex][1] }

# --- the game's own settings (data\7952987A\settings.ini): the same values F10 shows and changes ---
$gameRows = Read-GameSettings $gameIni
# The ray-tracing rows, by key: a settings file the game wrote before it had its own [ray_tracing] section
# (it moves them there at its next start) still shows them together here.
$rtKeys = @('rt_preset', 'bvh_quality', 'rt_directional_shadows', 'rt_local_shadows', 'rt_lod_light_shadows', 'rt_dynamic_shadows',
    'global_illumination_quality', 'reflection_quality', 'mirror_quality', 'directional_shadow_quality', 'local_shadow_quality',
    'shadow_soft_shadows', 'directional_screen_space_shadow_quality')
foreach ($r in $gameRows) { if ($r.Key -in $rtKeys) { $r.Section = 'ray_tracing' } }
if ($gameRows.Count -gt 0 -and -not ($gameRows | Where-Object { $_.Key -eq 'rt_preset' })) {
    $gameRows.Insert(0, [pscustomobject]@{ Section = 'ray_tracing'; Key = 'rt_preset'; Value = 'default'; Label = 'All ray tracing'
        About = 'Sets every row of this section (Low to Ultra) to one level, the switches on above Low; Default puts every one back to the game''s own (the console''s).'
        Items = @('default', 'low', 'medium', 'high', 'ultra'); When = 'Takes effect at once.' })
}
# In the order the game lists them (the preset first).
$gameRows = [System.Collections.Generic.List[object]]@(@($gameRows | Where-Object { $_.Section -ne 'ray_tracing' }) +
    @($rtKeys | ForEach-Object { $k = $_; $gameRows | Where-Object { $_.Key -eq $k } }))
$gameChoices = [ordered]@{}   # settings.ini key -> its ComboBox (items in .Tag, first value in .AccessibleName)
$tips = New-Object System.Windows.Forms.ToolTip
$tips.AutoPopDelay = 30000
function Get-GameRow([string]$key) { foreach ($r in $gameRows) { if ($r.Key -eq $key) { return $r } }; $null }
# A choice for settings.ini's `key`: items @(label, value); $compact: one row with the about text as a tooltip.
function Add-GameChoice([string]$key, [string]$label, [object[]]$items, [string]$hint, [bool]$compact = $false) {
    $row = Get-GameRow $key
    $value = if ($row) { $row.Value } else { 'default' }
    $list = [System.Collections.Generic.List[object]]::new()
    foreach ($i in $items) { $list.Add($i) }
    $at = -1
    for ($i = 0; $i -lt $list.Count; $i++) { if ($list[$i][1] -eq $value) { $at = $i; break } }
    if ($at -lt 0 -and $value) { $list.Add(@("Custom: $value", $value)); $at = $list.Count - 1 }
    $l = Add-Label $label ($script:y + 3) ($script:col + 10) 180
    $c = New-Object System.Windows.Forms.ComboBox
    $c.DropDownStyle = 'DropDownList'
    $c.Location = New-Object System.Drawing.Point(($script:col + 195), $script:y)
    $c.Size = New-Object System.Drawing.Size(340, 24)
    foreach ($i in $list) { [void]$c.Items.Add($i[0]) }
    $c.SelectedIndex = [Math]::Max(0, $at)
    $c.Tag = $list
    $c.AccessibleName = $list[[Math]::Max(0, $at)][1]
    $script:page.Controls.Add($c)
    if ($compact) {
        if ($hint) { $tips.SetToolTip($c, $hint); $tips.SetToolTip($l, $hint) }
        $script:y += 30
    } elseif ($hint) {
        Add-Label $hint ($script:y + 27) ($script:col + 10) 525 $true 46 | Out-Null
        $script:y += 76
    } else { $script:y += 32 }
    $gameChoices[$key] = $c
    $c
}
function Get-GameChoice([string]$key) { $c = $gameChoices[$key]; $c.Tag[$c.SelectedIndex][1] }
function Set-GameChoice([string]$key, [string]$value) {
    $c = $gameChoices[$key]
    for ($i = 0; $i -lt $c.Tag.Count; $i++) { if ($c.Tag[$i][1] -eq $value) { $c.SelectedIndex = $i; return } }
    # A value the game's settings file does not list yet (written by an older larp.exe, refreshed at
    # the next start): added, so that a maker tab's pick of it is kept.
    if ($c.Tag -is [System.Collections.Generic.List[object]]) {
        $c.Tag.Add(@($value, $value)); [void]$c.Items.Add($value); $c.SelectedIndex = $c.Items.Count - 1
    }
}
$onOff = @(@('On', 'on'), @('Off', 'off'))
function Start-Column([int]$left) { $script:col = $left; $script:y = 12 }

# ================= Setup =================
$script:page = New-Page 'Setup'
$cardText = "Graphics card: $gpu" + $(if ($driver) { " (driver $driver)" } else { '' }) + "    Monitor: $monitor" + $(if ($refresh) { " at $refresh Hz" } else { '' })
$cl = Add-Label $cardText 12
$cl.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
Add-Label 'This replaces configure.cmd. Choose the game''s folder once; the other steps are for NVIDIA cards and can be done at any time.' 34 10 1100 $true | Out-Null

$script:y = 70
Add-Label 'Game folder (the one with game_scarlett_master.exe)' ($script:y + 3) 10 330 | Out-Null
$gameBox = New-Object System.Windows.Forms.TextBox
$gameBox.Location = New-Object System.Drawing.Point(345, $script:y)
$gameBox.Size = New-Object System.Drawing.Size(560, 24)
$gameBox.Text = [string](Get-GameDir)
$script:page.Controls.Add($gameBox)
$browse = New-Object System.Windows.Forms.Button
$browse.Text = 'Browse...'
$browse.Location = New-Object System.Drawing.Point(915, ($script:y - 1))
$browse.Size = New-Object System.Drawing.Size(90, 26)
$script:page.Controls.Add($browse)
$useDir = New-Object System.Windows.Forms.Button
$useDir.Text = 'Use this folder'
$useDir.Location = New-Object System.Drawing.Point(1010, ($script:y - 1))
$useDir.Size = New-Object System.Drawing.Size(120, 26)
$script:page.Controls.Add($useDir)
$script:y += 40

# Status rows: a label that says how it is now, and a button that does the step.
$status = @{}
function Add-Step([string]$name, [string]$title, [string]$button) {
    Add-Label $title ($script:y + 5) 10 330 | Out-Null
    $s = Add-Label '' ($script:y + 5) 345 560
    $b = New-Object System.Windows.Forms.Button
    $b.Text = $button
    $b.Location = New-Object System.Drawing.Point(915, $script:y)
    $b.Size = New-Object System.Drawing.Size(215, 28)
    $script:page.Controls.Add($b)
    $status[$name] = $s
    $script:y += 36
    $b
}
$bStream = Add-Step 'streamline' 'NVIDIA Streamline (DLSS frame generation)' 'Download Streamline'
$bHeap = Add-Step 'heap' 'NVIDIA shader heap (stops Device Removed)' 'Set shader heap (admin)'
$bPref = Add-Step 'pref' 'Windows graphics preference for larp.exe' 'Use high-performance GPU'
$bHags = Add-Step 'hags' 'Hardware-accelerated GPU scheduling' 'Open graphics settings'
$bNr = Add-Step 'nr' 'DLSS 5 model (nvngx_dlssnr.dll)' 'Add DLSS 5 model...'
$script:y += 6
Add-Label 'Output' $script:y 10 200 | Out-Null
$script:y += 20
$out = New-Object System.Windows.Forms.TextBox
$out.Multiline = $true
$out.ReadOnly = $true
$out.ScrollBars = 'Vertical'
$out.Font = New-Object System.Drawing.Font('Consolas', 9)
$out.Location = New-Object System.Drawing.Point(10, $script:y)
$out.Size = New-Object System.Drawing.Size(1120, 230)
$script:page.Controls.Add($out)

function Update-Status {
    $dir = Get-GameDir
    $useDir.Enabled = $true
    $status['streamline'].Text = if (Test-Streamline) { 'In the package (bin\streamline)' } elseif ($isNvidia) { 'Missing: download it (frame generation goes through NGX meanwhile)' } else { 'Not needed (no NVIDIA card)' }
    $bStream.Enabled = $isNvidia -and -not (Test-Streamline)
    if ($isNvidia) {
        $mb = Get-ShaderHeapMb
        $want = Get-WantedShaderHeapMb
        $status['heap'].Text = if ($mb -ge $want) { "$mb MiB (set)" } elseif ($mb) { "$mb MiB; $want MiB recommended" } else { "Driver default (512 MiB); $want MiB recommended" }
        $bHeap.Enabled = $mb -lt $want
    } else { $status['heap'].Text = 'Not needed (no NVIDIA card)'; $bHeap.Enabled = $false }
    $two = @(Get-Gpus).Count -ge 2
    $status['pref'].Text = if (-not $two) { 'One GPU: nothing to choose' } elseif (Test-GpuPreference) { 'High performance (set)' } else { 'Not set: Windows may pick the built-in GPU' }
    $bPref.Enabled = $two -and -not (Test-GpuPreference)
    $status['hags'].Text = if (Test-Hags) { 'On' } else { 'Off: DLSS frame generation needs it (turn on, then restart Windows)' }
    $bHags.Enabled = -not (Test-Hags)
    $nrHave = @('standard', 'fp16') | Where-Object {
        $d = Join-Path $PSScriptRoot "dlssnr\$_"
        (Test-Path -LiteralPath (Join-Path $d 'nvngx_dlssnr.dll')) -or @(Get-ChildItem -LiteralPath $d -Filter *.rar -ErrorAction SilentlyContinue).Count
    }
    $status['nr'].Text = if ($nrHave) { "Added: $($nrHave -join ', ') (Picture tab turns it on)" } else { 'Not added: from RTX Remix 1.6 (standard), or the FP16 build for older RTX cards' }
    $tabs.TabPages[0].Text = if ($dir -and (Test-GameDir $dir)) { 'Setup' } else { 'Setup (!)' }
}
# Runs a step of setup.ps1 and shows what it wrote.
function Invoke-Step([scriptblock]$step) {
    $form.Cursor = [System.Windows.Forms.Cursors]::WaitCursor
    try {
        $lines = & $step 6>&1 | Where-Object { $_ -isnot [bool] } | ForEach-Object { "$_" }
        $out.AppendText((($lines -join "`r`n") + "`r`n"))
    } catch {
        $out.AppendText("$($_.Exception.Message)`r`n")
    } finally {
        $form.Cursor = [System.Windows.Forms.Cursors]::Default
        Update-Status
    }
}
$browse.Add_Click({
    $d = New-Object System.Windows.Forms.FolderBrowserDialog
    $d.Description = 'The game''s folder: the one with game_scarlett_master.exe'
    if ($gameBox.Text -and (Test-Path -LiteralPath $gameBox.Text)) { $d.SelectedPath = $gameBox.Text }
    if ($d.ShowDialog() -eq 'OK') {
        $gameBox.Text = $d.SelectedPath
        Invoke-Step { [void](Set-GameDir $gameBox.Text) }
    }
})
$useDir.Add_Click({ Invoke-Step { [void](Set-GameDir $gameBox.Text) } })
$bStream.Add_Click({ $out.AppendText("Streamline: downloading, this can take a few minutes...`r`n"); $form.Refresh(); Invoke-Step { [void](Get-Streamline -Yes) } })
$bHeap.Add_Click({ Invoke-Step { [void](Set-ShaderHeap -Yes) } })
$bPref.Add_Click({ Invoke-Step { [void](Set-GpuPreference -Yes) } })
$bHags.Add_Click({ Start-Process 'ms-settings:display-advancedgraphics' })
$bNr.Add_Click({
    $d = New-Object System.Windows.Forms.OpenFileDialog
    $d.Title = 'DLSS 5 model: nvngx_dlssnr.dll (RTX Remix 1.6), or the FP16 build''s .rar or .dll'
    $d.Filter = 'DLSS 5 model (*.dll;*.rar)|*.dll;*.rar'
    if ($d.ShowDialog() -ne 'OK') { return }
    $file = Get-Item -LiteralPath $d.FileName
    $build = if ($file.Name -match 'fp16|compat') { 'fp16' } else { 'standard' }
    $answer = [System.Windows.Forms.MessageBox]::Show("Add $($file.Name) as the $(if ($build -eq 'fp16') { 'FP16 (older RTX cards)' } else { 'standard (RTX 50)' }) model? No: the other one.", 'DLSS 5 model', 'YesNoCancel')
    if ($answer -eq 'Cancel') { return }
    if ($answer -eq 'No') { $build = if ($build -eq 'fp16') { 'standard' } else { 'fp16' } }
    $dir = Join-Path $PSScriptRoot "dlssnr\$build"
    New-Item -ItemType Directory -Force $dir | Out-Null
    $form.Cursor = [System.Windows.Forms.Cursors]::WaitCursor
    try {
        if ($file.Extension -ieq '.rar') {
            Copy-Item -LiteralPath $file.FullName $dir -Force
            & tar.exe -xf (Join-Path $dir $file.Name) -C $dir
            $found = Get-ChildItem -LiteralPath $dir -Recurse -Filter 'nvngx_dlssnr*.dll' | Select-Object -First 1
            if ($found -and $found.FullName -ne (Join-Path $dir 'nvngx_dlssnr.dll')) { Copy-Item -LiteralPath $found.FullName (Join-Path $dir 'nvngx_dlssnr.dll') -Force }
        } else {
            Copy-Item -LiteralPath $file.FullName (Join-Path $dir 'nvngx_dlssnr.dll') -Force
        }
        $out.AppendText("DLSS 5 model ($build): added from $($file.FullName)`r`n")
    } catch { $out.AppendText("DLSS 5 model: not added: $($_.Exception.Message)`r`n") }
    finally { $form.Cursor = [System.Windows.Forms.Cursors]::Default; Update-Status }
})

# ================= Game =================
$script:page = New-Page 'Game'
Start-Column 0
Add-Heading 'Start'
$consoles = @(@('Xbox Series X (best picture, 12 GB+ video memory)', 'x'), @('Xbox Series S (for cards with 8 GB)', 's'))
$cConsole = Add-Choice '_console' 'Console' $consoles $console 'Which Xbox the game thinks it runs on. Series X: full detail and textures (12 GB+ of video memory). Series S: lower detail for 8 GB cards. Ultrawide and 16:10 sizes need the Series X.'
$caps = @(@($(if ($autoCap) { "Auto: $autoCap fps (your $refresh Hz monitor, keeps VRR)" } else { 'Auto (from the primary monitor''s refresh)' }), 'auto'), @('Off', 'off'))
foreach ($n in 60, 72, 90, 116, 120, 138, 141, 144, 157, 165, 224, 240) { $caps += , @("$n fps", "$n") }
Add-Choice 'frame_cap' 'Frame cap (shown frames)' $caps 'auto' 'The most frames shown a second, generated ones included. Auto keeps it just under the monitor''s refresh (Refresh - Refresh x Refresh / 3600) so G-Sync/FreeSync stays on and no frame tears. Reflex''s own limiter does it while Reflex is on.' | Out-Null
Add-Choice 'frame_pacing' 'Frame pacing' @(@('The cap alone (as fast as it can, default)', 'cap'), @('Smooth (even frames, fewer of them)', 'smooth')) 'cap' 'Smooth: the game''s frames are held to the time they have lately taken, a little under its best, so they come at one even rate and frame generation''s pictures with them; uneven frames (camera turns, busy streets) show as judder. A few frames a second fewer at best. The cap alone: the game runs as fast as it can under the frame cap.' | Out-Null
Add-Choice 'weather' 'Weather fix' @(@('Off (the game''s)', 'off'), @('Classic (rain, storms and fog come back)', 'classic')) 'off' 'In this game version the weather gets stuck on the same sunny days. Classic walks it through every weather type over time (seasons and story chapters are not followed). After ZiZc3''s VI-Patch, via CNF''s larp. Takes effect at the next start.' | Out-Null
Add-Choice 'aim_vignette' 'Aim and speed vignette' @(@('On (the game''s)', 'on'), @('Off', 'off')) 'on' 'The black vignette the game draws when you aim or move fast. After ZiZc3''s VI-Patch, via Darner and CNF''s larp.' | Out-Null
Add-Choice 'lumasharpen' 'Luma sharpening' @(@('Off', 'off'), @('Light (0.4)', '0.4'), @('Medium (0.65)', '0.65'), @('Strong (1.0)', '1.0')) 'off' 'Sharpens the finished picture before the HUD (luma only, so colours stay; a clamp bounds halos). From DelusionFix. On top of the upscaler''s own sharpening.' | Out-Null
Add-Choice 'vibrance' 'Vibrance' @(@('Off', 'off'), @('Mild (0.15)', '0.15'), @('Medium (0.3)', '0.3'), @('Strong (0.5)', '0.5'), @('Muted (-0.2)', '-0.2')) 'off' 'Saturates dull colours more than already saturated ones; greys stay grey. From DelusionFix.' | Out-Null
Add-Choice 'lens_flare' 'Lens flare' @(@('On (the game''s)', 'on'), @('Off', 'off')) 'on' 'The game''s lens flares. After ZiZc3''s VI-Patch, via Darner and CNF''s larp.' | Out-Null
Add-Choice 'ds_triggers' 'PS5 adaptive triggers' @(@('Auto (with a PlayStation pad)', 'auto'), @('Off', 'off')) 'auto' 'The DualSense''s adaptive triggers, the R2 throttle notch and the PS5 rumble curve from the game''s PS5 build. From larp 1.2.0, via CNF''s larp.' | Out-Null
Add-Choice 'ds_haptics' 'PS5 haptics' @(@('Auto (with a PlayStation pad)', 'auto'), @('Off', 'off')) 'auto' 'The PS5 build''s haptic sounds on the DualSense''s actuators (USB). From larp 1.2.0, via CNF''s larp.' | Out-Null
Add-Choice 'ds_lightbar' 'PS5 light bar' @(@('As the game sets it', 'game'), @('Off', 'off'), @('Red', 'red'), @('Amber', 'amber'), @('Magenta', 'magenta'), @('White', 'white')) 'game' 'The DualSense''s light bar colour.' | Out-Null
Add-Choice 'pad_hides_cursor' 'Hide cursor on controller' @(@('On', 'on'), @('Off', 'off')) 'on' 'In fullscreen the mouse cursor hides while you play on a controller; moving the mouse or pressing a key shows it again. From CNF''s larp.' | Out-Null
Add-Choice 'darner_mouse' 'Mouse and keyboard' @(@('Off (gamepad)', 'off'), @('On (keys from the Controls tab)', 'on')) 'off' 'Gimzzy''s mouse and keyboard: the mouse turns the camera and aims 1:1, points and clicks in menus and drags the map. Keys on the Controls tab. F2 frees the pointer. Off: gamepads only.' | Out-Null
Add-Choice 'precompile' 'Precompile before start' $onOff 'on' 'Before the game starts, builds the shaders earlier runs used (only after an update or a change of option), so they are not built while you play. Off: they are built at the first loading screen instead.' | Out-Null

Start-Column 570
Add-Heading 'Upscaling and frame generation (every card)'
# The rows of the game's settings that are no maker's own; the makers' own are on their tabs.
function Get-RowItems([string]$key) {
    $r = Get-GameRow $key
    if (-not $r) { return $null }
    $items = [System.Collections.Generic.List[object]]::new()
    foreach ($v in $r.Items) { $items.Add(@($(if ($v -eq 'default') { 'Default (the game''s)' } else { $v }), $v)) }
    if ($items.Count -eq 0) { $items.Add(@('Default (the game''s)', 'default')) }
    , $items.ToArray()
}
# A row of the game's settings with its own label and about text (shared with F10).
function Add-RowChoice([string]$key, [string]$hint = '') {
    $r = Get-GameRow $key
    if (-not $r) { return }
    if (-not $hint) { $hint = $r.About }
    Add-GameChoice $key $r.Label (Get-RowItems $key) $hint | Out-Null
}
if ($gameRows.Count -eq 0) {
    Add-Label 'Start the game once: it writes its settings file, and the upscaler and frame generation rows show here and on the NVIDIA, AMD and Intel tabs.' $script:y 580 540 $true 46 | Out-Null
    $script:y += 54
} else {
    $techStatus = Add-Label '' $script:y 580 540 $false 40
    $techStatus.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
    $script:y += 44
    Add-RowChoice 'upscaler_mode' 'Render size while DLSS or FSR upscales: quality 0.667 of the output per side, balanced 0.58, performance 0.5, ultra performance 0.333. Ray Reconstruction has its own on the NVIDIA tab.'
    Add-RowChoice 'upscaler_sharpening' 'Sharpening of the upscaled picture: FSR''s own under FSR, NVIDIA Image Scaling under DLSS.'
    Add-RowChoice 'frame_generation' 'Pictures generated between the game''s frames (2x to 4x; FSR makes one). Which maker''s generator makes them: its tab (NVIDIA or AMD). Needs DLSS or FSR upscaling.'
}
$script:y += 4
Add-Label 'Which upscaler and frame generator run, and each maker''s own options and fixes, are on the NVIDIA, AMD and Intel tabs. The rest of the F10 menu is on the In-game tab. F9 shows frame rate and memory; F7 first person.' $script:y 580 540 $true 48 | Out-Null

# ================= In-game (F10) =================
# The game's settings as F10 shows them, read from data\7952987A\settings.ini: the upscaler and its modes,
# frame generation and its multiplier, Reflex, Anti-Lag 2, the frame rate and the quality options.
$script:page = New-Page 'In-game (F10)'
$notSaved = @('resolution', 'borderless', 'vehicle_camera', 'vram_limit', 'profile_quality', 'language')
$notHere = @('resolution', 'borderless', 'vehicle_camera', 'vram_limit', 'profile_quality', 'language',
    'upscaler', 'upscaler_mode', 'upscaler_sharpening', 'frame_generation', 'frame_generator', 'rr_mode', 'rr_preset', 'reflex', 'antilag2', 'dlss_mfg_unlock')
$visualDir = Join-Path $presetDir 'visual'
$presetRows = @('quality_preset', 'rt_preset')
Start-Column 0
if ($gameRows.Count -eq 0) {
    Add-Label 'The game writes its settings file at its first start: start it once and these show the same settings as its F10 menu (upscaler, frame generation, quality).' 12 10 1100 $true | Out-Null
} else {
    Add-Label 'The settings of the F10 menu (data\7952987A\settings.ini), written when you save or start; F10 can change them again while you play. Point at a row for what it does. Default: the game''s own value.' 12 10 1100 $true 34 | Out-Null
    # Visual presets: every row of this tab saved under a name (bin\presets\visual\<name>.ini) and put back.
    Add-Label 'Visual preset' 55 10 180 | Out-Null
    $vp = New-Object System.Windows.Forms.ComboBox
    $vp.DropDownStyle = 'DropDownList'
    $vp.Location = New-Object System.Drawing.Point(195, 52)
    $vp.Size = New-Object System.Drawing.Size(340, 24)
    $script:page.Controls.Add($vp)
    function Update-VisualList {
        $vp.Items.Clear(); [void]$vp.Items.Add('(choose one to load it)')
        if (Test-Path -LiteralPath $visualDir) { foreach ($f in Get-ChildItem -LiteralPath $visualDir -Filter *.ini | Sort-Object Name) { [void]$vp.Items.Add($f.BaseName) } }
        $vp.SelectedIndex = 0
    }
    Update-VisualList
    $vp.Add_SelectedIndexChanged({
        if ($vp.SelectedIndex -le 0) { return }
        $file = Join-Path $visualDir ($vp.SelectedItem + '.ini')
        foreach ($line in [IO.File]::ReadAllLines($file)) {
            # launcher.<key> = value: one of the launcher's own options (options.ini; _console the console).
            if ($line -match '^\s*launcher\.([a-z0-9_]+)\s*=\s*(.*?)\s*$' -and $choices.Contains($Matches[1])) {
                $c = $choices[$Matches[1]]; $v = $Matches[2]
                for ($i = 0; $i -lt $c.Tag.Count; $i++) { if ($c.Tag[$i][1] -eq $v) { $c.SelectedIndex = $i; break } }
                continue
            }
            # (Not the two presets: set, they would put every row they cover to one level.)
            if ($line -match '^\s*([a-z0-9_]+)\s*=\s*(.*?)\s*$' -and $gameChoices.Contains($Matches[1]) -and $Matches[1] -notin $presetRows) { Set-GameChoice $Matches[1] $Matches[2] }
        }
        Sync-MakerPicks
    })
    $saveVp = New-Object System.Windows.Forms.Button
    $saveVp.Text = 'Save as preset...'
    $saveVp.Location = New-Object System.Drawing.Point(545, 51)
    $saveVp.Size = New-Object System.Drawing.Size(130, 26)
    $script:page.Controls.Add($saveVp)
    $saveVp.Add_Click({
        Add-Type -AssemblyName Microsoft.VisualBasic
        $name = [Microsoft.VisualBasic.Interaction]::InputBox('A name for these settings (the rows of this tab):', 'Visual preset', '')
        $name = ($name -replace '[^\w \.-]', '').Trim()
        if (-not $name) { return }
        New-Item -ItemType Directory -Force $visualDir | Out-Null
        $out = [System.Collections.Generic.List[string]]::new()
        $out.Add("; Visual preset '$name' (the launcher's In-game tab), $(Get-Date -Format 'yyyy-MM-dd HH:mm')")
        # (The upscaler and frame generation rows, now on the Game and makers' tabs, are saved too.)
        foreach ($k in $gameChoices.Keys) { if ($k -notin $notSaved -and $k -notin $presetRows) { $out.Add("$k = $(Get-GameChoice $k)") } }
        [IO.File]::WriteAllLines((Join-Path $visualDir "$name.ini"), $out)
        Update-VisualList
    })
    Add-Label 'Saves every row of this tab, the upscaler and frame generation under a name; choosing one puts its values back (then Save or Start).' 56 685 440 $true | Out-Null

    $sections = @(@('picture', 0, 'Picture (effect checked in the game''s code)'), @('ray_tracing', 0, 'Ray tracing (and the shadows, reflections and lighting it may drive)'), @('untested', 570, 'Quality (the game reads them; the effect on a PC is untested)'))
    foreach ($sec in $sections) {
        if ($sec[0] -eq 'ray_tracing') { $script:col = 0; $script:y += 16 } else { $script:col = $sec[1]; $script:y = 92 }
        Add-Heading $sec[2]
        foreach ($r in $gameRows) {
            if ($r.Section -ne $sec[0] -or $r.Key -in $notHere) { continue }
            $items = [System.Collections.Generic.List[object]]::new()
            foreach ($v in $r.Items) { $items.Add(@($(if ($v -eq 'default') { 'Default (the game''s)' } else { $v }), $v)) }
            if ($items.Count -eq 0) { $items.Add(@('Default (the game''s)', 'default')) }
            $tip = "$($r.Label). $($r.About)"
            if ($r.When) { $tip += "`n$($r.When)" }
            if ($r.When -match 'start') { $tip += "`nIn F10 a change here needs a restart." }
            Add-GameChoice $r.Key $r.Label $items.ToArray() $tip $true | Out-Null
        }
    }
    # "All ray tracing": one level on every option of the ray-tracing section, switches on above Low, as F10 does.
    if ($gameChoices.Contains('rt_preset')) {
        $gameChoices['rt_preset'].Add_SelectedIndexChanged({
            $level = Get-GameChoice 'rt_preset'
            $at = [array]::IndexOf(@('low', 'medium', 'high', 'ultra'), $level)
            foreach ($r in $gameRows) {
                if ($r.Section -ne 'ray_tracing' -or $r.Key -eq 'rt_preset' -or -not $gameChoices.Contains($r.Key)) { continue }
                # Default: every row back to the game's own (the console's) values.
                if ($level -eq 'default') { Set-GameChoice $r.Key 'default'; continue }
                if ($at -lt 0) { return }
                $values = @($r.Items | Where-Object { $_ -ne 'default' })
                if (($values -join ',') -eq 'low,medium,high,ultra') { Set-GameChoice $r.Key $level }
                elseif (($values -join ',') -eq 'off,on') { Set-GameChoice $r.Key $(if ($at -eq 0) { 'off' } else { 'on' }) }
                elseif ($values.Count -gt 0) { Set-GameChoice $r.Key $values[[Math]::Min($at, $values.Count - 1)] }
            }
        })
    }
    # "All quality options": one level put on every option of Low to Ultra, as F10 does.
    if ($gameChoices.Contains('quality_preset')) {
        $gameChoices['quality_preset'].Add_SelectedIndexChanged({
            $level = Get-GameChoice 'quality_preset'
            if ($level -notin 'default', 'low', 'medium', 'high', 'ultra') { return }
            foreach ($r in $gameRows) {
                $levels = @($r.Items | Where-Object { $_ -ne 'default' })
                if ($r.Key -ne 'quality_preset' -and $gameChoices.Contains($r.Key) -and ($levels -join ',') -eq 'low,medium,high,ultra') { Set-GameChoice $r.Key $level }
            }
        })
    }
}

# ================= Display =================
$script:page = New-Page 'Display'
Start-Column 0
Add-Heading 'Resolution and ultrawide'
$sizes = @(@('The game''s setting (below, F10)', 'default'), @("This monitor ($monitor) at each start", 'monitor'))
# The monitor the game opens on: Windows' monitors, by number and device name.
$monitors = @(, @('Primary monitor', 'primary'))
$screens = @([System.Windows.Forms.Screen]::AllScreens)
for ($i = 0; $i -lt $screens.Count; $i++) {
    $sc = $screens[$i]
    $label = "{0}: {1}x{2}{3} ({4})" -f ($i + 1), $sc.Bounds.Width, $sc.Bounds.Height, $(if ($sc.Primary) { ', primary' } else { '' }), $sc.DeviceName
    $monitors += , @($label, $sc.DeviceName.ToLowerInvariant())
}
Add-Choice 'monitor' 'Monitor' $monitors 'primary' 'The monitor the game opens on: its window starts in the middle of it, borderless covers it, and the frame cap''s Auto takes its refresh. Sizes are as Windows scales them; the game uses the monitor''s own pixels.' | Out-Null
Add-Choice 'resolution' 'Output resolution from' $sizes 'default' 'The game''s setting: the size chosen below (the same as F10''s). This monitor: its own size at every start, whatever F10 says.' | Out-Null
$gs = @(, @('The game''s own (16:9)', 'default'))
foreach ($z in @(@('3840x2160 (16:9)', '3840x2160'), @('2560x1440 (16:9)', '2560x1440'), @('1920x1080 (16:9)', '1920x1080'),
    @('2560x1080 (21:9 ultrawide)', '2560x1080'), @('3440x1440 (21:9 ultrawide)', '3440x1440'), @('3840x1600 (21:9 ultrawide)', '3840x1600'), @('5120x2160 (21:9 ultrawide)', '5120x2160'),
    @('3840x1080 (32:9 super ultrawide)', '3840x1080'), @('5120x1440 (32:9 super ultrawide)', '5120x1440'), @('7680x2160 (32:9 super ultrawide)', '7680x2160'),
    @('1920x1200 (16:10)', '1920x1200'), @('2560x1600 (16:10)', '2560x1600'), @('2880x1800 (16:10)', '2880x1800'), @('3840x2400 (16:10)', '3840x2400'))) { $gs += , $z }
Add-GameChoice 'resolution' 'Output resolution' $gs 'The ultrawide fix: 21:9 and 32:9 fill the screen (no black bars, wider view); menus and the HUD stay 16:9 in the middle. Series X only. Shared with F10 (a change there needs a restart).' | Out-Null
Add-GameChoice 'borderless' 'Borderless fullscreen' @(@('The game''s setting (Alt+Enter)', 'default'), @('On', 'on'), @('Off (window)', 'off')) 'A window that covers the whole screen: switching away is instant and G-Sync/FreeSync still works. Off: a normal window. Shared with F10.' | Out-Null
Add-Choice 'prompts' 'Button prompts' @(@('Auto (your keys with mouse and keyboard on, else the pad''s)', 'auto'), @('Xbox', 'xbox'), @('PlayStation', 'playstation'), @('Keyboard keys', 'keys')) 'auto' 'Which buttons the game''s hints show. Keyboard keys are the ones bound on the Controls tab (Interact shows F if F is bound to it). Auto: your keys while mouse and keyboard is on, PlayStation symbols when a DualSense/DS4 is in, else Xbox.' | Out-Null
Start-Column 570
Add-Heading 'Camera'
Add-GameChoice 'vehicle_camera' 'Driving camera' @(@('The game''s own', 'default'), @('Auto (re-centres 1.5 s after the mouse)', 'auto'), @('Never re-centre', 'off'), @('The game''s own (on)', 'on')) 'Gimzzy''s auto-centre, for mouse players. Game build 1.0.2.1. Shared with F10.' | Out-Null
$ultra = Add-Label '' ($script:y + 10) 580 540 $true 60
function Update-Ultra {
    $v = Get-Choice 'resolution'; if ($v -eq 'monitor') { $v = $monitor } else { $v = Get-GameChoice 'resolution' }
    $ultra.Text = if ($v -match '^(\d+)x(\d+)$' -and ([double]$Matches[1] / [double]$Matches[2]) -gt 1.9) {
        if ((Get-Choice '_console') -eq 's') { 'The chosen size is ultrawide: it needs the Series X (Game tab). As a Series S the game keeps its own size.' }
        else { 'Ultrawide on. If the HUD looks wrong, choose a 16:9 size here; nothing else changes.' }
    } else { '' }
}
$choices['resolution'].Add_SelectedIndexChanged({ Update-Ultra })
$gameChoices['resolution'].Add_SelectedIndexChanged({ Update-Ultra })
$cConsole.Add_SelectedIndexChanged({ Update-Ultra })
$script:col = 570; $script:y = $ultra.Top + 66
Add-Heading 'HDR'
Add-Choice 'hdr' 'HDR10 output' @(@('Off (SDR)', 'off'), @('On', 'on')) 'off' 'Presents in HDR10 when Windows'' HDR is on for the monitor. Only then does the game offer its own HDR mode and HDR menu (in its Display settings). Off: SDR, as before.' | Out-Null
Add-Choice 'hdr_paper_white' 'Menu and HUD brightness' @(@('150 nits', '150'), @('100 nits', '100'), @('200 nits', '200'), @('250 nits', '250'), @('300 nits', '300')) '150' 'The brightness of the menus, HUD and larp''s panels over HDR (paper white).' | Out-Null
Add-Choice 'hdr_tonemap' 'HDR tone mapping' @(@('RenoDRT (reference)', 'renodrt'), @('ACES filmic', 'aces'), @('DICE neutral', 'dice'), @('Reinhard', 'reinhard'), @('The game''s curve, graded', 'game'), @('Off (the game''s own picture)', 'off')) 'renodrt' 'Tone mapping and grading before the HUD, built in (hdr-larp''s, after RenoDX; no ReShade needed). Only with HDR on. Peak brightness below is its target; exposure, contrast, saturation, black floor, vignette and the rest are in F10 (Picture), live. Off: the game''s HDR as before.' | Out-Null
Add-Choice 'hdr_max_nits' 'Peak brightness' @(@('The monitor''s own', 'display'), @('400 nits', '400'), @('600 nits', '600'), @('1000 nits', '1000'), @('1500 nits', '1500'), @('4000 nits', '4000')) 'display' 'The peak the game tone-maps to. The monitor''s own is what Windows reports; set it lower if highlights clip.' | Out-Null

# ================= Performance =================
$script:page = New-Page 'Performance'
Start-Column 0
Add-Heading 'Shader building (on suits most PCs)'
Add-Choice 'compile_async' 'Build shaders in the background' $onOff 'on' 'On: a draw whose shader is not built yet is skipped for the moment it takes to build (no hitch; a new object can be missing for a second). Off: the game waits for it (a short hitch each time). Things the game keeps from frame to frame always wait.' | Out-Null
Add-Choice 'cull_first' 'Visible shaders first' $onOff 'on' 'The shaders that decide what is visible (trees, objects) are built before any other and always waited for, so nothing flickers in or out.' | Out-Null
Add-Choice 'threads_auto' 'Thread pools by CPU' $onOff 'on' 'Sizes larp''s worker threads by the CPU''s fast cores and cache instead of fixed counts. Off: the counts of larp-amd 4.5.' | Out-Null
Add-Choice 'compile_threads' 'Shader build threads' @(@('Default (3/4 of the CPU)', 'default'), @('Max (all of the CPU)', 'max'), @('8', '8'), @('4', '4')) 'default' 'Threads that build shaders at the first start and after updates. Max is fastest but leaves the PC busy meanwhile.' | Out-Null
Add-Choice 'pipeline_hold' 'First screen waits for' @(@('All shaders (default)', 'all'), @('Only those drawn before (faster)', 'drawn')) 'all' 'All: the start waits until every shader the game made before is built. Drawn: only those drawn in earlier sessions; faster to the menu, the rest is built while you play.' | Out-Null
Add-Choice 'pipeline_wait' 'When a shader is late' @(@('Wait for it (always right)', 'full'), @('Wait at most 8 ms', '8'), @('Wait at most 4 ms', '4')) 'full' 'Full: a draw waits until its shader is built. A number: after that long the draw is skipped this frame; smoother while driving, but a new material can show black or missing until its shader is built (minutes after an update).' | Out-Null
Add-Choice 'cpu_cores' 'CPU cores' @(@('Fast cores (default)', 'fast'), @('Free (Windows decides)', 'free'), @('The game''s own', 'title')) 'fast' 'Fast: the game''s threads on the fastest cores (or those with the bigger cache on X3D CPUs). Free: Windows places them; try it on Intel CPUs with E-cores that stutter.' | Out-Null
Start-Column 570
Add-Choice 'first_draw' 'Shaders made in play' @(@('As the game asks (default)', 'off'), @('All at once', 'on')) 'off' 'All at once: every shader the game creates while you play is built right away instead of when first drawn (GIMZZY, via larp-dilih). Fewer first-sight hitches; larp-dilih measured about 3.7 GB more memory.' | Out-Null
Add-Heading 'PC memory'
Add-Choice 'memory_saver' 'Memory saver' @(@('On (default)', 'on'), @('Off', 'off')) 'on' 'Idle copies in the PC''s memory are let go after 5 s instead of 10, and freed write-combined pages are kept for reuse (up to 64 MB) instead of handed back and asked for again (GIMZZY, via larp-dilih 1.2.3: fewer long frames on 32 GB PCs).' | Out-Null
Add-Heading 'Video memory'
Add-Choice 'kept_auto_cap' 'Kept textures on small cards' @(@('Capped on 12 GB or less (default)', 'on'), @('As much as the card allows', 'off')) 'on' 'On cards with 12 GB or less, detailed texture levels larp keeps for reuse are held to a 24th of the budget (128 to 512 MB), so they do not crowd out what the game streams (DelusionFix). Larger cards are not affected. Kept texture levels below sets an exact cap instead.' | Out-Null
Add-Choice 'kept_textures' 'Kept texture levels' @(@('As much as the card allows (default)', 'default'), @('At most 16 GB', '16384'), @('At most 8 GB', '8192'), @('At most 4 GB', '4096'), @('At most 2 GB', '2048')) 'default' 'larp keeps detailed texture levels the game let go, in case it asks again: video memory fills up to just under the card''s budget and stays there. That is a cache, not a leak. Cap it to keep memory for other programs or recording.' | Out-Null
Add-GameChoice 'vram_limit' 'Video memory limit' @(@('Default (off: Windows'' budget)', 'default'), @('Off', 'off'), @('90% of the card''s memory', '90%'), @('85% of the card''s memory', '85%'), @('80% of the card''s memory', '80%'), @('75% of the card''s memory', '75%'), @('70% of the card''s memory', '70%'), @('65% of the card''s memory', '65%'), @('60% of the card''s memory', '60%'), @('55% of the card''s memory', '55%'), @('50% of the card''s memory', '50%')) 'Holds larp to a share of the card''s own memory (90% at most): the kept textures and the layer''s pools stay under it, leaving room for other programs or recording. Shared with F10, where a change applies at once. The game''s own streaming is not cut by it (see its budget below).' | Out-Null
Add-Choice 'card_budget' 'Video memory larp may use' @(@('What Windows allows (default)', 'default'), @('24 GB', '24576'), @('16 GB', '16384'), @('12 GB', '12288'), @('10 GB', '10240'), @('8 GB', '8192')) 'default' 'A fixed budget in MB, for testing how a smaller card behaves. The Video memory limit above takes its place whenever it is set (in F10 too), so leave this at default and use the limit.' | Out-Null
Add-Choice 'stream_budget' 'Game''s streaming budget' @(@('The game''s own', 'default'), @('5000 MB', '5000'), @('4000 MB', '4000'), @('3000 MB', '3000'), @('2000 MB', '2000')) 'default' 'The game''s own budget for streamed textures and geometry (6236 MB as a Series X). Lower it only for a card whose memory fills (VRAM row of F9): textures get coarser; too low and they pop.' | Out-Null
Add-Heading 'Fast paths (turn one off only to test a problem)'
Add-Choice 'opt_fast_heap_tables' 'Fast heap tables' $onOff 'on' '' | Out-Null
Add-Choice 'opt_copy_batch' 'Copy batching' $onOff 'on' '' | Out-Null
Add-Choice 'opt_view_mirror' 'Descriptor view mirror' $onOff 'on' '' | Out-Null
Add-Choice 'opt_list_reuse' 'Command list reuse' $onOff 'on' '' | Out-Null
Add-Choice 'opt_release_held' 'Release held memory' $onOff 'on' '' | Out-Null
Add-Choice 'opt_window_clip' 'Clip GPU-owned windows' $onOff 'on' 'CPU reads of memory only the GPU writes are cut short instead of copied.' | Out-Null

# ================= NVIDIA / AMD / Intel =================
# Each maker's upscaler, frame generation and fixes on a tab of its own. All are available whatever the
# card; a tab for another maker's cards says so, and warns once when it is opened.
$mine = if ($isNvidia) { 'nvidia' } elseif ($isAmd) { 'amd' } elseif ($isIntel) { 'intel' } else { '' }
$makerName = @{ nvidia = 'NVIDIA GeForce'; amd = 'AMD Radeon'; intel = 'Intel Arc' }
$makerTabs = @{}
function New-MakerPage([string]$maker, [string]$title) {
    $script:page = New-Page $title
    $makerTabs[$title] = $maker
    Start-Column 0
    if ($mine -and $maker -ne $mine) {
        $w = Add-Label "These options are for $($makerName[$maker]) cards. This PC has $gpu ($($makerName[$mine])): most of them do nothing on it, and some (the fixes) cost long shader rebuilds or break the picture. Change them only to test." 8 10 1110 $false 36
        $w.ForeColor = [System.Drawing.Color]::DarkRed
        $w.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
        $script:y = 52
    } elseif (-not $mine) {
        Add-Label "larp could not tell which maker made this PC's card ($gpu): choose the tab of its maker." 8 10 1110 $true 20 | Out-Null
        $script:y = 36
    } else {
        Add-Label "Your card: $gpu." 8 10 1110 $true 20 | Out-Null
        $script:y = 36
    }
    $script:y
}
# The game's upscaler and frame generator rows, each one value for every maker: kept here, out of sight,
# and chosen through each maker's tab (its own values, or "not this maker's").
$makerPicks = [System.Collections.Generic.List[object]]::new()
$script:syncing = $false
foreach ($k in 'upscaler', 'frame_generator') {
    $items = Get-RowItems $k
    if (-not $items) { continue }
    $r = Get-GameRow $k
    $list = [System.Collections.Generic.List[object]]::new()
    foreach ($i in $items) { $list.Add($i) }
    $at = -1
    for ($i = 0; $i -lt $list.Count; $i++) { if ($list[$i][1] -eq $r.Value) { $at = $i; break } }
    if ($at -lt 0 -and $r.Value) { $list.Add(@("Custom: $($r.Value)", $r.Value)); $at = $list.Count - 1 }
    $c = New-Object System.Windows.Forms.ComboBox
    $c.DropDownStyle = 'DropDownList'
    foreach ($i in $list) { [void]$c.Items.Add($i[0]) }
    $c.SelectedIndex = [Math]::Max(0, $at)
    $c.Tag = $list
    $c.AccessibleName = $list[[Math]::Max(0, $at)][1]
    $gameChoices[$k] = $c
}
function Sync-MakerPicks {
    $script:syncing = $true
    foreach ($m in $makerPicks) {
        $v = Get-GameChoice $m.Key
        $want = if ($v -in $m.Values) { $v } else { '__none' }
        for ($i = 0; $i -lt $m.Combo.Tag.Count; $i++) { if ($m.Combo.Tag[$i][1] -eq $want) { $m.Combo.SelectedIndex = $i; break } }
    }
    $script:syncing = $false
    Update-TechStatus
}
function Get-TechName([string]$key, [string]$v) {
    $names = @{ dlss = 'NVIDIA DLSS (NVIDIA tab)'; 'dlss-rr' = 'NVIDIA DLSS Ray Reconstruction (NVIDIA tab)'; fsr = 'AMD FSR (AMD tab)'; off = 'off'; default = 'the game''s own' }
    if ($key -eq 'frame_generator') { $names = @{ dlss = 'NVIDIA DLSS (NVIDIA tab)'; skodar = 'Skodar (DLSS through Streamline, NVIDIA tab)'; fsr = 'AMD FSR (AMD tab)'; default = 'the default (DLSS on NVIDIA, else FSR)' } }
    if ($names.ContainsKey($v)) { $names[$v] } else { $v }
}
function Update-TechStatus {
    if (-not $techStatus) { return }
    $up = if ($gameChoices.Contains('upscaler')) { Get-TechName 'upscaler' (Get-GameChoice 'upscaler') } else { '?' }
    $fg = if ($gameChoices.Contains('frame_generator')) { Get-TechName 'frame_generator' (Get-GameChoice 'frame_generator') } else { '?' }
    $xe = if ($choices.Contains('xess_fg') -and (Get-Choice 'xess_fg') -ne 'off') { " - XeSS $((Get-Choice 'xess_fg'))x in its place (Intel tab)" } else { '' }
    $techStatus.Text = "Upscaler: $up`nFrame generator: $fg$xe"
}
# A maker's choice for a shared row: its own values, or "not this maker's" (which, if the row held one
# of this maker's values, puts the game's own back).
function Add-MakerPick([string]$key, [string]$label, [object[]]$own, [string]$none, [string]$hint) {
    if (-not $gameChoices.Contains($key)) { return }
    $list = [System.Collections.Generic.List[object]]::new()
    foreach ($i in $own) { $list.Add($i) }
    $list.Add(@($none, '__none'))
    Add-Label $label ($script:y + 3) ($script:col + 10) 180 | Out-Null
    $c = New-Object System.Windows.Forms.ComboBox
    $c.DropDownStyle = 'DropDownList'
    $c.Location = New-Object System.Drawing.Point(($script:col + 195), $script:y)
    $c.Size = New-Object System.Drawing.Size(340, 24)
    foreach ($i in $list) { [void]$c.Items.Add($i[0]) }
    $c.Tag = $list
    $script:page.Controls.Add($c)
    $values = @($own | ForEach-Object { $_[1] })
    $makerPicks.Add([pscustomobject]@{ Key = $key; Combo = $c; Values = $values })
    $c.Add_SelectedIndexChanged({
        if ($script:syncing) { return }
        $pick = $this
        $m = $makerPicks | Where-Object { $_.Combo -eq $pick } | Select-Object -First 1
        $v = $pick.Tag[$pick.SelectedIndex][1]
        if ($v -eq '__none') { if ((Get-GameChoice $m.Key) -in $m.Values) { Set-GameChoice $m.Key 'default' } }
        else { Set-GameChoice $m.Key $v }
        Sync-MakerPicks
    })
    if ($hint) { Add-Label $hint ($script:y + 27) ($script:col + 10) 525 $true 46 | Out-Null; $script:y += 76 } else { $script:y += 32 }
}

# ---- NVIDIA ----
$top = New-MakerPage 'nvidia' 'NVIDIA'
Add-Heading 'DLSS upscaling'
Add-MakerPick 'upscaler' 'Upscaler' @(@('DLSS', 'dlss'), @('DLSS Ray Reconstruction', 'dlss-rr')) 'Not DLSS (another maker''s, or the game''s own)' 'DLSS upscales the picture; Ray Reconstruction also replaces the game''s ray-tracing denoisers (sharper reflections and lighting, costs more). Render size: Upscaler mode on the Game tab; Ray Reconstruction''s below.'
Add-RowChoice 'rr_mode'
Add-RowChoice 'rr_preset'
Add-Choice 'dlss_preset' 'DLSS model preset' @(@('Default (M)', 'default'), @('K (transformer, best quality)', 'k'), @('J (less ghosting, more flicker)', 'j'), @('L (sharper, costlier)', 'l'), @('M (fast transformer)', 'm')) 'default' 'Which DLSS Super Resolution model runs (NVIDIA''s presets). K is NVIDIA''s quality default, M its Performance default, L its Ultra Performance one.' | Out-Null
Add-Heading 'DLSS frame generation and Reflex'
Add-MakerPick 'frame_generator' 'Frame generator' @(@('DLSS frame generation', 'dlss'), @('Skodar (DLSS through Streamline, larp-dilih''s)', 'skodar')) 'Not DLSS (another maker''s)' 'NVIDIA''s generator: 2x to 4x on RTX 50 (the multiplier is on the Game tab). Skodar: the same model driven as larp-dilih 1.2.3 does, with Streamline''s own swap chain, the game''s camera and its picture without the HUD (fewer torn edges and HUD smears); RTX 40 and 50, taken at the next start, the Streamline row below does not matter for it.'
Add-Choice 'streamline' 'NVIDIA Streamline' @(@('Off: DLSS frame generation through NGX (default)', 'off'), @('On: through Streamline', 'on')) 'off' 'How DLSS frame generation runs. Off (default): through NGX, the tested path. On: through NVIDIA''s Streamline (bin\streamline); it turns Reflex on while it runs, as it needs it. Try it if NGX frame generation paces badly.' | Out-Null
Add-RowChoice 'reflex'
Add-RowChoice 'dlss_mfg_unlock' 'RTX 40 cards: lets DLSS frame generation make 3x and 4x (NVIDIA''s model and Streamline changed in memory; nothing changes if their versions do not match). Needs Streamline on (above). RTX 40 has no hardware pacing past 2x. RTX 50 has it already. From CNF''s larp.'
Add-Label 'The NVIDIA shader heap and the GPU preference are on the Setup tab.' $script:y 10 525 $true 20 | Out-Null
Start-Column 570
$script:y = $top
Add-Heading 'DLSS 5: 3D-Guided Neural Rendering'
Add-Choice 'dlss_nr' 'Neural rendering' @(@('Off', 'off'), @('On', 'on')) 'off' 'NVIDIA''s DLSS 5 model re-lights and re-shades each frame after DLSS (photoreal lighting and materials). Needs DLSS (or DLAA) as the upscaler in F10 and the model added on the Setup tab. RTX 50 by NVIDIA''s word; the FP16 build is for older RTX cards. Costs a lot of GPU time; untested in larp.' | Out-Null
Add-Choice 'dlss_nr_build' 'Model build' @(@('Standard (RTX 50)', 'standard'), @('FP16 (older RTX cards)', 'fp16')) 'standard' '' | Out-Null
Add-Choice 'dlss_nr_intensity' 'Intensity' @(@('1.0 (full)', '1.0'), @('0.75', '0.75'), @('0.5', '0.5'), @('0.25', '0.25')) '1.0' 'How much of the model''s picture is shown over the game''s.' | Out-Null
Add-Choice 'dlss_nr_structure' 'Structure' @(@('0.7 (RTX Remix''s)', '0.7'), @('1.0', '1.0'), @('0.5', '0.5'), @('0.3', '0.3'), @('0', '0')) '0.7' 'How much surface detail and material structure the model adds.' | Out-Null
Add-Choice 'dlss_nr_tone' 'Tone' @(@('0.3 (RTX Remix''s)', '0.3'), @('0.5', '0.5'), @('0.7', '0.7'), @('0.1', '0.1'), @('0', '0')) '0.3' 'How much the model changes local lighting and tone.' | Out-Null
Add-Choice 'dlss_nr_skin' 'Characters' @(@('0.5 (RTX Remix''s)', '0.5'), @('0.3', '0.3'), @('0.7', '0.7'), @('1.0', '1.0'), @('0 (leave faces alone)', '0')) '0.5' 'Structure strength on the characters the model finds (with Auto mask).' | Out-Null
Add-Choice 'dlss_nr_automask' 'Auto mask' $onOff 'on' 'The model finds characters itself and treats them apart.' | Out-Null
Add-Choice 'dlss_nr_model' 'Look' @(@('Model A', 'a'), @('Model B', 'b'), @('Model C', 'c')) 'a' 'NVIDIA''s three appearance models (RTX Remix''s Model A to C).' | Out-Null
Add-Choice 'dlss_nr_network' 'Network' @(@('B: lighter (RTX Remix''s)', 'b'), @('A: full', 'a')) 'b' 'The network size: B costs less GPU time.' | Out-Null

# ---- AMD ----
$top = New-MakerPage 'amd' 'AMD'
Add-Heading 'FSR upscaling'
Add-MakerPick 'upscaler' 'Upscaler' @(, @('FSR (FSR 4 where the card has it, else 3.1)', 'fsr')) 'Not FSR (another maker''s, or the game''s own)' 'AMD''s upscaler; runs on any card. Render size and sharpening: Game tab.'
Add-Heading 'FSR frame generation and Anti-Lag'
Add-MakerPick 'frame_generator' 'Frame generator' @(, @('FSR frame generation', 'fsr')) 'Not FSR (another maker''s)' 'AMD''s generator: one picture between two frames (2x), on any card. Works with either upscaler.'
Add-Choice 'fg_proxy' 'FSR frame generation pacing' @(@('AMD swap chain (no ghosting)', 'on'), @('larp (more frames, some ghosting)', 'off')) 'on' 'How FSR frame generation''s frames are paced: through AMD''s own swap chain (smooth, no ghosting) or by larp (a few frames more, some ghosting at low frame rates). Only while FSR generates the frames.' | Out-Null
Add-Choice 'fsr_fg_version' 'FSR frame generation version' @(@('Auto (newest)', 'default'), @('3.1', '3.1'), @('4.0', '4.0')) 'default' 'Which FSR frame generation runs. Auto takes the newest the card offers. An RX 9000 whose picture goes black with frame generation on: try 3.1.' | Out-Null
Add-RowChoice 'antilag2'
Start-Column 570
$script:y = $top
Add-Heading 'Radeon fixes ("Default" already turns on what the card needs)'
Add-Choice 'heap_first_lane' 'RX 6000 world crash' @(@('Default (on for RX 6000)', 'default'), @('On', 'on'), @('Off', 'off')) 'default' 'RX 6000 (RDNA 2) crashing with "device removed" soon after entering the world: reads texture indices once a wave. Side effect: green water and lights; on RX 7000/9000 only the side effect. Rebuilds all shaders.' | Out-Null
Add-Choice 'heap_nonuniform' 'RX 6000 cutscene crash' @(@('Default (on for RX 6000)', 'default'), @('On', 'on'), @('Off', 'off'), @('Default + indirect light shader', 'default,3e7c51f5a390d0f0')) 'default' 'RX 6000 crashing at the first cutscene or on damage effects. If it still crashes after some minutes, add the indirect light shader. Rebuilds all shaders.' | Out-Null
Add-Choice 'no_live_quads' 'World-entry crash' @(@('Default (3 known shaders)', 'default'), @('Off', 'off'), @('All such shaders (hours)', 'all')) 'default' 'AMD crash 0x887A0006 on entering the world: the pixel shaders named in crash reports are translated in a safer form. All: every such shader, but the AMD driver then builds for hours at the first start.' | Out-Null
Add-Choice 'amd_leave_out' 'RX 9000 mission crashes' @(@('Default (RX 9000)', 'default'), @('Off (draw everything)', 'off'), @('On (also RX 7000)', 'on'), @('Default + second shader', 'default,4cc64e0e379e2541')) 'default' 'RX 9000 crashing in the gun shop, the boat mission and mission cutscenes: leaves out the one effect shader that crashes the driver (a small effect goes missing).' | Out-Null
Add-Choice 'wave_lanes' 'Shader wave width' @(@('Auto (the card''s widest)', 'default'), @('32 (as NVIDIA)', '32'), @('64', '64')) 'default' 'AMD cards run waves of 32 and 64. An RX 9000 whose picture stays black: try 32. Rebuilds all shaders (20 to 30 minutes).' | Out-Null
Add-Choice 'defer_discards' 'Deferred discards (test)' @(@('Off', 'off'), @('On (an hour of building)', 'on')) 'off' 'Another fix for the world-entry crash (upstream pull request 61), only to test; the AMD driver builds for over an hour.' | Out-Null

# ---- Intel ----
$top = New-MakerPage 'intel' 'Intel'
Add-Heading 'XeSS frame generation'
Add-Choice 'xess_fg' 'XeSS frame generation' @(@('Off (DLSS or FSR, as chosen)', 'off'), @('XeSS 2x', '2'), @('XeSS 3x', '3'), @('XeSS 4x', '4')) 'off' 'Intel''s frame generation; runs on any card and is the best choice on Intel Arc. It takes the place of the frame generator chosen on the NVIDIA or AMD tab. Intel''s files are in the package (bin\xess); a package without them downloads them at the first start (77 MB).' | Out-Null
$choices['xess_fg'].Add_SelectedIndexChanged({ Update-TechStatus })
Add-Heading 'Upscaling'
Add-Label 'XeSS upscaling is not in larp yet. On Intel Arc, FSR (AMD tab) upscales well: it runs on any card.' $script:y 10 525 $true 32 | Out-Null
$script:y += 40
Add-Heading 'Intel CPUs'
Add-Label 'Intel CPUs with E-cores that stutter: CPU cores = Free on the Performance tab. Processors without the console''s AMD-only instructions have the busiest of them patched once, at their first use.' $script:y 10 525 $true 46 | Out-Null

# ================= Diagnostics =================
$script:page = New-Page 'Diagnostics'
Start-Column 0
Add-Heading 'Any card: for crash reports and tests'
Add-Choice 'rt_narrow_barriers' 'Ray-tracing barriers' @(@('Narrow (default)', 'on'), @('Wide (to test)', 'off')) 'on' 'Narrow: structure copies wait only on what they wrote (CNF''s larp). Wide: on every write before them, as before; try it if ray-traced shadows or reflections flicker.' | Out-Null
Add-Choice 'interp_f16_fix' '16-bit interpolation fix' @(@('On (default)', 'on'), @('Off (to test)', 'off')) 'on' 'Gimzzy''s fix for blocky smoke, fire and blood. Off only to test a lighting or hair problem; shaders translate again once when changed.' | Out-Null
Add-Choice 'dynamic_depth_bias' 'Shared shadow pipelines' @(@('On (default)', 'on'), @('Off (to test)', 'off')) 'on' 'On: shadow passes with different depth bias share one pipeline (DelusionFix). Off: one each, as before; try it if shadows look misplaced.' | Out-Null
Add-Choice 'audio_priority' 'Audio decoder priority' @(@('Pro Audio (default)', 'on'), @('As before', 'off')) 'on' 'The audio decoder runs time critical in Windows'' Pro Audio class, so it is not starved when every core is busy (crackle at low frame rates). Split audio frames are joined across the game''s buffers and a dry voice waits 50 ms for a refill. From DelusionFix.' | Out-Null
Add-Choice 'plane_composite' 'Picture and HUD in one draw' @(@('On (default)', 'on'), @('Off (to test)', 'off')) 'on' 'Draws the picture and the HUD over it in one pass at each present instead of two (DelusionFix). Off only to test a HUD problem.' | Out-Null
Add-Choice 'guards' 'Stability guards' @(@('On (default)', 'on'), @('Off (to test a problem)', 'off')) 'on' 'Hang and crash guards and the copy group, from a public larp smoothness patch via CNF''s larp: a stuck lookup bounded, a record set kept under its limit, card waits timed, a panic in a hook caught, small copies from standing heaps and made ahead, lists sent as each is ready.' | Out-Null
Add-Choice 'gpu_debug' 'GPU crash data' @(@('Off', 'off'), @('On', 'on')) 'off' 'Records how far the card came, so a "device removed" crash names the shader in logs\play.log. Costs speed: on only to send a crash log (Zip logs).' | Out-Null
Add-Choice 'fg_hudless' 'Frame generation without HUD' @(@('Off', 'off'), @('On (HUD does not ghost)', 'on')) 'off' 'Generated frames are made from the picture without the HUD, so the HUD does not smear. One crash report at a cutscene with it on (RX 9000).' | Out-Null
Add-Choice 'leave_out' 'Shaders left out' @(, @('None', 'none')) 'none' 'Shader hashes from a crash log to skip, to test a crash: written in options.ini as leave_out = hash,hash.' | Out-Null
Add-Choice 'mesh_counts' 'Mesh counts' @(@('Default', 'default'), @('Exact', 'exact')) 'default' 'Exact mesh shader output counts, to test geometry spikes. Rebuilds the mesh shaders.' | Out-Null
Add-Choice 'byte_views' 'Byte views' @(@('Default', 'default'), @('Off', 'off')) 'default' 'Off only to test: buffers read as bytes through typed views.' | Out-Null
Add-Choice 'shader_replace' 'Shader replacements' $onOff 'on' 'Hand-fixed shaders shipped in bin\shader-replace (water, faces, effects). Off only to test.' | Out-Null
Add-Choice 'audio_reverb' 'Audio reverb' $onOff 'on' 'The game''s convolution reverb. Off saves some CPU.' | Out-Null
Add-Choice 'audio_gain' 'Audio gain' @(@('Default', 'default'), @('0.5', '0.5'), @('1.5', '1.5'), @('2', '2')) 'default' 'Louder or quieter than the game''s own mix.' | Out-Null

# ================= Controls =================
$script:page = New-Page 'Controls'
$keysPage = $script:page
# What each pad control does in GTA VI, by control scheme: on foot, and in a vehicle.
$actions = @{
    default = @{
        LT = @('Aim', 'Brake / reverse'); RT = @('Shoot', 'Accelerate'); LB = @('Holster (hold: weapon wheel)', 'Aim from the car')
        RB = @('Cover', 'Shoot from the car'); A = @('Jump / climb', 'Handbrake'); B = @('Crouch (hold: rest)', 'Headlights')
        X = @('Melee', 'Plane: yaw left'); Y = @('Interact / enter', 'Exit vehicle'); LS = @('Run (twice: sprint)', 'Horn / nitrous')
        RS = @('Look behind', 'Look behind'); View = @('Map', 'Map'); Menu = @('Pause', 'Pause')
        DpadUp = @('Phone', 'Phone'); DpadDown = @('Objective / minimap', 'Objective / minimap'); DpadLeft = @('Radio', 'Left indicator')
        DpadRight = @('Detonate (hold: partner)', 'Right indicator'); StickMouse = @('Stick gestures', 'Hot-wire / hijack: circle the mouse'); Move = @('Move', 'Steer'); Look = @('Camera', 'Camera'); Sprint = @('Run, sprint (LS)', '-')
    }
}
# The right stick's movement is the mouse, through the game's own look (1:1, on foot, aiming and in
# vehicles): the Look rows are only for keys as well (a plane's pitch and roll with Vehicle keys on).
$actions.default.Look = @('Camera: the mouse (1:1)', 'Camera: the mouse; plane: pitch/roll keys')
$actions.classic = @{}
foreach ($k in $actions.default.Keys) { $actions.classic[$k] = $actions.default[$k] }
$actions.classic.A = @('Run / sprint', 'Handbrake'); $actions.classic.X = @('Jump / climb', 'Plane: yaw left')
$actions.classic.B = @('Melee', 'Headlights'); $actions.classic.LS = @('Crouch', 'Horn / nitrous'); $actions.classic.Sprint = @('-', '-')

$rows = @(
    @('MoveUp', 'Left stick up', 'Move'), @('MoveDown', 'Left stick down', 'Move'), @('MoveLeft', 'Left stick left', 'Move'), @('MoveRight', 'Left stick right', 'Move'),
    @('Sprint', 'Sprint key', 'Sprint'),
    @('StickMouse', 'Mouse as sticks (hold)', 'StickMouse'),
    @('RT', 'RT', 'RT'), @('LT', 'LT', 'LT'), @('RB', 'RB', 'RB'), @('LB', 'LB', 'LB'),
    @('A', 'A', 'A'), @('B', 'B', 'B'), @('X', 'X', 'X'), @('Y', 'Y', 'Y'),
    @('LS', 'Left stick click', 'LS'), @('RS', 'Right stick click', 'RS'),
    @('View', 'View', 'View'), @('Menu', 'Menu', 'Menu'),
    @('DpadUp', 'D-pad up', 'DpadUp'), @('DpadDown', 'D-pad down', 'DpadDown'), @('DpadLeft', 'D-pad left', 'DpadLeft'), @('DpadRight', 'D-pad right', 'DpadRight'),
    @('LookUp', 'Right stick up (extra keys)', 'Look'), @('LookDown', 'Right stick down (extra keys)', 'Look'), @('LookLeft', 'Right stick left (extra keys)', 'Look'), @('LookRight', 'Right stick right (extra keys)', 'Look')
)

$rowNames = @($rows | ForEach-Object { $_[0] })
function Read-Bindings([string]$file) {
    $b = @{ _scheme = 'default' }
    if (-not (Test-Path -LiteralPath $file)) { return $b }
    foreach ($line in Get-Content -LiteralPath $file) {
        if ($line -match '^\s*#\s*Scheme\s*=\s*(\w+)') { $b._scheme = $Matches[1].ToLowerInvariant(); continue }
        $t = ($line -split '#', 2)[0].Trim()
        if (-not $t -or $t -notmatch '=') { continue }
        $k, $v = $t -split '=', 2
        $k = $k.Trim(); $v = $v.Trim()
        # (A control on several lines keeps all their keys; the hashtable ignores case, as bindings.ini does.)
        if ($b.ContainsKey($k) -and $k -in $rowNames) { $b[$k] = $b[$k] + ', ' + $v } else { $b[$k] = $v }
    }
    $b
}

Add-Label 'Mouse and keyboard, as bindings.ini. Turn it on on the Game tab. Several keys: separate with commas. Keys: letters, digits, Space, Enter, Esc, Tab, Shift, Ctrl, Alt, Backspace, Up, Down, Left, Right, Mouse1 to Mouse5, WheelUp, WheelDown.' 8 10 1120 $true 34 | Out-Null
Add-Label 'In-game control scheme' 49 10 150 | Out-Null
$cScheme = New-Object System.Windows.Forms.ComboBox
$cScheme.DropDownStyle = 'DropDownList'
$cScheme.Location = New-Object System.Drawing.Point(160, 46)
$cScheme.Size = New-Object System.Drawing.Size(220, 24)
[void]$cScheme.Items.Add('Default (GTA VI''s own)'); [void]$cScheme.Items.Add('Classic (GTA V-like)')
$keysPage.Controls.Add($cScheme)
$bPreset = New-Object System.Windows.Forms.Button
$bPreset.Text = 'Load the scheme''s keys'
$bPreset.Location = New-Object System.Drawing.Point(388, 45)
$bPreset.Size = New-Object System.Drawing.Size(160, 26)
$keysPage.Controls.Add($bPreset)
Add-Label 'Pick the scheme set in the game (Settings > Controls); its keys match it.' 50 560 560 $true | Out-Null

$grid = New-Object System.Windows.Forms.DataGridView
$grid.Location = New-Object System.Drawing.Point(10, 80)
$grid.Size = New-Object System.Drawing.Size(560, 380)
$grid.AllowUserToAddRows = $false; $grid.AllowUserToDeleteRows = $false; $grid.AllowUserToResizeRows = $false
$grid.RowHeadersVisible = $false
$grid.SelectionMode = 'CellSelect'
$grid.BackgroundColor = [System.Drawing.SystemColors]::Window
$grid.RowTemplate.Height = 22
foreach ($c in @(@('Pad', 'Controller', 118), @('Foot', 'On foot', 150), @('Car', 'In a vehicle', 120), @('Keys', 'Keys', 150))) {
    $gc = New-Object System.Windows.Forms.DataGridViewTextBoxColumn
    $gc.Name = $c[0]; $gc.HeaderText = $c[1]; $gc.Width = $c[2]
    $gc.SortMode = 'NotSortable'
    $gc.ReadOnly = $c[0] -ne 'Keys'
    if ($gc.ReadOnly) { $gc.DefaultCellStyle.ForeColor = [System.Drawing.Color]::DimGray }
    [void]$grid.Columns.Add($gc)
}
$grid.Columns['Pad'].DefaultCellStyle.ForeColor = [System.Drawing.Color]::Black
foreach ($r in $rows) { [void]$grid.Rows.Add($r[1], '', '', '') }
$keysPage.Controls.Add($grid)

# The settings of bindings.ini
$sy = 468
Add-Label 'Mouse look speed' ($sy + 3) 10 110 | Out-Null
$nSens = New-Object System.Windows.Forms.NumericUpDown
$nSens.DecimalPlaces = 3; $nSens.Increment = 0.05; $nSens.Minimum = 0.1; $nSens.Maximum = 10
# 1.000: the default speed; 2.000 twice as fast.
$nSens.Location = New-Object System.Drawing.Point(120, $sy); $nSens.Size = New-Object System.Drawing.Size(70, 24)
$keysPage.Controls.Add($nSens)
Add-Label 'Aim speed' ($sy + 3) 205 65 | Out-Null
$tAim = New-Object System.Windows.Forms.TextBox
$tAim.Location = New-Object System.Drawing.Point(272, $sy); $tAim.Size = New-Object System.Drawing.Size(55, 24)
$keysPage.Controls.Add($tAim)
Add-Label '(empty: as look)' ($sy + 3) 330 100 $true | Out-Null
Add-Label 'Sprint' ($sy + 3) 435 40 | Out-Null
$cSprint = New-Object System.Windows.Forms.ComboBox
$cSprint.DropDownStyle = 'DropDownList'
$cSprint.Location = New-Object System.Drawing.Point(478, $sy); $cSprint.Size = New-Object System.Drawing.Size(92, 24)
$sprintModes = @(@('Click twice', 'double'), @('Click once', 'click'), @('Hold stick', 'holdls'), @('Tap A', 'tapa'), @('Hold A', 'holda'))
foreach ($m in $sprintModes) { [void]$cSprint.Items.Add($m[0]) }
$keysPage.Controls.Add($cSprint)
$sy += 32
function New-Check([string]$text, [int]$left, [int]$width) {
    $c = New-Object System.Windows.Forms.CheckBox
    $c.Text = $text
    $c.Location = New-Object System.Drawing.Point($left, $sy); $c.Size = New-Object System.Drawing.Size($width, 22)
    $keysPage.Controls.Add($c)
    $c
}
$kInvert = New-Check 'Invert Y' 10 80
$kNative = New-Check '1:1 aim (native)' 95 120
$kMenu = New-Check 'Mouse in menus and map' 220 165
$kVehicle = New-Check 'Vehicle keys (W/S throttle, mouse shoots)' 390 270
$sy += 28
Add-Label 'The right stick is the mouse: it turns the camera 1:1 through the game''s own look, on foot and in vehicles (no stick emulation, so its rows need no keys). F2 frees the pointer. Vehicle keys: in a car W/S are throttle and brake, the mouse buttons shoot; flying, A/D yaw and the look keys pitch and roll.' $sy 10 560 $true 48 | Out-Null

# The controller, drawn beside the keys: each control's action in the chosen scheme and the keys bound to it.
$pad = New-Object System.Windows.Forms.Panel
$pad.Location = New-Object System.Drawing.Point(585, 80)
$pad.Size = New-Object System.Drawing.Size(555, 480)
$pad.BackColor = [System.Drawing.Color]::White
$pad.BorderStyle = 'FixedSingle'
$keysPage.Controls.Add($pad)

function Get-Scheme { if ($cScheme.SelectedIndex -eq 1) { 'classic' } else { 'default' } }
function Get-GridKeys([string]$name) {
    for ($i = 0; $i -lt $rows.Count; $i++) { if ($rows[$i][0] -eq $name) { return [string]$grid.Rows[$i].Cells['Keys'].Value } }
    ''
}
function Update-Actions {
    $a = $actions[(Get-Scheme)]
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $act = $a[$rows[$i][2]]
        $grid.Rows[$i].Cells['Foot'].Value = $act[0]
        $grid.Rows[$i].Cells['Car'].Value = $act[1]
    }
    $pad.Invalidate()
}
function Set-BindingsView($b) {
    $cScheme.SelectedIndex = if ($b._scheme -eq 'classic') { 1 } else { 0 }
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $grid.Rows[$i].Cells['Keys'].Value = [string]$b[$rows[$i][0]]
    }
    $s = 1.0; if ($b.Sensitivity) { [double]::TryParse($b.Sensitivity, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$s) | Out-Null }
    # A value under 0.2 is from an older bindings.ini (the stick's speed, 0.045 the default): as a multiplier.
    if ($s -lt 0.2) { $s = $s / 0.045 }
    $nSens.Value = [decimal][Math]::Round([Math]::Min(10, [Math]::Max(0.1, $s)), 3)
    $tAim.Text = [string]$b.AimSensitivity
    $mode = if ($b.SprintMode) { $b.SprintMode.ToLowerInvariant() } elseif ($b._scheme -eq 'classic') { 'click' } else { 'double' }
    if ($mode -eq 'twice') { $mode = 'double' } elseif ($mode -eq 'hold') { $mode = 'holdls' } elseif ($mode -eq 'tap') { $mode = 'tapa' }
    $cSprint.SelectedIndex = [Math]::Max(0, [array]::IndexOf(@($sprintModes | ForEach-Object { $_[1] }), $mode))
    $flag = { param($v, $d) if ($null -eq $v -or $v -eq '') { $d } else { $v -match '^(1|on|true|yes)$' } }
    $kInvert.Checked = & $flag $b.InvertY $false
    $kNative.Checked = & $flag $b.NativeAim $true
    $kMenu.Checked = & $flag $b.MenuMouse $true
    $kVehicle.Checked = & $flag $b.VehicleKeys $true
    $script:stickBoth = if (& $flag $b.StickMouseBoth $false) { 'on' } else { 'off' }
    Update-Actions
}
$keyNames = '^([A-Za-z0-9]|Space|Enter|Esc|Tab|Shift|Ctrl|Alt|Backspace|Up|Down|Left|Right|Mouse[1-5]|WheelUp|WheelDown|0x[0-9A-Fa-f]{1,2})$'
function Save-Keys {
    $scheme = Get-Scheme
    $lines = [System.Collections.Generic.List[string]]::new()
    $lines.Add("# Scheme = $scheme")
    $lines.Add("# Mouse and keyboard for GTA VI's $(if ($scheme -eq 'classic') { 'Classic' } else { 'Default' }) control scheme. Written by the launcher's Controls tab;")
    $lines.Add('# one line per pad control: control = key, key, ...  (# starts a comment). Read at the start of the game.')
    $aim = $tAim.Text.Trim()
    if ($aim -and $aim -notmatch '^[0-9]*\.?[0-9]+$') { throw "Aim speed: not a number: $aim" }
    $lines.Add('Sensitivity = ' + $nSens.Value.ToString([Globalization.CultureInfo]::InvariantCulture))
    if ($aim) { $lines.Add("AimSensitivity = $aim") }
    $lines.Add('InvertY = ' + $(if ($kInvert.Checked) { 'on' } else { 'off' }))
    $lines.Add('NativeAim = ' + $(if ($kNative.Checked) { 'on' } else { 'off' }))
    $lines.Add('MenuMouse = ' + $(if ($kMenu.Checked) { 'on' } else { 'off' }))
    $lines.Add('VehicleKeys = ' + $(if ($kVehicle.Checked) { 'on' } else { 'off' }))
    $lines.Add('StickMouseBoth = ' + $script:stickBoth)
    $lines.Add('SprintMode = ' + $sprintModes[[Math]::Max(0, $cSprint.SelectedIndex)][1])
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $keys = @(([string]$grid.Rows[$i].Cells['Keys'].Value) -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
        $bad = @($keys | Where-Object { $_ -notmatch $keyNames })
        if ($bad.Count) { throw "$($rows[$i][1]): not a key: $($bad -join ', ')" }
        if ($keys.Count) { $lines.Add("$($rows[$i][0]) = " + ($keys -join ', ')) }
    }
    Set-Content -Path $bindFile -Value $lines -Encoding ascii
}
$bPreset.Add_Click({
    $p = Join-Path $presetDir "$(Get-Scheme).ini"
    if (Test-Path -LiteralPath $p) { Set-BindingsView (Read-Bindings $p) }
})
$cScheme.Add_SelectedIndexChanged({ Update-Actions })
$grid.Add_CellEndEdit({ $pad.Invalidate() })

$pad.Add_Paint({
    param($sender, $e)
    $g = $e.Graphics
    $g.SmoothingMode = 'AntiAlias'
    $g.TextRenderingHint = 'ClearTypeGridFit'
    $a = $actions[(Get-Scheme)]
    $body = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(222, 224, 228))
    $dark = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(70, 72, 78))
    $line = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(150, 150, 155)), 1
    $f1 = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Bold)
    $f2 = New-Object System.Drawing.Font('Segoe UI', 8)
    $grey = [System.Drawing.Brushes]::DimGray
    $blue = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(0, 90, 170))
    $cx = 277; $cy = 230
    # body: two grips and the middle
    $g.FillEllipse($body, $cx - 120, $cy - 70, 130, 200)
    $g.FillEllipse($body, $cx - 10, $cy - 70, 130, 200)
    $g.FillRectangle($body, $cx - 70, $cy - 70, 140, 100)
    # triggers and bumpers
    $g.FillRectangle($dark, $cx - 100, $cy - 108, 46, 22); $g.FillRectangle($dark, $cx + 54, $cy - 108, 46, 22)
    $g.FillRectangle($dark, $cx - 108, $cy - 80, 66, 12); $g.FillRectangle($dark, $cx + 42, $cy - 80, 66, 12)
    # sticks, d-pad, small buttons
    $ls = @(($cx - 70), ($cy - 25)); $rs = @(($cx + 35), ($cy + 25)); $dp = @(($cx - 35), ($cy + 25))
    $g.FillEllipse($dark, $ls[0] - 17, $ls[1] - 17, 34, 34); $g.FillEllipse($dark, $rs[0] - 17, $rs[1] - 17, 34, 34)
    $g.FillRectangle($dark, $dp[0] - 6, $dp[1] - 18, 12, 36); $g.FillRectangle($dark, $dp[0] - 18, $dp[1] - 6, 36, 12)
    $view = @(($cx - 18), ($cy - 38)); $menu = @(($cx + 18), ($cy - 38))
    $g.FillEllipse($dark, $view[0] - 6, $view[1] - 6, 12, 12); $g.FillEllipse($dark, $menu[0] - 6, $menu[1] - 6, 12, 12)
    $fx = $cx + 70; $fy = $cy - 25
    $face = @{
        Y = @($fx, ($fy - 20), [System.Drawing.Color]::FromArgb(230, 180, 0))
        X = @(($fx - 20), $fy, [System.Drawing.Color]::FromArgb(30, 110, 220))
        B = @(($fx + 20), $fy, [System.Drawing.Color]::FromArgb(210, 40, 40))
        A = @($fx, ($fy + 20), [System.Drawing.Color]::FromArgb(40, 160, 60))
    }
    foreach ($k in $face.Keys) {
        $br = New-Object System.Drawing.SolidBrush $face[$k][2]
        $g.FillEllipse($br, $face[$k][0] - 9, $face[$k][1] - 9, 18, 18)
        $g.DrawString($k, $f1, [System.Drawing.Brushes]::White, $face[$k][0] - 5, $face[$k][1] - 8)
        $br.Dispose()
    }
    $moveKeys = (@('MoveUp', 'MoveLeft', 'MoveDown', 'MoveRight') | ForEach-Object { Get-GridKeys $_ } | Where-Object { $_ }) -join ' '
    $sprintKeys = Get-GridKeys 'Sprint'
    # callouts: label, pad control, the point on the pad, left or right side, row
    $callouts = @(
        @('LT', 'LT', ($cx - 77), ($cy - 97), 'L', 0), @('LB', 'LB', ($cx - 75), ($cy - 74), 'L', 1),
        @('View', 'View', $view[0], $view[1], 'L', 2), @('LS', 'LS', $ls[0], $ls[1], 'L', 3),
        @('Left stick', 'Move', ($ls[0] - 17), $ls[1], 'L', 4),
        @('D-pad up', 'DpadUp', $dp[0], ($dp[1] - 16), 'L', 5), @('D-pad left', 'DpadLeft', ($dp[0] - 16), $dp[1], 'L', 6),
        @('D-pad down', 'DpadDown', $dp[0], ($dp[1] + 16), 'L', 7), @('D-pad right', 'DpadRight', ($dp[0] + 16), $dp[1], 'L', 8),
        @('RT', 'RT', ($cx + 77), ($cy - 97), 'R', 0), @('RB', 'RB', ($cx + 75), ($cy - 74), 'R', 1),
        @('Menu', 'Menu', $menu[0], $menu[1], 'R', 2), @('Y', 'Y', $face.Y[0], $face.Y[1], 'R', 3),
        @('B', 'B', $face.B[0], $face.B[1], 'R', 4), @('X', 'X', $face.X[0], $face.X[1], 'R', 5),
        @('A', 'A', $face.A[0], $face.A[1], 'R', 6), @('RS', 'RS', $rs[0], $rs[1], 'R', 7),
        @('Right stick', 'Look', ($rs[0] + 17), $rs[1], 'R', 8)
    )
    foreach ($c in $callouts) {
        $act = $a[$c[1]]
        $keys = switch ($c[1]) { 'Move' { $moveKeys } 'Look' { 'Mouse' } default { Get-GridKeys $c[1] } }
        if ($c[1] -eq 'LS' -and $sprintKeys -and (Get-Scheme) -eq 'default') { $keys = ($keys, "$sprintKeys (sprint key)" | Where-Object { $_ }) -join ', ' }
        $ty = 12 + $c[5] * 50
        if ($c[4] -eq 'L') { $tx = 6; $ax = 140 } else { $tx = 418; $ax = 414 }
        $g.DrawLine($line, $ax, $ty + 8, $c[2], $c[3])
        $g.DrawString("$($c[0]): $($act[0])", $f1, [System.Drawing.Brushes]::Black, (New-Object System.Drawing.RectangleF($tx, $ty, 134, 16)))
        $g.DrawString("car: $($act[1])", $f2, $grey, (New-Object System.Drawing.RectangleF($tx, ($ty + 15), 134, 15)))
        if ($keys) { $g.DrawString($keys, $f2, $blue, (New-Object System.Drawing.RectangleF($tx, ($ty + 29), 134, 15))) }
    }
    $g.DrawString("GTA VI $(if ((Get-Scheme) -eq 'classic') { 'Classic' } else { 'Default' }) layout. Black: on foot, grey: in a vehicle, blue: your keys.", $f2, $grey, 120, 458)
    $body.Dispose(); $dark.Dispose(); $line.Dispose(); $f1.Dispose(); $f2.Dispose(); $blue.Dispose()
})

$initial = if (Test-Path -LiteralPath $bindFile) { $bindFile } else { Join-Path $presetDir 'default.ini' }
Set-BindingsView (Read-Bindings $initial)

# ================= tab order and the makers' warnings =================
$order = @('Setup', 'Game', 'Display', 'NVIDIA', 'AMD', 'Intel', 'In-game (F10)', 'Performance', 'Diagnostics', 'Controls')
$pages = @($tabs.TabPages | ForEach-Object { $_ })
$tabs.TabPages.Clear()
foreach ($n in $order) { foreach ($pg in $pages) { if ($pg.Text -eq $n) { [void]$tabs.TabPages.Add($pg) } } }
foreach ($pg in $pages) { if ($pg.Text -notin $order) { [void]$tabs.TabPages.Add($pg) } }
$warned = @{}
$tabs.Add_SelectedIndexChanged({
    $pg = $tabs.SelectedTab
    if (-not $pg -or -not $makerTabs.ContainsKey($pg.Text)) { return }
    $maker = $makerTabs[$pg.Text]
    if (-not $mine -or $maker -eq $mine -or $warned.ContainsKey($maker)) { return }
    $warned[$maker] = $true
    [System.Windows.Forms.MessageBox]::Show("These are the options for $($makerName[$maker]) cards, and this PC has $gpu.`n`nThey stay available, but most do nothing on your card and some (the fixes) can cost long shader rebuilds or break the picture. Your card's options are on the $(@{ nvidia = 'NVIDIA'; amd = 'AMD'; intel = 'Intel' }[$mine]) tab.", 'larp frontier', 'OK', 'Warning') | Out-Null
})
Sync-MakerPicks

# ================= buttons =================
$by = 616
function Save-Choices {
    try { Save-Keys } catch { [System.Windows.Forms.MessageBox]::Show("Controls: $($_.Exception.Message)", 'larp frontier') | Out-Null; return $false }
    $values = [ordered]@{}
    foreach ($k in $choices.Keys) { if ($k -ne '_console') { $values[$k] = Get-Choice $k } }
    # The game's settings: only rows changed here, so a value F10 wrote meanwhile is not overwritten.
    $game = [ordered]@{}
    foreach ($k in $gameChoices.Keys) { $v = Get-GameChoice $k; if ($v -ne $gameChoices[$k].AccessibleName) { $game[$k] = $v } }
    try {
        if ($game.Count -gt 0) {
            Write-GameSettings $gameIni $game
            foreach ($k in $game.Keys) { $gameChoices[$k].AccessibleName = $game[$k] }
        }
    } catch { [System.Windows.Forms.MessageBox]::Show("settings.ini: $($_.Exception.Message)", 'larp frontier') | Out-Null; return $false }
    try {
        Write-Options $values
        Set-Content -Path $state -Value (Get-Choice '_console') -Encoding ascii
    } catch { [System.Windows.Forms.MessageBox]::Show("options.ini: $($_.Exception.Message)", 'larp frontier') | Out-Null; return $false }
    return $true
}
function Start-Game([string]$which) {
    if (-not (Save-Choices)) { return }
    $dir = Get-GameDir
    if (-not ($dir -and (Test-GameDir $dir))) {
        $tabs.SelectedIndex = 0
        [System.Windows.Forms.MessageBox]::Show('Choose the game''s folder on the Setup tab first.', 'larp frontier') | Out-Null
        return
    }
    if (-not $NoStart) {
        $cmd = if ($which -eq 's') { 'series-s.cmd' } else { 'series-x.cmd' }
        Start-Process -FilePath (Join-Path $Root $cmd) -WorkingDirectory $Root
    }
    $form.Close()
}
function Add-Button([string]$text, [int]$left, [int]$width, [scriptblock]$click) {
    $b = New-Object System.Windows.Forms.Button
    $b.Text = $text
    $b.Location = New-Object System.Drawing.Point($left, $by)
    $b.Size = New-Object System.Drawing.Size($width, 32)
    $b.Add_Click($click)
    $form.Controls.Add($b)
    $b
}
Add-Button 'Open logs folder' 10 120 {
    $dir = Join-Path $Root 'logs'
    New-Item -ItemType Directory -Force $dir | Out-Null
    Start-Process explorer.exe $dir
} | Out-Null
Add-Button 'Zip logs for a report' 136 140 {
    # logs\*.log, options.ini, bindings.ini and the game's settings in one zip, the Windows user name taken out
    $tmp = Join-Path $env:TEMP ('larp-logs-' + [guid]::NewGuid().ToString('n'))
    New-Item -ItemType Directory -Force $tmp | Out-Null
    $files = @(Get-ChildItem (Join-Path $Root 'logs') -Filter *.log -ErrorAction SilentlyContinue)
    $files += @(Get-Item (Join-Path $Root 'options.ini'), $bindFile -ErrorAction SilentlyContinue)
    $files += @(Get-ChildItem (Join-Path $Root 'data') -Recurse -Include settings.ini, crashes.log -ErrorAction SilentlyContinue)
    foreach ($f in $files) {
        $text = [IO.File]::ReadAllText($f.FullName)
        $text = $text.Replace("\Users\$env:USERNAME", '\Users\<user>').Replace("/Users/$env:USERNAME", '/Users/<user>')
        [IO.File]::WriteAllText((Join-Path $tmp $f.Name), $text)
    }
    $made = Join-Path $Root ('larp-logs-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.zip')
    if ($files.Count -gt 0) {
        Compress-Archive -Path (Join-Path $tmp '*') -DestinationPath $made -Force
        Start-Process explorer.exe "/select,`"$made`""
    } else {
        [System.Windows.Forms.MessageBox]::Show('No logs yet: start the game once.', 'larp frontier') | Out-Null
    }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
} | Out-Null
Add-Button 'Save' ($W - 440) 90 { if (Save-Choices) { [System.Windows.Forms.MessageBox]::Show('Saved to options.ini, bindings.ini and the game''s settings.ini.', 'larp frontier') | Out-Null } } | Out-Null
$startX = Add-Button 'Start (Series X)' ($W - 344) 160 { Start-Game 'x' }
Add-Button 'Start (Series S)' ($W - 178) 160 { Start-Game 's' } | Out-Null

Update-Status
Update-Ultra
$form.AcceptButton = $startX
$form.Add_Shown({ $form.Activate(); if (-not ((Get-GameDir) -and (Test-GameDir (Get-GameDir)))) { $tabs.SelectedIndex = 0 } else { $tabs.SelectedIndex = 1 } })
$form.ClientSize = New-Object System.Drawing.Size($W, ($by + 44))
[void]$form.ShowDialog()
