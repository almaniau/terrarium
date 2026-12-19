# Does a running program free the mouse for every other one? Confines the
# cursor to the screen less one pixel and counts how often that is undone.
# 0 is right; Terrarium as wallpaper used to free it every frame.
#   powershell -ExecutionPolicy Bypass -File scripts/mouse-lock-check.ps1 -Seconds 10
param([int]$Seconds = 10)
Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Text;
public static class Clip {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool ClipCursor(ref R r);
  [DllImport("user32.dll", EntryPoint="ClipCursor")] static extern bool Free(IntPtr p);
  [DllImport("user32.dll")] static extern bool GetClipCursor(out R r);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  public static string Run(int seconds) {
    SetProcessDPIAware();
    var want = new R { l = 1, t = 1, r = GetSystemMetrics(0) - 1, b = GetSystemMetrics(1) - 1 };
    var sb = new StringBuilder(); var sw = Stopwatch.StartNew(); int lost = 0, sw_ = 0; long last = -1000; IntPtr fg = GetForegroundWindow(); int fgc = 0;
    try {
      ClipCursor(ref want);
      while (sw.ElapsedMilliseconds < seconds * 1000) {
        R now; GetClipCursor(out now);
        var f = GetForegroundWindow(); if (f != fg) { fgc++; fg = f; last = sw.ElapsedMilliseconds; }
        if (now.l != want.l || now.t != want.t || now.r != want.r || now.b != want.b) {
          // Windows itself frees the mouse when you switch windows.
          System.Threading.Thread.Sleep(20); f = GetForegroundWindow(); if (f != fg) { fgc++; fg = f; last = sw.ElapsedMilliseconds; }
          if (sw.ElapsedMilliseconds - last < 300) sw_++; else lost++;
          if (lost > 0 && lost <= 8) sb.Append(sw.ElapsedMilliseconds).Append("ms ").Append(now.l+","+now.t+","+now.r+","+now.b).Append("; ");
          ClipCursor(ref want);
        }
        System.Threading.Thread.Sleep(1);
      }
    } finally { Free(IntPtr.Zero); }
    var c = new StringBuilder(64); GetClassName(fg, c, 64);
    return "freed " + lost + " times in " + seconds + " s, plus " + sw_ + " by switching windows; foreground changes " + fgc + " (now " + c + "); " + sb;
  }
}
'@
[Clip]::Run($Seconds)
