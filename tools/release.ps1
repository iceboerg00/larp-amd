# Commits, builds, packages and releases larp frontier from this PC, without GitHub Actions:
#
#   release.cmd                         asks for the version (default vYYYY.MM.DD) and a commit message
#   release.cmd -Version v2026.12.07 -Message "What changed"
#
# Steps, each said as it runs:
#   1. commits what is changed in this clone (git add -A), if anything, with the message given;
#   2. builds larp.exe and its shader replacements here (cargo build --release --locked -p larp);
#   3. makes the package with tools\package.ps1, the runtime DLLs from larp-runtime.zip (beside this
#      clone, or -Runtime path), Intel XeSS from Intel's release;
#   4. pushes main and the version tag as cuddlyblanket;
#   5. makes the GitHub release with the zips and SHA256SUMS.txt (GitHub CLI "gh"), its text from
#      package\RELEASE-NOTES.md. The tag's GitHub Actions run, if any, then leaves this release alone.
# -NoPush stops after step 3 (the package in dist\ to try first).
param(
    [string]$Version = '',
    [string]$Message = '',
    [string]$Runtime = '',
    [switch]$NoPush
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$repo = 'cuddlyblanket/larp-frontier'
$remote = "https://cuddlyblanket@github.com/$repo.git"

function Step([string]$text) { Write-Host ''; Write-Host "== $text" -ForegroundColor Cyan }
function Run([string]$what, [scriptblock]$block) {
    & $block
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

if (-not (Test-Path (Join-Path $root '.git'))) { throw "$root is not a git clone: run this from the clone (push-to-github.cmd makes one)" }
if (-not $Version) {
    $default = 'v' + (Get-Date -Format 'yyyy.MM.dd')
    $Version = Read-Host "Version tag [$default]"
    if (-not $Version) { $Version = $default }
}
if ($Version -notmatch '^v\d') { throw "a version tag starts with v and a digit (as v2026.12.07), not $Version" }
if (git tag --list $Version) { throw "the tag $Version is there already: choose another version" }

Step '1. Commit'
$changed = git status --porcelain
if ($changed) {
    git status --short
    if (-not $Message) { $Message = Read-Host 'Commit message' }
    if (-not $Message) { throw 'no commit message' }
    Run 'git add' { git add -A }
    Run 'git commit' { git commit -m $Message }
} else {
    Write-Host 'nothing to commit'
}

Step '2. Build'
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'cargo was not found: install Rust from https://rustup.rs' }
Run 'cargo build' { cargo build --release --locked -p larp }

Step '3. Package'
if (-not $Runtime) { $Runtime = Join-Path (Split-Path -Parent $root) 'larp-runtime.zip' }
if (-not (Test-Path -LiteralPath $Runtime)) { Write-Warning "no runtime zip at ${Runtime}: the package is made without the runtime DLLs" }
$dist = Join-Path $root 'dist'
if (Test-Path -LiteralPath $dist) { Remove-Item -LiteralPath $dist -Recurse -Force }
& (Join-Path $PSScriptRoot 'package.ps1') -Runtime $Runtime -Version $Version -Out $dist
Get-Content (Join-Path $dist 'SHA256SUMS.txt')
if ($NoPush) { Write-Host ''; Write-Host "Made in $dist; nothing pushed (-NoPush)."; return }

Step '4. Push'
Run 'git tag' { git tag $Version }
Run 'git push main' { git push $remote main:main }
Run 'git push tag' { git push $remote "refs/tags/$Version" }

Step '5. Release'
$files = @(Get-ChildItem -LiteralPath $dist -File | ForEach-Object { $_.FullName })
$notes = Join-Path $root 'package\RELEASE-NOTES.md'
$body = (Get-Content -LiteralPath $notes -Raw) + "`n`n_Built locally ($(Get-Date -Format 'yyyy-MM-dd HH:mm')), commit $(git rev-parse --short HEAD)._`n"
$bodyFile = Join-Path $dist '..\release-notes.tmp.md'
[IO.File]::WriteAllText($bodyFile, $body)
$gh = Get-Command gh -ErrorAction SilentlyContinue
if ($gh) {
    $user = (gh api user -q .login 2>$null)
    if ($user -ne 'cuddlyblanket') {
        Write-Host "GitHub CLI is signed in as '$user', not cuddlyblanket: sign in as cuddlyblanket."
        gh auth login -h github.com -w
    }
    gh release create $Version @files --repo $repo --title "larp frontier $Version" --notes-file $bodyFile
    if ($LASTEXITCODE -eq 0) {
        Remove-Item -LiteralPath $bodyFile -Force
        Write-Host ''
        Write-Host "Released: https://github.com/$repo/releases/tag/$Version"
        return
    }
}
Write-Host ''
Write-Host 'The release still needs making (GitHub CLI "gh" missing, not signed in, or refused):'
Write-Host "  https://github.com/$repo/releases/new  tag $Version, title 'larp frontier $Version',"
Write-Host "  the text of $bodyFile, and attach every file of $dist"
Start-Process "https://github.com/$repo/releases/new?tag=$Version"
Start-Process explorer.exe $dist
