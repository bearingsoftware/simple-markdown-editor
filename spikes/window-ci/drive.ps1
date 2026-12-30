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

# The bytes, or nothing while the editor holds the file.
function Read-Document {
    try { return [Convert]::ToHexString([System.IO.File]::ReadAllBytes($document)) }
    catch [System.IO.IOException] { return $null }
}

function Wait-Document([string] $expected) {
    $want = [Convert]::ToHexString($utf8.GetBytes($expected))
    $before = Read-Document
    try { [void](Wait-Until 15 'the expected bytes' { (Read-Document) -ceq $want }) }
    catch {
        $now = Read-Document
        Copy-Item $document (Join-Path $Out "mismatch-$($result.steps.Count).md")
        $changed = if ($now -ceq $before) { 'file not changed while waiting' } else { 'file changed' }
        throw "$($_.Exception.Message); $changed; wanted $($want.Length / 2) bytes, got $($now.Length / 2), starting $($now.Substring(0, [math]::Min(64, $now.Length)))"
    }
    "$($want.Length / 2) bytes match"
}

# Saves the window's client area and returns how many distinct colours it holds.
function Save-Shot([IntPtr] $hwnd, [string] $name, [switch] $Printed) {
    $rect = [Win+RECT]::new()
    [void][Win]::GetClientRect($hwnd, [ref]$rect)
    $origin = [Win+POINT]::new()
    [void][Win]::ClientToScreen($hwnd, [ref]$origin)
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
        for ($y = 0; $y -lt $bitmap.Height; $y += 2) {
            for ($x = 0; $x -lt $bitmap.Width; $x++) { [void]$colours.Add($bitmap.GetPixel($x, $y).ToArgb()) }
        }
        return $colours.Count
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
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

        [void](Step 'drawn' {
            $script:colours = 0
            try { [void](Wait-Until 20 'drawn text' { ($script:colours = Save-Shot $hwnd 'opened') -gt 16 }) }
            catch { throw "$($_.Exception.Message); $script:colours distinct colours on screen, $(Save-Shot $hwnd 'opened-printed' -Printed) by PrintWindow" }
            "$script:colours distinct colours on screen, $(Save-Shot $hwnd 'opened-printed' -Printed) by PrintWindow"
        })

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
            [void](Step 'save' { [Win]::Chord(0x11, 0x53); Wait-Document ($ascii + $original) })
            [void](Step 'non-ascii' {
                [Win]::Unicode($eAcute)
                [Win]::Chord(0x11, 0x53)
                Wait-Document ($ascii + $eAcute + $original)
            })
            [void](Step 'drawn-after' { "$(Save-Shot $hwnd 'typed') distinct colours" })
        } elseif ((Read-Document) -ceq [Convert]::ToHexString($utf8.GetBytes($original)) -and -not [Win]::Title($hwnd).Contains($dot)) {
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
                [Win]::PostKey($hwnd, 0x11, 0x53)
                try { Wait-Document ($ascii + $original) } finally { [Win]::Release($hwnd, 0x11) }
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
