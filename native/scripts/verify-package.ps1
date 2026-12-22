#requires -Version 7.2
# Verify the archive itself, never an installed client or personal profiles.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Archive)
$ErrorActionPreference='Stop'
$zip=(Resolve-Path -LiteralPath $Archive).Path
$sum=((Get-Content -LiteralPath "$zip.sha256" -Raw) -split '\s+')[0]
if($sum -ne (Get-FileHash -LiteralPath $zip).Hash){throw 'Package hash mismatch'}
$root=Join-Path ([IO.Path]::GetTempPath()) ("v2rayn-rs-test-"+[guid]::NewGuid().ToString('N'))
$warp=$env:V2RAYN_TEST_WARP
$cache=$env:LOCALAPPDATA
$cores=$env:V2RAYN_TEST_CORES
$tun=$env:V2RN_CHECK_XRAY_TUN
Push-Location "$PSScriptRoot/.."
try {
    Expand-Archive -LiteralPath $zip -DestinationPath $root
    $exe=Join-Path $root 'v2rayn-rs.exe'
    $env:V2RAYN_TEST_CORES=Join-Path $root 'cores'
    $env:V2RN_CHECK_XRAY_TUN='1'
    if(!(Test-Path -LiteralPath "$root/LICENSE-GPUI-APACHE")){throw 'Missing UI license'}
    foreach($option in '--check-cores','--smoke','--benchmark'){
        & $exe $option
        if($LASTEXITCODE){throw "Failed $option"}
    }
    $env:LOCALAPPDATA=Join-Path $root 'isolated'
    [IO.Directory]::CreateDirectory($env:LOCALAPPDATA)|Out-Null
    foreach($mode in 'default','warp'){
        $env:V2RAYN_TEST_WARP=if($mode -eq 'warp'){'1'}else{$null}
        $frames=@(& $exe --ui-smoke)
        if($LASTEXITCODE -or $frames -notcontains 'GPUI suite OK' -or @($frames -like 'GPUI frame OK*').Count -ne 22){throw "Frame check failed for $mode"}
        if($mode -eq 'warp' -and $frames -notcontains 'Windows WARP requested'){throw 'Software rendering was not requested'}
        Write-Host "$mode passed 22 frames"
    }
    # Run the packaged executable with the same synthetic input checks as CI.
    $events=@(& $exe --ui-smoke --clicks)
    if($LASTEXITCODE -or $events -notcontains 'GPUI click suite OK'){
        throw "Packaged GPUI click regression: $($events | Select-Object -Last 3)"
    }
    Write-Host 'Packaged GPUI click suite OK'
    $env:LOCALAPPDATA=$cache
    cargo test --locked -- --include-ignored --skip fetch_test_chain
    if($LASTEXITCODE){throw 'Core fixtures failed'}
    Write-Host "Verified SHA256 $sum"
}finally{
    $env:LOCALAPPDATA=$cache
    $env:V2RAYN_TEST_WARP=$warp
    $env:V2RAYN_TEST_CORES=$cores
    $env:V2RN_CHECK_XRAY_TUN=$tun
    Pop-Location
    $full=[IO.Path]::GetFullPath($root)
    if([IO.Path]::GetFileName($full) -match '^v2rayn-rs-test-[0-9a-f]{32}$' -and [IO.Path]::GetDirectoryName($full) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and (Test-Path -LiteralPath $full)){
        Remove-Item -LiteralPath $full -Recurse -Force
    }
}
