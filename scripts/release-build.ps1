#requires -Version 7.0
param(
  [Parameter(Mandatory=$true)][string]$Target,
  [string]$Installer = 'auto',
  [string]$OutRoot = 'target/release-artifacts',
  [string]$IsccPath = ''
)

if ($env:GITHUB_ACTIONS -eq "true" -and $Installer -eq "skip") { throw "BLOCKED: CI requires an installer" }

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
Set-Location $proj
. (Join-Path $PSScriptRoot 'release-iscc.ps1')

if ($IsccPath) {
  if (-not [System.IO.Path]::IsPathFullyQualified($IsccPath)) { throw "ISCC path must be fully qualified: $IsccPath" }
  if (-not (Test-Path -LiteralPath $IsccPath -PathType Leaf)) { throw "BLOCKED: ISCC path is not a file: $IsccPath" }
  $isccVersion = Get-IsccVersion -IsccPath $IsccPath
  if ($null -eq $isccVersion) { throw "BLOCKED: cannot read ISCC version at $IsccPath" }
  if ($isccVersion -ne '7.1.1') { throw "BLOCKED: ISCC at $IsccPath reports Inno Setup $isccVersion, expected 7.1.1" }
  Write-Host "PASS: ISCC $IsccPath reports Inno Setup $isccVersion"
} elseif ($Installer -ne 'skip') {
  throw "BLOCKED: no ISCC path provided (GitHub Actions must pass -IsccPath; no PATH fallback)"
}

$arch = switch ($Target) {
  'x86_64-pc-windows-msvc' { 'x64' }
  'aarch64-pc-windows-msvc' { 'arm64' }
  default { throw "Unsupported target: $Target" }
}

$iss = $null
if ($Installer -ne 'skip') {
  $iss = Join-Path $proj "packaging/window-move-$arch.iss"
  if (-not (Test-Path -LiteralPath $iss -PathType Leaf)) { throw "BLOCKED: missing Inno script $iss" }
  if ($arch -eq 'arm64') {
    $issText = Get-Content -Raw -LiteralPath $iss
    if ($issText -notmatch '(?m)^\s*SetupArchitecture=x86\s*$') {
      throw "BLOCKED: arm64 installer must pin SetupArchitecture=x86 (Win10 ARM has no x64 emulation): $iss"
    }
    if ($issText -match '(?m)^\s*ArchitecturesAllowed=.*x64compatible') {
      throw "BLOCKED: arm64 installer must not require x64compatible: $iss"
    }
  }
}

$out = Join-Path (Join-Path $proj $OutRoot) $arch
if (-not [System.IO.Path]::IsPathRooted($out)) { throw "OutDir must be absolute: $out" }
. ./scripts/release-source.ps1 -Arch $arch -OutDir $out

$cargoToml = Get-Content (Join-Path $proj 'Cargo.toml') -Raw
$versionMatch = [regex]::Match($cargoToml, '(?m)^version = "([^"]+)"')
if (-not $versionMatch.Success) { throw 'Could not read version from Cargo.toml' }
$version = $versionMatch.Groups[1].Value

Write-Host "Building $Target ($arch) version $version (static CRT)"
$env:RUSTFLAGS = '-Ctarget-feature=+crt-static'
cargo build --release --locked --target $Target
if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $Target" }
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue

$bin = "target/$Target/release/window-move.exe"
if (-not (Test-Path $bin)) { throw "Missing binary: $bin" }

New-Item -ItemType Directory -Path $out -Force | Out-Null
$zipName = "window-move-$version-$arch.zip"
$zipPath = Join-Path $out $zipName
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

$stage = Join-Path $out "stage-$arch"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Copy-Item $bin -Destination $stage
Copy-Item "assets/window-move.ico" -Destination $stage -ErrorAction SilentlyContinue
Copy-Item "LICENSE" -Destination $stage
Copy-Item "README.md" -Destination $stage -ErrorAction SilentlyContinue

Compress-Archive -Path "$stage/*" -DestinationPath $zipPath -CompressionLevel Optimal
Remove-Item $stage -Recurse -Force
Write-Host "Created: $zipPath ($((Get-Item $zipPath).Length) bytes)"

$exeSha = (Get-FileHash $bin -Algorithm SHA256).Hash
$zipSha = (Get-FileHash $zipPath -Algorithm SHA256).Hash
Add-Content -Path (Join-Path $out "RELEASE-META-$arch.txt") -Encoding ASCII -Value "zip_sha256=$zipSha`nexe_sha256=$exeSha"
Write-Host "Recorded zip_sha256=$zipSha exe_sha256=$exeSha"

if ($Installer -ne 'skip' -and $IsccPath) {
  $sourceDir = Join-Path $proj ("target/" + $Target + "/release")
  if (-not [System.IO.Path]::IsPathRooted($sourceDir)) { throw "SourceDir must be absolute: $sourceDir" }
  if (-not (Test-Path -LiteralPath (Join-Path $sourceDir 'window-move.exe'))) {
    throw "BLOCKED: payload EXE missing in $sourceDir"
  }
  & $IsccPath /DMyAppVersion=$version "/DSourceDir=$sourceDir" "/DOutDir=$out" $iss
  if ($LASTEXITCODE -ne 0) { throw "Inno Setup compile failed" }
  $setupPath = Join-Path $out "window-move-$version-$arch-setup.exe"
  $setupBytes = [System.IO.File]::ReadAllBytes($setupPath)
  $peOffset = [BitConverter]::ToInt32($setupBytes, 0x3c)
  $machine = [BitConverter]::ToUInt16($setupBytes, $peOffset + 4)
  $expected = if ($arch -eq 'arm64') { 0x014c } else { 0x8664 }
  if ($machine -ne $expected) {
    throw "BLOCKED: installer PE machine 0x$($machine.ToString('x')) != expected 0x$($expected.ToString('x')) for $arch"
  }
  Write-Host "PASS: installer bootstrap PE machine 0x$($machine.ToString('x')) for $arch"
  $setupSha = (Get-FileHash $setupPath -Algorithm SHA256).Hash
  Add-Content -Path (Join-Path $out "RELEASE-META-$arch.txt") -Encoding ASCII -Value "setup_sha256=$setupSha"
  Write-Host "Created installer for $arch (setup_sha256=$setupSha)"
}
Write-Host "BUILD OK: $arch"
