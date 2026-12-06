# The setup without the launcher: names the game's folder in game-dir.txt, then offers NVIDIA's
# Streamline download and the NVIDIA driver settings (bin\setup.ps1 has the steps; the launcher's Setup
# tab does the same). Started by configure.cmd.
#
#   configure.cmd                  asks for the folder, then the optional steps
#   configure.cmd -GameDir D:\GTA6
#   configure.cmd -StreamlineOnly  only the Streamline download
#   configure.cmd -NvidiaOnly      only the NVIDIA driver settings
#   configure.cmd -NoStreamline -NoNvidia
param([string]$GameDir, [switch]$StreamlineOnly, [switch]$NoStreamline, [switch]$NvidiaOnly, [switch]$NoNvidia)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'setup.ps1')

if ($StreamlineOnly) { [void](Get-Streamline); return }
if ($NvidiaOnly) { Set-NvidiaFixes; return }

if (-not $GameDir) { $GameDir = Read-Host 'Folder of the game (the one with game_scarlett_master.exe)' }
if (-not (Set-GameDir $GameDir)) { throw "no game_scarlett_master.exe in $GameDir" }
if (-not $NoStreamline -and (Test-Nvidia)) { [void](Get-Streamline) }
if (-not $NoNvidia) { Set-NvidiaFixes }
Write-Host 'Now start launcher.cmd, or series-x.cmd / series-s.cmd.'
