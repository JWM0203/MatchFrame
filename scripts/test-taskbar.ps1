# Exercise persisted hidden-taskbar state in an isolated profile, then close our own window.
[CmdletBinding()]param([Parameter(Mandatory)][string]$Executable,[Parameter(Mandatory)][string]$RunDirectory)
$ErrorActionPreference='Stop'
if(![IO.Path]::IsPathRooted($RunDirectory) -or (Test-Path -LiteralPath $RunDirectory)){throw 'Use a new absolute directory'}
$null=New-Item -ItemType Directory -Path $RunDirectory
$exe=(Resolve-Path -LiteralPath $Executable).Path
$previous=$env:MATCHFRAME_HOME
$env:MATCHFRAME_HOME=$RunDirectory
try {
 '{"show_taskbar":false,"auto":false}'|Set-Content -LiteralPath (Join-Path $RunDirectory 'settings.json') -Encoding utf8
 $child=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
 try{
  $report=& (Join-Path $PSScriptRoot 'test-shell.ps1') -ChildId $child.Id -Executable $exe -ExpectedTaskbar Hidden
  $report
  $report | Set-Content -LiteralPath (Join-Path $RunDirectory 'taskbar.txt') -Encoding utf8
 }finally{
  if(!$child.HasExited -and $child.Path -eq $exe){
   [void]$child.CloseMainWindow()
   if(!$child.WaitForExit(8000)){throw 'Hidden taskbar window did not close'}
  }
 }
}finally{
 $env:MATCHFRAME_HOME=$previous
}
