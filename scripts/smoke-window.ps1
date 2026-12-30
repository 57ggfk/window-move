Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SmokeWindow {
  [StructLayout(LayoutKind.Sequential)]
  struct NotifyIconIdentifier {
    public uint cbSize;
    public IntPtr hWnd;
    public uint uID;
    public Guid guidItem;
  }
  [StructLayout(LayoutKind.Sequential)]
  struct NativeRect {
    public int Left;
    public int Top;
    public int Right;
    public int Bottom;
  }
  delegate bool EnumCallback(IntPtr hwnd, IntPtr data);
  [DllImport("user32.dll")]
  static extern bool EnumWindows(EnumCallback callback, IntPtr data);
  [DllImport("user32.dll")]
  public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  public static extern IntPtr FindWindowW(string cls, string title);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int length);
  [DllImport("user32.dll")]
  public static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")]
  public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll", SetLastError = true)]
  public static extern int GetWindowLongW(IntPtr hwnd, int index);
  [DllImport("shell32.dll")]
  static extern int Shell_NotifyIconGetRect(ref NotifyIconIdentifier identifier, out NativeRect rect);

  public static bool HasTrayIcon(IntPtr hwnd, uint id) {
    var identifier = new NotifyIconIdentifier {
      cbSize = (uint)Marshal.SizeOf(typeof(NotifyIconIdentifier)),
      hWnd = hwnd,
      uID = id
    };
    NativeRect rect;
    return Shell_NotifyIconGetRect(ref identifier, out rect) == 0;
  }

  // An IME overlay can be the first visible unowned window of the same process.
  public static IntPtr Find(int pid, string title) {
    IntPtr result = IntPtr.Zero;
    EnumWindows((hwnd, data) => {
      if (!Matches(hwnd, pid, title)) return true;
      result = hwnd;
      return false;
    }, IntPtr.Zero);
    return result;
  }

  public static bool Matches(IntPtr hwnd, int pid, string title) {
    if (!IsWindowVisible(hwnd) || GetWindowThreadProcessId(hwnd, out int owner) == 0 || owner != pid)
      return false;
    var text = new StringBuilder(title.Length + 2);
    return GetWindowTextW(hwnd, text, text.Capacity) == title.Length && text.ToString() == title;
  }
}
'@

$managerTitle = 'window-move · Window Move'

function Wait-SmokeWindow([Diagnostics.Process]$Process, [string]$Title) {
  return Wait-SmokeWindowFor $Process $Title 20
}

function Wait-SmokeWindowFor([Diagnostics.Process]$Process, [string]$Title, [int]$Seconds) {
  $deadline = [DateTime]::UtcNow.AddSeconds($Seconds)
  do {
    # Start-Process -PassThru can cache HasExited; Get-Process is authoritative.
    $handle = [SmokeWindow]::Find($Process.Id, $Title)
    if ($handle -ne [IntPtr]::Zero) { return $handle }
    $running = Get-Process -Id $Process.Id -ErrorAction SilentlyContinue
    if (-not $running) {
      $Process.Refresh()
      $code = if ($Process.HasExited) { $Process.ExitCode } else { 'unknown' }
      throw "PID $($Process.Id) exited ($code) before showing its window"
    }
    $running.Dispose()
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $deadline)
  throw "Expected window not found for PID $($Process.Id) (alive)"
}

function Close-SmokeWindow([Diagnostics.Process]$Process, [IntPtr]$Handle, [string]$Title) {
  if ($Process.HasExited -or ![SmokeWindow]::Matches($Handle, $Process.Id, $Title)) {
    throw "Lost window for PID $($Process.Id) before WM_CLOSE"
  }
  if (![SmokeWindow]::PostMessageW($Handle, 0x0010, 0, 0)) { throw 'WM_CLOSE failed' }
}

function Wait-SmokeManagerExit([Diagnostics.Process]$Process, [int]$TimeoutMs) {
  if (!$Process.WaitForExit($TimeoutMs)) {
    throw "Manager PID $($Process.Id) timed out after $TimeoutMs ms waiting for exit"
  }
  if ($Process.ExitCode -ne 0) { throw "Manager returned exit code $($Process.ExitCode)" }
}

function Test-SmokeTrayIcon([Diagnostics.Process]$Process) {
  if ([SmokeWindow]::FindWindowW('Shell_TrayWnd', $null) -eq [IntPtr]::Zero) {
    return $false
  }
  $tray = [SmokeWindow]::FindWindowW('WindowMoveTray', $null)
  $owner = 0
  if ($tray -eq [IntPtr]::Zero -or
      ![SmokeWindow]::GetWindowThreadProcessId($tray, [ref]$owner) -or
      $owner -ne $Process.Id) {
    return $false
  }
  $deadline = [datetime]::UtcNow.AddSeconds(2)
  do {
    if ([SmokeWindow]::HasTrayIcon($tray, 1)) { return $true }
    Start-Sleep -Milliseconds 50
  } while ([datetime]::UtcNow -lt $deadline)
  return $false
}

function Test-SmokeTrayClose([Diagnostics.Process]$Process, [IntPtr]$Handle, [int]$TimeoutMs) {
  if (!(Test-SmokeTrayIcon $Process)) {
    Write-Host 'INFO: tray icon unavailable; verifying default close exits normally'
    Close-SmokeWindow $Process $Handle $managerTitle
    Wait-SmokeManagerExit $Process $TimeoutMs
    return
  }

  $tray = [SmokeWindow]::FindWindowW('WindowMoveTray', $null)
  $owner = 0
  foreach ($command in 1, 3) { # Tray menu Open, then Exit
    if ($command -eq 3 -and ![SmokeWindow]::Matches($Handle, $Process.Id, $managerTitle)) {
      $Handle = Wait-SmokeWindowFor $Process $managerTitle 4
    }
    Close-SmokeWindow $Process $Handle $managerTitle
    $deadline = [datetime]::UtcNow.AddSeconds(4)
    while ([SmokeWindow]::IsWindowVisible($Handle) -and [datetime]::UtcNow -lt $deadline) {
      Start-Sleep -Milliseconds 50
    }
    if ($Process.WaitForExit(200)) {
      $Process.Refresh()
      $code = if ($Process.HasExited) { $Process.ExitCode } else { 'unknown' }
      throw "Tray icon was available but WM_CLOSE exited (code $code)"
    }
    if ([SmokeWindow]::IsWindowVisible($Handle)) {
      throw 'Expected WM_CLOSE to hide the manager and keep it running'
    }
    if (![SmokeWindow]::GetWindowThreadProcessId($tray, [ref]$owner) -or $owner -ne $Process.Id) {
      throw 'Lost tray window before WM_COMMAND'
    }
    if (![SmokeWindow]::PostMessageW($tray, 0x0111, $command, 0)) { throw 'Tray WM_COMMAND failed' }
    if ($command -eq 1 -and (Wait-SmokeWindowFor $Process $managerTitle 4) -ne $Handle) {
      throw 'Tray Open did not restore the same manager'
    }
  }
}

# Use a child-only profile and keep the manager off the user's global shortcuts.
function Invoke-SmokeManager {
  param(
    [string]$Exe,
    [switch]$Layout,
    [switch]$CloseToTray,
    [int]$WaitSeconds = 20,
    [int]$TimeoutMs = 2000,
    [scriptblock]$Check
  )
  $existing = $null
  if ([Threading.Mutex]::TryOpenExisting('Local\WindowMoveSingleInstance', [ref]$existing)) {
    $existing.Dispose()
    throw 'Window Move is already running in this session'
  }
  $profileRoot = Join-Path ([IO.Path]::GetTempPath()) ("wm-smoke-" + [guid]::NewGuid().ToString('N'))
  $folder = New-Item -ItemType Directory -Path (Join-Path $profileRoot 'Window Move')
  $manager = $null
  try {
    $preferences = @('toggle=off', 'move_foreground=off', 'tray_hint_shown=true')
    if (!$CloseToTray) { $preferences += 'close_action=exit' }
    $preferences | Set-Content -LiteralPath (Join-Path $folder.FullName 'settings.txt') -Encoding ascii
    $start = [Diagnostics.ProcessStartInfo]::new($Exe)
    $start.UseShellExecute = $false
    $start.EnvironmentVariables['LOCALAPPDATA'] = $profileRoot
    if ($Layout) { $start.Arguments = 'layout' }
    $manager = [Diagnostics.Process]::Start($start)
    $handle = Wait-SmokeWindowFor $manager $managerTitle $WaitSeconds
    if ($Check) { & $Check $manager $handle }
    if ($CloseToTray) {
      Test-SmokeTrayClose $manager $handle $TimeoutMs
    } else {
      Close-SmokeWindow $manager $handle $managerTitle
    }
    Wait-SmokeManagerExit $manager $TimeoutMs
    Write-Host "PASS: manager PID $($manager.Id) layout=$Layout close-to-tray=$CloseToTray (exit=0)"
  } finally {
    if ($manager) {
      if (!$manager.HasExited) {
        $manager.Kill()
        [void]$manager.WaitForExit(2000)
      }
      $manager.Dispose()
    }
    Remove-Item -LiteralPath $profileRoot -Recurse -Force
  }
}
