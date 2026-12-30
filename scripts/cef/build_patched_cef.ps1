#Requires -Version 7.0
<#
.SYNOPSIS
    Track B build script: fetches pinned CEF/Chromium, integrates Lino kernel patches,
    builds Windows x64 Chrome-Runtime CEF binary distribution, and archives it as .tar.zst.
.NOTES
    Requires a Windows x64 build machine with >= 160 GB free SSD, >= 32 GB RAM,
    Visual Studio 2022, Windows 11 SDK, depot_tools, and zstd.
#>
param(
    [string]$WorkspaceRoot = "C:\lino-cef-build",
    [string]$OutDir = "$PSScriptRoot\..\..\out"
)

$ErrorActionPreference = "Stop"

$VersionFile = Join-Path $PSScriptRoot "..\..\patches\CHROMIUM_VERSION"
$Vars = @{}
Get-Content $VersionFile | ForEach-Object {
    if ($_ -match "^([^=]+)=(.+)$") { $Vars[$Matches[1].Trim()] = $Matches[2].Trim() }
}

$CefBranch = $Vars["CEF_BRANCH"]
$ChromiumVer = $Vars["CHROMIUM_VERSION"]
Write-Host "=== Track B: Building Patched Lino CEF (branch=$CefBranch, Chromium=$ChromiumVer) ==="

New-Item -ItemType Directory -Force -Path $WorkspaceRoot, $OutDir | Out-Null

# 1. Stage Lino kernel module into Blink once source checkout is present
$BlinkLinoDir = Join-Path $WorkspaceRoot "chromium\src\third_party\blink\renderer\core\lino"
$AutomateScript = Join-Path $WorkspaceRoot "automate-git.py"
if (-not (Test-Path $AutomateScript)) {
    Invoke-WebRequest -Uri "https://bitbucket.org/chromiumembedded/cef/raw/master/tools/automate/automate-git.py" -OutFile $AutomateScript
}

$env:GN_DEFINES = "is_official_build=true proprietary_codecs=true ffmpeg_branding=Chrome enable_precompiled_headers=false use_thin_lto=true"
$env:CEF_USE_GN = "1"
$env:DEPOT_TOOLS_WIN_TOOLCHAIN = "0"

# Checkout pinned CEF + Chromium
python3 $AutomateScript `
    --download-dir=$WorkspaceRoot `
    --branch=$CefBranch `
    --x64-build `
    --no-build `
    --no-distrib

# Stage Lino kernel C++20 modules & inject Chromium/CEF hooks idempotently
python3 (Join-Path $PSScriptRoot "apply_lino_hooks.py") --chromium-src (Join-Path $WorkspaceRoot "chromium\src")

# Apply any unified .patch files under patches/chromium and patches/cef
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

# Build & create binary distribution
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
