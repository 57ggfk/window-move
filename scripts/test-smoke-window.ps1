#requires -Version 7.0
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/smoke-window.ps1"

function Assert-SmokeFailure([scriptblock]$Action, [string]$Pattern, [string]$Name) {
  $failed = $false
  try {
    $null = & $Action
  } catch {
    $failed = $true
    if ($_.Exception.Message -notmatch $Pattern) {
      throw "Expected '$Pattern' in '$Name', got: $($_.Exception.Message)"
    }
  }
  if (!$failed) { throw "Expected '$Name' to fail" }
}

$quick = Start-Process -FilePath (Get-Process -Id $PID).Path -ArgumentList @(
  '-NoProfile', '-Command', 'Start-Sleep -Milliseconds 150; exit 7'
) -PassThru
try {
  Assert-SmokeFailure { Wait-SmokeWindowFor $quick 'SmokeQuickExit' 2 } `
    'exited \(7\) before showing its window' 'stale HasExited'
  Write-Host 'PASS: stale HasExited reports process exit with code'
} finally {
  if (!$quick.HasExited) { $quick.Kill() }
  $quick.Dispose()
}

$hidden = Start-Process -FilePath (Get-Process -Id $PID).Path -ArgumentList @(
  '-NoProfile', '-Command', 'Start-Sleep -Seconds 3'
) -PassThru
try {
  Assert-SmokeFailure { Wait-SmokeWindowFor $hidden 'SmokeMissingWindow' 1 } `
    'Expected window not found for PID .* \(alive\)' 'missing window timeout'
  Write-Host 'PASS: missing window timeout reports live process'
} finally {
  if (!$hidden.HasExited) { $hidden.Kill() }
  $hidden.Dispose()
}

$exe = Join-Path $PSScriptRoot '../target/release/window-move.exe'
if (-not (Test-Path $exe)) { throw "Missing release binary: $exe" }
$alive = Start-Process -FilePath $exe -PassThru
try {
  $handle = Wait-SmokeWindowFor $alive $managerTitle 10
  Write-Host 'PASS: Wait-SmokeWindowFor finds live manager window'
  if ($handle -eq [IntPtr]::Zero) { throw 'Missing manager handle' }
  if (![SmokeWindow]::Matches($handle, $alive.Id, $managerTitle)) {
    throw 'Manager window does not match process and title'
  }
  Close-SmokeWindow $alive $handle $managerTitle
  if (!$alive.WaitForExit(3000)) { throw 'Fixture did not close on WM_CLOSE' }
  Write-Host 'PASS: Close-SmokeWindow closes manager window'
} finally {
  if (!$alive.HasExited) { $alive.Kill() }
  $alive.Dispose()
}

Write-Host 'SMOKE WINDOW TEST OK'
