# The setup steps, shared by the launcher's Setup tab (launcher.ps1) and configure.cmd (configure.ps1):
#
#   Set-GameDir        names the game's folder (the one holding game_scarlett_master.exe) in game-dir.txt
#   Get-Streamline     NVIDIA's Streamline SDK into bin\streamline (DLSS frame generation through Streamline).
#                      Release packages ship it; this downloads it from NVIDIA's GitHub releases (signature
#                      checked) where it is missing (a package made without the runtime DLLs)
#   Set-ShaderHeap     NVIDIA's shader heap for larp.exe (larp.exe nv-profile; one administrator prompt):
#                      512 MiB by default, which fills once the ray tracing and compute pipelines load and ends
#                      in Device Removed (0x887A0005)
#   Set-GpuPreference  Windows' graphics preference for bin\larp.exe: the high-performance GPU (a PC with an
#                      integrated GPU beside the card)
#   Get-SetupStatus    what is set and what is not, for the launcher
#
# Each writes what it did with Write-Host and returns $true when it did it. -Yes runs a step without asking.
# Dot-source it: . "$PSScriptRoot\setup.ps1"

$SetupBin = $PSScriptRoot
$SetupRoot = Split-Path -Parent $PSScriptRoot

$StreamlineVersion = '2.14.16'
$StreamlineUrl = "https://github.com/NVIDIA-RTX/Streamline/releases/download/v$StreamlineVersion/streamline-sdk-v$StreamlineVersion.zip"
# The files larp loads (crates/larp-gpu/src/streamline.rs): the interposer and its plugins, and DLSS-G's model.
$StreamlineFiles = @('sl.interposer.dll', 'sl.common.dll', 'sl.dlss_g.dll', 'sl.reflex.dll', 'sl.pcl.dll', 'nvngx_dlssg.dll')

function Test-GameDir([string]$Dir) {
    if (-not $Dir) { return $false }
    $Dir = $Dir.Trim().Trim('"')
    return (Test-Path -LiteralPath (Join-Path $Dir 'game_scarlett_master.exe'))
}

function Get-GameDir {
    $file = Join-Path $SetupRoot 'game-dir.txt'
    if (-not (Test-Path -LiteralPath $file)) { return $null }
    $d = (Get-Content -LiteralPath $file -TotalCount 1)
    if ($d) { return $d.Trim() } else { return $null }
}

function Set-GameDir([string]$Dir) {
    $Dir = $Dir.Trim().Trim('"')
    if (-not (Test-GameDir $Dir)) {
        Write-Host "Game folder: no game_scarlett_master.exe in $Dir"
        return $false
    }
    $Dir = (Resolve-Path -LiteralPath $Dir).Path
    $Dir | Set-Content -Encoding utf8 (Join-Path $SetupRoot 'game-dir.txt')
    Write-Host "Game folder: $Dir"
    return $true
}

function Test-Streamline {
    Test-Path -LiteralPath (Join-Path (Join-Path $SetupBin 'streamline') 'sl.interposer.dll')
}

function Get-Streamline([switch]$Yes) {
    $dest = Join-Path $SetupBin 'streamline'
    if (Test-Streamline) {
        Write-Host "Streamline: already in $dest"
        return $true
    }
    if (-not $Yes) {
        Write-Host ''
        Write-Host "Optional: NVIDIA Streamline SDK $StreamlineVersion for DLSS frame generation through Streamline"
        Write-Host "  (NVIDIA cards only; downloaded from $StreamlineUrl, roughly 100-300 MB)."
        $answer = Read-Host 'Download it now? [y/N]'
        if ($answer -notmatch '^(y|yes)$') {
            Write-Host 'Streamline: skipped (DLSS frame generation goes through NGX).'
            return $false
        }
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    # (Windows PowerShell's progress bar slows a large download many times over.)
    $ProgressPreference = 'SilentlyContinue'
    $work = Join-Path ([IO.Path]::GetTempPath()) ("larp-streamline-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        $zip = Join-Path $work 'streamline.zip'
        $url = $StreamlineUrl
        try {
            Write-Host "Streamline: downloading $url ..."
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip -TimeoutSec 1800
        } catch {
            # The asset's name may differ: ask GitHub for the release's assets.
            Write-Host "Streamline: not found under that name ($($_.Exception.Message)); asking GitHub for the release's files"
            $release = Invoke-RestMethod -UseBasicParsing -Uri "https://api.github.com/repos/NVIDIA-RTX/Streamline/releases/tags/v$StreamlineVersion" -Headers @{ 'User-Agent' = 'larp-setup' }
            $asset = $release.assets | Where-Object { $_.name -like '*.zip' -and $_.name -notlike '*source*' } | Select-Object -First 1
            if (-not $asset) { throw "no zip among the release's files" }
            $url = $asset.browser_download_url
            Write-Host "Streamline: downloading $url ..."
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip -TimeoutSec 1800
        }
        Write-Host 'Streamline: unpacking ...'
        Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $work 'sdk') -Force
        # The release (production) DLLs: bin\x64, not the development or debug ones.
        $interposer = Get-ChildItem -LiteralPath (Join-Path $work 'sdk') -Recurse -Filter 'sl.interposer.dll' |
            Where-Object { $_.FullName -notmatch '\\(development|debug)\\' -and $_.Directory.Name -eq 'x64' } |
            Select-Object -First 1
        if (-not $interposer) { throw 'no release sl.interposer.dll (bin\x64) in the download' }
        $from = $interposer.Directory.FullName
        New-Item -ItemType Directory -Path $dest -Force | Out-Null
        $missing = @()
        foreach ($f in $StreamlineFiles) {
            $src = Join-Path $from $f
            if (Test-Path -LiteralPath $src) {
                Copy-Item -LiteralPath $src $dest -Force
            } elseif ($f -eq 'nvngx_dlssg.dll' -and (Test-Path -LiteralPath (Join-Path $SetupBin "dlss\$f"))) {
                Copy-Item -LiteralPath (Join-Path $SetupBin "dlss\$f") $dest -Force
            } else {
                $missing += $f
            }
        }
        # larp checks the interposer's signature before it loads it; check it here too.
        $sig = Get-AuthenticodeSignature -LiteralPath (Join-Path $dest 'sl.interposer.dll')
        if ($sig.Status -ne 'Valid') {
            Remove-Item -Recurse -Force -LiteralPath $dest
            throw "sl.interposer.dll is not validly signed ($($sig.Status)); nothing kept"
        }
        if ($missing.Count -gt 0) {
            Write-Host "Streamline: in $dest, but missing: $($missing -join ', ')"
        } else {
            Write-Host "Streamline ${StreamlineVersion}: in $dest (signed by $($sig.SignerCertificate.Subject))"
        }
        return $true
    } catch {
        Write-Host "Streamline: not set up: $($_.Exception.Message)"
        Write-Host "  You can download streamline-sdk-v$StreamlineVersion.zip yourself from https://github.com/NVIDIA-RTX/Streamline/releases"
        Write-Host "  and copy bin\x64\ $($StreamlineFiles -join ', ') into $dest"
        return $false
    } finally {
        Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
    }
}

# --- The graphics cards ---
function Get-Gpus {
    @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Basic|Virtual|Remote' })
}

function Test-Nvidia { [bool](@(Get-Gpus | Where-Object { $_.Name -match 'NVIDIA' }).Count) }

function Get-NvidiaVramGB {
    # The adapters' qwMemorySize in their driver keys (Win32_VideoController's AdapterRAM stops at 4 GB).
    $class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    $most = 0
    foreach ($k in (Get-ChildItem $class -ErrorAction SilentlyContinue)) {
        $p = Get-ItemProperty $k.PSPath -ErrorAction SilentlyContinue
        if ($p -and $p.DriverDesc -match 'NVIDIA' -and $p.'HardwareInformation.qwMemorySize') {
            $gb = [double]$p.'HardwareInformation.qwMemorySize' / 1GB
            if ($gb -gt $most) { $most = $gb }
        }
    }
    $most
}

function Get-ShaderHeapMb {
    # larp.exe nv-profile without arguments says the heap of each name: "... shader heap 2048 MiB (0x...)".
    $larp = Join-Path $SetupBin 'larp.exe'
    if (-not (Test-Path -LiteralPath $larp)) { return 0 }
    $was = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $out = (& $larp nv-profile 2>&1 | ForEach-Object { "$_" }) -join "`n"
    $ErrorActionPreference = $was
    if ($out -match 'shader heap (\d+) MiB') { [int]$Matches[1] } else { 0 }
}

function Get-WantedShaderHeapMb {
    $vram = Get-NvidiaVramGB
    if ($vram -gt 0 -and $vram -le 8.5) { 1024 } else { 2048 }
}

function Set-ShaderHeap([switch]$Yes) {
    if (-not (Test-Nvidia)) { Write-Host 'Shader heap: no NVIDIA card here, nothing to set.'; return $false }
    $mb = Get-WantedShaderHeapMb
    $have = Get-ShaderHeapMb
    if ($have -ge $mb) { Write-Host "Shader heap: already $have MiB for larp.exe"; return $true }
    if (-not $Yes) {
        Write-Host "Shader heap: $(if ($have) { "$have MiB" } else { "the driver's 512 MiB" }) now; $mb MiB stops the Device Removed crashes."
        $answer = Read-Host "Set it to $mb MiB? Windows asks for administrator rights once [Y/n]"
        if ($answer -match '^(n|no)$') { Write-Host 'Shader heap: left as it is.'; return $false }
    }
    $larp = Join-Path $SetupBin 'larp.exe'
    try {
        $p = Start-Process -FilePath $larp -ArgumentList @('nv-profile', '--mb', "$mb") -Verb RunAs -Wait -PassThru -WindowStyle Hidden
        $now = Get-ShaderHeapMb
        if ($now -ge $mb) {
            Write-Host "Shader heap: $now MiB for larp.exe (an NVIDIA profile; it stays until the profile is deleted)"
            return $true
        }
        Write-Host "Shader heap: not set (exit $($p.ExitCode)). From an administrator PowerShell: & `"$larp`" nv-profile --mb $mb"
    } catch {
        Write-Host "Shader heap: not set ($($_.Exception.Message))."
    }
    return $false
}

$GpuPrefKey = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'

function Test-GpuPreference {
    $larp = Join-Path $SetupBin 'larp.exe'
    (Get-ItemProperty -Path $GpuPrefKey -Name $larp -ErrorAction SilentlyContinue).$larp -eq 'GpuPreference=2;'
}

function Set-GpuPreference([switch]$Yes) {
    $gpus = Get-Gpus
    if ($gpus.Count -lt 2) { Write-Host 'Graphics preference: one GPU here, nothing to choose.'; return $true }
    if (Test-GpuPreference) { Write-Host 'Graphics preference: larp.exe already on the high-performance GPU'; return $true }
    if (-not $Yes) {
        $answer = Read-Host 'Set larp.exe to the high-performance GPU in Windows graphics settings? [Y/n]'
        if ($answer -match '^(n|no)$') { return $false }
    }
    $larp = Join-Path $SetupBin 'larp.exe'
    if (-not (Test-Path $GpuPrefKey)) { New-Item -Path $GpuPrefKey | Out-Null }
    Set-ItemProperty -Path $GpuPrefKey -Name $larp -Value 'GpuPreference=2;'
    Write-Host 'Graphics preference: larp.exe on the high-performance GPU (Settings > System > Display > Graphics shows it)'
    return $true
}

function Test-Hags {
    (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name HwSchMode -ErrorAction SilentlyContinue).HwSchMode -eq 2
}

# The NVIDIA steps of configure.cmd, asked one by one.
function Set-NvidiaFixes([switch]$Yes) {
    if (-not (Test-Nvidia)) { Write-Host 'NVIDIA driver settings: no NVIDIA card here, nothing to set.'; return }
    Write-Host ''
    Write-Host "NVIDIA driver settings for $((Get-Gpus | Where-Object { $_.Name -match 'NVIDIA' } | Select-Object -First 1).Name):"
    [void](Set-ShaderHeap -Yes:$Yes)
    [void](Set-GpuPreference -Yes:$Yes)
    if (Test-Hags) {
        Write-Host 'Hardware-accelerated GPU scheduling: on'
    } else {
        Write-Host 'Hardware-accelerated GPU scheduling: OFF. DLSS frame generation needs it: Settings > System > Display >'
        Write-Host 'Graphics > Change default graphics settings, turn it on, and restart Windows.'
    }
}
