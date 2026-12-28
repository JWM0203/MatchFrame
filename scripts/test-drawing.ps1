# Replay an isolated native-window drag. Measures widget submission, not display latency.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$RunDirectory
)
$ErrorActionPreference='Stop'
if(![IO.Path]::IsPathRooted($RunDirectory) -or (Test-Path -LiteralPath $RunDirectory)){
    throw 'Use a new absolute benchmark directory'
}
$exe=(Resolve-Path -LiteralPath $Executable).Path
$root=Split-Path -Parent $PSScriptRoot
$oldHome=$env:MATCHFRAME_HOME
$env:MATCHFRAME_HOME=Join-Path $RunDirectory 'profile'
try {
    $fixtures=Join-Path $env:MATCHFRAME_HOME 'fixtures'
    $null=New-Item -ItemType Directory -Path $fixtures -Force
    foreach($name in 'match1.mp4','coach.mfcase'){
        Copy-Item -LiteralPath (Join-Path $root "fixtures\$name") -Destination $fixtures
    }
    $null=New-Item -ItemType File -Path (Join-Path $RunDirectory 'bench-ink')
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $job=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList ('--verify-ui "'+$RunDirectory+'" --demo') -RedirectStandardError "$RunDirectory\err.log"
    $peak=0
    while(!$job.HasExited){
        $job.Refresh()
        if(!$job.HasExited){$peak=[Math]::Max([long]$peak,[long]$job.PeakWorkingSet64)}
        if($timer.Elapsed.TotalSeconds -gt 90){
            if(!$job.HasExited -and $job.Path -eq $exe){[void]$job.CloseMainWindow()}
            throw 'Drawing test timed out'
        }
        Start-Sleep -Milliseconds 60
    }
    if($job.ExitCode -ne 0){throw "Drawing test exited with code $($job.ExitCode)"}
    $rows=Import-Csv -LiteralPath "$RunDirectory\drag.csv"
    $history=Get-Content -LiteralPath "$RunDirectory\history.json" -Raw|ConvertFrom-Json
    if($history.Count -ne 80 -or $rows.Count -ne 290){throw 'Incomplete benchmark'}
    foreach($n in 6,96){
        $sample=@($rows|Where-Object {[int]$_.marks -eq $n})
        if($sample.Count -ne 145){throw "Missing samples at $n marks"}
        $times=@($sample|ForEach-Object {[long]$_.workspace_ns}|Sort-Object)
        $stale=@($sample|Where-Object {[Math]::Abs([double]$_.preview_error_px) -gt 0.01})
        if($stale.Count){throw "$($stale.Count) missing or stale endpoints at $n marks"}
        "PASS $n marks, 145 samples, median $($times[72]) ns, p95 $($times[137]) ns, current endpoint"
    }
    [ordered]@{peak_bytes=$peak;binary=(Get-FileHash -LiteralPath $exe).Hash;duration=$timer.Elapsed.TotalSeconds;exit=$job.ExitCode} |
        ConvertTo-Json|Set-Content -LiteralPath "$RunDirectory\run.json" -Encoding utf8
}finally{
    $env:MATCHFRAME_HOME=$oldHome
}
