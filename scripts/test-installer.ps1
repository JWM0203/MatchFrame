# Exercise the release binary only in its isolated /SMOKE destination and HKCU key.
[CmdletBinding()]param([Parameter(Mandatory)][string]$Installer,[Parameter(Mandatory)][string]$Payload)
$ErrorActionPreference='Stop'
$Installer=(Resolve-Path -LiteralPath $Installer).Path
$Payload=(Resolve-Path -LiteralPath $Payload).Path
$version=(Get-Item -LiteralPath $Installer).VersionInfo.ProductVersion
if(!$version){throw 'Missing installer version'}
$work=Join-Path $env:TEMP 'MatchFrame-Installer-Test'
$homeDir=Join-Path $work 'app'
$exe=Join-Path $homeDir 'MatchFrame.exe'
$remove=Join-Path $homeDir 'Uninstall.exe'
$key='HKCU:\Software\MatchFrame.InstallerTest'
$start=Join-Path $work 'Start.lnk'
$desk=Join-Path $work 'Desktop.lnk'
$foreign=Join-Path $homeDir 'user.txt'
$customModel=Join-Path $homeDir 'models\coach-local.onnx'
$profileDir=Join-Path $work 'MatchFrame'
$sentinel=Join-Path $profileDir 'settings.json'
$analysis=@('models\spivak-resnet152.uint8.onnx','models\spivak-heads.onnx','models\SPIVAK-NOTICES.txt','models\CC-BY-4.0.txt')
$expected=@('MatchFrame.exe','START_HERE.txt','THIRD-PARTY-NOTICES.txt','models\onnxruntime.dll','models\rf-detr-nano.uint8.onnx','models\rf-detr-medium.uint8.onnx') + $analysis
$actual=@(Get-ChildItem -LiteralPath $Payload -Recurse -File | ForEach-Object {[IO.Path]::GetRelativePath($Payload,$_.FullName)})
if(Compare-Object -ReferenceObject $expected -DifferenceObject $actual -CaseSensitive){throw 'Unexpected portable payload'}
$notices=Get-Content -LiteralPath (Join-Path $Payload 'THIRD-PARTY-NOTICES.txt') -Encoding utf8 -Raw
if(!$notices.Contains('Yahoo Inc. and Spivak contributors') -or !$notices.Contains('Attribution 4.0 International')){throw 'Missing action spotting attribution or license'}
function Invoke-SmokeInstall([string]$binary,[int]$expectedCode=0,[string]$fromVersion=''){
 $arguments='/S /SMOKE'
 if($fromVersion){$arguments+=" /UPDATE /FROM=$fromVersion"}
 $child=Start-Process -FilePath $binary -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
 if($child.ExitCode -ne $expectedCode){throw "NSIS exit code $($child.ExitCode), expected $expectedCode for $binary"}
}
function Assert-UserData{
 if([IO.File]::ReadAllText($sentinel) -cne '{"turf":false}' -or [IO.File]::ReadAllText($foreign) -cne 'keep' -or [IO.File]::ReadAllText($customModel) -cne 'local'){throw 'User data changed'}
}
if((Test-Path -LiteralPath $work) -or (Test-Path -LiteralPath $key)){throw 'Smoke folder or test registration already exists. Inspect it before retrying.'}
$previousTmp,$previousHome=$env:TMP,$env:MATCHFRAME_HOME
$env:TMP=$env:TEMP
$env:MATCHFRAME_HOME=$profileDir
$ws=New-Object -ComObject WScript.Shell
try{
 $null=New-Item -ItemType Directory -Path $profileDir,$homeDir
 [IO.File]::WriteAllText($sentinel,'{"turf":false}')
 [IO.File]::WriteAllText($foreign,'keep')
 Invoke-SmokeInstall $Installer 3 '0.3.0'
 if((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $key)){throw 'Automatic update installed without an existing owner'}
 'PASS update refused a fresh installation'
 # A colliding file must survive even when the target app is absent.
 [IO.File]::WriteAllText($remove,'unrelated')
 Invoke-SmokeInstall $Installer 3
 if([IO.File]::ReadAllText($remove) -cne 'unrelated' -or (Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $key)){throw 'Existing file not protected'}
 Remove-Item -LiteralPath $remove
 'PASS refused unrelated installer files'
 $null=New-Item -ItemType Directory -Path (Join-Path $homeDir 'models')
 [IO.File]::WriteAllText($customModel,'local')
 foreach($relative in $analysis){
  $collision=Join-Path $homeDir $relative
  [IO.File]::WriteAllText($collision,'unrelated')
  Invoke-SmokeInstall $Installer 3
  if([IO.File]::ReadAllText($collision) -cne 'unrelated' -or (Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $key)){throw "Existing model file not protected $relative"}
  Remove-Item -LiteralPath $collision
 }
 'PASS refused collisions for recognition model and notices'
 foreach($pass in 1,2){
  Invoke-SmokeInstall $Installer
  foreach($file in $expected){
   if((Get-FileHash -LiteralPath (Join-Path $homeDir $file)).Hash -ne (Get-FileHash -LiteralPath (Join-Path $Payload $file)).Hash){throw "Payload changed $file"}
  }
  $record=Get-ItemProperty -LiteralPath $key
  if($record.InstallLocation -ne $homeDir -or $record.DisplayVersion -ne $version -or $record.DisplayIcon -ne "$exe,0" -or
     $record.UninstallString -ne ('"'+$remove+'"') -or $record.QuietUninstallString -ne ('"'+$remove+'" /S') -or !(Test-Path -LiteralPath $remove)){throw 'Invalid test registration'}
  foreach($path in $desk,$start){
   if(!(Test-Path -LiteralPath $path -PathType Leaf)){throw "Missing $path"}
   $link=$ws.CreateShortcut($path)
   if($link.TargetPath -ne $exe -or $link.WorkingDirectory -ne $homeDir -or $link.Arguments -or $link.IconLocation.Replace(', ', ',') -ne "$exe,0"){throw "Shortcut mismatch $path | $($link.TargetPath) | $($link.IconLocation) | $($link.WorkingDirectory)"}
  }
  Assert-UserData
  if($pass -eq 1){
   $link=$ws.CreateShortcut($start)
   $link.IconLocation="$env:SystemRoot\System32\shell32.dll,1"
   $link.Save()
   Remove-Item -LiteralPath $desk
   [IO.File]::WriteAllText((Join-Path $homeDir 'START_HERE.txt'),'old guide')
   foreach($relative in $analysis){[IO.File]::WriteAllText((Join-Path $homeDir $relative),'repair this payload')}
  }
  "PASS isolated install $pass, $($expected.Count) payloads, test registration and shell links"
 }
 $marker=Join-Path $homeDir 'matchframe.install'
 $originalMarker=[IO.File]::ReadAllBytes($marker)
 # A stale helper, a changed marker or a second running copy must leave the old payload untouched.
 $guide=Join-Path $homeDir 'START_HERE.txt'
 [IO.File]::WriteAllText($guide,'unchanged')
 $previousVersion='0.3.0-beta.1'
 try{
  Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value $previousVersion
  Invoke-SmokeInstall $Installer 3 $previousVersion
  [IO.File]::WriteAllText($marker,"MatchFrame $previousVersion",[Text.Encoding]::ASCII)
  Invoke-SmokeInstall $Installer 3 '0.2.2'
  $lock=[IO.File]::Open($exe,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None)
  try{Invoke-SmokeInstall $Installer 3 $previousVersion}finally{$lock.Dispose()}
  if([IO.File]::ReadAllText($guide) -cne 'unchanged'){throw 'Update wrote to a rejected installation'}
  'PASS update rejected mismatched records, stale helper and locked executable'
  Remove-Item -LiteralPath $desk
  $menuHash=(Get-FileHash -LiteralPath $start).Hash
  Invoke-SmokeInstall $Installer 0 $previousVersion
  if((Test-Path -LiteralPath $desk) -or (Get-FileHash -LiteralPath $start).Hash -ne $menuHash){throw 'Update changed shortcut preferences'}
  if((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -ne $version -or [IO.File]::ReadAllText($marker) -cne "MatchFrame $version"){throw 'Update version not committed'}
  if((Get-FileHash -LiteralPath $guide).Hash -ne (Get-FileHash -LiteralPath (Join-Path $Payload 'START_HERE.txt')).Hash){throw 'Update skipped payload'}
  Assert-UserData
  'PASS beta upgrade preserves absent desktop shortcut, start menu and user data'
 }finally{
  if((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -eq $previousVersion){
   Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value $version
   [IO.File]::WriteAllBytes($marker,$originalMarker)
  }
 }
 # A repurposed shortcut must survive update, repair and removal.
 $link=$ws.CreateShortcut($desk)
 $link.TargetPath=Join-Path $env:SystemRoot 'System32\notepad.exe'
 $link.Save()
 $preservedHash=(Get-FileHash -LiteralPath $desk).Hash
 Invoke-SmokeInstall $Installer 0 $version
 if((Get-FileHash -LiteralPath $desk).Hash -ne $preservedHash){throw 'Update overwrote a foreign link'}
 # Simulate a pre-spotting installation inside the isolated test registration.
 # Matching ownership of the app alone must not grant ownership of new files.
 try{
  Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value '0.1.1'
  [IO.File]::WriteAllText($marker,'MatchFrame 0.1.1',[Text.Encoding]::ASCII)
  Invoke-SmokeInstall $Installer 3
  if((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -ne '0.1.1'){throw 'Overwrote an unowned model file on upgrade'}
  foreach($relative in $analysis){Remove-Item -LiteralPath (Join-Path $homeDir $relative)}
  Invoke-SmokeInstall $Installer
  if((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -ne $version){throw 'Failed to upgrade a pre-spotting installation'}
  foreach($relative in $analysis){
   if((Get-FileHash -LiteralPath (Join-Path $homeDir $relative)).Hash -ne (Get-FileHash -LiteralPath (Join-Path $Payload $relative)).Hash){throw "Upgrade changed $relative"}
  }
  Assert-UserData
  'PASS pre-spotting upgrade protects collisions and adds missing action assets'
 }finally{
  if((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -eq '0.1.1'){
   Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value $version
   [IO.File]::WriteAllBytes($marker,$originalMarker)
   foreach($relative in $analysis){
    if(!(Test-Path -LiteralPath (Join-Path $homeDir $relative))){Copy-Item -LiteralPath (Join-Path $Payload $relative) -Destination (Join-Path $homeDir $relative)}
   }
  }
 }
 if((Get-FileHash -LiteralPath $desk).Hash -ne $preservedHash){throw 'Repair overwrote a foreign link'}
}finally{
 try{
  if((Test-Path -LiteralPath $key) -and (Test-Path -LiteralPath $remove) -and (Get-ItemPropertyValue -LiteralPath $key -Name InstallLocation) -eq $homeDir){
   Invoke-SmokeInstall $remove
   for($i=0;$i -lt 100 -and (Test-Path -LiteralPath $remove);$i++){Start-Sleep -Milliseconds 100}
  }
 }finally{$env:TMP,$env:MATCHFRAME_HOME=$previousTmp,$previousHome}
}
Assert-UserData
if((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $start) -or (Get-FileHash -LiteralPath $desk).Hash -ne $preservedHash -or
   @(Get-ChildItem -LiteralPath $homeDir -Force -Recurse -File).Count -ne 2){throw 'Incomplete uninstall or altered foreign link'}
'PASS uninstall removed managed files and registration, preserved user data and foreign shortcut'
