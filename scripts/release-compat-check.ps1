#requires -Version 7.0
# Portable release-engineering compatibility check (no ISCC required).
# Verifies installer architecture authorization and bootstrap-PE wiring so the
# CI path cannot silently ship an x64 bootstrap for an ARM64 payload (Windows
# 10 ARM has no x64 emulation) or an unauthorized architecture.
param()

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot

function Read-Text([string]$Rel) {
  $p = Join-Path $proj $Rel
  if (-not (Test-Path $p)) { throw "BLOCKED: missing file $Rel" }
  Get-Content -Raw -LiteralPath $p
}

function Assert-True([bool]$Cond, [string]$Msg) {
  if (-not $Cond) { throw "BLOCKED: $Msg" }
  Write-Host "PASS: $Msg"
}

$arm64Iss = Read-Text 'packaging\window-move-arm64.iss'
$x64Iss = Read-Text 'packaging\window-move-x64.iss'
$build = Read-Text 'scripts\release-build.ps1'
$verify = Read-Text 'scripts\release-verify.ps1'

# ARM64 payload: x86 bootstrap, arm64-only authorization, no x64compatible gate.
Assert-True ($arm64Iss -match '(?m)^\s*SetupArchitecture=x86\s*$') 'arm64.iss pins SetupArchitecture=x86'
Assert-True ($arm64Iss -match '(?m)^\s*ArchitecturesAllowed=arm64\s*$') 'arm64.iss ArchitecturesAllowed=arm64'
Assert-True ($arm64Iss -match '(?m)^\s*ArchitecturesInstallIn64BitMode=arm64\s*$') 'arm64.iss ArchitecturesInstallIn64BitMode=arm64'
Assert-True ($arm64Iss -notmatch '(?m)^\s*ArchitecturesAllowed=.*x64compatible') 'arm64.iss does not require x64compatible'

# x64 payload: x64-only authorization.
Assert-True ($x64Iss -match '(?m)^\s*ArchitecturesAllowed=x64compatible and not arm64\s*$') 'x64.iss ArchitecturesAllowed=x64compatible and not arm64'
Assert-True ($x64Iss -match '(?m)^\s*ArchitecturesInstallIn64BitMode=x64compatible\s*$') 'x64.iss ArchitecturesInstallIn64BitMode=x64compatible'
Assert-True ($x64Iss -match '(?m)^\s*SetupArchitecture=x64\s*$') 'x64.iss pins SetupArchitecture=x64 (x64 bootstrap matches release-build 0x8664 check)'

# Build path must enforce bootstrap PE per arch and pin the arm64 x86 directive.
Assert-True ($build -match 'SetupArchitecture=x86') 'release-build.ps1 pins arm64 x86 bootstrap'
Assert-True ($build -match '0x014c') 'release-build.ps1 expects x86 bootstrap PE for arm64'
Assert-True ($build -match 'ArchitecturesAllowed=\.\*x64compatible') 'release-build.ps1 rejects x64compatible gate on arm64'

# Verify path must expect x86 bootstrap for arm64 payload.
Assert-True ($verify -match "expectedSetupArch = if \(\`$Arch -eq 'arm64'\) \{ 'x86' \} else \{ 'x64' \}") 'release-verify.ps1 expects x86 bootstrap for arm64'

# Version single source: Cargo.toml version must match release notes filename.
$cargo = Read-Text 'Cargo.toml'
$m = [regex]::Match($cargo, '(?m)^version = "([^"]+)"')
Assert-True $m.Success 'Cargo.toml has a version'
$version = $m.Groups[1].Value
$notes = Join-Path $proj "docs\RELEASE-NOTES-$version.md"
Assert-True (Test-Path $notes) "release notes exist for Cargo.toml version $version ($notes)"

Write-Host 'COMPAT OK: installer architectures and bootstrap wiring consistent'
