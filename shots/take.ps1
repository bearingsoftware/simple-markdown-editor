# FINCH-867. CI only.
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'GitHub Actions only.' }
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct DEVMODE {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string name;
    public ushort spec, driver, size, extra; public uint fields;
    public int x, y; public uint orient, fixedOut;
    public short color, duplex, yres, ttopt, collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form;
    public ushort logPixels; public uint bpp, width, height, flags, freq, a, b, c, d, e, f, g, h;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string dev, int n, ref DEVMODE m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref DEVMODE m, uint flags);
  [DllImport("user32.dll")] public static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] public static extern int QueryDisplayConfig(uint f, ref uint np, byte[] p, ref uint nm, byte[] m, IntPtr z);
  [DllImport("user32.dll")] public static extern int DisplayConfigGetDeviceInfo(int[] p);
  [DllImport("user32.dll")] public static extern int DisplayConfigSetDeviceInfo(int[] p);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int s);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, IntPtr extra);
  public static void Source() { keybd_event(0x11, 0x1D, 0, IntPtr.Zero); keybd_event(0xBF, 0x35, 0, IntPtr.Zero); keybd_event(0xBF, 0x35, 2, IntPtr.Zero); keybd_event(0x11, 0x1D, 2, IntPtr.Zero); }
  public static DEVMODE New() { var m = new DEVMODE(); m.size = (ushort)Marshal.SizeOf(typeof(DEVMODE)); return m; }
  public static List<DEVMODE> Modes() { var l = new List<DEVMODE>(); for (int i = 0; ; i++) { var m = New(); if (!EnumDisplaySettingsW(null, i, ref m)) return l; l.Add(m); } }
  public static int Apply(DEVMODE m) { m.fields = 0x180000; return ChangeDisplaySettingsW(ref m, 0); }
  // Undocumented, and what the Settings app calls: -3 reads the scale steps, -4 sets one.
  public static string Scale(int percent) {
    uint np, nm; GetDisplayConfigBufferSizes(2, out np, out nm);
    var p = new byte[np * 72]; var m = new byte[nm * 64];
    int q = QueryDisplayConfig(2, ref np, p, ref nm, m, IntPtr.Zero);
    if (q != 0 || np == 0) return "query " + q + " paths " + np;
    int lo = BitConverter.ToInt32(p, 0), hi = BitConverter.ToInt32(p, 4), id = BitConverter.ToInt32(p, 8);
    var g = new int[] { -3, 32, lo, hi, id, 0, 0, 0 };
    int r = DisplayConfigGetDeviceInfo(g);
    int[] steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
    string info = "get " + r + " min " + g[5] + " cur " + g[6] + " max " + g[7];
    int want = Array.IndexOf(steps, percent) + g[5];
    return info + " set(" + want + ") " + DisplayConfigSetDeviceInfo(new int[] { -4, 24, lo, hi, id, want });
  }
}
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr]-4)
New-Item -ItemType Directory -Force out, C:\Guide | Out-Null
Copy-Item shots\*.md, shots\*.json C:\Guide

$modes = [W]::Modes()
Write-Host "modes: $(($modes | ForEach-Object { "$($_.width)x$($_.height)" } | Select-Object -Unique) -join ' ')"
# 200% needs a desktop 1200 high; 1920x1080 stops at 175%.
$best = $modes | Where-Object { $_.width -eq 1600 -and $_.height -eq 1200 } | Select-Object -First 1
Write-Host "set $($best.width)x$($best.height): $([W]::Apply($best))"
Start-Sleep 2
Write-Host "scale: $([W]::Scale(200))"
Start-Sleep 2
Write-Host "desktop: $([W]::GetSystemMetrics(0))x$([W]::GetSystemMetrics(1))"

$state = "$env:LOCALAPPDATA\SimpleMarkdownEditor"
$config = "$env:APPDATA\SimpleMarkdownEditor"

function Shot([string] $Name, [string] $Theme, [string] $Chrome, [string[]] $Files, [switch] $Source) {
    Remove-Item -Recurse -Force $state, $config -ErrorAction SilentlyContinue
    New-Item -ItemType Directory $config | Out-Null
    @{ theme = $Theme; chrome = $Chrome } | ConvertTo-Json | Set-Content "$config\config.json"
    $start = [System.Diagnostics.ProcessStartInfo]::new('C:\mdedit\mdedit.exe')
    $start.UseShellExecute = $false
    foreach ($f in $Files) { $start.ArgumentList.Add("C:\Guide\$f") }
    $p = [System.Diagnostics.Process]::Start($start)
    for ($i = 0; $i -lt 100 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 200; $p.Refresh() }
    $h = $p.MainWindowHandle
    if ($h -eq 0) { throw "no window for $Name" }
    for ($i = 0; $i -lt 100 -and $p.MainWindowTitle -notlike '*Simple Markdown Editor'; $i++) { Start-Sleep -Milliseconds 200; $p.Refresh() }
    Start-Sleep 2
    $s = [W]::GetDpiForWindow($h) / 96
    # SWP_NOZORDER | SWP_NOSENDCHANGING: the second lets the window be larger than the desktop.
    [void][W]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, [int](1200 * $s), [int](860 * $s), 0x404)
    [void][W]::SetForegroundWindow($h)
    Start-Sleep 3
    if ($Source) { [W]::Source() }
    Start-Sleep 3
    $r = [W+RECT]::new(); [void][W]::GetWindowRect($h, [ref]$r)
    $v = [W+RECT]::new(); [void][W]::DwmGetWindowAttribute($h, 9, [ref]$v, 16)
    Write-Host "$Name dpi $($s * 96) window $($r.R - $r.L)x$($r.B - $r.T) visible $($v.R - $v.L)x$($v.B - $v.T) title '$($p.MainWindowTitle)'"
    $b = [System.Drawing.Bitmap]::new($r.R - $r.L, $r.B - $r.T)
    $g = [System.Drawing.Graphics]::FromImage($b)
    $dc = $g.GetHdc(); [void][W]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc)
    $crop = [System.Drawing.Rectangle]::new($v.L - $r.L + 2, $v.T - $r.T + 2, $v.R - $v.L - 4, $v.B - $v.T - 4)
    $c = $b.Clone($crop, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $c.Save("$PWD\out\$Name.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $c.Dispose(); $g.Dispose(); $b.Dispose()
    [void][W]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    if (-not $p.WaitForExit(15000)) { $p.Kill() }
}

$all = 'Harbour guide.md', 'Tide notes.md', 'routes.json'
foreach ($theme in 'dark', 'light') {
    # Windows' own setting too, for the title bar and menu.
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' AppsUseLightTheme ([int]($theme -eq 'light')) -Type DWord
    foreach ($chrome in 'strip', 'pane') { Shot "$theme-$chrome" $theme $chrome $all }
    Shot "$theme-json" $theme 'strip' @('routes.json', 'Harbour guide.md', 'Tide notes.md')
    Shot "$theme-source" $theme 'strip' $all -Source
}
