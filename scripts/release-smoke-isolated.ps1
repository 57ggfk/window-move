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
  $p = Start-Process -FilePath $exe -PassThru
  try {
    $handle = Wait-SmokeWindow $p $managerTitle
    $alive = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
    if (-not $alive) { throw 'GUI exited early' }
    Write-Host "PASS: default GUI alive with title=$managerTitle"
    Close-SmokeWindow $p $handle $managerTitle
    if (-not $p.WaitForExit(2000)) { throw 'default GUI did not close on WM_CLOSE' }
    if ($p.ExitCode -ne 0) { throw "default GUI exited nonzero: $($p.ExitCode)" }
    Write-Host 'PASS: default GUI closed cleanly (exit=0)'
  } finally {
    if (Get-Process -Id $p.Id -ErrorAction SilentlyContinue) { $p.Kill() }
  }

  Write-Host '=== 3. layout GUI launch + exit ==='
  $p2 = Start-Process -FilePath $exe -ArgumentList 'layout' -PassThru
  try {
    $handle2 = Wait-SmokeWindow $p2 $managerTitle
    $alive2 = Get-Process -Id $p2.Id -ErrorAction SilentlyContinue
    if (-not $alive2) { throw 'layout GUI exited early' }
    Write-Host 'PASS: layout GUI alive'
    Close-SmokeWindow $p2 $handle2 $managerTitle
    if (-not $p2.WaitForExit(2000)) { throw 'layout GUI did not close on WM_CLOSE' }
    if ($p2.ExitCode -ne 0) { throw "layout GUI exited nonzero: $($p2.ExitCode)" }
    Write-Host 'PASS: layout GUI closed cleanly (exit=0)'
  } finally {
    if (Get-Process -Id $p2.Id -ErrorAction SilentlyContinue) { $p2.Kill() }
  }

  Write-Host '=== SMOKE ISOLATED OK ==='
} finally {
  if ($owned) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
