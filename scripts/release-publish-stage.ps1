#requires -Version 7.0
# Stage the exact four verified artifacts plus the ORIGINAL SHA256SUMS.txt into a
# brand-new empty directory, as siblings, for a bounded gh release upload.
# This step never rebuilds, never re-hashes into a new manifest, and never accepts
# extra files. Run after release-gate.ps1 -VerifyOnly.
param(
  [string]$OutRoot = 'target/release-artifacts',
  [string]$StageRoot = 'target/release-publish'
)

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'release-artifacts.ps1')

function Resolve-Root([string]$Root) {
  if ([System.IO.Path]::IsPathRooted($Root)) { return $Root }
  return Join-Path $proj $Root
}

$rootAbs = Resolve-Root $OutRoot
$stageAbs = Resolve-Root $StageRoot
$cargoVersion = Get-CargoVersion -Proj $proj
$expected = Get-ExpectedArtifacts -Version $cargoVersion -Root $rootAbs
$sumsPath = Join-Path $rootAbs 'SHA256SUMS.txt'

Write-Host "Staging four $cargoVersion artifacts from $rootAbs into $stageAbs"

# Re-read producer metadata so the manifest is checked against production records,
# not just against whatever the files happen to hash to.
$metaHashByName = @{}
foreach ($e in $expected) {
  $metaPath = Join-Path (Join-Path $rootAbs $e.Arch) "RELEASE-META-$($e.Arch).txt"
  if (-not (Test-Path -LiteralPath $metaPath)) { throw "BLOCKED: missing $metaPath" }
  $kv = @{}
  foreach ($line in @(Get-Content -LiteralPath $metaPath)) {
    $t = $line.TrimEnd(); $idx = $t.IndexOf('=')
    if ($idx -gt 0) { $kv[$t.Substring(0, $idx)] = $t.Substring($idx + 1).Trim() }
  }
  if ($kv['arch'] -ne $e.Arch) { throw "BLOCKED: RELEASE-META-$($e.Arch).txt arch mismatch" }
  if ($kv['version'] -ne $cargoVersion) { throw "BLOCKED: RELEASE-META-$($e.Arch).txt version $($kv['version']) != Cargo.toml $cargoVersion" }
  if ($e.Kind -eq 'zip') {
    $metaHashByName[$e.Name] = $kv['zip_sha256']
    # The inner EXE must still match the recorded payload hash.
    $tmp = Join-Path $env:TEMP "wm-stage-x-$($e.Arch)"
    if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
    Expand-Archive -LiteralPath $e.FullPath -DestinationPath $tmp -Force
    $innerExe = Get-ChildItem $tmp -Filter '*.exe' -Recurse | Select-Object -First 1
    if (-not $innerExe) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; throw "BLOCKED: no EXE inside $($e.Name)" }
    $innerExeSha = (Get-FileHash -LiteralPath $innerExe.FullName -Algorithm SHA256).Hash
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    if ($innerExeSha -ne $kv['exe_sha256']) { throw "BLOCKED: $($e.Name) internal EXE SHA256 $innerExeSha != recorded $($kv['exe_sha256'])" }
    Write-Host "PASS: $($e.Name) internal EXE matches producer metadata"
  } else {
    $metaHashByName[$e.Name] = $kv['setup_sha256']
  }
  if ((Get-ReleaseSha256 -Path $e.FullPath) -ne $metaHashByName[$e.Name]) {
    throw "BLOCKED: $($e.Name) on-disk hash does not match producer metadata"
  }
}

# Manifest must already be correct before staging (never rewritten here).
function Resolve-ExpectedPath([string]$Name) {
  $hit = @($expected | Where-Object Name -eq $Name)
  if ($hit.Count -ne 1) { return $null }
  return $hit[0].FullPath
}
Assert-ReleaseManifest -Path $sumsPath -Expected $expected -Resolver ${function:Resolve-ExpectedPath} -MetaMap $metaHashByName | Out-Null

# Reject strays so an unverified package cannot be picked up by name-based staging.
$strays = Find-StrayReleaseFiles -Root $rootAbs -Expected $expected
if (@($strays).Count -gt 0) { throw "BLOCKED: unverified zip/setup present: $($strays -join '; ')" }
Write-Host 'PASS: no stray zip/setup outside the four expected artifacts'

# Brand-new empty staging directory; the original manifest bytes are preserved.
if (Test-Path -LiteralPath $stageAbs) { Remove-Item -LiteralPath $stageAbs -Recurse -Force }
New-Item -ItemType Directory -Path $stageAbs -Force | Out-Null
foreach ($e in $expected) { Copy-Item -LiteralPath $e.FullPath -Destination (Join-Path $stageAbs $e.Name) }
Copy-Item -LiteralPath $sumsPath -Destination (Join-Path $stageAbs 'SHA256SUMS.txt')

$srcManifest = Get-ReleaseSha256 -Path $sumsPath
$dstManifest = Get-ReleaseSha256 -Path (Join-Path $stageAbs 'SHA256SUMS.txt')
if ($srcManifest -ne $dstManifest) { throw 'BLOCKED: staged manifest bytes differ from the original' }
Write-Host "PASS: staged SHA256SUMS.txt is byte-identical to the original"

# Same-level verification exactly as a user would run it after download.
function Resolve-StagePath([string]$Name) { return (Join-Path $stageAbs $Name) }
$stageExpected = Get-ExpectedArtifacts -Version $cargoVersion -Root $stageAbs
Assert-ReleaseManifest -Path (Join-Path $stageAbs 'SHA256SUMS.txt') -Expected $stageExpected -Resolver ${function:Resolve-StagePath} -MetaMap $metaHashByName | Out-Null

$files = @(Get-ChildItem -LiteralPath $stageAbs -File)
$dirs = @(Get-ChildItem -LiteralPath $stageAbs -Directory)
if ($dirs.Count -ne 0) { throw "BLOCKED: staging dir must not contain subdirectories" }
if ($files.Count -ne 5) { throw "BLOCKED: staging dir must hold exactly 5 files, found $($files.Count)" }
$names = @($files | ForEach-Object Name)
$want = @($expected | ForEach-Object Name) + 'SHA256SUMS.txt'
if (($names.Count -ne $want.Count) -or (@(Compare-Object $names $want).Count -ne 0)) {
  throw "BLOCKED: staging dir contents differ from the expected upload set: $($names -join ', ')"
}
$names | ForEach-Object { Write-Host "  stage: $_" }
Write-Host "STAGE OK: $stageAbs holds the four artifacts plus the original manifest"
