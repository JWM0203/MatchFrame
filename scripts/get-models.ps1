#requires -Version 7.2
<#
.SYNOPSIS
Restore the verified Windows x64 inference runtime for a source checkout.
.PARAMETER Archive
Use an existing MatchFrame portable ZIP instead of downloading a new copy.
#>
[CmdletBinding()]
param([string]$Archive)

$ErrorActionPreference='Stop'
$zipHash='4b9faa0641a12c12700f958ebe88a8e698dadd1ea9ef43bf9bfb07f94f8a9478'
$url='https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-0.3.0-windows-x64.zip'
$models=Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'model-checksums.psd1')
$destination=Join-Path (Split-Path -Parent $PSScriptRoot) 'models'

function Assert-FileDigest([string]$Path,[string]$Expected) {
    if((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $Expected){
        throw "SHA-256 mismatch for $Path. Check the version or move your custom files aside."
    }
}

$missing=@(foreach($name in $models.Keys){
    $path=Join-Path $destination $name
    if(Test-Path -LiteralPath $path){
        Assert-FileDigest $path $models[$name]
    }else{
        $name
    }
})
if($Archive){
    $Archive=(Resolve-Path -LiteralPath $Archive).Path
    Assert-FileDigest $Archive $zipHash
}
if(!$missing.Count){
    Write-Output 'All pinned models, notices and ONNX Runtime are already verified.'
    return
}

$work=Join-Path ([IO.Path]::GetTempPath()) ('MatchFrame-models-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $work
try {
    if(!$Archive){
        $Archive=Join-Path $work 'MatchFrame.zip'
        Write-Output 'Downloading the MatchFrame 0.3.0 portable ZIP from GitHub Releases...'
        Invoke-WebRequest -Uri $url -OutFile $Archive
        Assert-FileDigest $Archive $zipHash
    }
    # Extract only the pinned runtime files into a fresh temporary directory.
    $zip=[IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        foreach($name in $missing){
            $matchesInZip=@($zip.Entries | Where-Object { $_.FullName -ceq "MatchFrame/models/$name" })
            if($matchesInZip.Count -ne 1){throw "Missing or duplicate ZIP entry for $name"}
            $stage=Join-Path $work $name
            [IO.Compression.ZipFileExtensions]::ExtractToFile($matchesInZip[0],$stage)
            Assert-FileDigest $stage $models[$name]
        }
    }finally{
        $zip.Dispose()
    }
    $null=New-Item -ItemType Directory -Path $destination -Force
    foreach($name in $missing){
        $out=Join-Path $destination $name
        [IO.File]::Copy((Join-Path $work $name),$out,$false)
        Assert-FileDigest $out $models[$name]
        Write-Output "Verified $name"
    }
}finally{
    # Only direct temporary files created here can exist in this generated folder.
    foreach($name in (@('MatchFrame.zip')+$missing)){
        $scratch=Join-Path $work $name
        if(Test-Path -LiteralPath $scratch -PathType Leaf){ Remove-Item -LiteralPath $scratch }
    }
    [IO.Directory]::Delete($work)
}
