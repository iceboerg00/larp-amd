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
$form.Text = 'larp-amd launcher'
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
        Add-Label $hint ($script:y + 26) ($script:col + 195) 340 $true 46 | Out-Null
        $script:y += 74
    } else { $script:y += 32 }
    $choices[$key] = $c
    $c
}
function Get-Choice([string]$key) { $c = $choices[$key]; $c.Tag[$c.SelectedIndex][1] }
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
    $status['streamline'].Text = if (Test-Streamline) { 'Downloaded (bin\streamline)' } elseif ($isNvidia) { 'Not downloaded: frame generation goes through NGX' } else { 'Not needed (no NVIDIA card)' }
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

# ================= Game =================
$script:page = New-Page 'Game'
Start-Column 0
Add-Heading 'Start'
$consoles = @(@('Xbox Series X (best picture, 12 GB+ video memory)', 'x'), @('Xbox Series S (for cards with 8 GB)', 's'))
$cConsole = Add-Choice '_console' 'Console' $consoles $console 'Ultrawide and 16:10 sizes need the Series X.'
Add-Choice 'frame_rate' 'Game frame rate' @(@('30 (the game''s own)', '30'), @('40', '40'), @('60', '60')) '60' 'What the game simulates at. Frame generation multiplies what is shown.' | Out-Null
$caps = @(@($(if ($autoCap) { "Auto: $autoCap fps (your $refresh Hz monitor, keeps VRR)" } else { 'Auto (from the primary monitor''s refresh)' }), 'auto'), @('Off', 'off'))
foreach ($n in 60, 72, 90, 116, 120, 138, 141, 144, 157, 165, 224, 240) { $caps += , @("$n fps", "$n") }
Add-Choice 'frame_cap' 'Frame cap (shown frames)' $caps 'auto' 'Refresh - Refresh x Refresh / 3600, under the monitor''s refresh so G-Sync/FreeSync stays on. Uses Reflex''s limiter when Reflex is on.' | Out-Null
Add-Choice 'darner_mouse' 'Mouse and keyboard' @(@('Off (gamepad)', 'off'), @('On (keys from the Controls tab)', 'on')) 'off' 'Gimzzy''s: 1:1 mouse camera and aim, mouse in menus and on the map. F2 frees the pointer.' | Out-Null
Add-Choice 'precompile' 'Precompile before start' $onOff 'on' 'Builds the shaders earlier runs used before the game starts (only after an update or a change).' | Out-Null

Start-Column 570
Add-Heading 'Frame generation and latency'
Add-Choice 'xess_fg' 'Intel XeSS frame generation' @(@('Off (use F10''s DLSS or FSR)', 'off'), @('XeSS 2x', '2'), @('XeSS 3x', '3'), @('XeSS 4x', '4')) 'off' 'Any card. Takes the place of the one in F10. First start downloads Intel''s files (77 MB).' | Out-Null
Add-Choice 'streamline' 'NVIDIA Streamline' $onOff 'on' $(if ($isNvidia) { 'DLSS frame generation through Streamline (download it on the Setup tab). Off: through NGX.' } else { 'NVIDIA cards only; ignored on this card.' }) | Out-Null
Add-Choice 'antilag2' 'AMD Anti-Lag 2' @(@('Choose in the game (F10)', 'menu'), @('On', 'on'), @('Off', 'off')) 'menu' $(if ($isAmd) { 'Lower input lag on AMD cards. Pauses itself while frame generation runs.' } else { 'AMD cards only.' }) | Out-Null
Add-Choice 'fg_proxy' 'FSR frame generation pacing' @(@('AMD swap chain (no ghosting)', 'on'), @('larp (more frames, some ghosting)', 'off')) 'on' '' | Out-Null
Add-Choice 'fsr_fg_version' 'FSR frame generation version' @(@('Auto (newest)', 'default'), @('3.1', '3.1'), @('4.0', '4.0')) 'default' 'RX 9000 with a black picture under frame generation: try 3.1.' | Out-Null
$script:y += 8
Add-Label 'In the game: F10 opens larp''s menu (upscaler, DLSS/DLAA/Ray Reconstruction quality, frame generation, Reflex). F9 shows frame rate and memory. F7 first person.' $script:y 580 540 $true 48 | Out-Null

# ================= Display =================
$script:page = New-Page 'Display'
Start-Column 0
Add-Heading 'Resolution and ultrawide'
$sizes = @(@('The game''s setting (F10)', 'default'), @("This monitor ($monitor)", 'monitor'),
    @('3840x2160 (16:9)', '3840x2160'), @('2560x1440 (16:9)', '2560x1440'), @('1920x1080 (16:9)', '1920x1080'),
    @('2560x1080 (21:9 ultrawide)', '2560x1080'), @('3440x1440 (21:9 ultrawide)', '3440x1440'), @('3840x1600 (21:9 ultrawide)', '3840x1600'), @('5120x2160 (21:9 ultrawide)', '5120x2160'),
    @('3840x1080 (32:9 super ultrawide)', '3840x1080'), @('5120x1440 (32:9 super ultrawide)', '5120x1440'), @('7680x2160 (32:9 super ultrawide)', '7680x2160'),
    @('1920x1200 (16:10)', '1920x1200'), @('2560x1600 (16:10)', '2560x1600'), @('2880x1800 (16:10)', '2880x1800'), @('3840x2400 (16:10)', '3840x2400'))
Add-Choice 'resolution' 'Output resolution' $sizes 'default' 'The ultrawide fix: 21:9 and 32:9 fill the screen (no black bars, wider view); menus and the HUD stay 16:9 in the middle. Series X only.' | Out-Null
Add-Choice 'borderless' 'Borderless fullscreen' @(@('The game''s setting (F10, Alt+Enter)', 'menu'), @('On', 'on'), @('Off (window)', 'off')) 'menu' '' | Out-Null
Add-Choice 'prompts' 'Button prompts' @(@('Auto (PlayStation when a DualSense/DS4 is in)', 'auto'), @('Xbox', 'xbox'), @('PlayStation', 'playstation'), @('Keyboard keys', 'keys')) 'auto' 'Which buttons the game''s hints show.' | Out-Null
Start-Column 570
Add-Heading 'Camera'
Add-Choice 'vehicle_camera' 'Driving camera' @(@('The game''s setting (F10)', 'menu'), @('Auto (re-centres 1.5 s after the mouse)', 'auto'), @('Never re-centre', 'off'), @('The game''s own', 'on')) 'menu' 'Gimzzy''s auto-centre, for mouse players. Game build 1.0.2.1.' | Out-Null
$ultra = Add-Label '' ($script:y + 10) 580 540 $true 60
function Update-Ultra {
    $v = Get-Choice 'resolution'; if ($v -eq 'monitor') { $v = $monitor }
    $ultra.Text = if ($v -match '^(\d+)x(\d+)$' -and ([double]$Matches[1] / [double]$Matches[2]) -gt 1.9) {
        if ((Get-Choice '_console') -eq 's') { 'The chosen size is ultrawide: it needs the Series X (Game tab). As a Series S the game keeps its own size.' }
        else { 'Ultrawide on. If the HUD looks wrong, choose a 16:9 size here; nothing else changes.' }
    } else { '' }
}
$choices['resolution'].Add_SelectedIndexChanged({ Update-Ultra })
$cConsole.Add_SelectedIndexChanged({ Update-Ultra })

# ================= Performance =================
$script:page = New-Page 'Performance'
Start-Column 0
Add-Heading 'CPU and shader building (all on is right for most PCs)'
Add-Choice 'compile_async' 'Build shaders in the background' $onOff 'on' 'New pipelines are built on other threads; a draw waits only when it must.' | Out-Null
Add-Choice 'cull_first' 'Visible shaders first' $onOff 'on' 'Pipelines the frame is waiting on are built before the rest.' | Out-Null
Add-Choice 'threads_auto' 'Thread pools by CPU' $onOff 'on' 'Worker counts from the CPU''s fast cores instead of fixed ones.' | Out-Null
Add-Choice 'compile_threads' 'Shader build threads' @(@('Default (3/4 of the CPU)', 'default'), @('Max (all of the CPU)', 'max'), @('8', '8'), @('4', '4')) 'default' '' | Out-Null
Add-Choice 'cpu_cores' 'CPU cores' @(@('Fast cores (default)', 'fast'), @('Free (Windows decides)', 'free'), @('The game''s own', 'title')) 'fast' 'Intel CPUs with E-cores and stutter: try Free.' | Out-Null
Add-Choice 'pipeline_hold' 'Start waits for' @(@('All shaders (default)', 'all'), @('Only those drawn before (faster)', 'drawn')) 'all' 'Faster to the menu; the rest is built while you play.' | Out-Null
Add-Choice 'pipeline_wait' 'Pipeline wait' @(@('Full (always right)', 'full'), @('8 ms (smoother)', '8'), @('4 ms (smoothest)', '4')) 'full' 'Short stutters while driving: try 8 ms. Something can be missing for a frame.' | Out-Null
Start-Column 570
Add-Heading 'Fast paths (turn one off only to test a problem)'
Add-Choice 'opt_fast_heap_tables' 'Fast heap tables' $onOff 'on' '' | Out-Null
Add-Choice 'opt_copy_batch' 'Copy batching' $onOff 'on' '' | Out-Null
Add-Choice 'opt_view_mirror' 'Descriptor view mirror' $onOff 'on' '' | Out-Null
Add-Choice 'opt_list_reuse' 'Command list reuse' $onOff 'on' '' | Out-Null
Add-Choice 'opt_release_held' 'Release held memory' $onOff 'on' '' | Out-Null
Add-Choice 'opt_window_clip' 'Clip GPU-owned windows' $onOff 'on' 'CPU reads of memory only the GPU writes are cut short.' | Out-Null
Add-Choice 'stream_budget' 'Streaming budget' @(@('The game''s own', 'default'), @('5000 MB', '5000'), @('4000 MB', '4000'), @('3000 MB', '3000'), @('2000 MB', '2000')) 'default' 'For a card whose memory fills (VRAM row of F9). Too low and textures pop.' | Out-Null

# ================= AMD and Intel fixes =================
$script:page = New-Page 'Troubleshooting'
Start-Column 0
$t = Add-Label 'Change these only to fix a problem, one at a time. "Default" is chosen for your card automatically. Most changes here build all shaders again at the next start.' 12 10 1100 $true
$script:y = 40
Add-Heading 'AMD Radeon crash fixes'
Add-Choice 'heap_first_lane' 'RX 6000 crash fix' @(@('Default (on for RX 6000)', 'default'), @('On', 'on'), @('Off', 'off')) 'default' 'Device removed soon after entering the world on RX 6000. Can tint water green on RX 7000/9000.' | Out-Null
Add-Choice 'heap_nonuniform' 'RX 6000 cutscene fix' @(@('Default (on for RX 6000)', 'default'), @('On', 'on'), @('Off', 'off'), @('Default + indirect light shader', 'default,3e7c51f5a390d0f0')) 'default' 'First cutscene and damage effects crash on RX 6000.' | Out-Null
Add-Choice 'no_live_quads' 'World-entry crash fix' @(@('Default (3 shaders on AMD)', 'default'), @('Off', 'off'), @('All (hours of compiling)', 'all')) 'default' 'Crash 0x887A0006 on entering the world.' | Out-Null
Add-Choice 'amd_leave_out' 'RX 9000 mission crash fix' @(@('Default (RX 9000)', 'default'), @('Off (draw everything)', 'off'), @('On (also RX 7000)', 'on'), @('Default + second shader', 'default,4cc64e0e379e2541')) 'default' 'Gun shop, boat mission and cutscene crashes.' | Out-Null
Add-Choice 'defer_discards' 'Deferred discards (test)' @(@('Off', 'off'), @('On (over an hour of compiling)', 'on')) 'off' '' | Out-Null
Add-Choice 'wave_lanes' 'Shader wave width' @(@('Auto', 'default'), @('32 (as NVIDIA)', '32'), @('64', '64')) 'default' 'RX 9000 whose picture stays black: try 32.' | Out-Null
Start-Column 570
$script:y = 40
Add-Heading 'Everyone'
Add-Choice 'gpu_debug' 'GPU crash data' @(@('Off', 'off'), @('On', 'on')) 'off' 'Device removed: turn on, play until it crashes, then Zip logs for a report.' | Out-Null
Add-Choice 'fg_hudless' 'Frame generation without HUD' @(@('Off', 'off'), @('On (HUD does not ghost)', 'on')) 'off' '' | Out-Null
Add-Choice 'leave_out' 'Shaders left out' @(, @('None', 'none')) 'none' 'Hashes from logs\play.log go in options.ini (leave_out = ...).' | Out-Null
Add-Choice 'mesh_counts' 'Mesh counts' @(@('Default', 'default'), @('Exact', 'exact')) 'default' '' | Out-Null
Add-Choice 'byte_views' 'Byte views' @(@('Default', 'default'), @('Off', 'off')) 'default' '' | Out-Null
Add-Choice 'shader_replace' 'Shader replacements' $onOff 'on' '' | Out-Null
Add-Choice 'audio_reverb' 'Audio reverb' $onOff 'on' '' | Out-Null
Add-Choice 'audio_gain' 'Audio gain' @(@('Default', 'default'), @('0.5', '0.5'), @('1.5', '1.5'), @('2', '2')) 'default' '' | Out-Null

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
        DpadRight = @('Detonate (hold: partner)', 'Right indicator'); Move = @('Move', 'Steer'); Look = @('Camera', 'Camera'); Sprint = @('Run, sprint (LS)', '-')
    }
}
$actions.classic = @{}
foreach ($k in $actions.default.Keys) { $actions.classic[$k] = $actions.default[$k] }
$actions.classic.A = @('Run / sprint', 'Handbrake'); $actions.classic.X = @('Jump / climb', 'Plane: yaw left')
$actions.classic.B = @('Melee', 'Headlights'); $actions.classic.LS = @('Crouch', 'Horn / nitrous'); $actions.classic.Sprint = @('-', '-')

$rows = @(
    @('MoveUp', 'Left stick up', 'Move'), @('MoveDown', 'Left stick down', 'Move'), @('MoveLeft', 'Left stick left', 'Move'), @('MoveRight', 'Left stick right', 'Move'),
    @('Sprint', 'Sprint key', 'Sprint'),
    @('RT', 'RT', 'RT'), @('LT', 'LT', 'LT'), @('RB', 'RB', 'RB'), @('LB', 'LB', 'LB'),
    @('A', 'A', 'A'), @('B', 'B', 'B'), @('X', 'X', 'X'), @('Y', 'Y', 'Y'),
    @('LS', 'Left stick click', 'LS'), @('RS', 'Right stick click', 'RS'),
    @('View', 'View', 'View'), @('Menu', 'Menu', 'Menu'),
    @('DpadUp', 'D-pad up', 'DpadUp'), @('DpadDown', 'D-pad down', 'DpadDown'), @('DpadLeft', 'D-pad left', 'DpadLeft'), @('DpadRight', 'D-pad right', 'DpadRight'),
    @('LookUp', 'Right stick up (keys)', 'Look'), @('LookDown', 'Right stick down (keys)', 'Look'), @('LookLeft', 'Right stick left (keys)', 'Look'), @('LookRight', 'Right stick right (keys)', 'Look')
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
$nSens.DecimalPlaces = 3; $nSens.Increment = 0.005; $nSens.Minimum = 0.005; $nSens.Maximum = 0.5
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
Add-Label 'F2 frees the mouse pointer and takes it back. Vehicle keys: in a car W and S are RT and LT, the mouse buttons RB and LB; flying, A/D yaw and the look keys pitch and roll.' $sy 10 560 $true 34 | Out-Null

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
    $s = 0.045; if ($b.Sensitivity) { [double]::TryParse($b.Sensitivity, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$s) | Out-Null }
    $nSens.Value = [decimal][Math]::Min(0.5, [Math]::Max(0.005, $s))
    $tAim.Text = [string]$b.AimSensitivity
    $mode = if ($b.SprintMode) { $b.SprintMode.ToLowerInvariant() } elseif ($b._scheme -eq 'classic') { 'click' } else { 'double' }
    if ($mode -eq 'twice') { $mode = 'double' } elseif ($mode -eq 'hold') { $mode = 'holdls' } elseif ($mode -eq 'tap') { $mode = 'tapa' }
    $cSprint.SelectedIndex = [Math]::Max(0, [array]::IndexOf(@($sprintModes | ForEach-Object { $_[1] }), $mode))
    $flag = { param($v, $d) if ($null -eq $v -or $v -eq '') { $d } else { $v -match '^(1|on|true|yes)$' } }
    $kInvert.Checked = & $flag $b.InvertY $false
    $kNative.Checked = & $flag $b.NativeAim $true
    $kMenu.Checked = & $flag $b.MenuMouse $true
    $kVehicle.Checked = & $flag $b.VehicleKeys $true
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

# ================= buttons =================
$by = 616
function Save-Choices {
    try { Save-Keys } catch { [System.Windows.Forms.MessageBox]::Show("Controls: $($_.Exception.Message)", 'larp-amd') | Out-Null; return $false }
    $values = [ordered]@{}
    foreach ($k in $choices.Keys) { if ($k -ne '_console') { $values[$k] = Get-Choice $k } }
    try {
        Write-Options $values
        Set-Content -Path $state -Value (Get-Choice '_console') -Encoding ascii
    } catch { [System.Windows.Forms.MessageBox]::Show("options.ini: $($_.Exception.Message)", 'larp-amd') | Out-Null; return $false }
    return $true
}
function Start-Game([string]$which) {
    if (-not (Save-Choices)) { return }
    $dir = Get-GameDir
    if (-not ($dir -and (Test-GameDir $dir))) {
        $tabs.SelectedIndex = 0
        [System.Windows.Forms.MessageBox]::Show('Choose the game''s folder on the Setup tab first.', 'larp-amd') | Out-Null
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
        [System.Windows.Forms.MessageBox]::Show('No logs yet: start the game once.', 'larp-amd') | Out-Null
    }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
} | Out-Null
Add-Button 'Save' ($W - 440) 90 { if (Save-Choices) { [System.Windows.Forms.MessageBox]::Show('Saved to options.ini and bindings.ini.', 'larp-amd') | Out-Null } } | Out-Null
$startX = Add-Button 'Start (Series X)' ($W - 344) 160 { Start-Game 'x' }
Add-Button 'Start (Series S)' ($W - 178) 160 { Start-Game 's' } | Out-Null

Update-Status
Update-Ultra
$form.AcceptButton = $startX
$form.Add_Shown({ $form.Activate(); if (-not ((Get-GameDir) -and (Test-GameDir (Get-GameDir)))) { $tabs.SelectedIndex = 0 } else { $tabs.SelectedIndex = 1 } })
$form.ClientSize = New-Object System.Drawing.Size($W, ($by + 44))
[void]$form.ShowDialog()
