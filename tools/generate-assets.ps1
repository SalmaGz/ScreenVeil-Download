<#
.SYNOPSIS
  Regenerates ScreenVeil's icon, installer artwork and README banner from code.

.DESCRIPTION
  Everything is drawn with System.Drawing (no external tools), so the branding stays
  consistent and reproducible. Run with Windows PowerShell 5.1:

    powershell -ExecutionPolicy Bypass -File tools\generate-assets.ps1

  Outputs:
    crates\screenveil\res\ScreenVeil.ico      multi-size application icon
    assets\branding\logo-256.png, logo-512.png    logo images
    assets\branding\banner.png                    README banner
    assets\branding\wizard-*.bmp                  Inno Setup wizard images
#>
param(
    [string]$BrandingDir = (Join-Path $PSScriptRoot '..\assets\branding'),
    [string]$AppAssetsDir = (Join-Path $PSScriptRoot '..\crates\screenveil\res')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'branding-common.ps1')
New-Item -ItemType Directory -Force $BrandingDir, $AppAssetsDir | Out-Null


# Classic BMP-in-ICO encoding (32-bit with alpha), which every Windows API understands.
function Get-DibBytes([System.Drawing.Bitmap]$bmp) {
    $w = $bmp.Width; $h = $bmp.Height
    $ms = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($ms)
    $bw.Write([int]40); $bw.Write([int]$w); $bw.Write([int]($h * 2))
    $bw.Write([int16]1); $bw.Write([int16]32)
    $bw.Write([int]0); $bw.Write([int]0); $bw.Write([int]0); $bw.Write([int]0); $bw.Write([int]0); $bw.Write([int]0)
    for ($y = $h - 1; $y -ge 0; $y--) {
        for ($x = 0; $x -lt $w; $x++) {
            $c = $bmp.GetPixel($x, $y)
            $bw.Write([byte]$c.B); $bw.Write([byte]$c.G); $bw.Write([byte]$c.R); $bw.Write([byte]$c.A)
        }
    }
    $maskStride = [int]([Math]::Ceiling($w / 32.0)) * 4
    $bw.Write((New-Object byte[] ($maskStride * $h)))
    $bw.Flush()
    return $ms.ToArray()
}

# --- Application icon -------------------------------------------------------
$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = @()
foreach ($size in $sizes) {
    $bmp = New-LogoBitmap $size
    if ($size -ge 256) { $bytes = Get-PngBytes $bmp } else { $bytes = Get-DibBytes $bmp }
    $images += , @($size, $bytes)
    $bmp.Dispose()
}

$icoPath = Join-Path $AppAssetsDir 'ScreenVeil.ico'
$fs = [System.IO.File]::Create($icoPath)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([int16]0); $bw.Write([int16]1); $bw.Write([int16]$images.Count)
$offset = 6 + 16 * $images.Count
foreach ($img in $images) {
    $size = $img[0]; $bytes = $img[1]
    $dim = if ($size -ge 256) { 0 } else { $size }
    $bw.Write([byte]$dim); $bw.Write([byte]$dim); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([int16]1); $bw.Write([int16]32)
    $bw.Write([int]$bytes.Length); $bw.Write([int]$offset)
    $offset += $bytes.Length
}
foreach ($img in $images) { $bw.Write([byte[]]$img[1]) }
$bw.Close()
Write-Host "Icon:    $icoPath"

# --- Logo PNGs --------------------------------------------------------------
foreach ($size in 256, 512) {
    $bmp = New-LogoBitmap $size
    $path = Join-Path $BrandingDir "logo-$size.png"
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host "Logo:    $path"
}


# --- README banner ----------------------------------------------------------
$bw_ = 1280; $bh = 360
$banner = New-Object System.Drawing.Bitmap($bw_, $bh, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($banner)
$g.SmoothingMode = 'AntiAlias'; $g.TextRenderingHint = 'AntiAliasGridFit'
Fill-Soft $g $bw_ $bh
Draw-Logo $g 150 150 105
$titleFont = New-Font @('Segoe UI Variable Display Semibold', 'Segoe UI Semibold') 76 ([System.Drawing.FontStyle]::Regular)
$tagFont = New-Font @('Segoe UI Variable Text', 'Segoe UI') 30 ([System.Drawing.FontStyle]::Regular)
$g.DrawString('ScreenVeil', $titleFont, (New-Object System.Drawing.SolidBrush($Plum)), 335, 108)
$g.DrawString('Your screen. Your space. Your privacy.', $tagFont, (New-Object System.Drawing.SolidBrush($Muted)), 342, 205)
$g.Dispose()
$bannerPath = Join-Path $BrandingDir 'banner.png'
$banner.Save($bannerPath, [System.Drawing.Imaging.ImageFormat]::Png)
$banner.Dispose()
Write-Host "Banner:  $bannerPath"

# --- Inno Setup wizard images (24-bit BMP) ---------------------------------
function Save-Bmp24([System.Drawing.Bitmap]$src, [string]$path) {
    $out = New-Object System.Drawing.Bitmap($src.Width, $src.Height, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($out)
    $g.DrawImage($src, 0, 0, $src.Width, $src.Height)
    $g.Dispose()
    $out.Save($path, [System.Drawing.Imaging.ImageFormat]::Bmp)
    $out.Dispose()
    Write-Host "Wizard:  $path"
}

foreach ($scale in 1, 2) {
    $w = 164 * $scale; $h = 314 * $scale
    $bmp = New-Object System.Drawing.Bitmap($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.TextRenderingHint = 'AntiAliasGridFit'
    Fill-Soft $g $w $h
    $logo = 84 * $scale
    Draw-Logo $g $logo (($w - $logo) / 2) (70 * $scale)
    $f1 = New-Font @('Segoe UI Variable Display Semibold', 'Segoe UI Semibold') (22 * $scale) ([System.Drawing.FontStyle]::Regular)
    $f2 = New-Font @('Segoe UI Variable Text', 'Segoe UI') (11 * $scale) ([System.Drawing.FontStyle]::Regular)
    $fmt = New-Object System.Drawing.StringFormat; $fmt.Alignment = 'Center'
    $g.DrawString('ScreenVeil', $f1, (New-Object System.Drawing.SolidBrush($Plum)), (New-Object System.Drawing.RectangleF(0, (172 * $scale), $w, (40 * $scale))), $fmt)
    $g.DrawString("Your screen.`nYour space.`nYour privacy.", $f2, (New-Object System.Drawing.SolidBrush($Muted)), (New-Object System.Drawing.RectangleF(0, (206 * $scale), $w, (70 * $scale))), $fmt)
    $g.Dispose()
    Save-Bmp24 $bmp (Join-Path $BrandingDir "wizard-large-$($scale * 100).bmp")
    $bmp.Dispose()

    $sw = 55 * $scale
    $small = New-Object System.Drawing.Bitmap($sw, $sw, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.Clear([System.Drawing.Color]::White)
    Draw-Logo $g ($sw - 8 * $scale) (4 * $scale) (4 * $scale)
    $g.Dispose()
    Save-Bmp24 $small (Join-Path $BrandingDir "wizard-small-$($scale * 100).bmp")
    $small.Dispose()
}
