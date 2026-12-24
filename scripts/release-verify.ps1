#requires -Version 7.0
param(
  [Parameter(Mandatory=$true)][string]$Arch,
  [string]$Version,
  [string]$OutRoot = 'target/release-artifacts',
  [switch]$NoInstall,
  [switch]$GuiTest,
  [switch]$CiInstall
)

$ErrorActionPreference = 'Stop'
$proj = Split-Path -Parent $PSScriptRoot
if (-not $Version) {
  $cargoToml = Get-Content (Join-Path $proj 'Cargo.toml') -Raw
  $m = [regex]::Match($cargoToml, '(?m)^version = "([^"]+)"')
  if (-not $m.Success) { throw 'Could not read version from Cargo.toml' }
  $Version = $m.Groups[1].Value
}
$out = Join-Path (Join-Path $proj $OutRoot) $Arch
$zip = Join-Path $out "window-move-$Version-$Arch.zip"
$setup = Join-Path $out "window-move-$Version-$Arch-setup.exe"

function Get-PEArch([string]$path) {
  $bytes = [System.IO.File]::ReadAllBytes($path)
  $peOffset = [BitConverter]::ToInt32($bytes, 0x3c)
  $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
  if ($machine -eq 0x8664) { return 'x64' }
  if ($machine -eq 0xAA64) { return 'arm64' }
  if ($machine -eq 0x014c) { return 'x86' }
  return "unknown-0x$($machine.ToString('x'))"
}

function Get-PEImports([string]$path) {
  $bytes = [System.IO.File]::ReadAllBytes($path)
  $peOffset = [BitConverter]::ToInt32($bytes, 0x3c)
  $optOffset = $peOffset + 24
  $magic = [BitConverter]::ToUInt16($bytes, $optOffset)
  $dataDirOffset = $optOffset + $(if ($magic -eq 0x20b) { 112 } else { 96 })
  $importRva = [BitConverter]::ToUInt32($bytes, $dataDirOffset + 8)
  $sectionsOffset = $optOffset + $(if ($magic -eq 0x20b) { 240 } else { 224 })
  $numSections = [BitConverter]::ToUInt16($bytes, $peOffset + 6)
  if ($numSections -eq 0) { throw "PE section count is 0 (invalid or unsupported image): $path" }
  $sections = @()
  for ($i = 0; $i -lt $numSections; $i++) {
    $s = $sectionsOffset + $i * 40
    $vsize = [BitConverter]::ToUInt32($bytes, $s + 8)
    $vaddr = [BitConverter]::ToUInt32($bytes, $s + 12)
    $rawSize = [BitConverter]::ToUInt32($bytes, $s + 16)
    $rawPtr = [BitConverter]::ToUInt32($bytes, $s + 20)
    $sections += [pscustomobject]@{ VAddr = $vaddr; VSize = $vsize; RawPtr = $rawPtr; RawSize = $rawSize }
  }
  function RvaToOffset($rva) {
    foreach ($sec in $sections) {
      if ($rva -ge $sec.VAddr -and $rva -lt ($sec.VAddr + [Math]::Max($sec.VSize, $sec.RawSize))) {
        return $sec.RawPtr + ($rva - $sec.VAddr)
      }
    }
    return $null
  }
  $imports = @()
  $o = RvaToOffset $importRva
  while ($o -ne $null -and $o -lt $bytes.Length - 20) {
    $nameRva = [BitConverter]::ToUInt32($bytes, $o + 12)
    if ($nameRva -eq 0) { break }
    $nameOff = RvaToOffset $nameRva
    $name = ''
    for ($k = 0; $k -lt 200; $k++) {
      $c = [char]$bytes[$nameOff + $k]
      if ($c -eq [char]0) { break }
      $name += $c
    }
    $imports += $name
    $o += 20
  }
  return $imports
}

Write-Host "Verifying $Arch package v$Version"
if (-not (Test-Path $zip)) { throw "Missing zip: $zip" }
$hasSetup = Test-Path $setup
if (-not $NoInstall -and -not $hasSetup) { throw "Missing setup: $setup" }

# 1. ZIP: extract, check EXE/DLL architecture and runtime deps
$extractDir = Join-Path $env:TEMP "wm-verify-$Arch"
if (Test-Path $extractDir) { Remove-Item $extractDir -Recurse -Force }
Expand-Archive -Path $zip -DestinationPath $extractDir -Force
$exe = Get-ChildItem $extractDir -Filter '*.exe' | Select-Object -First 1
if (-not $exe) { throw "No EXE in zip" }
$exeArch = Get-PEArch $exe.FullName
if ($exeArch -ne $Arch) { throw "EXE arch mismatch: $exeArch != $Arch" }
Write-Host "PASS: EXE arch $exeArch matches $Arch"

$dlls = Get-ChildItem $extractDir -Filter '*.dll' -Recurse
foreach ($dll in $dlls) {
  $dllArch = Get-PEArch $dll.FullName
  if ($dllArch -ne $Arch) { throw "DLL arch mismatch: $($dll.Name) $dllArch != $Arch" }
}
Write-Host "PASS: $($dlls.Count) DLLs match $Arch"

$imports = Get-PEImports $exe.FullName
$bad = $imports | Where-Object { $_ -match 'VCRUNTIME|MSVCP|api-ms-win-crt' }
if ($bad) { throw "Static CRT violated: $($bad -join ', ')" }
Write-Host "PASS: no VCRUNTIME/MSVCP/api-ms-win-crt imports (static CRT)"

$greenExeSha = (Get-FileHash $exe.FullName -Algorithm SHA256).Hash
Write-Host "Green zip EXE SHA256: $greenExeSha"

# 2. CLI smoke: list must enumerate screens/windows
$listOut = & $exe.FullName list 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) { throw "list CLI failed: $listOut" }
if ($listOut -notmatch 'screens: \d+') { throw "list output missing screens" }
Write-Host "PASS: list CLI runs (screens/windows enumerated)"

# 3. GUI smoke: default startup, responsive, clean exit
if ($GuiTest) {
  $p = Start-Process -FilePath $exe.FullName -PassThru
  Start-Sleep -Seconds 4
  $alive = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
  if (-not $alive) { throw "GUI exited early" }
  if ($alive.MainWindowTitle -notlike '*Window Move*') { throw "Unexpected window title: $($alive.MainWindowTitle)" }
  Write-Host "PASS: GUI alive with title '$($alive.MainWindowTitle)'"
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
  Write-Host "PASS: GUI closed"
}

# 4. Installer: only on dedicated CI runner, never on user system
if ($hasSetup -and -not $NoInstall) {
  if (-not $CiInstall) { Write-Host "SKIP: installer install test requires dedicated CI runner (-CiInstall)"; }
  else {
    # Inno Setup installs are x86/x64 PEs. Windows 10 ARM has no x64
    # emulation, so the ARM64 payload must install via an x86 bootstrap;
    # the bootstrap arch is not the payload arch. The real payload arch is
    # verified on the installed EXE below.
    $setupArch = Get-PEArch $setup
    $expectedSetupArch = if ($Arch -eq 'arm64') { 'x86' } else { 'x64' }
    if ($setupArch -ne $expectedSetupArch) {
      throw "Setup bootstrap arch $setupArch != expected $expectedSetupArch for $Arch"
    }
    Write-Host "PASS: Setup bootstrap arch $setupArch for $Arch"
    $installDir = Join-Path $env:TEMP "wm-install-$Arch"
    if (Test-Path $installDir) { Remove-Item $installDir -Recurse -Force }
    $args = "/VERYSILENT","/SUPPRESSMSGBOXES","/NORESTART","/CURRENTUSER","/DIR=$installDir"
    $p = Start-Process -FilePath $setup -ArgumentList $args -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "Install failed: $($p.ExitCode)" }
    $instExe = Join-Path $installDir "window-move.exe"
    if (-not (Test-Path $instExe)) { throw "Installed EXE missing: $instExe" }
    $instArch = Get-PEArch $instExe
    if ($instArch -ne $Arch) { throw "Installed EXE arch mismatch: $instArch != $Arch" }
    $instImports = Get-PEImports $instExe
    $instBad = $instImports | Where-Object { $_ -match 'VCRUNTIME|MSVCP|api-ms-win-crt' }
    if ($instBad) { throw "Installed EXE static CRT violated: $($instBad -join ', ')" }
    $instExeSha = (Get-FileHash $instExe -Algorithm SHA256).Hash
    if ($instExeSha -ne $greenExeSha) {
      throw "Installed EXE SHA256 $instExeSha != green zip EXE SHA256 $greenExeSha (installer replaced payload)"
    }
    Write-Host "PASS: installed EXE SHA256 matches green zip EXE SHA256"
    # Installed EXE must actually run (CLI + GUI)
    $instList = & $instExe list 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "Installed EXE list failed: $instList" }
    if ($instList -notmatch 'screens: \d+') { throw "Installed EXE list output missing screens" }
    Write-Host "PASS: installed EXE list runs"
    $instProc = Start-Process -FilePath $instExe -PassThru
    Start-Sleep -Seconds 4
    $instAlive = Get-Process -Id $instProc.Id -ErrorAction SilentlyContinue
    if (-not $instAlive) { throw "Installed EXE GUI exited early" }
    if ($instAlive.MainWindowTitle -notlike '*Window Move*') { throw "Installed EXE unexpected title: $($instAlive.MainWindowTitle)" }
    Write-Host "PASS: installed EXE GUI alive with title '$($instAlive.MainWindowTitle)'"
    Stop-Process -Id $instProc.Id -Force -ErrorAction SilentlyContinue
    # Uninstall via Inno uninstaller, verify exit code and no residue
    $unins = Get-ChildItem $installDir -Filter 'unins*.exe' | Select-Object -First 1
    if (-not $unins) { throw "Uninstaller not found in $installDir" }
    $up = Start-Process -FilePath $unins.FullName -ArgumentList "/VERYSILENT","/SUPPRESSMSGBOXES","/NORESTART" -Wait -PassThru
    if ($up.ExitCode -ne 0) { throw "Uninstall failed: $($up.ExitCode)" }
    if (Test-Path $installDir) {
      $leftover = Get-ChildItem $installDir -Recurse -Force -ErrorAction SilentlyContinue
      if ($leftover) { throw "Uninstall left residue in $installDir" }
    }
    Write-Host "PASS: install+run+uninstall verified on CI runner"
  }
}

Remove-Item $extractDir -Recurse -Force
Write-Host "VERIFY OK: $Arch"
