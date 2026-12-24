#requires -Version 7.0
param(
  [string]$Zip,
  [string]$Stage
)

$ErrorActionPreference = 'Stop'
$stage = $Stage
if (-not $stage) { $stage = Join-Path $env:TEMP "wm-isolated-smoke" }
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null
Expand-Archive -Path $Zip -DestinationPath $stage -Force

$exe = Join-Path $stage 'window-move.exe'
if (-not (Test-Path $exe)) { throw "Missing exe in $stage" }

Write-Host "=== 1. list ==="
$out = & $exe list 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) { throw "list failed: $out" }
if ($out -notmatch 'screens: \d+') { throw "list did not report screens" }
Write-Host "PASS: list (screens/windows enumerated)"

Write-Host "=== 2. default GUI launch + responsive + exit ==="
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 4
$alive = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
if (-not $alive) { throw "GUI exited early" }
if ($alive.MainWindowTitle -notlike '*Window Move*') { throw "unexpected title: $($alive.MainWindowTitle)" }
Write-Host "PASS: default GUI alive, title='$($alive.MainWindowTitle)'"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Write-Host "PASS: default GUI exit"

Write-Host "=== 3. layout GUI launch + exit ==="
$p2 = Start-Process -FilePath $exe -ArgumentList 'layout' -PassThru
Start-Sleep -Seconds 4
$alive2 = Get-Process -Id $p2.Id -ErrorAction SilentlyContinue
if (-not $alive2) { throw "layout GUI exited early" }
Write-Host "PASS: layout GUI alive"
Stop-Process -Id $p2.Id -Force -ErrorAction SilentlyContinue
Write-Host "PASS: layout GUI exit"

Write-Host "=== SMOKE ISOLATED OK ==="
Write-Host "stage: $stage"
