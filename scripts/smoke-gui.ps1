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

$args = @()
if ($Layout) { $args += 'layout' }

Write-Host "launching: $exe $($args -join ' ')"
$proc = Start-Process -FilePath $exe -ArgumentList $args -PassThru
try {
  Start-Sleep -Seconds $WaitSeconds
  $handle = [SmokeWindow]::Find($proc.Id, $managerTitle)
  if ($proc.HasExited -or $handle -eq [IntPtr]::Zero) { throw 'Manager window not ready' }
  Write-Host "PASS: window alive with title '$managerTitle' (pid $($proc.Id))"

  Start-Sleep -Seconds 1
  if ($proc.HasExited -or ![SmokeWindow]::Matches($handle, $proc.Id, $managerTitle)) {
    throw 'Manager window lost during alive check'
  }
  Close-SmokeWindow $proc $handle $managerTitle
  if (!$proc.WaitForExit(2000)) { throw 'Manager did not close on WM_CLOSE' }
  Write-Host "PASS: window closed cleanly on WM_CLOSE"
} finally {
  if (!$proc.HasExited) { $proc.Kill() }
  $proc.Dispose()
}
exit 0
