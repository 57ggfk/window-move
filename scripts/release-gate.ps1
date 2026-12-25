#requires -Version 7.0
param(
  [string]$OutRoot = 'target/release-artifacts',
  [switch]$VerifyOnly
)

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'release-artifacts.ps1')

function Resolve-Root([string]$Root) {
  if ([System.IO.Path]::IsPathRooted($Root)) { return $Root }
  return Join-Path $proj $Root
}

function Get-Meta([string]$Arch, [string]$Dir) {
  $metaPath = Join-Path $Dir "RELEASE-META-$Arch.txt"
  if (-not (Test-Path $metaPath)) { throw "BLOCKED: missing RELEASE-META-$Arch.txt" }
  $kv = @{}
  foreach ($line in (Get-Content $metaPath)) {
    $line = $line.TrimEnd()
    $idx = $line.IndexOf('=')
    if ($idx -gt 0) { $kv[$line.Substring(0, $idx)] = $line.Substring($idx + 1).Trim() }
  }
  foreach ($k in 'commit','tree','version','arch','zip_sha256','exe_sha256','setup_sha256') {
    if (-not $kv.ContainsKey($k)) { throw "BLOCKED: RELEASE-META-$Arch.txt missing key $k" }
  }
  if ($kv['arch'] -ne $Arch) { throw "BLOCKED: RELEASE-META-$Arch.txt arch=$($kv['arch']) != $Arch" }
  return $kv
}

$cargoVersion = Get-CargoVersion -Proj $proj
$rootAbs = Resolve-Root $OutRoot
# The four deliverable names are derived from the Cargo version plus the fixed
# architecture list; nothing else may be published.
$expected = Get-ExpectedArtifacts -Version $cargoVersion -Root $rootAbs
$sumsPath = Join-Path $rootAbs 'SHA256SUMS.txt'

# Source binding: every RELEASE-META's commit/tree must match the actual git HEAD,
# not merely agree with each other (blocks wrong-source or swapped artifacts).
$headCommit = (& git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Could not read HEAD commit' }
$headTree = (& git rev-parse 'HEAD^{tree}').Trim()
if ($LASTEXITCODE -ne 0) { throw 'Could not read HEAD tree' }

$final = New-Object System.Collections.Generic.List[string]
$metaAll = @{}
$metaHashByName = @{}
foreach ($arch in 'x64','arm64') {
  $dir = Join-Path $rootAbs $arch
  if (-not (Test-Path $dir)) { throw "BLOCKED: missing artifact dir for $arch" }
  $meta = Get-Meta $arch $dir
  $metaAll[$arch] = $meta

  $zipName = "window-move-$($meta['version'])-$arch.zip"
  $zipPath = Join-Path $dir $zipName
  if (-not (Test-Path $zipPath)) { throw "BLOCKED: missing artifact $zipName" }
  $actualZip = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash
  if ($actualZip -ne $meta['zip_sha256']) {
    throw "BLOCKED: $zipName SHA256 mismatch (recorded=$($meta['zip_sha256']) actual=$actualZip)"
  }
  Write-Host "PASS: $zipName SHA256 matches recorded hash"
  $metaHashByName[$zipName] = $actualZip
  # Independently verify the real EXE inside the ZIP (not just the exe_sha256 field).
  $tmp = Join-Path $env:TEMP "wm-gate-x-$arch"
  if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
  Expand-Archive -LiteralPath $zipPath -DestinationPath $tmp -Force
  $innerExe = Get-ChildItem $tmp -Filter '*.exe' -Recurse | Select-Object -First 1
  if (-not $innerExe) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; throw "BLOCKED: no EXE inside $zipName" }
  $innerExeSha = (Get-FileHash -LiteralPath $innerExe.FullName -Algorithm SHA256).Hash
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
  if ($innerExeSha -ne $meta['exe_sha256']) {
    throw "BLOCKED: $zipName internal EXE SHA256 $innerExeSha != recorded exe_sha256 $($meta['exe_sha256'])"
  }
  Write-Host "PASS: $zipName internal EXE SHA256 matches exe_sha256"
  $final.Add("$actualZip  $zipName")

  $setupName = "window-move-$($meta['version'])-$arch-setup.exe"
  $setupPath = Join-Path $dir $setupName
  if (-not (Test-Path $setupPath)) { throw "BLOCKED: missing installer $setupName" }
  $actualSetup = (Get-FileHash -LiteralPath $setupPath -Algorithm SHA256).Hash
  if ($actualSetup -ne $meta['setup_sha256']) {
    throw "BLOCKED: $setupName SHA256 mismatch (recorded=$($meta['setup_sha256']) actual=$actualSetup)"
  }
  Write-Host "PASS: $setupName SHA256 matches recorded hash"
  $final.Add("$actualSetup  $setupName")
  $metaHashByName[$setupName] = $actualSetup
}

# Cross-arch source binding: both arches must share commit/tree/version
$m0 = $metaAll['x64']; $m1 = $metaAll['arm64']
if ($m0['commit'] -ne $m1['commit']) { throw "BLOCKED: source commit differs between arches ($($m0['commit'])) != ($($m1['commit']))" }
if ($m0['tree'] -ne $m1['tree']) { throw "BLOCKED: source tree differs between arches" }
if ($m0['version'] -ne $m1['version']) { throw "BLOCKED: version differs between arches" }
if ($m0['commit'] -ne $headCommit) { throw "BLOCKED: artifact commit $($m0['commit']) != git HEAD $headCommit" }
if ($m0['tree'] -ne $headTree) { throw "BLOCKED: artifact tree $($m0['tree']) != git HEAD tree $headTree" }
if ($m0['version'] -ne $cargoVersion) { throw "BLOCKED: artifact version $($m0['version']) != Cargo.toml $cargoVersion" }
Write-Host "PASS: source binding commit=$($m0['commit']) tree=$($m0['tree']) version=$($m0['version']) (both arches agree, match git HEAD, match Cargo.toml)"

# Exactly four artifacts, no duplicates or extras
$total = 0
foreach ($arch in 'x64','arm64') {
  $dir = Join-Path $rootAbs $arch
  $zips = @(Get-ChildItem $dir -Filter '*.zip')
  $setups = @(Get-ChildItem $dir -Filter '*-setup.exe')
  if ($zips.Count -ne 1) { throw "BLOCKED: $arch has $($zips.Count) zips, need 1" }
  if ($setups.Count -ne 1) { throw "BLOCKED: $arch has $($setups.Count) installers, need 1" }
  $total += 2
}
if ($total -ne 4) { throw "BLOCKED: expected 4 artifacts, found $total" }
Write-Host "PASS: exactly 4 artifacts (x64/arm64 zip + setup), no duplicates"

# No stray zip/setup may hide at the top level or in unexpected nested dirs:
# only the four expected files are publishable.
$strays = Find-StrayReleaseFiles -Root $rootAbs -Expected $expected
if (@($strays).Count -gt 0) {
  throw "BLOCKED: unverified zip/setup files present (top level or nested): $($strays -join '; ')"
}
Write-Host "PASS: no stray zip/setup outside the four expected artifacts"

function Resolve-ExpectedPath([string]$Name) {
  $hit = @($expected | Where-Object Name -eq $Name)
  if ($hit.Count -ne 1) { return $null }
  return $hit[0].FullPath
}

if ($VerifyOnly) {
  # Publish re-verification: the ORIGINAL manifest must exist and be exactly right.
  # Never rewrite, never recompute-and-overwrite, whatever the outcome.
  Assert-ReleaseManifest -Path $sumsPath -Expected $expected -Resolver ${function:Resolve-ExpectedPath} -MetaMap $metaHashByName | Out-Null
  Write-Host 'VerifyOnly: original SHA256SUMS.txt verified and left byte-identical'
} else {
  # Normal mode is the ONLY mode allowed to produce SHA256SUMS.txt. Any leftover
  # copy from a previous run must not survive into this build.
  if (Test-Path -LiteralPath $sumsPath) {
    Remove-Item -LiteralPath $sumsPath -Force
    Write-Host "Removed stale SHA256SUMS.txt before regeneration: $sumsPath"
  }
  [System.IO.File]::WriteAllText($sumsPath, ($final -join "`n") + "`n", [System.Text.Encoding]::ASCII)
  Write-Host "Wrote $sumsPath"
  Get-Content $sumsPath | ForEach-Object { Write-Host "  $_" }
  # Self-verify what we just wrote so a stale/partial read cannot slip through.
  Assert-ReleaseManifest -Path $sumsPath -Expected $expected -Resolver ${function:Resolve-ExpectedPath} -MetaMap $metaHashByName | Out-Null
}

Write-Host "GATE OK: 4 artifacts + SHA256 consistent for v$cargoVersion"
