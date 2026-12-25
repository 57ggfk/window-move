#requires -Version 7.0
# Shared Inno Setup compiler helpers. Dot-source this file; it only defines
# functions and performs no side effects on load.

function Get-IsccVersionFromText([string]$Raw) {
  if ([string]::IsNullOrWhiteSpace($Raw)) { return $null }
  $version = $Raw.Trim()
  if ($version -notmatch '^\d+\.\d+\.\d+$') { return $null }
  return $version
}

function Get-IsccVersion {
  param([string]$IsccPath)
  if ([string]::IsNullOrWhiteSpace($IsccPath) -or -not (Test-Path -LiteralPath $IsccPath)) { return $null }
  $psi = [System.Diagnostics.ProcessStartInfo]::new()
  $psi.FileName = $IsccPath
  $psi.Arguments = '--version'
  $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true
  $psi.RedirectStandardError = $true
  $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
  $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8
  $proc = [System.Diagnostics.Process]::Start($psi)
  $stdout = $proc.StandardOutput.ReadToEnd()
  $proc.WaitForExit()
  $proc.StandardError.ReadToEnd() | Out-Null
  if ($proc.ExitCode -ne 0) { return $null }
  return Get-IsccVersionFromText $stdout
}
