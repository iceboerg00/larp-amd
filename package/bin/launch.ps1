# Starts the game with the program in this folder, in its window, and waits for it to end. Started by
# series-x.cmd (the game sees an Xbox Series X), series-s.cmd (which passes -SeriesS) and the launcher's
# Start buttons; -Intro keeps the game's intro video.
#
# The game's folder is read from game-dir.txt (the launcher's Setup tab or configure.cmd writes it), the
# options from options.ini, the keys from bindings.ini, all in the package's folder, at each launch. The
# shader cache, the game's saves and settings, and the log stay there too: cache\, data\, logs\play.log
# (written anew at each launch).
param([switch]$Intro, [switch]$SeriesS)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: open launcher.cmd and choose the game folder on its Setup tab (or run configure.cmd)' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: choose the game folder again on the launcher's Setup tab" }

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps its default here.
# Each option: default, the values it takes (a regex), and what to say when it is not one of them.
$hex = '[0-9a-f]{16}'
$spec = [ordered]@{
    # 4.5's
    frame_rate      = @('menu', '^(menu|30|40|60|72|90|100|120|144|165|180|240|300)$', 'menu, 30, 40, 60, 72, 90, 100, 120, 144, 165, 180, 240 or 300')
    stream_budget   = @('default', '^(default|[1-9][0-9]{0,6})$', 'default or a number of MB (as 2000)')
    wave_lanes      = @('default', '^(default|32|64)$', 'default, 32 or 64')
    darner_mouse    = @('off', '^(off|on)$', 'off or on')
    fsr_fg_version  = @('default', '^(default|3\.1|4\.0)$', 'default, 3.1 or 4.0')
    gpu_debug       = @('off', '^(off|on)$', 'off or on')
    mesh_counts     = @('default', '^(default|exact)$', 'default or exact')
    heap_first_lane = @('default', '^(default|on|off)$', 'default, on or off')
    audio_gain      = @('default', '^(default|[0-4](\.[0-9]+)?)$', 'default or a number from 0 to 4 (as 0.5)')
    audio_reverb    = @('on', '^(on|off)$', 'on or off')
    byte_views      = @('default', '^(default|off)$', 'default or off')
    shader_replace  = @('on', '^(on|off)$', 'on or off')
    pipeline_wait   = @('full', '^(full|[1-9][0-9]?)$', 'full or a number of milliseconds (as 8)')
    cpu_cores       = @('fast', '^(fast|free|title)$', 'fast, free or title')
    compile_threads = @('default', '^(default|low|medium|high|max|[1-9]|[12][0-9]|3[0-2])$', 'default, max or a number from 1 to 32')
    leave_out       = @('none', "^(none|$hex(,$hex)*)$", 'none or shader hashes of 16 hex digits separated by commas')
    fg_hudless      = @('off', '^(off|on)$', 'off or on')
    heap_nonuniform = @('default', "^(default|off|on|(default,)?$hex(,$hex)*)$", 'default, on, off or shader hashes')
    no_live_quads   = @('default', "^(default|off|all|$hex(,$hex)*)$", 'default, off, all or shader hashes')
    amd_leave_out   = @('default', "^(default|off|on|((default|on),)?$hex(,$hex)*)$", 'default, off, on or shader hashes')
    defer_discards  = @('off', '^(off|on)$', 'off or on')
    pipeline_hold   = @('all', '^(all|drawn)$', 'all or drawn')
    fg_proxy        = @('on', '^(off|on)$', 'off or on')
    antilag2        = @('menu', '^(menu|off|on)$', 'menu, off or on')
    xess_fg         = @('off', '^(off|2|3|4)$', 'off, 2, 3 or 4')
    # this package's
    resolution      = @('default', '^(default|monitor|[1-9][0-9]{2,4}x[1-9][0-9]{2,4})$', 'default, monitor or a size as 3440x1440')
    frame_pacing    = @('cap', '^(smooth|cap)$', 'cap or smooth')
    weather         = @('off', '^(off|classic)$', 'off or classic')
    aim_vignette    = @('on', '^(on|off)$', 'on or off')
    lens_flare      = @('on', '^(on|off)$', 'on or off')
    pad_hides_cursor = @('on', '^(on|off)$', 'on or off')
    ds_triggers     = @('auto', '^(auto|off)$', 'auto or off')
    ds_haptics      = @('auto', '^(auto|off)$', 'auto or off')
    ds_lightbar     = @('game', '^(game|off|red|amber|magenta|white|#?[0-9a-fA-F]{6})$', 'game, off, a colour name or RRGGBB')
    guards          = @('on', '^(on|off)$', 'on or off')
    first_draw      = @('off', '^(on|off)$', 'on or off')
    lumasharpen     = @('off', '^(off|[0-2](\.[0-9]+)?|3)$', 'off or a strength from 0 to 3')
    vibrance        = @('off', '^(off|-?(0(\.[0-9]+)?|1))$', 'off or a number from -1 to 1')
    kept_auto_cap   = @('on', '^(on|off)$', 'on or off')
    audio_priority  = @('on', '^(on|off)$', 'on or off')
    plane_composite = @('on', '^(on|off)$', 'on or off')
    memory_saver    = @('on', '^(on|off)$', 'on or off')
    rt_narrow_barriers = @('on', '^(on|off)$', 'on or off')
    interp_f16_fix  = @('on', '^(on|off)$', 'on or off')
    dynamic_depth_bias = @('on', '^(on|off)$', 'on or off')
    monitor         = @('primary', '^(primary|[1-9]|\\\\\.\\display[0-9]+)$', 'primary, a number (1, 2, ...) or a device name as \\.\DISPLAY2')
    borderless      = @('menu', '^(menu|on|off)$', 'menu, on or off')
    prompts         = @('auto', '^(auto|xbox|playstation|keys)$', 'auto, xbox, playstation or keys')
    vehicle_camera  = @('menu', '^(menu|on|auto|off)$', 'menu, on, auto or off')
    frame_cap       = @('auto', '^(auto|off|[1-9][0-9]{1,2}(\.[0-9]+)?)$', 'auto, off or a number of frames a second')
    precompile      = @('on', '^(on|off)$', 'on or off')
    streamline      = @('off', '^(on|off)$', 'on or off')
    compile_async   = @('on', '^(on|off)$', 'on or off')
    cull_first      = @('on', '^(on|off)$', 'on or off')
    threads_auto    = @('on', '^(on|off)$', 'on or off')
    opt_fast_heap_tables = @('on', '^(on|off)$', 'on or off')
    opt_copy_batch  = @('on', '^(on|off)$', 'on or off')
    opt_view_mirror = @('on', '^(on|off)$', 'on or off')
    opt_list_reuse  = @('on', '^(on|off)$', 'on or off')
    opt_release_held = @('on', '^(on|off)$', 'on or off')
    opt_window_clip = @('on', '^(on|off)$', 'on or off')
    kept_textures   = @('default', '^(default|[1-9][0-9]{2,5})$', 'default or a number of MB (as 4096)')
    dlss_preset     = @('default', '^(default|j|k|l|m)$', 'default, j, k, l or m')
    dlss_nr         = @('off', '^(off|on)$', 'off or on')
    dlss_nr_build   = @('standard', '^(standard|fp16)$', 'standard or fp16')
    dlss_nr_intensity = @('1.0', '^(0(\.[0-9]+)?|1(\.0+)?)$', 'a number from 0 to 1')
    dlss_nr_structure = @('0.7', '^(0(\.[0-9]+)?|1(\.0+)?)$', 'a number from 0 to 1')
    dlss_nr_tone    = @('0.3', '^(0(\.[0-9]+)?|1(\.0+)?)$', 'a number from 0 to 1')
    dlss_nr_skin    = @('0.5', '^(0(\.[0-9]+)?|1(\.0+)?)$', 'a number from 0 to 1')
    dlss_nr_model   = @('a', '^(a|b|c)$', 'a, b or c')
    dlss_nr_network = @('b', '^(a|b)$', 'a or b')
    dlss_nr_automask = @('on', '^(on|off)$', 'on or off')
    hdr             = @('off', '^(off|on)$', 'off or on')
    hdr_paper_white = @('150', '^([89][0-9]|[1-4][0-9]{2}|500)$', 'a number of nits from 80 to 500')
    hdr_tonemap     = @('renodrt', '^(renodrt|aces|dice|reinhard|game|off)$', 'renodrt, aces, dice, reinhard, game or off')
    hdr_max_nits    = @('display', '^(display|[2-9][0-9]{2}|[1-9][0-9]{3}|10000)$', 'display or a number of nits from 200 to 10000')
    card_budget     = @('default', '^(default|[1-9][0-9]{3,5})$', 'default or a number of MB (as 16384)')
    vram_limit      = @('menu', '^(menu|off|90|85|80|75|70|65|60|55|50)$', 'menu, off or a share from 50 to 90 (as 80)')
}
# Options earlier packages wrote that no longer do anything: read and passed over.
$gone = @('opt_null_skip')
$ini = Join-Path $here 'options.ini'
# Options the game's settings file (F10) now owns: moved there once, so F10 can change them again.
. (Join-Path $bin 'gamesettings.ps1')
# A first start: the game at 60 frames a second, as the launcher always ran it (its console cap is 30).
if (-not (Test-Path -LiteralPath (Get-GameSettingsPath $here))) { Write-GameSettings (Get-GameSettingsPath $here) ([ordered]@{ frame_rate = '60' }) }
foreach ($m in Move-OptionsToGame $ini (Get-GameSettingsPath $here)) { Write-Host "options.ini: $m moved to the game's settings (data\7952987A\settings.ini, F10)" }
$opt = @{}
foreach ($k in $spec.Keys) { $opt[$k] = $spec[$k][0] }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($k -in $gone) { continue }
        if ($null -eq $v -or -not $spec.Contains($k)) { throw "${ini}: not an option: $line" }
        if ($v -notmatch $spec[$k][1]) { throw "${ini}: $k is $($spec[$k][2]), not $v" }
        $opt[$k] = $v
    }
}

# Intel XeSS frame generation: Intel's own SDK release, fetched once into bin\xess when xess_fg asks for it
# (pinned and checked against its SHA-256) where the package has no bin\xess (release packages ship it). Only
# its two DLLs and the licence.
$XessUrl = 'https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip'
$XessSha = '88B8A373F30E33F3558A77A93E634F11B8132FC3047EA1A8EDEEAD32B8471990'
function Get-Xess {
    $dir = Join-Path $bin 'xess'
    if ((Test-Path (Join-Path $dir 'libxess_fg.dll')) -and (Test-Path (Join-Path $dir 'libxell.dll'))) { return $true }
    $tmp = Join-Path $env:TEMP "larp-xess-$(Get-Random)"
    try {
        New-Item -ItemType Directory -Force $tmp, $dir | Out-Null
        $zip = Join-Path $tmp 'xess.zip'
        Write-Host "Intel XeSS: downloading Intel's SDK once (77 MB) from github.com/intel/xess ..."
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest $XessUrl -OutFile $zip -UseBasicParsing -TimeoutSec 900
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $XessSha) { throw 'the download is not Intel''s file (hash mismatch)' }
        Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $tmp 'x')
        foreach ($f in 'libxess_fg.dll', 'libxell.dll') { Copy-Item -LiteralPath (Join-Path $tmp "x\bin\$f") $dir -Force }
        Copy-Item -LiteralPath (Join-Path $tmp 'x\LICENSE.txt') (Join-Path $dir 'LICENSE-XeSS.txt') -Force
        $true
    } catch {
        Write-Host "Intel XeSS: not downloaded ($($_.Exception.Message)); this run uses the frame generation of F10."
        $false
    } finally { if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue } }
}
$xess = $opt['xess_fg'] -ne 'off' -and (Get-Xess)

# The output size. "monitor": the primary monitor's own size, in real pixels (not scaled by Windows' text size).
$resolution = $opt['resolution']
if ($resolution -eq 'monitor') {
    try {
        Add-Type -Namespace LarpLaunch -Name Dpi -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
        [void][LarpLaunch.Dpi]::SetProcessDPIAware()
        Add-Type -AssemblyName System.Windows.Forms
        # The monitor chosen in the launcher (Display tab), else the primary one.
        $screen = [System.Windows.Forms.Screen]::PrimaryScreen
        $all = [System.Windows.Forms.Screen]::AllScreens
        if ($opt['monitor'] -match '^[1-9]$' -and [int]$opt['monitor'] -le $all.Count) { $screen = $all[[int]$opt['monitor'] - 1] }
        elseif ($opt['monitor'] -ne 'primary') { $found = $all | Where-Object { $_.DeviceName -ieq $opt['monitor'] } | Select-Object -First 1; if ($found) { $screen = $found } }
        $b = $screen.Bounds
        $resolution = "$($b.Width)x$($b.Height)"
    } catch { $resolution = 'default' }
}
# The title's own sizes; any other (ultrawide, 16:10) is listed in place of one of its modes, as a Series X only.
$listed = @('3840x2160', '2560x1440', '1920x1080', '1664x936', '1280x720')
if ($resolution -ne 'default' -and $resolution -notin $listed) {
    if ($SeriesS) {
        Write-Host "resolution: $resolution needs the Xbox Series X (series-x.cmd); this run keeps the game's setting"
        $resolution = 'default'
    } else {
        $w, $h = $resolution -split 'x' | ForEach-Object { [double]$_ }
        Write-Host ("resolution: {0} ({1:N2}:1); the interface stays 16:9 in the middle" -f $resolution, ($w / $h))
    }
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_OPTIONS_INI = $ini
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
if ($opt['wave_lanes'] -ne 'default') { $env:LARP_HOST_MAX_WAVE = $opt['wave_lanes'] }
# Mouse and keyboard: Gimzzy's (keys, sensitivity and sprint from bindings.ini).
if ($opt['darner_mouse'] -eq 'on') {
    $bindings = Join-Path $here 'bindings.ini'
    if (Test-Path -LiteralPath $bindings) {
        $env:LARP_MNK = '1'
        $env:LARP_MNK_BINDINGS = $bindings
    } else {
        Write-Host 'mouse and keyboard: no bindings.ini; open the launcher''s Controls tab and save a layout'
    }
}
if ($opt['fsr_fg_version'] -ne 'default') { $env:LARP_FSR_FG_VERSION = $opt['fsr_fg_version'] }
if ($opt['gpu_debug'] -eq 'on') { $env:LARP_D3D12_DRED = '1' }
if ($opt['pipeline_wait'] -ne 'full') { $env:LARP_PIPELINE_WAIT_MS = $opt['pipeline_wait'] }
if ($opt['cpu_cores'] -ne 'fast') { $env:LARP_CORES = $opt['cpu_cores'] }
if ($opt['compile_threads'] -ne 'default') { $env:LARP_PRELOAD_THREADS = $opt['compile_threads'] }
if ($opt['leave_out'] -ne 'none') { $env:LARP_LEAVE_OUT = $opt['leave_out'] }
if ($opt['fg_hudless'] -eq 'off') { $env:LARP_FG_HUDLESS = '0' }
if ($opt['heap_nonuniform'] -ne 'default') { $env:LARP_HEAP_NONUNIFORM = $opt['heap_nonuniform'] }
if ($opt['mesh_counts'] -eq 'exact') { $env:LARP_MESH_COUNTS = 'exact' }
if ($opt['no_live_quads'] -eq 'off') { $env:LARP_NO_LIVE_QUADS = '0' }
elseif ($opt['no_live_quads'] -ne 'default') { $env:LARP_NO_LIVE_QUADS = $opt['no_live_quads'] }
if ($opt['amd_leave_out'] -ne 'default') { $env:LARP_AMD_LEAVE_OUT = $opt['amd_leave_out'] }
if ($opt['defer_discards'] -eq 'on') { $env:LARP_DEFER_DISCARDS = '1' }
if ($opt['pipeline_hold'] -eq 'drawn') { $env:LARP_PIPELINE_HOLD = 'drawn' }
if ($opt['fg_proxy'] -eq 'on') { $env:LARP_FSR_FG_PROXY = '1' }
if ($xess) { $env:LARP_XESS_FG = $opt['xess_fg']; $env:LARP_XESS_PATH = Join-Path $bin 'xess' }
if ($opt['heap_first_lane'] -eq 'on') { $env:LARP_HEAP_FIRST_LANE = '1' }
if ($opt['heap_first_lane'] -eq 'off') { $env:LARP_HEAP_FIRST_LANE = '0' }
if ($opt['audio_gain'] -ne 'default') { $env:LARP_DSP_GAIN = $opt['audio_gain'] }
if ($opt['audio_reverb'] -eq 'off') { $env:LARP_DSP_CONVOLVE = '0' }
if ($opt['byte_views'] -eq 'off') { $env:LARP_BYTE_VIEWS = '0' }
if ($opt['shader_replace'] -eq 'off') { $env:LARP_SHADER_REPLACE = '0' }
# A size the game's settings list is set there (F10); only the monitor's own size, when it is not one, is fixed here.
if ($resolution -ne 'default') {
    if ($resolution -in $GameSizes) { Write-GameSettings (Get-GameSettingsPath $here) ([ordered]@{ resolution = $resolution }) }
    else { $env:LARP_RESOLUTION = $resolution }
}
if ($opt['prompts'] -ne 'auto') { $env:LARP_PROMPTS = $opt['prompts'] }
$env:LARP_FRAME_CAP = $opt['frame_cap']
if ($opt['frame_pacing'] -eq 'smooth') { $env:LARP_FRAME_PACING = 'smooth' }
# CNF's title patches (each checks the title's bytes first): the stuck weather, the aiming / speed
# vignette, the lens flare; and the cursor hidden in fullscreen while a pad plays.
if ($opt['weather'] -eq 'classic') { $env:LARP_WEATHER = 'classic' }
if ($opt['aim_vignette'] -eq 'off') { $env:LARP_NO_AIM_VIGNETTE = '1' }
if ($opt['lens_flare'] -eq 'off') { $env:LARP_NO_LENS_FLARE = '1' }
if ($opt['pad_hides_cursor'] -eq 'off') { $env:LARP_PAD_HIDES_CURSOR = '0' }
# PS5 controller (larp 1.2.0 via CNF's larp): adaptive triggers, haptics and the light bar,
# on by themselves while a PlayStation pad is connected.
if ($opt['ds_triggers'] -eq 'off') { $env:LARP_DS_TRIGGERS = '0' }
if ($opt['ds_haptics'] -eq 'off') { $env:LARP_DS_HAPTICS = '0' }
if ($opt['ds_lightbar'] -ne 'game') { $env:LARP_DS_LIGHTBAR = $opt['ds_lightbar'] }
# The stability guards and the copy group (cnf-extras via CNF's larp), on by default in larp.exe.
if ($opt['guards'] -eq 'off') { $env:LARP_DEFAULTS = 'off' }
# larp-dilih 1.2.3 (GIMZZY): pipelines made at once in play; memory saver and write-combined keep.
if ($opt['first_draw'] -eq 'on') { $env:LARP_FIRST_DRAW = '1' }
# DelusionFix 1.6.0: picture pass, small-card texture cap, audio decoder, one-draw present.
if ($opt['lumasharpen'] -ne 'off') { $env:LARP_LUMASHARPEN = $opt['lumasharpen'] }
if ($opt['vibrance'] -ne 'off') { $env:LARP_VIBRANCE = $opt['vibrance'] }
if ($opt['kept_auto_cap'] -eq 'off') { $env:LARP_KEPT_AUTO_CAP = '0' }
if ($opt['audio_priority'] -eq 'off') { $env:LARP_AUDIO_PRIORITY = '0' }
if ($opt['plane_composite'] -eq 'off') { $env:LARP_PLANE_COMPOSITE = '0' }
if ($opt['memory_saver'] -eq 'off') { $env:LARP_MEMORY_SAVER = 'off'; $env:LARP_WC_KEEP = '0' }
# Switches for an A/B on a picture problem.
if ($opt['rt_narrow_barriers'] -eq 'off') { $env:LARP_RT_NARROW_BARRIERS = '0' }
if ($opt['interp_f16_fix'] -eq 'off') { $env:LARP_INTERP_F16_FIX = '0' }
if ($opt['dynamic_depth_bias'] -eq 'off') { $env:LARP_DYNAMIC_DEPTH_BIAS = '0' }
# The monitor the game opens on (its refresh sets the frame cap's auto).
if ($opt['monitor'] -ne 'primary') { $env:LARP_MONITOR = $opt['monitor'] }
# Streamline's swap chain and Intel's cannot both be the swap chain: XeSS frame generation, asked
# for, goes without Streamline.
if ($opt['streamline'] -eq 'off' -or $xess) { $env:LARP_STREAMLINE = '0' }
if ($opt['compile_async'] -eq 'off') { $env:LARP_COMPILE_ASYNC = '0' }
if ($opt['cull_first'] -eq 'off') { $env:LARP_CULL_FIRST = '0' }
if ($opt['threads_auto'] -eq 'off') { $env:LARP_THREADS_AUTO = '0' }
if ($opt['opt_fast_heap_tables'] -eq 'off') { $env:LARP_FAST_HEAP_TABLES = '0' }
if ($opt['opt_copy_batch'] -eq 'off') { $env:LARP_OPT_COPY_BATCH = '0' }
if ($opt['opt_view_mirror'] -eq 'off') { $env:LARP_OPT_VIEW_MIRROR = '0' }
if ($opt['opt_list_reuse'] -eq 'off') { $env:LARP_OPT_LIST_REUSE = '0' }
if ($opt['opt_release_held'] -eq 'off') { $env:LARP_OPT_RELEASE_HELD = '0' }
if ($opt['opt_window_clip'] -eq 'off') { $env:LARP_OPT_WINDOW_CLIP = '0' }
if ($opt['kept_textures'] -ne 'default') { $env:LARP_KEPT_MIPS_MB = $opt['kept_textures'] }
if ($opt['dlss_preset'] -ne 'default') { $env:LARP_DLSS_PRESET = $opt['dlss_preset'] }
# HDR10: the game's HDR mode and its HDR menu show only with it (Windows' HDR must be on too).
if ($opt['hdr'] -eq 'on') {
    $env:LARP_HDR = '1'
    $env:LARP_HDR_PAPER_WHITE = $opt['hdr_paper_white']
    if ($opt['hdr_max_nits'] -ne 'display') { $env:LARP_HDR_MAX_NITS = $opt['hdr_max_nits'] }
    # Tone mapping before the HUD (hdr-larp, native; crate larp-gpu tonemap): RenoDRT unless chosen.
    if ($opt['hdr_tonemap'] -ne 'renodrt') { $env:LARP_HDR_TONEMAP = $opt['hdr_tonemap'] }
}
# DLSS 5 neural rendering: the model the launcher's Setup tab put in bin\dlssnr\<build>, copied to the
# model folder (bin\dlss) where NGX looks; a .rar there is unpacked with Windows' tar first.
if ($opt['dlss_nr'] -eq 'on') {
    $nrDir = Join-Path $bin "dlssnr\$($opt['dlss_nr_build'])"
    $nrDll = Join-Path $nrDir 'nvngx_dlssnr.dll'
    if (-not (Test-Path -LiteralPath $nrDll)) {
        $rar = Get-ChildItem -LiteralPath $nrDir -Filter *.rar -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($rar) {
            Write-Host "DLSS 5: unpacking $($rar.Name) ..."
            & tar.exe -xf $rar.FullName -C $nrDir
            $found = Get-ChildItem -LiteralPath $nrDir -Recurse -Filter 'nvngx_dlssnr*.dll' | Select-Object -First 1
            if ($found -and $found.FullName -ne $nrDll) { Copy-Item -LiteralPath $found.FullName $nrDll -Force }
        }
    }
    $target = Join-Path $bin 'dlss\nvngx_dlssnr.dll'
    if (Test-Path -LiteralPath $nrDll) {
        $have = Get-Item -LiteralPath $target -ErrorAction SilentlyContinue
        $want = Get-Item -LiteralPath $nrDll
        if (-not $have -or $have.Length -ne $want.Length) { Copy-Item -LiteralPath $nrDll $target -Force }
        $env:LARP_DLSS_NR = '1'
        $env:LARP_DLSS_NR_INTENSITY = $opt['dlss_nr_intensity']
        $env:LARP_DLSS_NR_STRUCTURE = $opt['dlss_nr_structure']
        $env:LARP_DLSS_NR_TONE = $opt['dlss_nr_tone']
        $env:LARP_DLSS_NR_SKIN = $opt['dlss_nr_skin']
        $env:LARP_DLSS_NR_MODEL = @{ a = '0'; b = '1'; c = '2' }[$opt['dlss_nr_model']]
        $env:LARP_DLSS_NR_PRESET = $opt['dlss_nr_network']
        $env:LARP_DLSS_NR_AUTOMASK = $(if ($opt['dlss_nr_automask'] -eq 'on') { '1' } else { '0' })
    } else {
        Write-Host "DLSS 5: no model in $nrDir (the launcher's Setup tab: Add DLSS 5 model); this run is without it"
    }
}

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
# The two runs before this one are kept: play-1.log (the last) and play-2.log.
if (Test-Path -LiteralPath $log) {
    $one = Join-Path $logs 'play-1.log'
    if (Test-Path -LiteralPath $one) { Move-Item -LiteralPath $one (Join-Path $logs 'play-2.log') -Force }
    Move-Item -LiteralPath $log $one -Force
}

# logs\system.log: the hardware and Windows of this PC, for bug reports (no user or machine names).
try {
    $gpu = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Basic|Virtual|Remote' }
    $cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
    $os = Get-CimInstance Win32_OperatingSystem
    $sys = @(
        "graphics: " + (($gpu | ForEach-Object { "$($_.Name) (driver $($_.DriverVersion))" }) -join '; ')
        "cpu:      $cpu"
        ("ram:      {0:N1} GB, commit limit (RAM + page file) {1:N1} GB" -f ($os.TotalVisibleMemorySize / 1MB), ($os.TotalVirtualMemorySize / 1MB))
        "windows:  $($os.Caption) $($os.Version) (build $($os.BuildNumber))"
        "console:  Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
        "options:  " + (($opt.Keys | Sort-Object | ForEach-Object { "$_=$($opt[$_])" }) -join ' ')
    )
    Set-Content -Path (Join-Path $logs 'system.log') -Value $sys -Encoding utf8
} catch { }
Set-Location $here

# Pipelines earlier runs made, compiled before play into the caches the game loads (only when the
# translator, the cache folder or the list changed since the last precompile). Same switches as the
# game, so it fills the cache the game reads; Streamline is not needed for it.
if ($opt['precompile'] -eq 'on') {
    Write-Host 'precompile: pipelines from earlier runs (skipped when nothing changed)'
    $sl = $env:LARP_STREAMLINE
    $env:LARP_STREAMLINE = '0'
    # Straight to the console (its progress bar is on stderr, which 'Stop' would take for an error).
    $ErrorActionPreference = 'Continue'
    & (Join-Path $bin 'larp.exe') precompile --if-needed
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { Write-Host "precompile: ended with $code; the game makes what is missing as it plays" }
    if ($null -eq $sl) { Remove-Item env:LARP_STREAMLINE -ErrorAction SilentlyContinue } else { $env:LARP_STREAMLINE = $sl }
}

$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($opt['stream_budget'] -ne 'default') { $args_ += @('--stream-budget', $opt['stream_budget']) }
if ($opt['card_budget'] -ne 'default') { $args_ += @('--card-budget', $opt['card_budget']) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
Write-Host "options.ini: frame cap $($opt['frame_cap']), stream budget $($opt['stream_budget'])"
Write-Host "log:  $log"
$p = Start-Process -FilePath (Join-Path $bin 'larp.exe') -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
