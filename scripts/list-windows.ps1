param([string]$Proc = 'todo-super')
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class WinEnum {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  public struct RECT { public int L, T, R, B; }
  public static List<string> List(uint target) {
    var res = new List<string>();
    EnumWindows((h, l) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (pid == target) {
        var sb = new StringBuilder(256);
        GetWindowTextW(h, sb, 256);
        RECT r; GetWindowRect(h, out r);
        res.Add(string.Format("hwnd={0} vis={1} title=[{2}] rect={3},{4},{5},{6}", h, IsWindowVisible(h), sb.ToString(), r.L, r.T, r.R, r.B));
      }
      return true;
    }, IntPtr.Zero);
    return res;
  }
}
"@
Get-Process $Proc -ErrorAction SilentlyContinue | ForEach-Object {
  Write-Output ("pid " + $_.Id + " handle " + $_.MainWindowHandle)
  [WinEnum]::List([uint32]$_.Id) | ForEach-Object { Write-Output $_ }
}
