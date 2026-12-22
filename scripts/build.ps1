param(
  [switch]$Release
)
$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
Set-Location $proj
if ($Release) {
  cargo build --release
  Write-Host "built: target/release/window-move.exe"
} else {
  cargo build
  Write-Host "built: target/debug/window-move.exe"
}
