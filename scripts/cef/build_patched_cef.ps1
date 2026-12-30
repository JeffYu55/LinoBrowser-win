#Requires -Version 7.0
<#
.SYNOPSIS
    Track B build script: resolves or reads pinned CEF/Chromium 159 (branch 8154),
    injects Lino 14-dimension kernel patches, builds Windows x64 CEF Chrome-Style
    binary distribution, and archives it as .tar.zst.
.NOTES
    Uses modern GitHub CEF upstream (`https://github.com/chromiumembedded/cef`).
    Requires a Windows x64 build machine with >= 160 GB free SSD, >= 32 GB RAM,
    Visual Studio 2022, Windows 11 SDK, depot_tools, Python 3, and zstd.
#>
param(
    [string]$WorkspaceRoot = "C:\lino-cef-build",
    [string]$OutDir = "$PSScriptRoot\..\..\out",
    [switch]$AutoResolveLatest
)

$ErrorActionPreference = "Stop"

if ($AutoResolveLatest) {
    Write-Host "Resolving latest upstream stable CEF/Chromium from SpotifyCDN..."
    python3 (Join-Path $PSScriptRoot "resolve_latest_cef.py") --channel stable --platform windows64 --write
}

$VersionFile = Join-Path $PSScriptRoot "..\..\patches\CHROMIUM_VERSION"
$Vars = @{}
Get-Content $VersionFile | ForEach-Object {
    if ($_ -match "^([^=]+)=(.+)$") { $Vars[$Matches[1].Trim()] = $Matches[2].Trim() }
}

$CefBranch = $Vars["CEF_BRANCH"]
$ChromiumVer = $Vars["CHROMIUM_VERSION"]
$AutomateUrl = if ($Vars["CEF_AUTOMATE_URL"]) { $Vars["CEF_AUTOMATE_URL"] } else { "https://raw.githubusercontent.com/chromiumembedded/cef/master/tools/automate/automate-git.py" }

Write-Host "=== Track B: Building Patched Lino CEF (branch=$CefBranch, Chromium=$ChromiumVer) ==="

New-Item -ItemType Directory -Force -Path $WorkspaceRoot, $OutDir | Out-Null

$AutomateScript = Join-Path $WorkspaceRoot "automate-git.py"
Invoke-WebRequest -Uri $AutomateUrl -OutFile $AutomateScript

$env:GN_DEFINES = "is_official_build=true proprietary_codecs=true ffmpeg_branding=Chrome enable_precompiled_headers=false use_thin_lto=true"
$env:CEF_USE_GN = "1"
$env:DEPOT_TOOLS_WIN_TOOLCHAIN = "0"

# Checkout pinned CEF (GitHub upstream) + Chromium milestone
python3 $AutomateScript `
    --download-dir=$WorkspaceRoot `
    --branch=$CefBranch `
    --x64-build `
    --no-build `
    --no-distrib

# Stage Lino 14-dimension kernel C++20 modules & inject Chromium/CEF function-body hooks idempotently
python3 (Join-Path $PSScriptRoot "apply_lino_hooks.py") --chromium-src (Join-Path $WorkspaceRoot "chromium\src")

# Apply any extra unified .patch files under patches/chromium and patches/cef
foreach ($PatchDir in @("chromium", "cef")) {
    $FullPatchDir = Join-Path $PSScriptRoot "..\..\patches\$PatchDir"
    if (Test-Path $FullPatchDir) {
        Get-ChildItem -Path $FullPatchDir -Filter "*.patch" | Sort-Object Name | ForEach-Object {
            Write-Host "Applying patch: $($_.Name)"
            $TargetRepo = if ($PatchDir -eq "cef") { Join-Path $WorkspaceRoot "chromium\src\cef" } else { Join-Path $WorkspaceRoot "chromium\src" }
            git -C $TargetRepo apply --check $_.FullName
            git -C $TargetRepo apply $_.FullName
        }
    }
}

# Build & create binary distribution (CEF 159 uses Chrome Bootstrap by default; Chrome Style per window)
python3 $AutomateScript `
    --download-dir=$WorkspaceRoot `
    --branch=$CefBranch `
    --x64-build `
    --no-update `
    --force-build `
    --minimal-distrib

$DistDir = Get-ChildItem -Path (Join-Path $WorkspaceRoot "chromium\src\cef\binary_distrib") -Directory -Filter "cef_binary_*_windows64_minimal" | Select-Object -First 1
if (-not $DistDir) { throw "Failed to locate built CEF binary distribution." }

$ArchivePath = Join-Path $OutDir "lino-cef-win64-$ChromiumVer.tar.zst"
tar --zstd -cf $ArchivePath -C $DistDir.Parent.FullName $DistDir.Name
Write-Host "Created patched CEF archive: $ArchivePath"
