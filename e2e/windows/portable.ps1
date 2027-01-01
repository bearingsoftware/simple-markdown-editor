# MDEDIT-237, portable: unzip the portable zip to a path with a space and a non-ASCII letter, run it,
# type and save. It writes no registry entry.
param(
    [Parameter(Mandatory)] [string] $Packages,
    [Parameter(Mandatory)] [string] $Out
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'portable.ps1 types into the desktop: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\E2E.psm1" -Force

$utf8 = [System.Text.UTF8Encoding]::new($false)
$eAcute = [string][char]0x00E9
$original = Get-SampleText
$zip = Get-Package $Packages '-portable.zip'

$folder = Join-Path $env:RUNNER_TEMP "e2e $eAcute portable"
if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force }
$exe = Join-Path $folder 'mdedit.exe'
$document = Join-Path $folder 'portable.md'
# Where the editor keeps its session, portable or not.
$stateDir = Join-Path $env:LOCALAPPDATA 'SimpleMarkdownEditor'

function Get-FolderFiles {
    Get-ChildItem -LiteralPath $folder -Recurse -Force | ForEach-Object { [System.IO.Path]::GetRelativePath($folder, $_.FullName) } | Sort-Object
}

function Assert-NoRegistryEntry {
    $found = @(Get-EditorRegistry 'HKCU')
    if ($found) { throw "wanted no HKCU key of the editor's, got $($found -join '; ')" }
    'no HKCU key of the editor''s'
}

$code = Invoke-EditorTest -Name 'portable' -Out $Out -Body {
    Invoke-Step 'unzip' {
        Expand-Archive -LiteralPath $zip -DestinationPath $folder
        if (-not (Test-Path -LiteralPath $exe)) { throw "wanted $exe, got: $((Get-FolderFiles) -join ', ')" }
        [System.IO.File]::WriteAllBytes($document, $utf8.GetBytes($original))
        $script:unzipped = @(Get-FolderFiles)
        $unzipped -join ', '
    }
    Invoke-Step 'no registry entry before' { Assert-NoRegistryEntry }

    $opened = Open-Editor '' $document (Get-TitleFor 'portable.md') -Exe $exe
    Invoke-Step 'type and save' {
        Send-Keystrokes 'Run 42 '
        Wait-Title $opened.window (Get-TitleFor 'portable.md' -Modified) | Out-Null
        Send-Unicode $eAcute
        $typed = $utf8.GetBytes("Run 42 $eAcute$original")
        # The idle timer's redraw would clear the title's mark after a save that did not, so the
        # save waits until the timer has run.
        Wait-StoredCopy $typed $document | Out-Null
        Send-Save
        Wait-FileBytes $document $typed 'typed'
    }
    Invoke-Step 'the title shows the saved state' { Wait-Title $opened.window (Get-TitleFor 'portable.md') }
    Invoke-Step 'close' { Close-Editor $opened.process $opened.window }

    Invoke-Step 'no registry entry after' { Assert-NoRegistryEntry }
    Invoke-Step 'the session is in LOCALAPPDATA' {
        $session = Join-Path $stateDir 'session.json'
        if (-not (Test-Path -LiteralPath $session)) { throw "wanted $session, got no file" }
        $paths = @((Get-Content -LiteralPath $session -Raw | ConvertFrom-Json).tabs.path)
        if ($paths.Count -ne 1 -or $paths[0] -ne $document) { throw "wanted the session to list $document, got $($paths -join ', ')" }
        $session
    }
    Invoke-Step 'the unzipped folder gained nothing' {
        $now = @(Get-FolderFiles)
        if (($now -join ', ') -cne ($unzipped -join ', ')) { throw "wanted $($unzipped -join ', '), got $($now -join ', ')" }
        "$($now.Count) entries"
    }
}

if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force }
exit $code
