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
. "$PSScriptRoot/smoke-window.ps1"

function Test-Topmost([IntPtr]$Handle) {
  $style = [SmokeWindow]::GetWindowLongW($Handle, -20) # GWL_EXSTYLE
  $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
  if ($style -eq 0 -and $errorCode -ne 0) { throw "Cannot read window style ($errorCode)" }
  return ($style -band 0x0008) -ne 0 # WS_EX_TOPMOST
}

function Invoke-Manager {
  # Rust writes UTF-8 to pipes even on desktops using a legacy code page.
  $previous = [Console]::OutputEncoding
  try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $output = & $exe @args 2>&1 | Out-String -Stream
    if ($LASTEXITCODE -ne 0) { throw "CLI failed ($LASTEXITCODE)" }
    return $output
  } finally {
    [Console]::OutputEncoding = $previous
  }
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
$fixtureHandle = [IntPtr]::Zero

try {
  $fixtureHandle = Wait-SmokeWindow $fixture $title
  $hwnd = '0x{0:x}' -f $fixtureHandle.ToInt64()
  function Get-FixtureRow {
    $alive = Get-Process -Id $fixture.Id -ErrorAction SilentlyContinue
    if (-not $alive) { throw "Fixture exited" }
    $alive.Dispose()
    if (![SmokeWindow]::Matches($fixtureHandle, $fixture.Id, $title)) {
      throw "Lost test window (PID $($fixture.Id), HWND $hwnd)"
    }
    $rows = @(Invoke-Manager list | Where-Object { $_.StartsWith("$hwnd`t") -and $_.Contains("`t$title`t") })
    if ($rows.Count -ne 1) { throw 'Failed to identify test window' }
    return $rows[0]
  }

  $null = Get-FixtureRow
  Write-Host "PASS: fixture PID $($fixture.Id), HWND $hwnd and title match"
  $managerHandle = [IntPtr]::Zero
  $manager = Start-Process -FilePath $exe -PassThru
  try {
    $managerHandle = Wait-SmokeWindow $manager $managerTitle
    if (!(Test-Topmost $managerHandle)) { throw 'Expected manager to start topmost' }
    if (Test-Topmost $fixtureHandle) { throw 'Expected a non-topmost fixture' }
    foreach ($expected in $true, $false) {
      $null = Get-FixtureRow
      Invoke-Manager --window-action $hwnd toggle-topmost
      $null = Get-FixtureRow
      $actual = Test-Topmost $fixtureHandle
      if ($actual -ne $expected) { throw "Fixture WS_EX_TOPMOST expected $expected, got $actual" }
      if (!(Get-Process -Id $manager.Id -ErrorAction SilentlyContinue) -or
          ![SmokeWindow]::Matches($managerHandle, $manager.Id, $managerTitle)) {
        throw 'Lost manager window'
      }
      if (!(Test-Topmost $managerHandle)) { throw 'Manager lost topmost' }
      Write-Host "PASS: fixture WS_EX_TOPMOST=$actual, manager WS_EX_TOPMOST=True"
    }
  } finally {
    if (Get-Process -Id $manager.Id -ErrorAction SilentlyContinue) {
      Close-SmokeWindow $manager $managerHandle $managerTitle
      if (!$manager.WaitForExit(4000)) { $manager.Kill() }
    }
    $manager.Dispose()
  }
  $current = Get-FixtureRow
  if ($current -cnotmatch "`t屏幕 ([0-9]+)`t") { throw 'Missing fixture screen' }
  $target = if ($screenCount -gt 1 -and $Matches[1] -eq '1') { 1 } else { 0 }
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
  if (Get-Process -Id $fixture.Id -ErrorAction SilentlyContinue) {
    Close-SmokeWindow $fixture $fixtureHandle $title
    if (!$fixture.WaitForExit(2000)) { $fixture.Kill() }
  }
  $fixture.Dispose()
}

foreach ($layoutMode in $false, $true) {
  & "$PSScriptRoot/smoke-gui.ps1" -Layout:$layoutMode -WaitSeconds $WaitSeconds
  if ($LASTEXITCODE -ne 0) { throw 'GUI smoke failed' }
}
Write-Host 'ALL PASS'
