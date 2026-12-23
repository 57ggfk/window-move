param(
  [switch]$Layout,
  [int]$WaitSeconds = 4
)

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
Set-Location $proj

$exe = Join-Path $proj 'target\release\window-move.exe'
if (-not (Test-Path $exe)) {
  Write-Host "FAIL: release binary missing: $exe"
  exit 1
}

$binary = [System.IO.File]::ReadAllBytes($exe)
$peOffset = [BitConverter]::ToInt32($binary, 0x3c)
$subsystem = [BitConverter]::ToUInt16($binary, $peOffset + 24 + 68)
if ($subsystem -ne 2) {
  throw "Expected Windows GUI subsystem (2), found $subsystem"
}
Write-Host "PASS: Windows GUI subsystem"

$args = @()
if ($Layout) { $args += 'layout' }

Write-Host "launching: $exe $($args -join ' ')"
$proc = Start-Process -FilePath $exe -ArgumentList $args -PassThru
Start-Sleep -Seconds $WaitSeconds

$alive = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
if (-not $alive) {
  Write-Host "FAIL: process exited early (pid $($proc.Id))"
  exit 1
}

$title = $alive.MainWindowTitle
if ($title -notlike '*Window Move*') {
  Write-Host "FAIL: unexpected title '$title'"
  Stop-Process -Id $proc.Id -Force
  exit 1
}

Write-Host "PASS: window alive with title '$title' (pid $($proc.Id))"

# Verify it stays alive another moment, then close via WM_CLOSE for clean shutdown.
Start-Sleep -Seconds 1
$still = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
if (-not $still) {
  Write-Host "FAIL: process exited while alive check ran"
  exit 1
}

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Win32Smoke {
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
}
'@

# WM_CLOSE = 0x0010
[Win32Smoke]::PostMessage($still.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep -Seconds 2

$closed = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
if ($closed) {
  Write-Host "WARN: process did not close on WM_CLOSE; forcing"
  Stop-Process -Id $proc.Id -Force
  exit 1
}

Write-Host "PASS: window closed cleanly on WM_CLOSE"
exit 0
