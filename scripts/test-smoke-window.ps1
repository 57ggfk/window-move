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
  if (!$quick.WaitForExit(10000)) { throw 'Exit-code fixture timed out' }
  Assert-SmokeFailure { Wait-SmokeWindowFor $quick 'SmokeQuickExit' 2 } `
    'exited \(7\) before showing its window' 'stale HasExited'
  Assert-SmokeFailure { Wait-SmokeManagerExit $quick 1000 } 'exit code 7' 'nonzero exit'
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
  Assert-SmokeFailure { Wait-SmokeManagerExit $hidden 100 } 'timed out' 'close timeout'
  Write-Host 'PASS: missing window timeout reports live process'
} finally {
  if (!$hidden.HasExited) { $hidden.Kill() }
  $hidden.Dispose()
}

$exe = Join-Path $PSScriptRoot '../target/release/window-move.exe'
if (-not (Test-Path $exe)) { throw "Missing release binary: $exe" }
Invoke-SmokeManager -Exe $exe -WaitSeconds 10 -TimeoutMs 3000 -Check {
  param($alive, $handle)
  if ($handle -eq [IntPtr]::Zero -or ![SmokeWindow]::Matches($handle, $alive.Id, $managerTitle)) {
    throw 'Manager window does not match process and title'
  }
  Write-Host 'PASS: Wait-SmokeWindowFor finds live manager window'
}

if ([SmokeWindow]::FindWindowW('Shell_TrayWnd', $null) -ne [IntPtr]::Zero) {
  Invoke-SmokeManager -Exe $exe -CloseToTray
}

Write-Host 'SMOKE WINDOW TEST OK'
