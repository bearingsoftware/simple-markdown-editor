# MDEDIT-236. Installs the editor, opens a file, types, saves, compares bytes, closes and uninstalls,
# timing each step. CI only: it sends real keystrokes and replaces any installed copy.
param(
    [Parameter(Mandatory)] [string] $Installer,
    [Parameter(Mandatory)] [string] $Out,
    [Parameter(Mandatory)] [int] $Run
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'drive.ps1 types into the desktop and replaces the installed editor: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Win
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)]
    struct MOUSEINPUT { public int dx, dy; public uint data, flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit)]
    struct UNION { [FieldOffset(0)] public MOUSEINPUT mouse; [FieldOffset(0)] public KEYBDINPUT key; }
    [StructLayout(LayoutKind.Sequential)]
    struct INPUT { public uint type; public UNION u; }

    delegate bool EnumProc(IntPtr hwnd, IntPtr lparam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr lparam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hwnd, ref POINT point);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool SystemParametersInfo(uint action, uint param, ref RECT value, uint flags);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint count, INPUT[] inputs, int size);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern short VkKeyScan(char c);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint from, uint to, bool attach);
    [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] state);
    [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] state);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern IntPtr GetProcessWindowStation();
    [DllImport("user32.dll")] static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr desktop);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool GetUserObjectInformation(IntPtr obj, int index, StringBuilder info, int length, out int needed);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int length, out int needed);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

    public static string Title(IntPtr hwnd)
    {
        var text = new StringBuilder(512);
        GetWindowText(hwnd, text, text.Capacity);
        return text.ToString();
    }

    public static IntPtr[] VisibleWindows(int process)
    {
        var found = new List<IntPtr>();
        EnumWindows((hwnd, _) =>
        {
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            if (pid == (uint)process && IsWindowVisible(hwnd)) found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }

    static string ObjectName(IntPtr obj)
    {
        var name = new StringBuilder(256);
        int needed;
        return GetUserObjectInformation(obj, 2, name, name.Capacity * 2, out needed) ? name.ToString() : "unknown";
    }

    public static string WindowStation() { return ObjectName(GetProcessWindowStation()); }

    public static string InputDesktop()
    {
        IntPtr desktop = OpenInputDesktop(0, false, 1);
        if (desktop == IntPtr.Zero) return "unavailable";
        try { return ObjectName(desktop); } finally { CloseDesktop(desktop); }
    }

    public static bool Elevated(IntPtr process)
    {
        IntPtr token;
        if (!OpenProcessToken(process, 8, out token)) throw new System.ComponentModel.Win32Exception();
        try
        {
            int value, needed;
            if (!GetTokenInformation(token, 20, out value, 4, out needed)) throw new System.ComponentModel.Win32Exception();
            return value != 0;
        }
        finally { CloseHandle(token); }
    }

    static INPUT Key(ushort vk, ushort scan, uint flags)
    {
        var input = new INPUT { type = 1 };
        input.u.key = new KEYBDINPUT { vk = vk, scan = scan, flags = flags };
        return input;
    }

    static void Send(List<INPUT> inputs)
    {
        uint sent = SendInput((uint)inputs.Count, inputs.ToArray(), Marshal.SizeOf(typeof(INPUT)));
        if (sent != inputs.Count)
            throw new InvalidOperationException("SendInput sent " + sent + " of " + inputs.Count + ", error " + Marshal.GetLastWin32Error());
    }

    // A key as a keyboard reports it: virtual key and scan code, with one optional held modifier.
    public static void Chord(ushort modifier, ushort vk)
    {
        var inputs = new List<INPUT>();
        if (modifier != 0) inputs.Add(Key(modifier, (ushort)MapVirtualKey(modifier, 0), 0));
        inputs.Add(Key(vk, (ushort)MapVirtualKey(vk, 0), 0));
        inputs.Add(Key(vk, (ushort)MapVirtualKey(vk, 0), 2));
        if (modifier != 0) inputs.Add(Key(modifier, (ushort)MapVirtualKey(modifier, 0), 2));
        Send(inputs);
    }

    // A character no key of the layout produces, sent as VK_PACKET.
    public static void Unicode(char c)
    {
        Send(new List<INPUT> { Key(0, c, 4), Key(0, c, 6) });
    }

    static void Post(IntPtr hwnd, ushort vk)
    {
        long down = 1 | ((long)MapVirtualKey(vk, 0) << 16);
        if (!PostMessage(hwnd, 0x100, (IntPtr)vk, (IntPtr)down) ||
            !PostMessage(hwnd, 0x101, (IntPtr)vk, (IntPtr)(down | 0xC0000000L)))
            throw new System.ComponentModel.Win32Exception();
    }

    // Posted messages do not move the keyboard state, so a held modifier is written into the state
    // the two threads share while attached. Held until Release.
    public static void PostKey(IntPtr hwnd, byte modifier, ushort vk)
    {
        uint pid;
        uint target = GetWindowThreadProcessId(hwnd, out pid);
        uint self = GetCurrentThreadId();
        if (modifier == 0) { Post(hwnd, vk); return; }
        if (!AttachThreadInput(self, target, true)) throw new InvalidOperationException("AttachThreadInput failed");
        var state = new byte[256];
        GetKeyboardState(state);
        state[modifier] = 0x80;
        SetKeyboardState(state);
        Post(hwnd, vk);
    }

    public static void Release(IntPtr hwnd, byte modifier)
    {
        uint pid;
        uint target = GetWindowThreadProcessId(hwnd, out pid);
        var state = new byte[256];
        GetKeyboardState(state);
        state[modifier] = 0;
        SetKeyboardState(state);
        AttachThreadInput(GetCurrentThreadId(), target, false);
    }
}
'@

[void][Win]::SetProcessDPIAware()

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Installer = (Resolve-Path $Installer).Path

$install = Join-Path $env:LOCALAPPDATA 'Programs\Simple Markdown Editor'
$exe = Join-Path $install 'mdedit.exe'
$uninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6B1E2F84-3C5A-4D97-A0E8-7F2C9D41B365}_is1'
$document = Join-Path $env:RUNNER_TEMP 'trial.md'
$dash = [string][char]0x2014
$dot = [string][char]0x2022
$eAcute = [char]0x00E9

# Plain text first, so the caret's starting offset of zero is not next to a concealed marker. CRLF,
# both emphasis tokens of each kind, non-ASCII text and no final newline.
$original = "Plain first line with *star* and _underscore_, **stars** and __underscores__.`r`n" +
    "`r`nNon-ASCII: caf$eAcute, $([char]0x6C49)$([char]0x5B57), $([char]0x03A9) $dash done.`r`n" +
    "- last line without a final newline"
$ascii = 'Run 42 '
$utf8 = [System.Text.UTF8Encoding]::new($false)

$result = [ordered]@{
    run = $Run
    pass = $false
    firstFailure = $null
    route = 'SendInput'
    foreground = $null
    environment = [ordered]@{
        imageOS = $env:ImageOS
        imageVersion = $env:ImageVersion
        osVersion = [Environment]::OSVersion.Version.ToString()
        sessionId = (Get-Process -Id $PID).SessionId
        userInteractive = [Environment]::UserInteractive
        windowStation = [Win]::WindowStation()
        inputDesktop = [Win]::InputDesktop()
        desktop = "$([Win]::GetSystemMetrics(0))x$([Win]::GetSystemMetrics(1))"
        videoControllers = @(Get-CimInstance Win32_VideoController | ForEach-Object Name)
        driverElevated = [Win]::Elevated((Get-Process -Id $PID).Handle)
    }
    steps = [System.Collections.Generic.List[object]]::new()
    probes = [System.Collections.Generic.List[object]]::new()
    reads = [System.Collections.Generic.List[object]]::new()
}

# Runs one step. A failure is recorded and returned, never retried; the caller decides what can
# still be measured after it.
function Step([string] $name, [scriptblock] $body) {
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $ok = $true
    try { $detail = & $body }
    catch { $ok = $false; $detail = "$($_.Exception.Message)" }
    $ms = [math]::Round($watch.Elapsed.TotalMilliseconds)
    $result.steps.Add([ordered]@{ name = $name; ok = $ok; ms = $ms; detail = "$detail" })
    if (-not $ok -and -not $result.firstFailure) { $result.firstFailure = $name }
    Write-Host "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $name ${ms}ms $detail"
    return $ok
}

# Polls until the body returns something truthy.
function Wait-Until([int] $seconds, [string] $what, [scriptblock] $body) {
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    do {
        $value = & $body
        if ($value) { return $value }
        Start-Sleep -Milliseconds 50
    } while ($watch.Elapsed.TotalSeconds -lt $seconds)
    throw "timed out after ${seconds}s waiting for $what"
}

# One read of the document: its bytes, or why there are none. It shares delete access so that the
# read cannot make the editor's rename over the file fail.
function Read-Document {
    try {
        $stream = [System.IO.File]::Open($document, 'Open', 'Read', 'ReadWrite, Delete')
        try {
            $copy = [System.IO.MemoryStream]::new()
            $stream.CopyTo($copy)
        } finally { $stream.Dispose() }
        $bytes = $copy.ToArray()
        return @{ hex = [Convert]::ToHexString($bytes); state = "$($bytes.Length) bytes"; text = $utf8.GetString($bytes) }
    }
    catch [System.IO.FileNotFoundException] { return @{ hex = $null; state = 'missing'; text = $null } }
    catch [System.IO.IOException], [System.UnauthorizedAccessException] {
        return @{ hex = $null; state = "locked ($($_.Exception.GetBaseException().GetType().Name))"; text = $null }
    }
}

# Polls until the body accepts a read. Every read goes into the result, consecutive equal ones as one
# line. `$before` is the read taken before the input was sent.
function Watch-Document([string] $label, $before, [string] $wantHex, [scriptblock] $accept) {
    $reads = [System.Collections.Generic.List[object]]::new()
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        return Wait-Until 15 "the document after $label" {
            $read = Read-Document
            $state = $read.state
            if ($null -ne $read.hex) {
                $state += if ($read.hex -ceq $wantHex) { ', as wanted' } elseif ($read.hex -ceq $before.hex) { ', as before' } else { ', other content' }
            }
            if ($reads.Count -and $reads[$reads.Count - 1].state -ceq $state) { $reads[$reads.Count - 1].times++ }
            else { $reads.Add([ordered]@{ ms = [math]::Round($clock.Elapsed.TotalMilliseconds); state = $state; times = 1 }) }
            if (& $accept $read) { $read }
        }
    } finally {
        $result.reads.Add([ordered]@{ after = $label; before = $before.state; reads = @($reads | ForEach-Object { "$($_.ms)ms $($_.state) x$($_.times)" }) })
    }
}

function Wait-Document([string] $label, $before, [string] $expected) {
    $want = [Convert]::ToHexString($utf8.GetBytes($expected))
    try { [void](Watch-Document $label $before $want { param($read) $read.hex -ceq $want }) }
    catch {
        $now = Read-Document
        if ($null -ne $now.hex) { [System.IO.File]::WriteAllBytes((Join-Path $Out "mismatch-$label.md"), [Convert]::FromHexString($now.hex)) }
        $head = if ($now.hex) { $now.hex.Substring(0, [math]::Min(64, $now.hex.Length)) }
        throw "$($_.Exception.Message); wanted $($want.Length / 2) bytes; before the input: $($before.state); last: $($now.state), starting $head; reads: $($result.reads[$result.reads.Count - 1].reads -join ', ')"
    }
    "$($want.Length / 2) bytes match"
}

# What was typed ahead of the original text, which every insertion so far went in front of.
function Get-Typed($read) {
    if ($null -eq $read.text -or -not $read.text.EndsWith($original, [StringComparison]::Ordinal)) {
        throw "the document no longer ends with the original text: $($read.state)"
    }
    $read.text.Substring(0, $read.text.Length - $original.Length)
}

# Saves a picture of the client area and returns how many distinct colours its document area holds,
# so the toolbar, tabs, status bar and taskbar cannot count. Heights are the editor's, at 96 DPI.
function Save-Shot([IntPtr] $hwnd, [string] $name, [switch] $Printed) {
    $rect = [Win+RECT]::new()
    [void][Win]::GetClientRect($hwnd, [ref]$rect)
    $origin = [Win+POINT]::new()
    [void][Win]::ClientToScreen($hwnd, [ref]$origin)
    $scale = [Win]::GetDpiForWindow($hwnd) / 96
    $bitmap = [System.Drawing.Bitmap]::new($rect.Right, $rect.Bottom)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        if ($Printed) {
            $hdc = $graphics.GetHdc()
            # PW_CLIENTONLY | PW_RENDERFULLCONTENT
            try { [void][Win]::PrintWindow($hwnd, $hdc, 3) } finally { $graphics.ReleaseHdc($hdc) }
        } else {
            $graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bitmap.Size)
        }
        $bitmap.Save((Join-Path $Out "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $colours = [System.Collections.Generic.HashSet[int]]::new()
        # Below the 48px toolbar and 30px tab strip, above the 24px status bar.
        $bottom = $bitmap.Height - [int](24 * $scale)
        for ($y = [int](78 * $scale); $y -lt $bottom; $y += 2) {
            for ($x = 0; $x -lt $bitmap.Width; $x++) { [void]$colours.Add($bitmap.GetPixel($x, $y).ToArgb()) }
        }
        return $colours.Count
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

# Moves and sizes the window to the desktop's work area, so that nothing of it is under the taskbar.
function Set-WorkArea([IntPtr] $hwnd) {
    $area = [Win+RECT]::new()
    # SPI_GETWORKAREA
    if (-not [Win]::SystemParametersInfo(0x30, 0, [ref]$area, 0)) { throw 'no work area' }
    # SWP_NOZORDER
    if (-not [Win]::SetWindowPos($hwnd, [IntPtr]::Zero, $area.Left, $area.Top, $area.Right - $area.Left, $area.Bottom - $area.Top, 4)) { throw 'SetWindowPos failed' }
    $client = [Win+RECT]::new()
    [void][Win]::GetClientRect($hwnd, [ref]$client)
    $origin = [Win+POINT]::new()
    [void][Win]::ClientToScreen($hwnd, [ref]$origin)
    if ($origin.X -lt $area.Left -or $origin.Y -lt $area.Top -or $origin.X + $client.Right -gt $area.Right -or $origin.Y + $client.Bottom -gt $area.Bottom) {
        throw "client area $($client.Right)x$($client.Bottom) at $($origin.X),$($origin.Y) is outside the work area"
    }
    "client $($client.Right)x$($client.Bottom), dpi $([Win]::GetDpiForWindow($hwnd))"
}

$process = $null
$hwnd = [IntPtr]::Zero
try {
    # A labelled loop, not `return`: leaving the script would skip the exit code at its end.
    :drive do {
        $installed = Step 'install' {
            $setup = Start-Process $Installer -PassThru -Wait -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/LOG=`"$Out\install.log`""
            if ($setup.ExitCode -ne 0) { throw "installer exit code $($setup.ExitCode)" }
            if (-not (Test-Path $exe)) { throw "no $exe after install" }
            "exit 0"
        }
        if (-not $installed) { break drive }

        # The runner's account is already elevated, so the app's token says nothing about the installer.
        # What can be checked is that setup ran in per-user mode and wrote only per-user state.
        [void](Step 'per-user' {
            if (-not (Test-Path "HKCU:\$uninstallKey")) { throw 'no per-user uninstall entry' }
            if (Test-Path "HKLM:\$uninstallKey") { throw 'a machine-wide uninstall entry exists' }
            $mode = @(Select-String -Path "$Out\install.log" -Pattern 'User privileges|install mode' | ForEach-Object { $_.Line -replace '^.{26}', '' })
            if (-not ($mode -match 'Non.?administrative install mode|Administrative install mode: No')) {
                throw "setup log does not show a non-administrative install: $($mode -join '; ')"
            }
            $mode -join '; '
        })

        [System.IO.File]::WriteAllBytes($document, $utf8.GetBytes($original))

        $launched = Step 'launch' {
            $start = [System.Diagnostics.ProcessStartInfo]::new($exe)
            $start.UseShellExecute = $false
            $start.ArgumentList.Add($document)
            $script:process = [System.Diagnostics.Process]::Start($start)
            $result.environment.appElevated = [Win]::Elevated($script:process.Handle)
            "pid $($script:process.Id), elevated $($result.environment.appElevated)"
        }
        if (-not $launched) { break drive }

        $title = "trial.md $dash Simple Markdown Editor"
        $shown = Step 'window' {
            $script:hwnd = Wait-Until 30 "a window titled '$title'" {
                if ($process.HasExited) { throw "the editor exited with code $($process.ExitCode)" }
                [Win]::VisibleWindows($process.Id) | Where-Object { [Win]::Title($_) -ceq $title } | Select-Object -First 1
            }
            "hwnd $hwnd"
        }
        if (-not $shown) {
            $titles = @([Win]::VisibleWindows($process.Id) | ForEach-Object { [Win]::Title($_) })
            Write-Host "visible windows: $($titles -join ' | ')"
            break drive
        }

        [void](Step 'front' {
            [void][Win]::ShowWindow($hwnd, 5)
            $asked = [Win]::SetForegroundWindow($hwnd)
            $front = [Win]::GetForegroundWindow()
            $result.foreground = $front -eq $hwnd
            $detail = "SetForegroundWindow $asked, foreground is $front '$([Win]::Title($front))'"
            if ($front -ne $hwnd) { throw $detail }
            $detail
        })

        # A blank page holds its background, the caret line and the caret: at most 4 colours. The
        # trial's first run had 342 in this area with the text drawn, anti-aliasing making the
        # shades. 32 is far from both.
        $drawnAbove = 32
        [void](Step 'drawn' {
            $fitted = Set-WorkArea $hwnd
            $script:screen = 0
            $script:printed = 0
            try {
                [void](Wait-Until 20 'drawn text' {
                    $script:screen = Save-Shot $hwnd 'opened'
                    $script:printed = Save-Shot $hwnd 'opened-printed' -Printed
                    $script:screen -gt $drawnAbove -and $script:printed -gt $drawnAbove
                })
            }
            catch { throw "$($_.Exception.Message); $fitted; document area: $script:screen colours on screen, $script:printed by PrintWindow" }
            "$fitted; document area: $script:screen colours on screen, $script:printed by PrintWindow"
        })

        # The app does not report its adapter, so the evidence is the graphics DLLs it has loaded.
        try {
            $process.Refresh()
            $modules = @($process.Modules | ForEach-Object ModuleName |
                    Where-Object { $_ -match '^(d3d|dxgi|dxil|dxcore|vulkan|opengl|nvwgf|nvoglv|amdxx|atidx|atiumd|igd|vm3dum)|warp' } | Sort-Object)
            $result.environment.graphicsModules = $modules
            $result.environment.adapter = if ($modules -contains 'd3d10warp.dll') { 'WARP (d3d10warp.dll loaded)' } else { 'not established' }
        }
        catch { $result.environment.adapter = "not established: $($_.Exception.Message)" }

        $typed = Step 'type' {
            foreach ($c in $ascii.ToCharArray()) {
                $scan = [Win]::VkKeyScan($c)
                $shift = if ($scan -band 0x100) { 0x10 } else { 0 }
                [Win]::Chord($shift, $scan -band 0xFF)
            }
            [void](Wait-Until 10 'the modified marker in the title' { [Win]::Title($hwnd).Contains($dot) })
            "title '$([Win]::Title($hwnd))'"
        }

        if ($typed) {
            [void](Step 'save' {
                $before = Read-Document
                [Win]::Chord(0x11, 0x53)
                Wait-Document 'save' $before ($ascii + $original)
            })
            [void](Step 'non-ascii' {
                $before = Read-Document
                [Win]::Unicode($eAcute)
                [Win]::Chord(0x11, 0x53)
                Wait-Document 'non-ascii' $before ($ascii + $eAcute + $original)
            })
            # Judged against what the document holds now, so an earlier failure does not fail it too.
            [void](Step 'unicode-lines' {
                $before = Read-Document
                $head = Get-Typed $before
                foreach ($c in "x`ry".ToCharArray()) { [Win]::Unicode($c) }
                [Win]::Chord(0x11, 0x53)
                Wait-Document 'unicode-lines' $before ($head + "x`r`ny" + $original)
            })
            [void](Step 'unicode-tab' {
                $before = Read-Document
                $head = Get-Typed $before
                foreach ($c in "p`tq".ToCharArray()) { [Win]::Unicode($c) }
                [Win]::Chord(0x11, 0x53)
                Wait-Document 'unicode-tab' $before ($head + "p`tq" + $original)
            })

            # A probe, not a step. Decided before the second run: the emoji is expected to be lost,
            # because winit decodes each surrogate alone, so it never counts in pass or fail.
            $watch = [System.Diagnostics.Stopwatch]::StartNew()
            $probe = [ordered]@{ name = 'unicode-emoji'; outcome = 'inconclusive'; restored = $false; ms = 0; detail = '' }
            try {
                $emoji = [char]::ConvertFromUtf32(0x1F600)
                $before = Read-Document
                $head = Get-Typed $before
                foreach ($c in $emoji.ToCharArray()) { [Win]::Unicode($c) }
                # A real key after it: once this is saved, the surrogates have been handled.
                [Win]::Chord(0, 0x5A)
                [Win]::Chord(0x11, 0x53)
                $after = Watch-Document 'unicode-emoji' $before '' {
                    param($read)
                    $null -ne $read.text -and $read.text.EndsWith("z$original", [StringComparison]::Ordinal)
                }
                $typedNow = Get-Typed $after
                if (-not $typedNow.StartsWith($head, [StringComparison]::Ordinal)) { throw 'the text before the probe changed' }
                $middle = $typedNow.Substring($head.Length, $typedNow.Length - $head.Length - 1)
                $probe.outcome = if ($middle -ceq '') { 'lost' } elseif ($middle -ceq $emoji) { 'kept' } else { 'altered' }
                $probe.detail = "inserted units: $(($middle.ToCharArray() | ForEach-Object { '{0:X4}' -f [int]$_ }) -join ' ')"

                # One Backspace for the sentinel and one for each character the probe left.
                $presses = 1 + [System.Globalization.StringInfo]::new($middle).LengthInTextElements
                $beforeRestore = Read-Document
                foreach ($press in 1..$presses) { [Win]::Chord(0, 0x08) }
                [Win]::Chord(0x11, 0x53)
                [void](Wait-Document 'unicode-emoji-restore' $beforeRestore ($head + $original))
                $probe.restored = $true
            }
            catch { $probe.detail += " $($_.Exception.Message)" }
            $probe.ms = [math]::Round($watch.Elapsed.TotalMilliseconds)
            $result.probes.Add($probe)
            Write-Host "probe $($probe.name): $($probe.outcome), restored $($probe.restored) $($probe.detail)"

            [void](Step 'drawn-after' {
                $colours = Save-Shot $hwnd 'typed'
                if ($colours -le $drawnAbove) { throw "only $colours distinct colours in the document area" }
                "$colours distinct colours in the document area"
            })
        } elseif ((Read-Document).hex -ceq [Convert]::ToHexString($utf8.GetBytes($original)) -and -not [Win]::Title($hwnd).Contains($dot)) {
            # Nothing arrived at all. Posted messages bypass the input queue and focus, so this is weaker
            # evidence; it is reported under its own step names and never makes the run pass.
            $result.route = 'posted messages after SendInput had no effect'
            [void](Step 'posted-type' {
                foreach ($c in $ascii.ToCharArray()) {
                    $scan = [Win]::VkKeyScan($c)
                    $shift = if ($scan -band 0x100) { 0x10 } else { 0 }
                    [Win]::PostKey($hwnd, $shift, $scan -band 0xFF)
                    if ($shift) {
                        # Released only once the editor has handled the key.
                        Start-Sleep -Milliseconds 100
                        [Win]::Release($hwnd, $shift)
                    }
                }
                [void](Wait-Until 10 'the modified marker in the title' { [Win]::Title($hwnd).Contains($dot) })
                "title '$([Win]::Title($hwnd))'"
            })
            [void](Step 'posted-save' {
                $before = Read-Document
                [Win]::PostKey($hwnd, 0x11, 0x53)
                try { Wait-Document 'posted-save' $before ($ascii + $original) } finally { [Win]::Release($hwnd, 0x11) }
            })
        }

        [void](Step 'close' {
            if (-not [Win]::PostMessage($hwnd, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)) { throw 'WM_CLOSE not posted' }
            if (-not $process.WaitForExit(20000)) { throw "still running 20s after WM_CLOSE, windows: $(@([Win]::VisibleWindows($process.Id) | ForEach-Object { [Win]::Title($_) }) -join ' | ')" }
            if ($process.ExitCode -ne 0) { throw "exit code $($process.ExitCode)" }
            'exit 0'
        })
    } while ($false)
}
catch {
    # Something outside a step: a driver bug, named as one.
    if (-not $result.firstFailure) { $result.firstFailure = 'driver' }
    $result.driverError = "$_`n$($_.ScriptStackTrace)"
    Write-Host $result.driverError
}
finally {
    if ($process -and -not $process.HasExited) { $process.Kill() }

    if (Test-Path "$install\unins000.exe") {
        [void](Step 'uninstall' {
            $removal = Start-Process "$install\unins000.exe" -PassThru -Wait -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$Out\uninstall.log`""
            if ($removal.ExitCode -ne 0) { throw "uninstaller exit code $($removal.ExitCode)" }
            [void](Wait-Until 30 'the exe to go' { -not (Test-Path $exe) })
            'exit 0'
        })
    }

    $log = Join-Path $env:LOCALAPPDATA 'SimpleMarkdownEditor\mdedit.log'
    if (Test-Path $log) { Copy-Item $log $Out }

    $result.pass = -not $result.firstFailure -and @($result.steps | Where-Object { $_.name -eq 'uninstall' }).Count -eq 1
    $result | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $Out 'result.json')
}

if (-not $result.pass) { exit 1 }
