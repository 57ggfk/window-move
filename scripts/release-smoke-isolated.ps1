#requires -Version 7.0
param(
  [string]$Zip
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/smoke-window.ps1"

$stage = Join-Path $env:TEMP ("wm-isolated-smoke-" + [Guid]::NewGuid().ToString('N'))
$owned = $false
try {
  if (-not $Zip) { throw 'Missing -Zip' }
  New-Item -ItemType Directory -Path $stage -Force | Out-Null
  $owned = $true
  Expand-Archive -Path $Zip -DestinationPath $stage -Force

  $exe = Join-Path $stage 'window-move.exe'
  if (-not (Test-Path $exe)) { throw "Missing exe in $stage" }

  Write-Host '=== 1. list ==='
  $out = & $exe list 2>&1 | Out-String
  if ($LASTEXITCODE -ne 0) { throw "list failed: $out" }
  if ($out -notmatch 'screens: \d+') { throw 'list did not report screens' }
  Write-Host 'PASS: list (screens/windows enumerated)'

  Write-Host '=== 2. default GUI launch + responsive + exit ==='
  Invoke-SmokeManager -Exe $exe

  Write-Host '=== 3. layout GUI launch + exit ==='
  Invoke-SmokeManager -Exe $exe -Layout

  if ([SmokeWindow]::FindWindowW('Shell_TrayWnd', $null) -ne [IntPtr]::Zero) {
    Write-Host '=== 4. default close + tray Open + tray Exit ==='
    Invoke-SmokeManager -Exe $exe -CloseToTray
  } else {
    Write-Host 'SKIP: this desktop has no system tray'
  }

  Write-Host '=== SMOKE ISOLATED OK ==='
} finally {
  if ($owned) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
