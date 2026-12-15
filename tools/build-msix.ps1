<#
.SYNOPSIS
  Builds the Microsoft Store package (MSIX) for ScreenVeil from a built ScreenVeil.exe.

.DESCRIPTION
  Lays out ScreenVeil.exe, the package images and AppxManifest.xml (filled in from
  packaging\msix\store-identity.json), builds resources.pri so Windows picks the right image
  for each display scale, and packs everything with makeappx.exe from the Windows SDK.

  The package is left unsigned: Partner Center signs what it publishes. (CI signs a separate
  copy with a throw-away test certificate only to install and smoke-test it.)

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\build-msix.ps1 -Exe target\release\ScreenVeil.exe -Version 0.2.0
#>
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$Version,
    [string]$OutputDir = (Join-Path $PSScriptRoot '..\artifacts\store')
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$packaging = Join-Path $root 'packaging\msix'

# Store packages need a four-part version whose last part is 0.
$parts = @(($Version -split '[-+]')[0].Split('.')) + @('0', '0', '0')
$packageVersion = "$([int]$parts[0]).$([int]$parts[1]).$([int]$parts[2]).0"

function Find-SdkTool([string]$name) {
    $found = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\$name" -ErrorAction SilentlyContinue |
        Sort-Object { [version]($_.Directory.Parent.Name) } -Descending | Select-Object -First 1
    if (-not $found) { throw "$name not found. Install the Windows 10/11 SDK." }
    return $found.FullName
}
$makeappx = Find-SdkTool 'makeappx.exe'
$makepri = Find-SdkTool 'makepri.exe'

$identity = Get-Content (Join-Path $packaging 'store-identity.json') -Raw | ConvertFrom-Json
foreach ($field in 'IdentityName', 'Publisher', 'PublisherDisplayName') {
    if (-not $identity.$field) { throw "store-identity.json is missing $field" }
}

$layout = Join-Path $root 'artifacts\msix-layout'
Remove-Item -Recurse -Force $layout -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $layout, (Join-Path $layout 'Assets'), $OutputDir | Out-Null

Copy-Item $Exe (Join-Path $layout 'ScreenVeil.exe')
Copy-Item (Join-Path $packaging 'Assets\*.png') (Join-Path $layout 'Assets')

function Escape-Xml([string]$text) { [System.Security.SecurityElement]::Escape($text) }
$manifest = (Get-Content (Join-Path $packaging 'AppxManifest.template.xml') -Raw).
    Replace('$IdentityName$', (Escape-Xml $identity.IdentityName)).
    Replace('$Publisher$', (Escape-Xml $identity.Publisher)).
    Replace('$PublisherDisplayName$', (Escape-Xml $identity.PublisherDisplayName)).
    Replace('$Version$', $packageVersion)
[IO.File]::WriteAllText((Join-Path $layout 'AppxManifest.xml'), $manifest, (New-Object System.Text.UTF8Encoding($false)))

Write-Host "==> Building resources.pri"
$priConfig = Join-Path $root 'artifacts\priconfig.xml'
& $makepri createconfig /cf $priConfig /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makepri createconfig failed' }
& $makepri new /pr $layout /cf $priConfig /mn (Join-Path $layout 'AppxManifest.xml') /of (Join-Path $layout 'resources.pri') /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makepri new failed' }

$output = Join-Path $OutputDir "ScreenVeil-$Version-store.msix"
Write-Host "==> Packing $output (package version $packageVersion)"
& $makeappx pack /d $layout /p $output /o
if ($LASTEXITCODE -ne 0) { throw 'makeappx pack failed' }
Write-Host "==> Done: $output"
