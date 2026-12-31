# MDEDIT-236. One table of runs and one of steps, from the result.json each drive job uploaded.
param(
    [Parameter(Mandatory)] [string] $Results,
    [Parameter(Mandatory)] [int] $Runs
)
$ErrorActionPreference = 'Stop'

function Get-Median([double[]] $values) {
    $sorted = @($values | Sort-Object)
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$middle] }
    return ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

$all = @()
$lines = @('## Runs', '', '| run | result | first failing step | route | foreground | image | session |',
    '| --- | --- | --- | --- | --- | --- | --- |')
foreach ($run in 1..$Runs) {
    $file = Join-Path $Results "drive-$run/result.json"
    if (-not (Test-Path $file)) {
        # A job that timed out or never started leaves no result, which is a failed run.
        $lines += "| $run | FAIL | no result uploaded | | | | |"
        continue
    }
    $result = Get-Content $file -Raw | ConvertFrom-Json
    $all += $result
    $verdict = if ($result.pass) { 'pass' } else { 'FAIL' }
    $lines += "| $run | $verdict | $($result.firstFailure) | $($result.route) | $($result.foreground) | $($result.environment.imageVersion) | $($result.environment.sessionId) |"
}

$lines += @('', "Passed: $(@($all | Where-Object pass).Count) of $Runs", '', '## Steps', '',
    '| step | ok | failed | p50 ms | max ms |', '| --- | --- | --- | --- | --- |')
$steps = @($all | ForEach-Object { $_.steps })
foreach ($name in @($steps | ForEach-Object name | Select-Object -Unique)) {
    $of = @($steps | Where-Object name -eq $name)
    $ms = [double[]]@($of | ForEach-Object ms)
    $ok = @($of | Where-Object ok).Count
    $lines += "| $name | $ok | $($of.Count - $ok) | $(Get-Median $ms) | $(($ms | Measure-Object -Maximum).Maximum) |"
}

$lines += @('', '## Probes (not counted in pass or fail)', '', '| probe | outcome | restored | runs |', '| --- | --- | --- | --- |')
$probes = @($all | ForEach-Object { $_.probes })
foreach ($group in @($probes | Group-Object name, outcome, restored)) {
    $first = $group.Group[0]
    $lines += "| $($first.name) | $($first.outcome) | $($first.restored) | $($group.Count) |"
}
$lines += @('', "Runs with no probe result: $($Runs - $probes.Count)", '', '## Adapter evidence', '')
foreach ($group in @($all | Group-Object { $_.environment.adapter })) { $lines += "- $($group.Name): $($group.Count) runs" }

$lines | ForEach-Object { Write-Host $_ }
if ($env:GITHUB_STEP_SUMMARY) { $lines | Add-Content $env:GITHUB_STEP_SUMMARY }
