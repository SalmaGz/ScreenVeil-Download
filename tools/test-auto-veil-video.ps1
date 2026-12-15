<#
  Checks that Auto-Veil waits while a video keeps the screen on, and veils once it stops.

  A stand-in "video player" holds a display-required power request, the same request browsers make
  while a video plays (Chrome and Edge call it "Video Wake Lock"). Auto-Veil is set to 1 minute.
  Nobody touches the keyboard or mouse during the test.

  Usage: tools\test-auto-veil-video.ps1 -Exe artifacts\publish\win-x64\ScreenVeil.exe
#>
param([Parameter(Mandatory)] [string]$Exe)

$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class VeilWindow {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
}
'@
# [NullString]::Value, not $null: PowerShell would pass "" and only find untitled windows.
function VeilShown { [VeilWindow]::FindWindow('ScreenVeil.Veil', [NullString]::Value) -ne [IntPtr]::Zero }

$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$data = Join-Path $temp 'ScreenVeilVideoTest'
Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $data | Out-Null
@{ OnboardingCompleted = $true; TrayTipShown = $true; AutoVeilOnIdle = $true; IdleMinutes = 1 } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json')
$env:SCREENVEIL_DATA_DIR = $data

$playerScript = Join-Path $data 'player.ps1'
Set-Content $playerScript @'
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Power {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct REASON_CONTEXT { public uint Version; public uint Flags; public string Reason; }
  [DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr PowerCreateRequest(ref REASON_CONTEXT context);
  [DllImport("kernel32.dll", SetLastError = true)] public static extern bool PowerSetRequest(IntPtr request, int type);
}
"@
$context = New-Object Power+REASON_CONTEXT
$context.Version = 0      # POWER_REQUEST_CONTEXT_VERSION
$context.Flags = 1        # POWER_REQUEST_CONTEXT_SIMPLE_STRING
$context.Reason = 'Video Wake Lock (ScreenVeil test)'
$request = [Power]::PowerCreateRequest([ref]$context)
if (-not [Power]::PowerSetRequest($request, 0)) {   # 0 = PowerRequestDisplayRequired
  throw "PowerSetRequest failed: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"
}
Start-Sleep -Seconds 900
'@

$player = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $playerScript -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 5
if ($player.HasExited) { throw "The stand-in video player stopped (exit code $($player.ExitCode))" }
Write-Host '--- Power requests while the stand-in video plays'
try { powercfg /requests | Out-Host } catch { Write-Host "powercfg unavailable: $_" }

$app = Start-Process $Exe -ArgumentList '--tray' -PassThru
try {
  # 1. Idle for well over the Auto-Veil time while the "video" plays: no veil.
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt 85) {
    if ($app.HasExited) { throw "ScreenVeil exited early with code $($app.ExitCode)" }
    if (VeilShown) { throw "Auto-Veil veiled after $([int]$clock.Elapsed.TotalSeconds) s although a video kept the screen on" }
    Start-Sleep -Seconds 1
  }
  Write-Host 'No veil while the video played (85 s without input, Auto-Veil set to 1 minute).'

  # 2. The video stops: Auto-Veil counts a full minute from then, then veils.
  Stop-Process -Id $player.Id -Force
  $stopped = [Diagnostics.Stopwatch]::StartNew()
  while (-not (VeilShown) -and $stopped.Elapsed.TotalSeconds -lt 100) { Start-Sleep -Seconds 1 }
  if (-not (VeilShown)) { throw 'Auto-Veil never veiled after the video stopped' }
  $after = [int]$stopped.Elapsed.TotalSeconds
  if ($after -lt 50) { throw "Auto-Veil veiled only $after s after the video stopped; it should wait the full minute" }
  Write-Host "Auto-Veil veiled $after s after the video stopped. Auto-Veil waits for videos."
} finally {
  Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
  Stop-Process -Id $player.Id -Force -ErrorAction SilentlyContinue
  Write-Host '--- ScreenVeil log'
  Get-Content (Join-Path $data 'logs/screenveil.log') -ErrorAction SilentlyContinue
}
