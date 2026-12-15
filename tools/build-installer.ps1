<#
.SYNOPSIS
  Builds a release of ScreenVeil: tests, optimised Rust build, Windows installer and portable zip.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\build-installer.ps1 -Version 0.2.0

  Outputs to artifacts\installer:
    ScreenVeil-Setup-<version>.exe             the installer people download
    ScreenVeil-<version>-win-x64-portable.zip  no-install version
    SHA256SUMS.txt                              checksums
#>
param(
    [string]$Version,
    [string]$Target = 'x86_64-pc-windows-msvc',
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $root

if (-not $Version) {
    $Version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
}

$numeric = ($Version -split '[-+]')[0]
$parts = @($numeric.Split('.')) + @('0', '0', '0')
$numericVersion = ($parts[0..3]) -join '.'

$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not (Test-Path $cargo)) { throw 'Cargo not found. Install Rust from https://rustup.rs' }

$publishDir = Join-Path $root 'artifacts\publish\win-x64'
$outputDir = Join-Path $root 'artifacts\installer'
Remove-Item -Recurse -Force $publishDir, $outputDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $publishDir, $outputDir | Out-Null

Write-Host "==> ScreenVeil $Version ($numericVersion) for $Target" -ForegroundColor Magenta

if (-not $SkipTests) {
    Write-Host '==> Running tests'
    & $cargo test --workspace --release --target $Target
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed — refusing to build a release.' }
}

Write-Host '==> Building ScreenVeil.exe'
& $cargo build --release --locked --target $Target -p screenveil
if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
Copy-Item (Join-Path $root "target\$Target\release\ScreenVeil.exe") $publishDir

$iscc = @(
    (Get-Command iscc -ErrorAction SilentlyContinue).Source,
    (Get-ChildItem "${env:ProgramFiles(x86)}\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -First 1).FullName,
    (Get-ChildItem "$env:ProgramFiles\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -First 1).FullName,
    (Get-ChildItem "$env:LOCALAPPDATA\Programs\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -First 1).FullName
) | Where-Object { $_ } | Select-Object -First 1

if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found. Install it from https://jrsoftware.org/isinfo.php' }

Write-Host "==> Building installer with $iscc"
& $iscc /Q "/DAppVersion=$Version" "/DAppNumericVersion=$numericVersion" "/DPublishDir=$publishDir" "/DOutputDir=$outputDir" installer\ScreenVeil.iss
if ($LASTEXITCODE -ne 0) { throw 'Installer build failed.' }

Write-Host '==> Creating portable zip'
Compress-Archive -Path (Join-Path $publishDir '*') -DestinationPath (Join-Path $outputDir "ScreenVeil-$Version-win-x64-portable.zip") -CompressionLevel Optimal

Get-ChildItem $outputDir -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name
} | Set-Content (Join-Path $outputDir 'SHA256SUMS.txt') -Encoding ascii

Write-Host '==> Done' -ForegroundColor Green
Get-ChildItem $outputDir | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } | Format-Table -AutoSize
