Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SmokeWindow {
  delegate bool EnumCallback(IntPtr hwnd, IntPtr data);
  [DllImport("user32.dll")]
  static extern bool EnumWindows(EnumCallback callback, IntPtr data);
  [DllImport("user32.dll")]
  static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int length);
  [DllImport("user32.dll")]
  static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")]
  public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll", SetLastError = true)]
  public static extern int GetWindowLongW(IntPtr hwnd, int index);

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
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  do {
    if ($Process.HasExited) { throw "PID $($Process.Id) exited ($($Process.ExitCode)) before showing its window" }
    $handle = [SmokeWindow]::Find($Process.Id, $Title)
    if ($handle -ne [IntPtr]::Zero) { return $handle }
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $deadline)
  throw "Expected window not found for PID $($Process.Id)"
}

function Close-SmokeWindow([Diagnostics.Process]$Process, [IntPtr]$Handle, [string]$Title) {
  if (!$Process.HasExited -and [SmokeWindow]::Matches($Handle, $Process.Id, $Title)) {
    [void][SmokeWindow]::PostMessageW($Handle, 0x0010, 0, 0) # WM_CLOSE
  }
}
