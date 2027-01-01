# MDEDIT-237, typing: in the installed editor, type plain text, a non-ASCII letter, a line break and a
# tab, save, and compare every byte of the file.
param(
    [Parameter(Mandatory)] [string] $Packages,
    [Parameter(Mandatory)] [string] $Out
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'typing.ps1 types into the desktop and replaces the installed editor: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\E2E.psm1" -Force

$utf8 = [System.Text.UTF8Encoding]::new($false)
$eAcute = [string][char]0x00E9
$original = Get-SampleText

$folder = Join-Path $env:RUNNER_TEMP 'e2e-typing'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory $folder | Out-Null
$document = Join-Path $folder 'typing.md'
[System.IO.File]::WriteAllBytes($document, $utf8.GetBytes($original))

function Assert-SavedTitle([string] $what) {
    Invoke-Step "the title after saving $what" { Wait-Title $window (Get-TitleFor 'typing.md') }
}

# Saves, and wants the file to be what was typed followed by the untouched original. The save waits
# until the idle timer has stored a copy of the edit: its redraw would otherwise clear the title's
# mark after a save that did not.
function Save-AndCompare([string] $typed, [string] $label) {
    Wait-Title $window (Get-TitleFor 'typing.md' -Modified) | Out-Null
    Wait-StoredCopy $utf8.GetBytes($typed + $original) $document | Out-Null
    Send-Save
    Wait-FileBytes $document $utf8.GetBytes($typed + $original) $label
}

$code = Invoke-EditorTest -Name 'typing' -Installer (Get-Package $Packages '-setup.exe') -Out $Out -Body {
    $opened = Open-Editor '' $document (Get-TitleFor 'typing.md')
    $editor = $opened.process
    $window = $opened.window

    Invoke-Step 'type plain text' {
        Send-Keystrokes 'Run 42 '
        Save-AndCompare 'Run 42 ' 'plain-text'
    }
    Assert-SavedTitle 'plain text'
    Invoke-Step 'type a non-ASCII letter' {
        Send-Unicode $eAcute
        Save-AndCompare "Run 42 $eAcute" 'non-ascii'
    }
    Assert-SavedTitle 'a non-ASCII letter'
    # The break is sent as a carriage return and has to arrive as the file's CRLF.
    Invoke-Step 'type a line break' {
        Send-Unicode "x`ry"
        Save-AndCompare "Run 42 ${eAcute}x`r`ny" 'line-break'
    }
    Assert-SavedTitle 'a line break'
    Invoke-Step 'type a tab' {
        Send-Unicode "p`tq"
        Save-AndCompare "Run 42 ${eAcute}x`r`nyp`tq" 'tab'
    }
    Assert-SavedTitle 'a tab'
    Invoke-Step 'close' { Close-Editor $editor $window }
    Invoke-Step 'the file after closing' {
        Wait-FileBytes $document $utf8.GetBytes("Run 42 ${eAcute}x`r`nyp`tq$original") 'close'
    }
}

Remove-Item -Recurse -Force $folder
exit $code
