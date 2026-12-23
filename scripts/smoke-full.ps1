param(
  [int]$WaitSeconds = 4,
  [string]$FixtureTitle
)

$ErrorActionPreference = 'Stop'
if ($FixtureTitle) {
  Add-Type -AssemblyName System.Windows.Forms
  $form = [System.Windows.Forms.Form]::new()
  $form.Text = $FixtureTitle
  $form.StartPosition = 'Manual'
  $form.SetBounds(64, 64, 480, 320)
  [System.Windows.Forms.Application]::Run($form)
  exit 0
}

$exe = Join-Path $PSScriptRoot '../target/release/window-move.exe'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class SmokeWindowStyle {
  [DllImport("user32.dll", SetLastError = true)]
  public static extern int GetWindowLongW(IntPtr hwnd, int index);
}
'@
function Test-Topmost([IntPtr]$Handle) {
  $style = [SmokeWindowStyle]::GetWindowLongW($Handle, -20) # GWL_EXSTYLE
  $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
  if ($style -eq 0 -and $errorCode -ne 0) { throw "Cannot read window style ($errorCode)" }
  return ($style -band 0x0008) -ne 0 # WS_EX_TOPMOST
}

function Invoke-Manager {
  $output = & $exe @args 2>&1 | Out-String -Stream
  if ($LASTEXITCODE -ne 0) { throw "CLI failed ($LASTEXITCODE): $output" }
  return $output
}

$list = Invoke-Manager list
$screenLine = $list -match '^screens: [0-9]+$'
if (!$screenLine -or !($list -match '^windows: [0-9]+$')) { throw 'Enumeration failed' }
$screenCount = [int]($screenLine[0] -replace '^screens: ', '')
if ($screenCount -lt 1) { throw 'Interactive Windows session required' }

$title = "PreviewSmoke-$([Guid]::NewGuid())"
$start = [Diagnostics.ProcessStartInfo]::new((Get-Process -Id $PID).Path)
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.Arguments = '-NoProfile -STA -File "{0}" -FixtureTitle {1}' -f $PSCommandPath, $title
$fixture = [Diagnostics.Process]::Start($start)

try {
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  do {
    Start-Sleep -Milliseconds 100
    $fixture.Refresh()
    if ($fixture.HasExited) { throw 'Fixture exited before showing a window' }
  } until ($fixture.MainWindowTitle -eq $title -or [DateTime]::UtcNow -ge $deadline)
  if ($fixture.MainWindowTitle -ne $title) { throw 'Fixture not ready' }
  $hwnd = '0x{0:x}' -f $fixture.MainWindowHandle.ToInt64()
  function Get-FixtureRow {
    $fixture.Refresh()
    if ($fixture.HasExited -or $fixture.MainWindowTitle -ne $title) { throw 'Lost test window' }
    $rows = @(Invoke-Manager list | Where-Object { $_.StartsWith("$hwnd`t") -and $_.Contains("`t$title`t") })
    if ($rows.Count -ne 1) { throw 'Failed to identify test window' }
    return $rows[0]
  }

  $initial = Get-FixtureRow
  $manager = Start-Process -FilePath $exe -PassThru
  try {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
      Start-Sleep -Milliseconds 100
      $manager.Refresh()
      if ($manager.HasExited) { throw 'Manager exited before topmost check' }
    } until ($manager.MainWindowTitle -like '*Window Move*' -or [DateTime]::UtcNow -ge $deadline)
    if ($manager.MainWindowTitle -notlike '*Window Move*') { throw 'Manager not ready' }
    $managerHandle = $manager.MainWindowHandle
    if (!(Test-Topmost $managerHandle)) { throw 'Expected manager to start topmost' }
    if (Test-Topmost $fixture.MainWindowHandle) { throw 'Expected a non-topmost fixture' }
    foreach ($expected in $true, $false) {
      $null = Get-FixtureRow
      Invoke-Manager --window-action $hwnd toggle-topmost
      $null = Get-FixtureRow
      $actual = Test-Topmost $fixture.MainWindowHandle
      if ($actual -ne $expected) { throw "Fixture WS_EX_TOPMOST expected $expected, got $actual" }
      if ($manager.HasExited -or !(Test-Topmost $managerHandle)) { throw 'Manager lost topmost' }
      Write-Host "PASS: fixture WS_EX_TOPMOST=$actual, manager WS_EX_TOPMOST=True"
    }
  } finally {
    if (!$manager.HasExited) {
      $manager.CloseMainWindow() | Out-Null
      if (!$manager.WaitForExit(4000)) { $manager.Kill() }
    }
    $manager.Dispose()
  }
  $target = if ($screenCount -gt 1 -and $initial.Contains("`t屏幕 1`t")) { 1 } else { 0 }
  Invoke-Manager --move-to-screen $hwnd $target
  if (!(Get-FixtureRow).Contains("`t屏幕 $($target + 1)`t")) { throw 'Wrong destination screen' }
  foreach ($action in 'maximize', 'restore') {
    Invoke-Manager --window-action $hwnd $action
    Start-Sleep -Milliseconds 400
    $expected = if ($action -eq 'maximize') { 'maximized' } else { 'normal' }
    if (!(Get-FixtureRow).EndsWith("`t$expected")) { throw "Expected $expected" }
  }
  Invoke-Manager --window-action $hwnd close
  if (!$fixture.WaitForExit(4000)) { throw 'Fixture did not close' }
} finally {
  if (!$fixture.HasExited) {
    $fixture.CloseMainWindow() | Out-Null
    if (!$fixture.WaitForExit(2000)) { $fixture.Kill() }
  }
  $fixture.Dispose()
}

foreach ($layoutMode in $false, $true) {
  & "$PSScriptRoot/smoke-gui.ps1" -Layout:$layoutMode -WaitSeconds $WaitSeconds
  if ($LASTEXITCODE -ne 0) { throw 'GUI smoke failed' }
}
Write-Host 'ALL PASS'
