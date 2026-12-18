param([int]$X, [int]$Y)
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class WinX {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  public static IntPtr Find(uint pid, string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid) {
        var sb = new StringBuilder(256); GetWindowTextW(h, sb, 256);
        if (sb.ToString() == title) { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@
[WinX]::SetProcessDPIAware() | Out-Null
$p = Get-Process todo-super -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { Write-Output 'no process'; exit 1 }
$h = [WinX]::Find([uint32]$p.Id, 'TodoSuper')
if ($h -eq [IntPtr]::Zero) { Write-Output 'no window'; exit 1 }
[WinX]::ShowWindow($h, 9) | Out-Null
[WinX]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 400
$pt = New-Object WinX+POINT
$pt.X = $X; $pt.Y = $Y
[WinX]::ClientToScreen($h, [ref]$pt) | Out-Null
Write-Output "click screen $($pt.X),$($pt.Y)"
[WinX]::SetCursorPos($pt.X, $pt.Y) | Out-Null
Start-Sleep -Milliseconds 150
[WinX]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[WinX]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
