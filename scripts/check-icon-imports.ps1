# Run in an MSVC developer shell, or pass the path to dumpbin.exe.
param(
  [string]$Exe = (Join-Path $PSScriptRoot '../target/release/window-move.exe'),
  [string]$Dumpbin = 'dumpbin.exe'
)

$ErrorActionPreference = 'Stop'
$imports = & $Dumpbin /nologo /imports $Exe
if ($LASTEXITCODE -ne 0 -or !($imports -match '^\s*user32\.dll\s*$')) {
  throw "Cannot read USER32 imports from $Exe"
}

# These names may appear in the EXE as strings for GetProcAddress.
$required = $imports -match '\b(GetDpiForWindow|GetSystemMetricsForDpi)\s*$'
if ($required) {
  throw "Windows 10 1607 DPI APIs must be optional: $($required.Trim() -join ', ')"
}
Write-Host 'PASS: No mandatory Windows 10 1607 icon DPI imports'
