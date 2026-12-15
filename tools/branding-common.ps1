# Shared drawing helpers for ScreenVeil branding (dot-sourced by generate-assets.ps1 and
# generate-store-assets.ps1) so every icon, tile and banner uses the exact same logo.

Add-Type -AssemblyName System.Drawing

$Pink = [System.Drawing.Color]::FromArgb(255, 0xF9, 0xA8, 0xCC)
$Lavender = [System.Drawing.Color]::FromArgb(255, 0xB7, 0x9C, 0xF2)
$Plum = [System.Drawing.Color]::FromArgb(255, 0x3B, 0x2E, 0x58)
$Muted = [System.Drawing.Color]::FromArgb(255, 0x8A, 0x7B, 0xA6)

function New-RoundedRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = [Math]::Max(0.1, $r * 2)
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function Add-Quad($path, [float]$x0, [float]$y0, [float]$cx, [float]$cy, [float]$x1, [float]$y1) {
    # Quadratic Bezier expressed as a cubic one.
    $c1x = $x0 + 2.0 / 3.0 * ($cx - $x0); $c1y = $y0 + 2.0 / 3.0 * ($cy - $y0)
    $c2x = $x1 + 2.0 / 3.0 * ($cx - $x1); $c2y = $y1 + 2.0 / 3.0 * ($cy - $y1)
    $path.AddBezier($x0, $y0, $c1x, $c1y, $c2x, $c2y, $x1, $y1)
}

# Draws the logo (designed on a 64x64 grid) into a square of $size at ($ox, $oy).
function Draw-Logo([System.Drawing.Graphics]$g, [float]$size, [float]$ox = 0, [float]$oy = 0) {
    $s = $size / 64.0
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality

    $rect = New-Object System.Drawing.RectangleF($ox, $oy, $size, $size)
    $bg = New-RoundedRect $ox $oy $size $size (18 * $s)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $Pink, $Lavender, [single]45)
    $g.FillPath($brush, $bg)

    # Soft highlight in the top-left corner.
    $hl = New-Object System.Drawing.Drawing2D.GraphicsPath
    $hl.AddEllipse($ox - 10 * $s, $oy - 14 * $s, 48 * $s, 40 * $s)
    $hlBrush = New-Object System.Drawing.Drawing2D.PathGradientBrush($hl)
    $hlBrush.CenterColor = [System.Drawing.Color]::FromArgb(70, 255, 255, 255)
    $hlBrush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 255, 255, 255))
    $g.SetClip($bg)
    $g.FillPath($hlBrush, $hl)
    $g.ResetClip()

    $white = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::White)
    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::White, [single](3.5 * $s))
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawLine($pen, $ox + 14 * $s, $oy + 15 * $s, $ox + 50 * $s, $oy + 15 * $s)

    $left = New-Object System.Drawing.Drawing2D.GraphicsPath
    $left.AddLine($ox + 15 * $s, $oy + 18 * $s, $ox + 30 * $s, $oy + 18 * $s)
    $left.AddBezier($ox + 30 * $s, $oy + 18 * $s, $ox + 28.5 * $s, $oy + 30 * $s, $ox + 23 * $s, $oy + 41 * $s, $ox + 15 * $s, $oy + 50 * $s)
    $left.CloseFigure()
    $g.FillPath($white, $left)

    $right = New-Object System.Drawing.Drawing2D.GraphicsPath
    $right.AddLine($ox + 49 * $s, $oy + 18 * $s, $ox + 34 * $s, $oy + 18 * $s)
    $right.AddBezier($ox + 34 * $s, $oy + 18 * $s, $ox + 35.5 * $s, $oy + 30 * $s, $ox + 41 * $s, $oy + 41 * $s, $ox + 49 * $s, $oy + 50 * $s)
    $right.CloseFigure()
    $g.FillPath($white, $right)

    $spark = New-Object System.Drawing.Drawing2D.GraphicsPath
    Add-Quad $spark ($ox + 32 * $s) ($oy + 33 * $s) ($ox + 33 * $s) ($oy + 40.5 * $s) ($ox + 39.5 * $s) ($oy + 41.5 * $s)
    Add-Quad $spark ($ox + 39.5 * $s) ($oy + 41.5 * $s) ($ox + 33 * $s) ($oy + 42.5 * $s) ($ox + 32 * $s) ($oy + 50 * $s)
    Add-Quad $spark ($ox + 32 * $s) ($oy + 50 * $s) ($ox + 31 * $s) ($oy + 42.5 * $s) ($ox + 24.5 * $s) ($oy + 41.5 * $s)
    Add-Quad $spark ($ox + 24.5 * $s) ($oy + 41.5 * $s) ($ox + 31 * $s) ($oy + 40.5 * $s) ($ox + 32 * $s) ($oy + 33 * $s)
    $spark.CloseFigure()
    $g.FillPath($white, $spark)
}

function New-LogoBitmap([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Transparent)
    Draw-Logo $g $size
    $g.Dispose()
    return $bmp
}

function Get-PngBytes([System.Drawing.Bitmap]$bmp) {
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    return $ms.ToArray()
}

function New-Font([string[]]$families, [float]$size, [System.Drawing.FontStyle]$style) {
    foreach ($family in $families) {
        try {
            $f = New-Object System.Drawing.Font($family, $size, $style, [System.Drawing.GraphicsUnit]::Pixel)
            if ($f.Name -eq $family) { return $f }
        } catch { }
    }
    return New-Object System.Drawing.Font('Segoe UI', $size, $style, [System.Drawing.GraphicsUnit]::Pixel)
}

function Fill-Soft([System.Drawing.Graphics]$g, [int]$w, [int]$h) {
    $rect = New-Object System.Drawing.Rectangle(0, 0, $w, $h)
    $bg = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, [System.Drawing.Color]::FromArgb(255, 0xFF, 0xF3, 0xF8), [System.Drawing.Color]::FromArgb(255, 0xEE, 0xE6, 0xFF), [single]60)
    $g.FillRectangle($bg, $rect)
    foreach ($blob in @(@(-0.25, -0.2, 0.9, $Pink, 70), @(0.45, 0.55, 0.9, $Lavender, 60))) {
        $bw = $blob[2] * [Math]::Max($w, $h)
        $p = New-Object System.Drawing.Drawing2D.GraphicsPath
        $p.AddEllipse([single]($blob[0] * $w), [single]($blob[1] * $h), [single]$bw, [single]$bw)
        $pb = New-Object System.Drawing.Drawing2D.PathGradientBrush($p)
        $pb.CenterColor = [System.Drawing.Color]::FromArgb($blob[4], $blob[3])
        $pb.SurroundColors = @([System.Drawing.Color]::FromArgb(0, $blob[3]))
        $g.FillPath($pb, $p)
    }
}
