param([switch]$Offline,[switch]$Release)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if(!$Offline){ & ./compatibility.ps1 -FetchCores }
$opts=@('--locked')
$mode='debug'
if($Release){$opts+='--release';$mode='release'}
cargo test @opts
if($LASTEXITCODE){throw 'Tests failed'}
cargo build @opts
if($LASTEXITCODE){throw 'Build failed'}
$target=(cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).target_directory
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item "$target/$mode/v2rayn-rs.exe" dist/ -Force
foreach($item in (Get-Content compatibility.json -Raw | ConvertFrom-Json)){
 if(!$item.exe){continue}
 $dir="cores/$($item.tag)"
 if((Get-FileHash "$dir/core.zip").Hash -ne $item.sha256){throw 'Archive mismatch'}
 New-Item -ItemType Directory -Force "dist/$dir" | Out-Null
 Expand-Archive "$dir/core.zip" "$dir/package" -Force
 $binary=Get-ChildItem "$dir/package" -Recurse -File -Filter $item.exe
 if(@($binary).Count -ne 1){throw 'Unexpected archive'}
 Copy-Item $binary.FullName "dist/$dir/" -Force
}
& ./dist/v2rayn-rs.exe --check-cores
if($LASTEXITCODE){throw 'Config checks failed'}
& ./dist/v2rayn-rs.exe --smoke
if($LASTEXITCODE){throw 'Loopback checks failed'}
