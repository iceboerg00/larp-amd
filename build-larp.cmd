@echo off
rem Builds larp.exe from this source and puts a clean copy of the package into the install folder:
rem   build-larp.cmd                      builds, then deploys to the folder below
rem   build-larp.cmd "D:\other\folder"    builds, then deploys there
rem   build-larp.cmd -NoDeploy            builds only (target\release\larp.exe)
rem Deploying copies bin\larp.exe and bin\shader-replace of this build, the scripts and presets of
rem package\, and fresh options.ini and bindings.ini (the old ones are kept as *.before-<date>.ini).
rem It keeps what the install made: cache\, data\, logs\, game-dir.txt, launcher.ini, bin\streamline,
rem bin\xess, and the runtime DLLs in bin\ (dlss, fsr, D3D12, SDL3, MSVC).
setlocal
cd /d "%~dp0"
set "INSTALL=E:\Grand Theft Auto VI\larp-amd-fix-4.5-plus1"
set DEPLOY=1
if /i "%~1"=="-NoDeploy" set DEPLOY=0
if not "%~1"=="" if /i not "%~1"=="-NoDeploy" if /i not "%~1"=="-Install" set "INSTALL=%~1"
where cargo >nul 2>nul || (echo cargo was not found: install Rust from https://rustup.rs and run this again. & pause & exit /b 1)
echo Building larp.exe (the first build can take a while)...
cargo build --release --locked -p larp
if errorlevel 1 (echo. & echo FAILED. & pause & exit /b 1)
echo.
echo Built: %~dp0target\release\larp.exe
if "%DEPLOY%"=="0" (pause & exit /b 0)
if not exist "%INSTALL%\bin\" (echo No install at "%INSTALL%" ^(no bin folder^): nothing deployed. & pause & exit /b 1)
tasklist /fi "imagename eq larp.exe" 2>nul | find /i "larp.exe" >nul && (echo larp.exe is running: close the game first. & pause & exit /b 1)
for /f %%d in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set STAMP=%%d
echo Deploying to "%INSTALL%" ...
for %%f in (options.ini bindings.ini) do if exist "%INSTALL%\%%f" copy /y "%INSTALL%\%%f" "%INSTALL%\%%~nf.before-%STAMP%.ini" >nul
copy /y "%~dp0target\release\larp.exe" "%INSTALL%\bin\larp.exe" >nul || goto fail
robocopy "%~dp0target\shader-replace" "%INSTALL%\bin\shader-replace" /MIR /NJH /NJS /NFL /NDL /NP >nul
if errorlevel 8 goto fail
robocopy "%~dp0package" "%INSTALL%" /E /NJH /NJS /NFL /NDL /NP /XF PACKAGING.txt RELEASE-NOTES.md runtime.sha256 >nul
if errorlevel 8 goto fail
for /f %%c in ('git -C "%~dp0." rev-parse --short HEAD 2^>nul') do set COMMIT=%%c
> "%INSTALL%\BUILD.txt" echo larp.exe built %STAMP% from %~dp0 %COMMIT%
>>"%INSTALL%\BUILD.txt" echo (larp-amd 4.5 with the larp-frontier changes; bin\shader-replace from the same build)
echo Done. Fresh options.ini and bindings.ini: your old ones are options.before-%STAMP%.ini and bindings.before-%STAMP%.ini.
echo Open launcher.cmd there to set your options again.
pause
exit /b 0
:fail
echo.
echo Deploy FAILED (see above).
pause
exit /b 1
