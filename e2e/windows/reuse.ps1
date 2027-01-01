# MDEDIT-237, reuse: with one file open, open a second the way Explorer does, through the registered
# verb. One process, one window, both files in it.
#
# It fails if the verb is served by anything but the running editor: a second process that hands its
# file over would leave the same window.
#
# The hosted runner's account is elevated (EnableLUA 1, integrity 0x3000, elevation type 1), and COM
# activated the per-user class there all the same, with and without an editor running. The run keeps
# recording this, so that a change in the runner can be told from a defect.
param(
    [Parameter(Mandatory)] [string] $Packages,
    [Parameter(Mandatory)] [string] $Out
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'reuse.ps1 types into the desktop and replaces the installed editor: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\E2E.psm1" -Force

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class Shell
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct SHELLEXECUTEINFO
    {
        public int cbSize;
        public uint fMask;
        public IntPtr hwnd;
        public string lpVerb, lpFile, lpParameters, lpDirectory;
        public int nShow;
        public IntPtr hInstApp, lpIDList;
        public string lpClass;
        public IntPtr hkeyClass;
        public uint dwHotKey;
        public IntPtr hIcon, hProcess;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool ShellExecuteExW(ref SHELLEXECUTEINFO info);
    [DllImport("ole32.dll")] static extern int CoCreateInstance(ref Guid clsid, IntPtr outer, uint context, ref Guid iid, out IntPtr instance);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int kind, IntPtr value, int length, out int needed);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid, uint index);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

    // The "open" verb of a ProgID on a file, with no dialog on failure. 0, or the Win32 error.
    public static int Open(string file, string progId)
    {
        var info = new SHELLEXECUTEINFO { fMask = 0x1 | 0x100 | 0x400, lpVerb = "open", lpFile = file, lpClass = progId, nShow = 5 };
        info.cbSize = Marshal.SizeOf(typeof(SHELLEXECUTEINFO));
        return ShellExecuteExW(ref info) ? 0 : Marshal.GetLastWin32Error();
    }

    // Asks COM for the class as a drop target in another process, and lets it go. The HRESULT.
    public static int Activate(Guid clsid)
    {
        var dropTarget = new Guid("00000122-0000-0000-C000-000000000046");
        IntPtr instance;
        int result = CoCreateInstance(ref clsid, IntPtr.Zero, 4, ref dropTarget, out instance);
        if (result >= 0) Marshal.Release(instance);
        return result;
    }

    // The integrity level (0x2000 medium, 0x3000 high) and elevation type (1 no split token, 2 full,
    // 3 limited) of a process.
    public static string Token(IntPtr process)
    {
        IntPtr token;
        if (!OpenProcessToken(process, 8, out token)) throw new Win32Exception();
        var buffer = Marshal.AllocHGlobal(256);
        try
        {
            int needed;
            if (!GetTokenInformation(token, 25, buffer, 256, out needed)) throw new Win32Exception();
            var sid = Marshal.ReadIntPtr(buffer);
            var last = (uint)(Marshal.ReadByte(GetSidSubAuthorityCount(sid)) - 1);
            var level = Marshal.ReadInt32(GetSidSubAuthority(sid, last));
            if (!GetTokenInformation(token, 18, buffer, 4, out needed)) throw new Win32Exception();
            return "integrity 0x" + level.ToString("X4") + ", elevation type " + Marshal.ReadInt32(buffer);
        }
        finally { Marshal.FreeHGlobal(buffer); CloseHandle(token); }
    }
}
'@

$utf8 = [System.Text.UTF8Encoding]::new($false)
$before = $utf8.GetBytes((Get-SampleText))
$clsid = '{9F2B4C6D-1E3A-4F58-9B7C-2D5E8A0F1C34}'
$progId = 'SimpleMarkdownEditor.Document'
$starts = 'e2e-process-starts'
$dash = [char]0x2014

$folder = Join-Path $env:RUNNER_TEMP 'e2e-reuse'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory $folder | Out-Null
$a = Join-Path $folder 'a.md'
$b = Join-Path $folder 'b.md'
[System.IO.File]::WriteAllBytes($a, $before)
[System.IO.File]::WriteAllBytes($b, $before)

function Get-Activation {
    $result = [Shell]::Activate([guid]$clsid)
    if ($result -ge 0) { 'activated' } else { "not activated, HRESULT 0x$('{0:X8}' -f $result): $([System.ComponentModel.Win32Exception]::new($result).Message)" }
}

function Get-Starts {
    Get-Event -SourceIdentifier $starts -ErrorAction SilentlyContinue | ForEach-Object { $_.SourceEventArgs.NewEvent }
}

# Runs a program of no interest and waits for the trace to report it. This takes the trace to deliver
# in the order of the starts, which nothing here has established, so that any earlier start is in too.
function Wait-Sentinel {
    $sentinel = Start-Process whoami.exe -PassThru -Wait -WindowStyle Hidden
    [void](Wait-Until 30 "the start of whoami.exe (pid $($sentinel.Id)) in the process trace" {
            @(Get-Starts | Where-Object ProcessID -eq $sentinel.Id).Count
        } { "starts of: $(@(Get-Starts | ForEach-Object { "$($_.ProcessName) $($_.ProcessID)" }) -join ', ')" })
}

$code = Invoke-EditorTest -Name 'reuse' -Installer (Get-Package $Packages '-setup.exe') -Out $Out -Body {
    $first = Open-Editor '' $a (Get-TitleFor 'a.md')

    Invoke-Step 'record: UAC and integrity' {
        $policy = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
        $shells = @(Get-Process explorer -ErrorAction SilentlyContinue | ForEach-Object { [Shell]::Token($_.Handle) })
        "EnableLUA $($policy.EnableLUA), ConsentPromptBehaviorAdmin $($policy.ConsentPromptBehaviorAdmin), FilterAdministratorToken $($policy.FilterAdministratorToken); " +
        "test: $([Shell]::Token((Get-Process -Id $PID).Handle)); editor: $([Shell]::Token($first.process.Handle)); explorer: $(if ($shells) { $shells -join ' / ' } else { 'not running' })"
    }
    Invoke-Step 'record: the class, with the editor running' { Get-Activation }

    try {
        Invoke-Step 'the process trace is live' {
            Register-CimIndicationEvent -SourceIdentifier $starts -Query "SELECT * FROM Win32_ProcessStartTrace WHERE ProcessName = 'mdedit.exe' OR ProcessName = 'whoami.exe'" | Out-Null
            Wait-Sentinel
            Remove-Event -SourceIdentifier $starts
            'reports starts'
        }
        Invoke-Step 'open the second file through the verb' {
            $failure = [Shell]::Open($b, $progId)
            if ($failure) { throw "wanted the 'open' verb of $progId to run, got Win32 error ${failure}: $([System.ComponentModel.Win32Exception]::new($failure).Message)" }
            'ShellExecuteEx succeeded'
        }
        Invoke-Step 'the same window shows the second file' { Wait-Title $first.window "b.md $dash 2/2 $dash Simple Markdown Editor" }
        Invoke-Step 'no editor process was started' {
            Wait-Sentinel
            $new = @(Get-Starts | Where-Object ProcessName -eq 'mdedit.exe' | ForEach-Object ProcessID)
            if ($new) { throw "wanted the running editor to take the file, got new mdedit.exe process $($new -join ', ')" }
            'none'
        }
        Invoke-Step 'one process, one window' {
            $processes = @(Get-Process mdedit | ForEach-Object Id)
            if ($processes.Count -ne 1 -or $processes[0] -ne $first.process.Id) { throw "wanted only process $($first.process.Id), got $($processes -join ', ')" }
            $windows = @([Win]::VisibleWindows($first.process.Id))
            if ($windows.Count -ne 1) { throw "wanted one visible window, got: $(@($windows | ForEach-Object { "'$([Win]::Title($_))'" }) -join ', ')" }
            "pid $($processes[0])"
        }
        Invoke-Step 'the first file is in the other tab' {
            Set-Foreground $first.window | Out-Null
            # Ctrl+Tab
            [Win]::Chord(0x11, 0x09)
            Wait-Title $first.window "a.md $dash 1/2 $dash Simple Markdown Editor"
        }
        Invoke-Step 'close' { Close-Editor $first.process $first.window }
        Invoke-Step 'the session lists both files' {
            $session = Join-Path $env:LOCALAPPDATA 'SimpleMarkdownEditor\session.json'
            $paths = @((Get-Content -LiteralPath $session -Raw | ConvertFrom-Json).tabs.path)
            if (($paths -join '|') -ne "$a|$b") { throw "wanted tabs $a, $b, got $($paths -join ', ')" }
            $paths -join ', '
        }
        Invoke-Step 'both files are unchanged' {
            Assert-FileBytes $a $before
            Assert-FileBytes $b $before
        }
    }
    finally {
        Unregister-Event -SourceIdentifier $starts -ErrorAction SilentlyContinue
        # Last, because it starts an editor: whether COM finds the class from the registry alone.
        Invoke-Step 'record: the class, with no editor running' {
            foreach ($process in @(Get-Process mdedit -ErrorAction SilentlyContinue)) {
                $process.Kill()
                $process.WaitForExit()
            }
            $outcome = Get-Activation
            "$outcome; editor processes after: $(@(Get-Process mdedit -ErrorAction SilentlyContinue).Count)"
        } -Cleanup
    }
}

Remove-Item -Recurse -Force $folder
exit $code
