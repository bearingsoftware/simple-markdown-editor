# MDEDIT-237, typing: in the installed editor, type plain text, a non-ASCII letter, a line break and a
# tab, save, and compare every byte of the file.
param(
    [Parameter(Mandatory)] [string] $Installer,
    [Parameter(Mandatory)] [string] $Out
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'typing.ps1 types into the desktop and replaces the installed editor: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\E2E.psm1" -Force

$utf8 = [System.Text.UTF8Encoding]::new($false)
$dash = [string][char]0x2014
$dot = [string][char]0x2022
$eAcute = [string][char]0x00E9
# CRLF, both emphasis tokens of each kind, non-ASCII text and no final newline. Plain text first, so
# the caret's starting offset of zero is not next to a concealed marker.
$original = "Plain first line with *star* and _underscore_, **stars** and __underscores__.`r`n" +
    "`r`nNon-ASCII: caf$eAcute, $([char]0x6C49)$([char]0x5B57), $([char]0x03A9) $dash done.`r`n" +
    "- last line without a final newline"

$folder = Join-Path $env:RUNNER_TEMP 'e2e-typing'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory $folder | Out-Null
$document = Join-Path $folder 'typing.md'
[System.IO.File]::WriteAllBytes($document, $utf8.GetBytes($original))

# Saves, and wants the file to be what was typed followed by the untouched original.
function Save-AndCompare([string] $typed, [string] $label) {
    Send-Save
    Wait-FileBytes $document $utf8.GetBytes($typed + $original) $label
}

$code = Invoke-EditorTest -Name 'typing' -Installer $Installer -Out $Out -Body {
    Invoke-Step 'launch' {
        $script:editor = Start-Editor $document
        "pid $($editor.Id)"
    }
    Invoke-Step 'window' {
        $script:window = Wait-EditorWindow $editor "typing.md $dash Simple Markdown Editor"
        "window $window"
    }
    Invoke-Step 'front' { Set-Foreground $window }
    # Also the sign that the editor is ready for input.
    Invoke-Step 'drawn' { "$(Set-WorkArea $window); $(Wait-Drawn $window 'opened')" }

    Invoke-Step 'type plain text' {
        Send-Keystrokes 'Run 42 '
        Wait-Until 10 "$dot in the window title" { [Win]::Title($window).Contains($dot) } { "'$([Win]::Title($window))'" } | Out-Null
        Save-AndCompare 'Run 42 ' 'plain-text'
    }
    Invoke-Step 'type a non-ASCII letter' {
        Send-Unicode $eAcute
        Save-AndCompare "Run 42 $eAcute" 'non-ascii'
    }
    # The break is sent as a carriage return and has to arrive as the file's CRLF.
    Invoke-Step 'type a line break' {
        Send-Unicode "x`ry"
        Save-AndCompare "Run 42 ${eAcute}x`r`ny" 'line-break'
    }
    Invoke-Step 'type a tab' {
        Send-Unicode "p`tq"
        Save-AndCompare "Run 42 ${eAcute}x`r`nyp`tq" 'tab'
    }
    Invoke-Step 'close' { Close-Editor $editor $window }
    Invoke-Step 'the file after closing' {
        Wait-FileBytes $document $utf8.GetBytes("Run 42 ${eAcute}x`r`nyp`tq$original") 'close'
    }
}

Remove-Item -Recurse -Force $folder
exit $code
