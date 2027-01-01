# MDEDIT-237. Shared by the end-to-end tests: input, waiting, reading, screenshots, the installer and
# step records. CI only. What it can drive is what docs/research/09-driving-a-window-in-ci.md measured.

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'The end-to-end tests type into the desktop and replace the installed editor: they run on GitHub Actions only.'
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
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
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
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);

    public static string Title(IntPtr hwnd)
    {
        var text = new StringBuilder(512);
        GetWindowText(hwnd, text, text.Capacity);
        return text.ToString();
    }

    static string ClassName(IntPtr hwnd)
    {
        var name = new StringBuilder(256);
        GetClassName(hwnd, name, name.Capacity);
        return name.ToString();
    }

    // winit creates its event helper WS_VISIBLE but layered and never shows it. It is told by its
    // class, so that an untitled second editor window would still be counted.
    public static IntPtr[] VisibleWindows(int process)
    {
        var found = new List<IntPtr>();
        EnumWindows((hwnd, _) =>
        {
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            if (pid == (uint)process && IsWindowVisible(hwnd) && ClassName(hwnd) != "Winit Thread Event Target") found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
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
            throw new InvalidOperationException("wanted SendInput to send " + inputs.Count + ", got " + sent + ", error " + Marshal.GetLastWin32Error());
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

    // A character sent as VK_PACKET, whether or not a key of the layout produces it.
    public static void Unicode(char c)
    {
        Send(new List<INPUT> { Key(0, c, 4), Key(0, c, 6) });
    }
}
'@

[void][Win]::SetProcessDPIAware()

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Simple Markdown Editor'
$InstalledExe = Join-Path $InstallDir 'mdedit.exe'
# Session, recovery copies and log, then settings.
$StateDirs = @((Join-Path $env:LOCALAPPDATA 'SimpleMarkdownEditor'), (Join-Path $env:APPDATA 'SimpleMarkdownEditor'))
# In research 09 a document area with nothing of the editor in it held 2 colours, drawn text 342.
$DrawnAbove = 32
$Run = $null

# What the installer adds under a hive's Software key: see crates/shell-win/src/registry.rs, and
# mdedit.iss for the uninstall entry.
$Clsid = '{9F2B4C6D-1E3A-4F58-9B7C-2D5E8A0F1C34}'
$ProgId = 'SimpleMarkdownEditor.Document'
$UninstallKey = 'Microsoft\Windows\CurrentVersion\Uninstall\{6B1E2F84-3C5A-4D97-A0E8-7F2C9D41B365}_is1'

# Runs one step and records it. A failure is never retried: it ends the test, unless the step is part
# of the cleanup, which goes on.
function Invoke-Step([string] $Name, [scriptblock] $Body, [switch] $Cleanup) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $ok = $true
    try { $detail = & $Body }
    catch { $ok = $false; $detail = "$($_.Exception.Message)" }
    $ms = [math]::Round($clock.Elapsed.TotalMilliseconds)
    $script:Run.steps.Add([ordered]@{ name = $Name; ok = $ok; ms = $ms; detail = "$detail" })
    Write-Host "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $Name ${ms}ms $detail"
    if (-not $ok) {
        if (-not $script:Run.firstFailure) { $script:Run.firstFailure = $Name }
        if (-not $Cleanup) { throw "step '$Name' failed: $detail" }
    }
}

# Polls until the body returns something truthy. On a timeout, `$Got` says what was there instead.
function Wait-Until([int] $Seconds, [string] $Wanted, [scriptblock] $Body, [scriptblock] $Got) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    do {
        $value = & $Body
        if ($value) { return $value }
        Start-Sleep -Milliseconds 50
    } while ($clock.Elapsed.TotalSeconds -lt $Seconds)
    $seen = if ($Got) { & $Got } else { 'nothing' }
    throw "wanted $Wanted; after ${Seconds}s got $seen"
}

# One read of a file: its bytes, or why there are none. It shares delete access so that the read
# cannot make the editor's rename over the file fail.
function Read-File([string] $Path) {
    try {
        $stream = [System.IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite, Delete')
        try {
            $copy = [System.IO.MemoryStream]::new()
            $stream.CopyTo($copy)
        } finally { $stream.Dispose() }
        $bytes = $copy.ToArray()
        return @{ bytes = $bytes; hex = [Convert]::ToHexString($bytes); state = "$($bytes.Length) bytes" }
    }
    catch [System.IO.FileNotFoundException] { return @{ bytes = $null; hex = $null; state = 'no file' } }
    catch [System.IO.IOException], [System.UnauthorizedAccessException] {
        return @{ bytes = $null; hex = $null; state = "a locked file ($($_.Exception.GetBaseException().GetType().Name))" }
    }
}

# Where two byte strings first differ, with up to 16 bytes of each from there.
function Format-Difference([byte[]] $Expected, [byte[]] $Actual) {
    $at = 0
    while ($at -lt $Expected.Length -and $at -lt $Actual.Length -and $Expected[$at] -eq $Actual[$at]) { $at++ }
    $from = {
        param([byte[]] $bytes)
        if ($at -ge $bytes.Length) { return 'the end' }
        [Convert]::ToHexString($bytes, $at, [math]::Min(16, $bytes.Length - $at))
    }
    "first difference at byte $at, wanted $(& $from $Expected), got $(& $from $Actual)"
}

# Polls until the file holds exactly these bytes. A mismatch is kept beside the results.
function Wait-FileBytes([string] $Path, [byte[]] $Expected, [string] $Label) {
    $hex = [Convert]::ToHexString($Expected)
    $last = @{}
    [void](Wait-Until 15 "$($Expected.Length) bytes in $(Split-Path $Path -Leaf) after $Label" {
            $last.read = Read-File $Path
            $last.read.hex -ceq $hex
        } {
            if ($null -eq $last.read.bytes) { return $last.read.state }
            [System.IO.File]::WriteAllBytes((Join-Path $script:Run.out "mismatch-$Label.bin"), $last.read.bytes)
            "$($last.read.state), $(Format-Difference $Expected $last.read.bytes)"
        })
    "$($Expected.Length) bytes match"
}

# Characters that have a key on the runner's US layout, sent as that key, with Shift where needed.
function Send-Keystrokes([string] $Text) {
    foreach ($c in $Text.ToCharArray()) {
        $scan = [Win]::VkKeyScan($c)
        if ($scan -eq -1) { throw "wanted a key for U+$('{0:X4}' -f [int]$c), got none on this layout" }
        $shift = if ($scan -band 0x100) { 0x10 } else { 0 }
        [Win]::Chord($shift, $scan -band 0xFF)
    }
}

function Send-Unicode([string] $Text) {
    foreach ($c in $Text.ToCharArray()) { [Win]::Unicode($c) }
}

function Send-Save { [Win]::Chord(0x11, 0x53) }

# A document with CRLF, both emphasis tokens of each kind, non-ASCII text and no final newline. Plain
# text first, so the caret's starting offset of zero is not next to a concealed marker.
function Get-SampleText {
    $eAcute = [char]0x00E9
    "Plain first line with *star* and _underscore_, **stars** and __underscores__.`r`n" +
    "`r`nNon-ASCII: caf$eAcute, $([char]0x6C49)$([char]0x5B57), $([char]0x03A9) $([char]0x2014) done.`r`n" +
    "- last line without a final newline"
}

# The window title of a file that is the only tab: the marker between the two says whether it has
# unsaved changes.
function Get-TitleFor([string] $File, [switch] $Modified) {
    $marker = if ($Modified) { [char]0x2022 } else { [char]0x2014 }
    "$File $marker Simple Markdown Editor"
}

function Get-Package([string] $Folder, [string] $Suffix) {
    $found = @(Get-ChildItem $Folder -File | Where-Object { $_.Name.EndsWith($Suffix) })
    if ($found.Count -ne 1) { throw "wanted one *$Suffix in $Folder, got $($found.Count)" }
    $found[0].FullName
}

# Which of the installer's keys and values a hive holds: 'HKCU' or 'HKLM'.
function Get-EditorRegistry([string] $Hive) {
    $software = "${Hive}:\Software"
    foreach ($key in "Classes\CLSID\$Clsid", "Classes\$ProgId", $UninstallKey, "WOW6432Node\$UninstallKey") {
        if (Test-Path -LiteralPath "$software\$key") { "$Hive $key" }
    }
    foreach ($extension in '.md', '.markdown') {
        $key = "$software\Classes\$extension\OpenWithProgids"
        if ((Test-Path -LiteralPath $key) -and (Get-Item -LiteralPath $key).GetValueNames() -contains $ProgId) {
            "$Hive Classes\$extension\OpenWithProgids $ProgId"
        }
    }
}

# Fails unless the machine holds nothing an earlier editor or test could have left.
function Assert-CleanStart {
    $left = @(
        Get-Process mdedit -ErrorAction SilentlyContinue | ForEach-Object { "process $($_.Id)" }
        @($InstallDir) + $StateDirs | Where-Object { Test-Path $_ }
        Get-EditorRegistry 'HKCU'
    )
    if ($left) { throw "wanted no editor process, folder or registry entry, got $($left -join '; ')" }
    'no process, folder or registry entry'
}

function Install-Editor([string] $Installer) {
    $setup = Start-Process $Installer -PassThru -Wait -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/LOG=`"$($script:Run.out)\install.log`""
    if ($setup.ExitCode -ne 0) { throw "wanted installer exit code 0, got $($setup.ExitCode)" }
    if (-not (Test-Path $InstalledExe)) { throw "wanted $InstalledExe after the install, got no file" }
    'exit 0'
}

function Uninstall-Editor {
    $removal = Start-Process "$InstallDir\unins000.exe" -PassThru -Wait -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$($script:Run.out)\uninstall.log`""
    if ($removal.ExitCode -ne 0) { throw "wanted uninstaller exit code 0, got $($removal.ExitCode)" }
    [void](Wait-Until 30 "no $InstalledExe" { -not (Test-Path $InstalledExe) } { 'the file still there' })
    'exit 0'
}

function Reset-EditorState {
    foreach ($directory in $StateDirs) {
        if (Test-Path $directory) { Remove-Item -Recurse -Force $directory }
    }
}

# Starts the installed editor, or the exe given. The process is remembered, so the cleanup can end it.
function Start-Editor([string[]] $Arguments, [string] $Exe = $InstalledExe) {
    $start = [System.Diagnostics.ProcessStartInfo]::new($Exe)
    $start.UseShellExecute = $false
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [System.Diagnostics.Process]::Start($start)
    $script:Run.processes.Add($process)
    $process
}

function Get-WindowTitles([System.Diagnostics.Process] $Process) {
    $titles = @([Win]::VisibleWindows($Process.Id) | ForEach-Object { "'$([Win]::Title($_))'" })
    if ($titles) { $titles -join ', ' } else { 'no visible window' }
}

function Wait-EditorWindow([System.Diagnostics.Process] $Process, [string] $Title) {
    Wait-Until 30 "a window titled '$Title'" {
        if ($Process.HasExited) { throw "wanted a window titled '$Title', got an exit with code $($Process.ExitCode)" }
        [Win]::VisibleWindows($Process.Id) | Where-Object { [Win]::Title($_) -ceq $Title } | Select-Object -First 1
    } { Get-WindowTitles $Process }
}

function Set-Foreground([IntPtr] $Window) {
    [void][Win]::ShowWindow($Window, 5)
    $asked = [Win]::SetForegroundWindow($Window)
    [void](Wait-Until 10 "window $Window in front" { [Win]::GetForegroundWindow() -eq $Window } {
            $front = [Win]::GetForegroundWindow()
            "$front '$([Win]::Title($front))' (SetForegroundWindow $asked)"
        })
    'in front'
}

# Moves and sizes the window to the desktop's work area, so that nothing of it is under the taskbar.
function Set-WorkArea([IntPtr] $Window) {
    $area = [Win+RECT]::new()
    # SPI_GETWORKAREA
    if (-not [Win]::SystemParametersInfo(0x30, 0, [ref]$area, 0)) { throw 'wanted the work area, got an error' }
    # SWP_NOZORDER
    if (-not [Win]::SetWindowPos($Window, [IntPtr]::Zero, $area.Left, $area.Top, $area.Right - $area.Left, $area.Bottom - $area.Top, 4)) { throw 'wanted the window resized, got a SetWindowPos error' }
    $client = [Win+RECT]::new()
    [void][Win]::GetClientRect($Window, [ref]$client)
    $origin = [Win+POINT]::new()
    [void][Win]::ClientToScreen($Window, [ref]$origin)
    if ($origin.X -lt $area.Left -or $origin.Y -lt $area.Top -or $origin.X + $client.Right -gt $area.Right -or $origin.Y + $client.Bottom -gt $area.Bottom) {
        throw "wanted the client area inside the work area, got $($client.Right)x$($client.Bottom) at $($origin.X),$($origin.Y)"
    }
    "client $($client.Right)x$($client.Bottom), dpi $([Win]::GetDpiForWindow($Window))"
}

# Saves a picture of the client area and returns how many distinct colours its document area holds,
# so the toolbar, tabs, status bar and taskbar cannot count. Heights are the editor's, at 96 DPI.
function Save-Shot([IntPtr] $Window, [string] $Name, [switch] $Printed) {
    $rect = [Win+RECT]::new()
    [void][Win]::GetClientRect($Window, [ref]$rect)
    $origin = [Win+POINT]::new()
    [void][Win]::ClientToScreen($Window, [ref]$origin)
    $scale = [Win]::GetDpiForWindow($Window) / 96
    $bitmap = [System.Drawing.Bitmap]::new($rect.Right, $rect.Bottom)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        if ($Printed) {
            $hdc = $graphics.GetHdc()
            # PW_CLIENTONLY | PW_RENDERFULLCONTENT
            try { [void][Win]::PrintWindow($Window, $hdc, 3) } finally { $graphics.ReleaseHdc($hdc) }
        } else {
            $graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bitmap.Size)
        }
        $bitmap.Save((Join-Path $script:Run.out "$Name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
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

# Polls until the document area has drawn content, by PrintWindow, which reads this window alone: a
# screen capture can hold something else over it. One screen capture is kept as a picture, and its
# count is reported without being judged.
function Wait-Drawn([IntPtr] $Window, [string] $Name) {
    $counts = @{ printed = 0 }
    [void](Wait-Until 20 "more than $DrawnAbove colours in the document area" {
            $counts.printed = Save-Shot $Window "$Name-printed" -Printed
            $counts.printed -gt $DrawnAbove
        } { "$($counts.printed) by PrintWindow" })
    "document area: $($counts.printed) colours by PrintWindow, $(Save-Shot $Window $Name) on screen"
}

function Close-Editor([System.Diagnostics.Process] $Process, [IntPtr] $Window) {
    # WM_CLOSE
    if (-not [Win]::PostMessage($Window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)) { throw 'wanted WM_CLOSE posted, got an error' }
    if (-not $Process.WaitForExit(20000)) { throw "wanted an exit within 20s of WM_CLOSE, got a running process with $(Get-WindowTitles $Process)" }
    if ($Process.ExitCode -ne 0) { throw "wanted exit code 0, got $($Process.ExitCode)" }
    'exit 0'
}

# Starts the editor and waits until it is in front and has drawn, which is also the sign that it is
# ready for input. The label tells one start from another in the steps and pictures.
function Open-Editor([string] $Label, [string[]] $Arguments, [string] $Title, [string] $Exe = $InstalledExe) {
    $opened = @{}
    Invoke-Step "launch$Label" {
        $opened.process = Start-Editor $Arguments $Exe
        "pid $($opened.process.Id)"
    }
    Invoke-Step "window$Label" {
        $opened.window = Wait-EditorWindow $opened.process $Title
        "'$Title'"
    }
    Invoke-Step "front$Label" { Set-Foreground $opened.window }
    Invoke-Step "drawn$Label" { "$(Set-WorkArea $opened.window); $(Wait-Drawn $opened.window "opened$Label")" }
    $opened
}

function Wait-Title([IntPtr] $Window, [string] $Title) {
    [void](Wait-Until 10 "the title '$Title'" { [Win]::Title($Window) -ceq $Title } { "'$([Win]::Title($Window))'" })
    "'$Title'"
}

# One read, for what has to be true already.
function Assert-FileBytes([string] $Path, [byte[]] $Expected) {
    $read = Read-File $Path
    if ($null -eq $read.bytes) { throw "wanted $($Expected.Length) bytes in $(Split-Path $Path -Leaf), got $($read.state)" }
    if ($read.hex -cne [Convert]::ToHexString($Expected)) {
        throw "wanted $($Expected.Length) bytes in $(Split-Path $Path -Leaf), got $($read.state), $(Format-Difference $Expected $read.bytes)"
    }
    "$($Expected.Length) bytes match"
}

# Kills the process, as a crash would end it.
function Stop-Editor([System.Diagnostics.Process] $Process) {
    $Process.Kill()
    if (-not $Process.WaitForExit(10000)) { throw "wanted process $($Process.Id) gone, got it still running" }
    "killed pid $($Process.Id)"
}

# The files of the recovery store: a manifest and one copy for each unsaved buffer.
function Get-StoredCopies {
    $directory = Join-Path $StateDirs[0] 'recovery'
    if (Test-Path $directory) { Get-ChildItem $directory -File }
}

# Polls until the store holds one copy, of exactly these bytes, that the manifest says is the
# document's. Only the idle timer writes it.
function Wait-StoredCopy([byte[]] $Expected, [string] $Document) {
    $hex = [Convert]::ToHexString($Expected)
    $seen = @{}
    [void](Wait-Until 15 "one stored copy of $($Expected.Length) bytes, named in the manifest as $(Split-Path $Document -Leaf)" {
            $files = @(Get-StoredCopies)
            $copies = @($files | Where-Object Extension -eq '.snapshot')
            $manifest = @($files | Where-Object Name -eq 'manifest.json')
            if ($copies.Count -ne 1 -or $manifest.Count -ne 1) { return $false }
            $seen.copy = Read-File $copies[0].FullName
            $list = Read-File $manifest[0].FullName
            if ($null -eq $list.bytes) { return $false }
            $seen.path = ([System.Text.Encoding]::UTF8.GetString($list.bytes) | ConvertFrom-Json).entries[0].path
            $seen.copy.hex -ceq $hex -and $seen.path -eq $Document
        } { "files: $(@(Get-StoredCopies | ForEach-Object Name) -join ', '); copy: $($seen.copy.state); manifest path: $($seen.path)" })
    "$($Expected.Length) bytes stored"
}

# One test: clean state, install if an installer is given, the body, then the cleanup and the result file whatever happened.
# Returns the exit code for the script.
function Invoke-EditorTest([string] $Name, [string] $Installer, [string] $Out, [scriptblock] $Body) {
    New-Item -ItemType Directory -Force $Out | Out-Null
    $script:Run = [ordered]@{
        test = $Name
        pass = $false
        firstFailure = $null
        environment = [ordered]@{
            imageOS = $env:ImageOS
            imageVersion = $env:ImageVersion
            osVersion = [Environment]::OSVersion.Version.ToString()
            desktop = "$([Win]::GetSystemMetrics(0))x$([Win]::GetSystemMetrics(1))"
        }
        steps = [System.Collections.Generic.List[object]]::new()
        processes = [System.Collections.Generic.List[object]]::new()
        out = (Resolve-Path $Out).Path
    }
    try {
        Reset-EditorState
        Invoke-Step 'clean start' { Assert-CleanStart }
        if ($Installer) { Invoke-Step 'install' { Install-Editor $Installer } }
        & $Body | Out-Host
    }
    catch {
        # Outside a step: a fault in the test itself, named as one.
        if (-not $script:Run.firstFailure) {
            $script:Run.firstFailure = 'test script'
            Write-Host "FAIL test script: $_`n$($_.ScriptStackTrace)"
            $script:Run.scriptError = "$_`n$($_.ScriptStackTrace)"
        }
    }
    finally {
        foreach ($process in $script:Run.processes) {
            if ($process.HasExited) { continue }
            foreach ($window in [Win]::VisibleWindows($process.Id)) {
                Invoke-Step 'picture of the window left open' { "$(Get-WindowTitles $process), $(Save-Shot $window "left-open-$($process.Id)" -Printed) colours" } -Cleanup
            }
            $process.Kill()
            $process.WaitForExit()
        }
        # Any the test did not start itself, such as one Windows started for it.
        foreach ($process in @(Get-Process mdedit -ErrorAction SilentlyContinue)) {
            $process.Kill()
            $process.WaitForExit()
        }
        if (Test-Path "$InstallDir\unins000.exe") { Invoke-Step 'uninstall' { Uninstall-Editor } -Cleanup }
        $log = Join-Path $StateDirs[0] 'mdedit.log'
        if (Test-Path $log) { Copy-Item $log $script:Run.out }
        Invoke-Step 'remove the editor state' { Reset-EditorState } -Cleanup

        $script:Run.pass = -not $script:Run.firstFailure
        $script:Run.Remove('processes')
        $script:Run | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $script:Run.out 'result.json')
    }
    if ($script:Run.pass) { return 0 }
    Write-Host "$Name failed at: $($script:Run.firstFailure)"
    return 1
}

Export-ModuleMember -Function Invoke-EditorTest, Invoke-Step, Wait-Until, Read-File, Wait-FileBytes, Assert-FileBytes, Send-Keystrokes,
    Send-Unicode, Send-Save, Open-Editor, Wait-EditorWindow, Wait-Title, Set-Foreground, Close-Editor, Stop-Editor, Uninstall-Editor,
    Get-SampleText, Get-TitleFor, Get-Package, Get-EditorRegistry,
    Get-StoredCopies, Wait-StoredCopy
