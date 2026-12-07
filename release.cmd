@echo off
rem Commits, builds, packages and releases from this PC, without GitHub Actions (tools\release.ps1).
rem   release.cmd    or    release.cmd -Version v2026.12.07 -Message "What changed"    or  ... -NoPush
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\release.ps1" %*
pause
