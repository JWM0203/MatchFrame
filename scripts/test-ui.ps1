# Launch the tested payload with an isolated profile and genuine local fixtures.
[CmdletBinding()]param([Parameter(Mandatory)][string]$Executable,[Parameter(Mandatory)][string]$RunDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=(Resolve-Path -LiteralPath $Executable).Path
if(!( [IO.Path]::IsPathRooted($RunDirectory)) -or (Test-Path -LiteralPath $RunDirectory)){throw 'Use a fresh absolute test directory'}
$oldHome=$env:MATCHFRAME_HOME
$env:MATCHFRAME_HOME=Join-Path $RunDirectory 'profile'
try{
 $fixtures=Join-Path $env:MATCHFRAME_HOME 'fixtures'
 $null=New-Item -ItemType Directory -Path $fixtures -Force
 foreach($name in 'match1.mp4','coach.mfcase'){
  Copy-Item -LiteralPath (Join-Path $root "fixtures\$name") -Destination $fixtures
 }
 $start=[Diagnostics.Stopwatch]::StartNew()
 $p=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList ('--verify-ui "'+$RunDirectory+'" --demo') -RedirectStandardError (Join-Path $RunDirectory 'stderr.log')
 $tray= & (Join-Path $PSScriptRoot 'test-shell.ps1') -ChildId $p.Id -Executable $exe
 $tray
 $maxWorking=0
 while(!$p.WaitForExit(150)){
  $p.Refresh()
  if(!$p.HasExited){$maxWorking=[Math]::Max([long]$maxWorking,[long]$p.WorkingSet64)}
  if($start.Elapsed.TotalSeconds -gt 210){$null=$p.CloseMainWindow();throw 'Test window timed out'}
 }
 if($p.ExitCode -ne 0){throw "UI test exited with code $($p.ExitCode)"}
 $checks=Get-Content -Encoding UTF8 -LiteralPath (Join-Path $RunDirectory 'checks.txt')
 $passed=@($checks|Where-Object {$_ -like 'PASS  *'})
 if($passed.Count -ne $checks.Count -or $passed.Count -lt 122){$checks; throw 'UI acceptance failed'}
 foreach($name in 'review','detection','playlist','board','settings','layers','triangle','output','circle-one','circle-three','circle-follow','review-controls-synthetic','analysis-smoke','compact-three','static-three','compact-static','duration','projects','projects-en','review-en','match-en','clips-en','settings-en','settings-tw','support','trim','updates'){
  if((Get-Item -LiteralPath (Join-Path $RunDirectory "$name.png")).Length -lt 10000){throw "No screenshot for $name"}
 }
 if((Get-Item -LiteralPath (Join-Path $RunDirectory 'circle-follow.mp4')).Length -lt 10000){throw 'No circle tracking export'}
 $summary="PASS $($passed.Count) UI checks. Sampled peak working set during UI test $([Math]::Round($maxWorking/1MB,1)) MiB"
 @($tray;$summary;(Get-FileHash -LiteralPath $exe).Hash)|Set-Content -LiteralPath (Join-Path $RunDirectory 'shell.txt') -Encoding utf8
 $summary
}finally{
 $env:MATCHFRAME_HOME=$oldHome
}
