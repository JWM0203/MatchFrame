#Requires -Version 7.0
# Isolated follow probe. Working set is resident memory. Private bytes are committed
# process memory. Both are for the launched UI process only, sampled in bytes.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$RunDirectory,
    [ValidateRange(80,100)][int]$SampleMs = 90,
    [ValidateRange(1,900)][int]$TimeoutSeconds = 150,
    [string]$CompareTo
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$exe = (Get-Item -LiteralPath $Executable -ErrorAction Stop).FullName
if (![IO.Path]::IsPathFullyQualified($RunDirectory) -or (Test-Path -LiteralPath $RunDirectory)) {
    throw 'Use a fresh absolute run directory'
}
$RunDirectory = [IO.Path]::GetFullPath($RunDirectory)
$phases = @('idle','single','line','triangle','stop','settled')

function Get-FollowChecks([string]$Directory) {
    $file = Join-Path $Directory 'checks.txt'
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw 'No checks.txt from the follow probe' }
    $lines = @(Get-Content -LiteralPath $file -Encoding utf8 | Where-Object { $_.Trim().Length })
    if (!$lines.Count -or @($lines | Where-Object { $_ -cnotmatch '^PASS(?:\s|$)' }).Count) {
        throw "Follow probe checks failed in $file"
    }
    return $lines.Count
}

function Get-FollowStats([object[]]$Rows) {
    foreach ($phase in @('all') + $phases) {
        $items = if ($phase -eq 'all') { $Rows } else { $Rows | Where-Object phase -eq $phase }
        $items = @($items)
        if (!$items.Count) { throw "No memory samples for $phase" }
        $stats = [ordered]@{
            phase = $phase
            count = $items.Count
            start_ms = [long]$items[0].elapsed_ms
            end_ms = [long]$items[-1].elapsed_ms
        }
        foreach ($metric in 'working_set_bytes','private_bytes') {
            [long[]]$sorted = @($items | ForEach-Object { [long]$_.$metric })
            $stats["start_$metric"] = $sorted[0]
            $stats["end_$metric"] = $sorted[-1]
            [Array]::Sort($sorted)
            $middle = $sorted.Length -shr 1
            $stats["median_$metric"] = ($sorted[$middle] + $sorted[($sorted.Length - 1) -shr 1]) / 2
            $stats["peak_$metric"] = $sorted[-1]
        }
        [pscustomobject]$stats
    }
}

$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash
$fixtureHashes = [ordered]@{}
foreach ($name in 'match1.mp4','coach.mfcase') {
    $fixtureHashes[$name] = (Get-FileHash -LiteralPath (Join-Path $root "fixtures\$name") -Algorithm SHA256).Hash
}
# Only compare successful runs with matching input fixtures and sampling cadence.
if ($CompareTo) {
    $base = Get-Content -LiteralPath (Join-Path $CompareTo 'summary.json') -Raw -Encoding utf8 | ConvertFrom-Json
    if ($base.validated -ne $true -or $base.exit_code -ne 0 -or $base.sample_ms -ne $SampleMs -or
        $base.checks_passed -ne (Get-FollowChecks $CompareTo)) { throw 'Invalid or incompatible baseline' }
    foreach ($name in $fixtureHashes.Keys) {
        if ($base.fixtures.$name -ne $fixtureHashes[$name]) { throw "Different baseline fixture $name" }
    }
    $csv = Join-Path $CompareTo 'samples.csv'
    if ((Get-FileHash -LiteralPath $csv -Algorithm SHA256).Hash -ne $base.samples_sha256) {
        throw 'Baseline samples have changed'
    }
    $baseline = @(Get-FollowStats @(Import-Csv -LiteralPath $csv))
}

$null = New-Item -ItemType Directory -Path $RunDirectory
$profilePath = Join-Path $RunDirectory 'profile'
$fixtures = Join-Path $profilePath 'fixtures'
$null = New-Item -ItemType Directory -Path $fixtures -Force
foreach ($name in $fixtureHashes.Keys) {
    Copy-Item -LiteralPath (Join-Path $root "fixtures\$name") -Destination $fixtures
}
$phaseFile = Join-Path $RunDirectory 'phase.txt'
$samplesFile = Join-Path $RunDirectory 'samples.csv'
$summaryFile = Join-Path $RunDirectory 'summary.json'
$rows = [Collections.Generic.List[object]]::new()
$run = [ordered]@{
    validated = $false
    executable_sha256 = $hash
    fixtures = $fixtureHashes
    sample_ms = $SampleMs
    started_utc = [DateTime]::UtcNow.ToString('o')
}
# Child-only environment and ArgumentList keep other sessions and paths with
# spaces independent of this probe. Never enumerate or stop other app instances.
$launch = [Diagnostics.ProcessStartInfo]::new($exe)
$launch.WorkingDirectory = $root
$launch.UseShellExecute = $false
$launch.CreateNoWindow = $true
$launch.WindowStyle = [Diagnostics.ProcessWindowStyle]::Hidden
$launch.RedirectStandardError = $true
$launch.Environment['MATCHFRAME_HOME'] = $profilePath
$launch.Environment['MATCHFRAME_FOLLOW_PROBE'] = '1'
foreach ($arg in '--verify-ui',$RunDirectory,'--demo') { $launch.ArgumentList.Add($arg) }

$p = $null
$stderr = $null
$phase = 'startup'
$peakPrivate = 0L
$timer = [Diagnostics.Stopwatch]::StartNew()
try {
    $p = [Diagnostics.Process]::Start($launch)
    $stderr = $p.StandardError.ReadToEndAsync()
    $run.process_id = $p.Id
    while (!$p.HasExited) {
        $at = $timer.ElapsedMilliseconds
        if ($at -ge $TimeoutSeconds * 1000) { throw 'Follow probe timed out' }
        $stamp = [DateTime]::UtcNow.ToString('o')
        if ([IO.File]::Exists($phaseFile)) {
            try {
                $line = [IO.File]::ReadAllText($phaseFile)
                if ($line -match '^[ \t]*(\w+)') { $phase = $Matches[1].ToLowerInvariant() }
            } catch [IO.IOException] {
                # phase.txt can be truncated and rewritten during a sample.
            }
        }
        $p.Refresh()
        if ($p.HasExited) { break }
        try {
            $ws = $p.WorkingSet64
            $privateBytes = $p.PrivateMemorySize64
            $peakWs = $p.PeakWorkingSet64
        } catch [InvalidOperationException] {
            if ($p.HasExited) { break }
            throw
        }
        if ($ws -gt 0 -and $privateBytes -gt 0) {
            $peakPrivate = [Math]::Max($peakPrivate, $privateBytes)
            $rows.Add([pscustomobject]@{
                timestamp_utc = $stamp
                elapsed_ms = $at
                phase = $phase
                working_set_bytes = $ws
                private_bytes = $privateBytes
                process_peak_working_set_bytes = $peakWs
                sampled_peak_private_bytes = $peakPrivate
            })
        }
        $delay = [Math]::Max(1L, ($at + $SampleMs) - $timer.ElapsedMilliseconds)
        if ($p.WaitForExit([int]$delay)) { break }
    }
    $run.exit_code = $p.ExitCode
    if ($p.ExitCode -ne 0) { throw "Follow probe exited with code $($p.ExitCode)" }
    $run.checks_passed = Get-FollowChecks $RunDirectory
    $stats = @(Get-FollowStats $rows.ToArray())
    if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $hash) { throw 'Executable changed during the probe' }
    $stats | Export-Csv -LiteralPath (Join-Path $RunDirectory 'phases.csv') -Encoding utf8
    $run.phases = $stats
    $run.process_peak_working_set_bytes = $rows[-1].process_peak_working_set_bytes
    $run.validated = $true
    if ($CompareTo) {
        $run.baseline_sha256 = $base.executable_sha256
        $run.delta_bytes = @(for ($i=0; $i -lt $stats.Length; $i++) {
            $diff = [ordered]@{phase=$stats[$i].phase}
            foreach ($key in 'median_working_set_bytes','peak_working_set_bytes','median_private_bytes','peak_private_bytes') {
                $diff[$key] = $stats[$i].$key - $baseline[$i].$key
            }
            [pscustomobject]$diff
        })
    }
} catch {
    $run.validated = $false
    $run.error = $_.Exception.Message
    throw
} finally {
    $run.elapsed_ms = $timer.ElapsedMilliseconds
    if ($p) {
        if (!$p.HasExited) {
            [void]$p.CloseMainWindow()
            if (!$p.WaitForExit(1500)) { $p.Kill(); [void]$p.WaitForExit(3000) }
        }
        if ($stderr -and $stderr.Wait(1500)) {
            [IO.File]::WriteAllText((Join-Path $RunDirectory 'stderr.log'), $stderr.Result)
        }
        $p.Dispose()
    }
    $run.samples = $rows.Count
    if ($rows.Count) {
        $rows | Export-Csv -LiteralPath $samplesFile -Encoding utf8
        $run.samples_sha256 = (Get-FileHash -LiteralPath $samplesFile -Algorithm SHA256).Hash
    }
    $run | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $summaryFile -Encoding utf8
}
"PASS $($run.checks_passed) checks, $($rows.Count) samples, SHA256 $hash"
$stats | Format-Table phase,count,
    @{n='Median WS MiB';e={[Math]::Round($_.median_working_set_bytes/1MB,1)}},
    @{n='Peak WS MiB';e={[Math]::Round($_.peak_working_set_bytes/1MB,1)}},
    @{n='Median private MiB';e={[Math]::Round($_.median_private_bytes/1MB,1)}},
    @{n='Peak private MiB';e={[Math]::Round($_.peak_private_bytes/1MB,1)}}
