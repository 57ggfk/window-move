#requires -Version 7.0
# Shared, independently testable release-artifact helpers.
# The four deliverable names are derived ONLY from the Cargo version plus the
# fixed architecture list, so producer metadata, real files, the inner EXE and
# the manifest can all be checked against one authoritative expectation.
# Dot-source this file; it performs no side effects on load.

$script:ReleaseArches = @('x64', 'arm64')

function Get-CargoVersion {
  param([string]$Proj)
  $raw = Get-Content -Raw -LiteralPath (Join-Path $Proj 'Cargo.toml')
  $m = [regex]::Match($raw, '(?m)^version = "([^"]+)"')
  if (-not $m.Success) { throw 'Could not read version from Cargo.toml' }
  return $m.Groups[1].Value
}

function Get-ExpectedArtifacts {
  # Returns exactly four ordered entries: {Arch; Kind; Name; RelPath; FullPath}
  # Callers should assign with [array] so a filtered single item stays an array.
  param(
    [string]$Version,
    [string]$Root
  )
  if ([string]::IsNullOrWhiteSpace($Version)) { throw 'Get-ExpectedArtifacts: empty version' }
  $list = New-Object System.Collections.Generic.List[object]
  foreach ($arch in $script:ReleaseArches) {
    $list.Add([pscustomobject]@{
      Arch    = $arch
      Kind    = 'zip'
      Name    = "window-move-$Version-$arch.zip"
      RelPath = "$arch/window-move-$Version-$arch.zip"
    })
    $list.Add([pscustomobject]@{
      Arch    = $arch
      Kind    = 'setup'
      Name    = "window-move-$Version-$arch-setup.exe"
      RelPath = "$arch/window-move-$Version-$arch-setup.exe"
    })
  }
  if ($list.Count -ne 4) { throw 'Get-ExpectedArtifacts: expected exactly four artifacts' }
  if ((($list | ForEach-Object Name) | Sort-Object -Unique).Count -ne 4) { throw 'Get-ExpectedArtifacts: duplicate expected names' }
  foreach ($e in $list) {
    $full = Join-Path $Root $e.RelPath
    $e | Add-Member -NotePropertyName FullPath -NotePropertyValue $full
  }
  return $list.ToArray()
}

function Read-ReleaseManifest {
  # Parse a SHA256SUMS-style file into typed arrays. Keeps raw lines for byte checks.
  param([string]$Path)
  if (-not (Test-Path -LiteralPath $Path)) { throw "BLOCKED: manifest missing: $Path" }
  [array]$raw = Get-Content -LiteralPath $Path
  $entries = New-Object System.Collections.Generic.List[object]
  foreach ($line in $raw) {
    if ($line.Trim().Length -eq 0) { continue }
    $m = [regex]::Match($line, '^([0-9a-fA-F]{64})  (.+)$')
    if (-not $m.Success) { throw "BLOCKED: manifest line not '<sha256><2 spaces><bare name>': $line" }
    $name = $m.Groups[2].Value
    if ($name -match '[\\/]') { throw "BLOCKED: manifest name must be a bare filename (no path): $name" }
    $entries.Add([pscustomobject]@{ Sha = $m.Groups[1].Value.ToUpperInvariant(); Name = $name })
  }
  return [pscustomobject]@{ RawLines = [string[]]$raw; Entries = [object[]]$entries.ToArray() }
}

function Assert-ReleaseManifest {
  # Strictly verify an existing manifest against expected artifacts. Never writes.
  # $Resolver maps a bare name to its real on-disk path (or $null when absent).
  # Local names are deliberately uncommon: a caller-supplied $Resolver scriptblock
  # runs inside this scope under PowerShell dynamic scoping.
  param(
    [string]$Path,
    [object]$Expected,
    [scriptblock]$Resolver,
    [hashtable]$MetaMap
  )
  $parsed = Read-ReleaseManifest -Path $Path
  [array]$entries = $parsed.Entries
  if ($entries.Count -eq 0) { throw 'BLOCKED: manifest is empty' }
  if ($entries.Count -ne $Expected.Count) { throw "BLOCKED: manifest has $($entries.Count) entries, expected exactly $($Expected.Count)" }
  [array]$names = $entries | ForEach-Object { $_.Name }
  [array]$unique = $names | Sort-Object -Unique
  if ($unique.Count -ne $entries.Count) { throw "BLOCKED: manifest has duplicate names: $($names -join ', ')" }
  [array]$expectedNames = @()
  foreach ($listing in $Expected) { $expectedNames += $listing.Name }
  foreach ($n in $names) {
    if ($expectedNames -notcontains $n) { throw "BLOCKED: manifest references unexpected file: $n" }
  }
  foreach ($n in $expectedNames) {
    if ($names -notcontains $n) { throw "BLOCKED: manifest missing entry for $n" }
  }
  foreach ($entry in $entries) {
    $resolved = & $Resolver $entry.Name
    if (-not $resolved) { throw "BLOCKED: manifest entry $($entry.Name) does not map to a real file" }
    if (-not (Test-Path -LiteralPath $resolved)) { throw "BLOCKED: manifest entry $($entry.Name) points at absent file: $resolved" }
    $actual = (Get-FileHash -LiteralPath $resolved -Algorithm SHA256).Hash.ToUpperInvariant()
    if ($actual -ne $entry.Sha) { throw "BLOCKED: manifest hash for $($entry.Name) is $($entry.Sha), actual file is $actual" }
    [array]$expHits = @()
    foreach ($candidate in $Expected) { if ($candidate.Name -eq $entry.Name) { $expHits += $candidate } }
    if ($expHits.Count -ne 1) { throw "BLOCKED: manifest entry $($entry.Name) maps to $($expHits.Count) expected artifacts" }
    $expectedEntry = $expHits[0]
    $metaSha = $null
    if ($MetaMap) { $metaSha = $MetaMap[$entry.Name] }
    if ($metaSha -and $metaSha.ToUpperInvariant() -ne $entry.Sha) {
      throw "BLOCKED: manifest entry $($entry.Name) is bound to the wrong hash ($($entry.Sha)) vs producer metadata ($metaSha)"
    }
  }
  Write-Host "PASS: manifest verified: $($entries.Count) unique entries, names and hashes match real files"
  return [object[]]$entries
}

function Find-StrayReleaseFiles {
  # Any zip/setup under Root that is not one of the four expected real paths.
  param([string]$Root, [object]$Expected)
  [array]$allowed = @()
  foreach ($x in $Expected) { $allowed += [System.IO.Path]::GetFullPath($x.FullPath).TrimEnd('\').ToLowerInvariant() }
  $strays = New-Object System.Collections.Generic.List[string]
  foreach ($f in @(Get-ChildItem -LiteralPath $Root -Recurse -File)) {
    if ($f.Extension -eq '.zip' -or $f.Name -like '*-setup.exe') {
      $full = [System.IO.Path]::GetFullPath($f.FullName).TrimEnd('\').ToLowerInvariant()
      if ($allowed -notcontains $full) { $strays.Add($f.FullName) }
    }
  }
  return [string[]]$strays.ToArray()
}

function Copy-ReleaseArtifacts {
  # Collect the four verified files plus the original manifest into a brand-new
  # EMPTY flat directory, as siblings. Refuses a non-empty or existing directory
  # so nothing extra can ride along and names cannot overwrite each other.
  param(
    [object]$Expected,
    [string]$ManifestPath,
    [string]$DestDir
  )
  if (Test-Path -LiteralPath $DestDir) {
    $existing = @(Get-ChildItem -LiteralPath $DestDir -Recurse -Force)
    if ($existing.Count -ne 0) { throw "BLOCKED: publish staging dir is not empty: $DestDir" }
  } else {
    New-Item -ItemType Directory -Path $DestDir -Force | Out-Null
  }
  # Pre-flight every source so a missing artifact cannot leave a half-staged dir.
  if (-not (Test-Path -LiteralPath $ManifestPath)) { throw "BLOCKED: missing manifest before staging: $ManifestPath" }
  foreach ($e in $Expected) {
    if (-not (Test-Path -LiteralPath $e.FullPath)) { throw "BLOCKED: missing artifact before staging: $($e.FullPath)" }
  }
  foreach ($e in $Expected) {
    Copy-Item -LiteralPath $e.FullPath -Destination (Join-Path $DestDir $e.Name)
  }
  Copy-Item -LiteralPath $ManifestPath -Destination (Join-Path $DestDir 'SHA256SUMS.txt')
  $written = @(Get-ChildItem -LiteralPath $DestDir -File)
  $expectedCount = $Expected.Count + 1
  if ($written.Count -ne $expectedCount) { throw "BLOCKED: staged dir has $($written.Count) files, expected $expectedCount" }
  [array]$names = $written | ForEach-Object { $_.Name }
  foreach ($e in $Expected) { if ($names -notcontains $e.Name) { throw "BLOCKED: staged dir missing $($e.Name)" } }
  if ($names -notcontains 'SHA256SUMS.txt') { throw 'BLOCKED: staged dir missing SHA256SUMS.txt' }
  return [object[]]$written
}

function Get-ReleaseSha256 {
  param([string]$Path)
  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToUpperInvariant()
}
