param(
  [switch]$Layout,
  [int]$WaitSeconds = 4
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/smoke-window.ps1"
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

Invoke-SmokeManager -Exe $exe -Layout:$Layout -WaitSeconds ([Math]::Max(10, $WaitSeconds)) -Check {
  param($proc, $handle)
  Write-Host "PASS: window alive with title '$managerTitle' (pid $($proc.Id))"
  Start-Sleep -Seconds 1
}
exit 0
