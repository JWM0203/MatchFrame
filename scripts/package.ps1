# Build once, validate, create a portable ZIP, and use only its hash-checked contents for NSIS.
#requires -Version 7.2
[CmdletBinding()]param(
    [Parameter(Mandatory)][string]$MakeNSIS,
    [Parameter(Mandatory)][string]$WorkRoot,
    [string]$Python='python',
    [switch]$WithMatchFixtures
)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root
if(![IO.Path]::IsPathRooted($WorkRoot)){throw 'Absolute work directory required'}
$run=Join-Path $WorkRoot ('package-'+[guid]::NewGuid().ToString('N'))
$env:TEMP=$run;$env:TMP=$run
$stage=Join-Path $run 'MatchFrame'
$null=New-Item -ItemType Directory -Path (Join-Path $stage 'models') -Force
$env:PYTHONUTF8='1'
# Rust panic locations must not expose the builder's local source and registry paths.
$target=(Resolve-Path -LiteralPath '.').Path
$cargoHome=if($env:CARGO_HOME){ $env:CARGO_HOME }else{ Join-Path $HOME '.cargo' }
$targetRoot=if($env:CARGO_TARGET_DIR){ [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR, $target) }else{ Join-Path $target 'target' }
$options=@(
    "--remap-path-prefix=$HOME=home",
    "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$target=matchframe",
    "--remap-path-prefix=$targetRoot=target"
)
if($env:CARGO_ENCODED_RUSTFLAGS){$options=@($env:CARGO_ENCODED_RUSTFLAGS)+$options}
elseif($env:RUSTFLAGS){$options=@($env:RUSTFLAGS -split '\s+' | Where-Object Length)+$options}
$env:CARGO_ENCODED_RUSTFLAGS=$options -join [char]31
$binary=Join-Path $targetRoot 'release\MatchFrame.exe'
$meta=Get-Content -Encoding utf8 -Raw Cargo.toml
if($meta -notmatch '(?m)^version = "([0-9.]+(?:-beta\.[0-9]+)?)"'){throw 'Missing version'}
$version=$Matches[1];$prefix="MatchFrame-$version-windows-x64"
$dist=Join-Path $root 'dist'
$null=New-Item -ItemType Directory -Force -Path $dist
cargo fmt --all -- --check
if($LASTEXITCODE){throw 'Rust formatting failed'}
cargo clippy --release --locked --all-targets -- -D warnings
if($LASTEXITCODE){throw 'Clippy failed'}
cargo test --release --locked --lib --tests
if($LASTEXITCODE){throw 'Rust tests failed'}
if($WithMatchFixtures){
 cargo test --release --locked --lib --tests -- --ignored
 if($LASTEXITCODE){throw 'Media tests failed'}
}else{
 Write-Warning 'Skipping match-specific media and UI tests. See CONTRIBUTING.md for the full suite.'
}
cargo build --release --locked --bin MatchFrame
if($LASTEXITCODE){throw 'Build failed'}
$appInfo=(Get-Item -LiteralPath $binary).VersionInfo
if($appInfo.ProductVersion -ne $version -or $appInfo.FileVersion -ne $version){throw 'Windows version resource does not match Cargo'}
"PASS Windows executable version $version"
$models=Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'model-checksums.psd1')
Copy-Item -LiteralPath $binary,'START_HERE.txt' -Destination $stage
foreach($name in $models.Keys){
 $destination=Join-Path $stage "models\$name"
 Copy-Item -LiteralPath (Join-Path $root "models\$name") -Destination $destination
 if((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -ne $models[$name]){throw "Unexpected model payload $name"}
}
& $Python -B scripts\notices.py (Join-Path $stage 'THIRD-PARTY-NOTICES.txt')
if($LASTEXITCODE){throw 'Notices generation failed'}
$zip=Join-Path $run "$prefix.zip"
[IO.Compression.ZipFile]::CreateFromDirectory($stage,$zip,[IO.Compression.CompressionLevel]::Optimal,$true)
$initial=(Get-FileHash -LiteralPath $zip).Hash
$check=Join-Path $run 'verify'
[IO.Compression.ZipFile]::ExtractToDirectory($zip,$check)
$payload=Join-Path $check 'MatchFrame'
$items=@(Get-ChildItem -LiteralPath $payload -File -Recurse)
if($items.Count -ne (3 + $models.Count)){throw 'Unrecognized ZIP contents'}
foreach($item in $items){
 $origin=Join-Path $stage ([IO.Path]::GetRelativePath($payload,$item.FullName))
 if((Get-FileHash $origin).Hash -ne (Get-FileHash $item.FullName).Hash){throw 'ZIP mismatch'}
}
if($WithMatchFixtures){
 & (Join-Path $PSScriptRoot 'test-ui.ps1') -Executable (Join-Path $payload 'MatchFrame.exe') -RunDirectory (Join-Path $run 'ui')
}
& (Join-Path $PSScriptRoot 'test-taskbar.ps1') -Executable (Join-Path $payload 'MatchFrame.exe') -RunDirectory (Join-Path $run 'taskbar')
$setup=Join-Path $run "$prefix-setup.exe"
& $MakeNSIS '/V2' '/INPUTCHARSET' 'UTF8' "/DVER=$version" "/DOUT=$setup" "/DSTAGE=$payload" (Join-Path $PSScriptRoot 'installer.nsi')
if($LASTEXITCODE){throw 'NSIS build failed'}
& (Join-Path $PSScriptRoot 'test-installer.ps1') -Installer $setup -Payload $payload
if((Get-FileHash -LiteralPath $zip).Hash -ne $initial){throw 'ZIP changed'}
Copy-Item -LiteralPath $zip,$setup -Destination $dist -Force
$hashes=foreach($item in $zip,$setup){
 $name=Split-Path -Leaf $item
 $hash=(Get-FileHash -LiteralPath (Join-Path $dist $name)).Hash.ToLowerInvariant()
 "$hash  $name"
}
$hashes|Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
$hashes
"Tested payload: $payload"
