@echo off
rem Builds larp.exe of this larp-amd 4.5 source with this package's additions (Streamline, DLSS RR/DLAA
rem quality, precompile, frame cap, Gimzzy's mouse and keyboard, ultrawide). The result is
rem target\release\larp.exe; with -Install it is also copied into ..\..\larp-amd-fix-4.5\bin (the old one kept
rem as larp.exe.orig-4.5).
cd /d "%~dp0"
where cargo >nul 2>nul || (echo cargo was not found: install Rust from https://rustup.rs and run this again. & pause & exit /b 1)
echo Building larp.exe (the first build can take a while)...
cargo build --release --locked -p larp
if errorlevel 1 (echo. & echo FAILED. & pause & exit /b 1)
echo.
echo Done: %~dp0target\release\larp.exe
set PKG=%USERPROFILE%\Downloads\larp-amd-fix-4.5\bin
if /i "%~1"=="-Install" (
  if exist "%PKG%\larp.exe" if not exist "%PKG%\larp.exe.orig-4.5" copy /y "%PKG%\larp.exe" "%PKG%\larp.exe.orig-4.5" >nul
  copy /y "%~dp0target\release\larp.exe" "%PKG%\larp.exe" && echo Copied into %PKG%
)
pause
