# MDEDIT-237, install: a silent per-user install leaves what mdedit.iss promises, in HKCU only; the
# installed exe opens a file and draws it; uninstalling removes it all and leaves the document alone.
param(
    [Parameter(Mandatory)] [string] $Packages,
    [Parameter(Mandatory)] [string] $Out
)

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'install.ps1 replaces the installed editor: it runs on GitHub Actions only.'
}

$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\E2E.psm1" -Force

$utf8 = [System.Text.UTF8Encoding]::new($false)
$before = $utf8.GetBytes((Get-SampleText))
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\Simple Markdown Editor'
$exe = Join-Path $installDir 'mdedit.exe'
$classes = 'HKCU:\Software\Classes'
$clsid = '{9F2B4C6D-1E3A-4F58-9B7C-2D5E8A0F1C34}'
$progId = 'SimpleMarkdownEditor.Document'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6B1E2F84-3C5A-4D97-A0E8-7F2C9D41B365}_is1'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Simple Markdown Editor.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Simple Markdown Editor.lnk'

$folder = Join-Path $env:RUNNER_TEMP 'e2e-install'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory $folder | Out-Null
$document = Join-Path $folder 'install.md'
[System.IO.File]::WriteAllBytes($document, $before)

# A value of a key, or of its default value when the name is empty.
function Assert-Value([string] $Key, [string] $Name, [string] $Expected) {
    $shown = "$Key [$(if ($Name) { $Name } else { 'default' })]"
    if (-not (Test-Path -LiteralPath $Key)) { throw "wanted $shown = '$Expected', got no key" }
    $item = Get-Item -LiteralPath $Key
    if ($item.GetValueNames() -notcontains $Name) { throw "wanted $shown = '$Expected', got no value" }
    $actual = $item.GetValue($Name)
    if ($actual -ne $Expected) { throw "wanted $shown = '$Expected', got '$actual'" }
}

$code = Invoke-EditorTest -Name 'install' -Installer (Get-Package $Packages '-setup.exe') -Out $Out -Body {
    Invoke-Step 'installed files' {
        $missing = @('mdedit.exe', 'LICENSE', 'THIRD-PARTY-NOTICES.txt', 'README.md', 'unins000.exe' |
                Where-Object { -not (Test-Path (Join-Path $installDir $_)) })
        if ($missing) { throw "wanted them in $installDir, got none of: $($missing -join ', ')" }
        'all present'
    }
    Invoke-Step 'per-user registry entries' {
        Assert-Value "$classes\CLSID\$clsid" '' 'Simple Markdown Editor'
        Assert-Value "$classes\CLSID\$clsid\LocalServer32" '' "`"$exe`""
        Assert-Value "$classes\$progId" '' 'Markdown Document'
        Assert-Value "$classes\$progId\DefaultIcon" '' "`"$exe`",0"
        Assert-Value "$classes\$progId\shell\open\DropTarget" 'CLSID' $clsid
        Assert-Value "$classes\$progId\shell\open\command" '' "`"$exe`" `"%1`""
        Assert-Value "$classes\.md\OpenWithProgids" $progId ''
        Assert-Value "$classes\.markdown\OpenWithProgids" $progId ''
        Assert-Value $uninstallKey 'DisplayName' 'Simple Markdown Editor'
        Assert-Value $uninstallKey 'DisplayIcon' $exe
        Assert-Value $uninstallKey 'Publisher' 'Bearing Software'
        Assert-Value $uninstallKey 'InstallLocation' "$installDir\"
        'as mdedit.iss and --register promise'
    }
    Invoke-Step 'nothing machine-wide' {
        $found = @(Get-EditorRegistry 'HKLM')
        if ($found) { throw "wanted no HKLM key, got $($found -join '; ')" }
        'no HKLM key'
    }
    # The runner's account is elevated, so what can be checked is the mode setup says it ran in.
    Invoke-Step 'setup ran per-user' {
        $mode = @(Select-String -Path (Join-Path $Out 'install.log') -Pattern 'User privileges|install mode' | ForEach-Object { $_.Line -replace '^.{26}', '' })
        if (-not ($mode -match 'Non.?administrative install mode|Administrative install mode: No')) {
            throw "wanted a non-administrative install in the setup log, got: $($mode -join '; ')"
        }
        $mode -join '; '
    }
    Invoke-Step 'shortcuts' {
        if (-not (Test-Path $startMenu)) { throw "wanted $startMenu, got no file" }
        if (Test-Path $desktop) { throw "wanted no desktop icon, which is off by default, got $desktop" }
        'Start menu only'
    }

    $opened = Open-Editor '' $document (Get-TitleFor 'install.md')
    Invoke-Step 'close' { Close-Editor $opened.process $opened.window }
    Invoke-Step 'the document after opening it' { Assert-FileBytes $document $before }

    Invoke-Step 'uninstall' { Uninstall-Editor }
    Invoke-Step 'the folder, shortcut and entries are gone' {
        # The uninstaller removes itself and the folder after it has exited.
        Wait-Until 30 'no folder, shortcut or registry entry' {
            -not (Test-Path $installDir) -and -not (Test-Path $startMenu) -and -not @(Get-EditorRegistry 'HKCU')
        } {
            @(@($installDir, $startMenu) | Where-Object { Test-Path $_ }) + @(Get-EditorRegistry 'HKCU') -join '; '
        } | Out-Null
        'all gone'
    }
    Invoke-Step 'the document after uninstalling' { Assert-FileBytes $document $before }
}

Remove-Item -Recurse -Force $folder
exit $code
