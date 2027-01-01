# MDEDIT-237, recovery: kill the editor with unsaved text and start it again; the text is back and the
# file untouched. Then save, kill and start again: nothing comes back.
param(
    [Parameter(Mandatory)] [string] $Packages,
    [Parameter(Mandatory)] [string] $Out
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'recovery.ps1 types into the desktop and replaces the installed editor: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\E2E.psm1" -Force

$utf8 = [System.Text.UTF8Encoding]::new($false)
$dot = [string][char]0x2022
$original = Get-SampleText
$before = $utf8.GetBytes($original)
$typed = $utf8.GetBytes("Run 42 $original")

$folder = Join-Path $env:RUNNER_TEMP 'e2e-recovery'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory $folder | Out-Null
$document = Join-Path $folder 'recovery.md'
[System.IO.File]::WriteAllBytes($document, $before)

$stateDir = Join-Path $env:LOCALAPPDATA 'SimpleMarkdownEditor'
# The log's lines saying a start brought unsaved text back.
function Get-RestoreLines {
    $read = Read-File (Join-Path $stateDir 'mdedit.log')
    if ($null -eq $read.bytes) { throw "wanted the editor's log, got $($read.state)" }
    $utf8.GetString($read.bytes) -split "`n" | Where-Object { $_ -match '(recovered|restored) \d+ unsaved' }
}

$code = Invoke-EditorTest -Name 'recovery' -Installer (Get-Package $Packages '-setup.exe') -Out $Out -Body {
    $first = Open-Editor '' $document (Get-TitleFor 'recovery.md')

    Invoke-Step 'type' {
        Send-Keystrokes 'Run 42 '
        Wait-Title $first.window (Get-TitleFor 'recovery.md' -Modified)
    }
    Invoke-Step 'the stored copy appears' { Wait-StoredCopy $typed $document }
    Invoke-Step 'kill' { Stop-Editor $first.process }
    Invoke-Step 'the file is unchanged after the kill' { Assert-FileBytes $document $before }

    $second = Open-Editor ' again' @() (Get-TitleFor 'recovery.md' -Modified)
    Invoke-Step 'the file is unchanged after the restart' { Assert-FileBytes $document $before }
    Invoke-Step 'the log records the recovery' {
        $lines = @(Get-RestoreLines)
        if ($lines.Count -ne 1 -or $lines[0] -notmatch 'recovered 1 unsaved') { throw "wanted one line recovering 1 buffer, got: $($lines -join ' | ')" }
        $lines[0]
    }
    Invoke-Step 'save writes the recovered text' {
        Send-Save
        Wait-FileBytes $document $typed 'recovered'
    }
    Invoke-Step 'the stored copy is removed' {
        [void](Wait-Until 5 'no file in the recovery folder' { -not @(Get-StoredCopies) } { @(Get-StoredCopies | ForEach-Object Name) -join ', ' })
        'the recovery folder is empty'
    }
    Invoke-Step 'the title shows the saved state' { Wait-Title $second.window (Get-TitleFor 'recovery.md') }
    Invoke-Step 'kill after saving' { Stop-Editor $second.process }

    $third = Open-Editor ' a third time' @() (Get-TitleFor 'recovery.md')
    Invoke-Step 'nothing comes back' {
        $title = [Win]::Title($third.window)
        if ($title.Contains($dot)) { throw "wanted no unsaved changes, got the title '$title'" }
        $copies = @(Get-StoredCopies | ForEach-Object Name)
        if ($copies) { throw "wanted no file in the recovery folder, got $($copies -join ', ')" }
        $lines = @(Get-RestoreLines)
        if ($lines.Count -ne 1) { throw "wanted only the first restart's recovery in the log, got: $($lines -join ' | ')" }
        Assert-FileBytes $document $typed
    }
    Invoke-Step 'close' { Close-Editor $third.process $third.window }
}

Remove-Item -Recurse -Force $folder
exit $code
