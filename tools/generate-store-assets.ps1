<#
.SYNOPSIS
  Generates the Microsoft Store package images (icons and tiles at every scale) and the Store
  listing artwork, all from the same logo code as the app icon.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\generate-store-assets.ps1

  Outputs:
    packaging\msix\Assets\*.png      images referenced by AppxManifest.xml (scale/targetsize variants)
    assets\store\*.png               artwork to upload in Partner Center (tile, poster, box art)
#>
param(
    [string]$PackageAssetsDir = (Join-Path $PSScriptRoot '..\packaging\msix\Assets'),
    [string]$StoreArtDir = (Join-Path $PSScriptRoot '..\assets\store')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'branding-common.ps1')
New-Item -ItemType Directory -Force $PackageAssetsDir, $StoreArtDir | Out-Null
Get-ChildItem $PackageAssetsDir -Filter *.png | Remove-Item

function Save-Png([System.Drawing.Bitmap]$bmp, [string]$path) {
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

function New-Canvas([int]$w, [int]$h) {
    $bmp = New-Object System.Drawing.Bitmap($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Transparent)
    $g.SmoothingMode = 'AntiAlias'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    return @($bmp, $g)
}

# A logo of $fraction of the canvas, centered on a transparent square.
function New-PaddedLogo([int]$size, [double]$fraction) {
    $bmp, $g = New-Canvas $size $size
    $logo = [float]([Math]::Round($size * $fraction))
    Draw-Logo $g $logo (($size - $logo) / 2) (($size - $logo) / 2)
    $g.Dispose()
    return $bmp
}

# --- Package images ---------------------------------------------------------
$scales = @{ 100 = 1.0; 125 = 1.25; 150 = 1.5; 200 = 2.0; 400 = 4.0 }

foreach ($scale in $scales.Keys) {
    $k = $scales[$scale]
    # App list / Start icon: the logo nearly fills it.
    Save-Png (New-PaddedLogo ([int][Math]::Round(44 * $k)) 0.92) (Join-Path $PackageAssetsDir "Square44x44Logo.scale-$scale.png")
    # Medium tile: logo with breathing room.
    Save-Png (New-PaddedLogo ([int][Math]::Round(150 * $k)) 0.62) (Join-Path $PackageAssetsDir "Square150x150Logo.scale-$scale.png")
    # Package logo shown by the Store and installer.
    Save-Png (New-PaddedLogo ([int][Math]::Round(50 * $k)) 0.92) (Join-Path $PackageAssetsDir "StoreLogo.scale-$scale.png")
}

# Taskbar / title bar icons. "altform-unplated" variants are drawn without a tile backplate.
foreach ($size in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) {
    foreach ($suffix in '', '_altform-unplated', '_altform-lightunplated') {
        Save-Png (New-PaddedLogo $size 1.0) (Join-Path $PackageAssetsDir "Square44x44Logo.targetsize-$size$suffix.png")
    }
}

# Wide tile: logo and name on the soft brand background.
foreach ($scale in 100, 125, 150, 200, 400) {
    $k = $scales[$scale]
    $w = [int][Math]::Round(310 * $k); $h = [int][Math]::Round(150 * $k)
    $bmp, $g = New-Canvas $w $h
    Fill-Soft $g $w $h
    $logo = [float](64 * $k)
    Draw-Logo $g $logo (36 * $k) (($h - $logo) / 2)
    $font = New-Font @('Segoe UI Variable Display Semibold', 'Segoe UI Semibold') (30 * $k) ([System.Drawing.FontStyle]::Regular)
    $g.DrawString('ScreenVeil', $font, (New-Object System.Drawing.SolidBrush($Plum)), [float](112 * $k), [float](($h - 42 * $k) / 2))
    $g.Dispose()
    Save-Png $bmp (Join-Path $PackageAssetsDir "Wide310x150Logo.scale-$scale.png")
}

Write-Host "Package images: $((Get-ChildItem $PackageAssetsDir -Filter *.png).Count) files in $PackageAssetsDir"

# --- Store listing artwork ---------------------------------------------------
function New-Art([int]$w, [int]$h, [double]$logoFraction, [bool]$withText, [string]$name) {
    $bmp, $g = New-Canvas $w $h
    Fill-Soft $g $w $h
    $logo = [float]([Math]::Min($w, $h) * $logoFraction)
    $top = if ($withText) { $h * 0.32 - $logo / 2 } else { ($h - $logo) / 2 }
    Draw-Logo $g $logo (($w - $logo) / 2) $top
    if ($withText) {
        $fmt = New-Object System.Drawing.StringFormat
        $fmt.Alignment = 'Center'
        $title = New-Font @('Segoe UI Variable Display Semibold', 'Segoe UI Semibold') ($w * 0.11) ([System.Drawing.FontStyle]::Regular)
        $tag = New-Font @('Segoe UI Variable Text', 'Segoe UI') ($w * 0.042) ([System.Drawing.FontStyle]::Regular)
        # Note: in PowerShell "," binds tighter than "*", so every computed argument is precomputed.
        $titleY = [float]($top + $logo + $h * 0.05)
        $titleH = [float]($w * 0.16)
        $tagY = [float]($titleY + $w * 0.15)
        $tagH = [float]($w * 0.1)
        $titleRect = [System.Drawing.RectangleF]::new(0, $titleY, [float]$w, $titleH)
        $tagRect = [System.Drawing.RectangleF]::new(0, $tagY, [float]$w, $tagH)
        $g.DrawString('ScreenVeil', $title, (New-Object System.Drawing.SolidBrush($Plum)), $titleRect, $fmt)
        $g.DrawString('Your screen. Your space. Your privacy.', $tag, (New-Object System.Drawing.SolidBrush($Muted)), $tagRect, $fmt)
    }
    $g.Dispose()
    Save-Png $bmp (Join-Path $StoreArtDir $name)
}

New-Art 300 300 0.78 $false 'app-tile-300x300.png'
New-Art 1080 1080 0.42 $true 'box-art-1080x1080.png'
New-Art 720 1080 0.5 $true 'poster-art-720x1080.png'
Write-Host "Store artwork: $StoreArtDir"
