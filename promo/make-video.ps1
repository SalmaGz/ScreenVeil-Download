# Builds the ScreenVeil promo video: promo/out/ScreenVeil-promo.mp4 (1920x1080, 60 fps, AAC).
#
# Needs: FFmpeg on PATH (winget install Gyan.FFmpeg) and, for the narration, edge-tts
# (python -m pip install edge-tts). Voice lines and timings come from promo/script.json.
#
#   ./promo/make-video.ps1            # everything
#   ./promo/make-video.ps1 -SkipVoice # reuse the recorded narration in promo/build/voice

param([switch]$SkipVoice)
$ErrorActionPreference = 'Stop'
$env:PATH = [Environment]::GetEnvironmentVariable('PATH', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('PATH', 'User')
$root = Split-Path -Parent $PSScriptRoot
$promo = Join-Path $root 'promo'
$build = Join-Path $promo 'build'
$out = Join-Path $promo 'out'
New-Item -ItemType Directory -Force $build, $out | Out-Null
$csc = 'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$ffmpeg = (Get-Command ffmpeg).Source

Write-Host '1/5 Compiling the renderer and the synthesizer'
& $csc /nologo /optimize+ /target:exe /platform:x64 /out:"$build\render.exe" /reference:System.Drawing.dll "$promo\render.cs"
if ($LASTEXITCODE) { throw 'render.cs failed to compile' }
& $csc /nologo /optimize+ /target:exe /platform:x64 /out:"$build\music.exe" "$promo\music.cs"
if ($LASTEXITCODE) { throw 'music.cs failed to compile' }

if (-not $SkipVoice) {
    Write-Host '2/5 Recording the narration'
    python "$promo\words.py"
    if ($LASTEXITCODE) { throw 'Recording the narration failed' }
}

Write-Host '3/5 Synthesizing the soundtrack'
& "$build\music.exe" "$build\music.wav"

Write-Host '4/5 Mixing voice and music'
# When each line starts (seconds); the visuals are timed to these.
$cues = [ordered]@{ hook = 0.8; intro = 6.9; veil = 12.4; wallpaper = 21.8; covers = 28.8; locked = 36.8; features = 42.0; offline = 50.2; outro = 56.0 }
$inputs = @(); $chains = @(); $labels = ''
$i = 0
foreach ($id in $cues.Keys) {
    $inputs += @('-i', (Join-Path $build "voice\$id.mp3"))
    $ms = [int]($cues[$id] * 1000)
    $chains += "[$i]aresample=48000,aformat=channel_layouts=stereo,adelay=${ms}|${ms}[v$i]"
    $labels += "[v$i]"
    $i++
}
$music = $i
$filter = ($chains -join ';') + ";${labels}amix=inputs=$i`:normalize=0,highpass=f=80,equalizer=f=3200:t=q:w=1.2:g=2.5,acompressor=threshold=-20dB:ratio=3:attack=5:release=150:makeup=2,apad=whole_dur=64[voice];" +
    "[voice]asplit=2[vkey][vmix];" +
    "[$music]volume=0.62[m];[m][vkey]sidechaincompress=threshold=0.02:ratio=8:attack=25:release=450:makeup=1[ducked];" +
    "[ducked][vmix]amix=inputs=2:normalize=0:duration=longest,loudnorm=I=-14:TP=-1.5:LRA=11,atrim=0:64[out]"
& $ffmpeg -y -hide_banner -loglevel error @inputs -i "$build\music.wav" -filter_complex $filter -map '[out]' -ar 48000 -c:a pcm_s16le "$build\mix.wav"
if ($LASTEXITCODE) { throw 'Mixing failed' }

Write-Host '5/5 Rendering 3840 frames in parallel'
# One part per CPU core (GDI+ drawing is single-threaded), then joined without re-encoding.
$total = 64 * 60
$parts = [Math]::Max(1, [Math]::Min(16, [int]$env:NUMBER_OF_PROCESSORS))
$per = [Math]::Ceiling($total / $parts)
$procs = @()
$list = @()
for ($p = 0; $p -lt $parts; $p++) {
    $a = $p * $per; $b = [Math]::Min($total, $a + $per)
    if ($a -ge $b) { break }
    $part = Join-Path $build ('part{0:00}.mp4' -f $p)
    $list += "file '$($part -replace '\\', '/')'"
    $procs += Start-Process "$build\render.exe" -ArgumentList 'video', "`"$ffmpeg`"", "`"$part`"", $a, $b -NoNewWindow -PassThru -RedirectStandardOutput (Join-Path $build ('part{0:00}.log' -f $p))
}
$procs | Wait-Process
foreach ($proc in $procs) { if ($proc.ExitCode) { throw "A render part failed (exit $($proc.ExitCode))" } }
Set-Content (Join-Path $build 'parts.txt') $list -Encoding ascii
& $ffmpeg -y -hide_banner -loglevel error -f concat -safe 0 -i (Join-Path $build 'parts.txt') -c copy "$build\video.mp4"
if ($LASTEXITCODE) { throw 'Joining the parts failed' }
$final = Join-Path $out 'ScreenVeil-promo.mp4'
& $ffmpeg -y -hide_banner -loglevel error -i "$build\video.mp4" -i "$build\mix.wav" -map 0:v -map 1:a -c:v copy -c:a aac -b:a 256k -shortest -movflags +faststart $final
if ($LASTEXITCODE) { throw 'Muxing failed' }
Write-Host "Done: $final"
