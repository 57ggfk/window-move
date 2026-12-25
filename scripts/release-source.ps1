#requires -Version 7.0
param(
  [Parameter(Mandatory=$true)][string]$Arch,
  [Parameter(Mandatory=$true)][string]$OutDir
)

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
Set-Location $proj

$cargoToml = Get-Content (Join-Path $proj 'Cargo.toml') -Raw
$versionMatch = [regex]::Match($cargoToml, '(?m)^version = "([^"]+)"')
if (-not $versionMatch.Success) { throw 'Could not read version from Cargo.toml' }
$version = $versionMatch.Groups[1].Value

$commit = (& git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Could not read HEAD commit' }
$tree = (& git rev-parse 'HEAD^{tree}').Trim()
if ($LASTEXITCODE -ne 0) { throw 'Could not read HEAD tree' }

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$meta = Join-Path $OutDir "RELEASE-META-$Arch.txt"
@(
"commit=$commit",
"tree=$tree",
"version=$version",
"arch=$Arch"
) | Set-Content -Path $meta -Encoding ASCII
Write-Host "RELEASE-META-${Arch}: commit=$commit tree=$tree version=$version arch=$Arch"
