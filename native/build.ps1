#requires -Version 7.0
param([switch]$Offline,[switch]$Release,[switch]$Rollback,[switch]$Package)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
function Test-Bundle([string]$Dir){
  $exe=Join-Path $Dir 'v2rayn-rs.exe'
  foreach($mode in '--check-cores','--smoke'){
    & $exe $mode
    if($LASTEXITCODE){throw "Core checks failed ($mode)"}
  }
}
function Install-Bundle([string]$Source){
  $old="history/$(Get-Date -Format yyyyMMdd-HHmmss)-$([guid]::NewGuid().ToString('N').Substring(0,6))"
  if(Test-Path dist){
    New-Item -ItemType Directory -Force history | Out-Null
    [IO.Directory]::Move("$PSScriptRoot/dist","$PSScriptRoot/$old")
  }
  try{[IO.Directory]::Move("$PSScriptRoot/$Source","$PSScriptRoot/dist")}
  catch{
    if(Test-Path $old){[IO.Directory]::Move("$PSScriptRoot/$old","$PSScriptRoot/dist")}
    throw
  }
  if(Test-Path $old){Write-Host "Previous bundle retained at $old"}
}
if($Rollback){
  $previous=Get-ChildItem history -Directory | Where-Object Name -Match '^\d{8}-\d{6}-[a-f0-9]{6}$' | Sort-Object Name -Descending | Select-Object -First 1
  if(!$previous){throw 'No previous bundle'}
  Test-Bundle "history/$($previous.Name)"
  Install-Bundle "history/$($previous.Name)"
  return
}
if(!$Offline){ & ./compatibility.ps1 -FetchCores }
$opts=@('--locked')
$mode='debug'
if($Release){$opts+='--release';$mode='release'}
cargo test @opts
if($LASTEXITCODE){throw 'Tests failed'}
cargo build @opts
if($LASTEXITCODE){throw 'Build failed'}
$meta=cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
$stage=".stage-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory $stage | Out-Null
Copy-Item "$($meta.target_directory)/$mode/v2rayn-rs.exe" $stage
Copy-Item README.md,../LICENSE,compatibility.json,network.example.json $stage
Copy-Item vendor/gpui/LICENSE-APACHE $stage/LICENSE-GPUI-APACHE
New-Item -ItemType Directory "$stage/scripts" | Out-Null
Copy-Item scripts/README.md,scripts/network-proxy.ps1,scripts/subscription.ps1 "$stage/scripts/"
foreach($item in (Get-Content compatibility.json -Raw | ConvertFrom-Json)){
 if(!$item.exe){continue}
 $dir="cores/$($item.tag)"
 if((Get-FileHash "$dir/core.zip").Hash -ne $item.sha256){throw 'Archive mismatch'}
 New-Item -ItemType Directory -Force "$stage/$dir" | Out-Null
 $archive=[IO.Compression.ZipFile]::OpenRead("$PSScriptRoot/$dir/core.zip")
 try{
  $license=@($archive.Entries | Where-Object Name -eq 'LICENSE')
  if($license.Count -eq 1){[IO.Compression.ZipFileExtensions]::ExtractToFile($license[0],"$PSScriptRoot/$stage/$dir/LICENSE")}
  $entries=@($archive.Entries | Where-Object Name -eq $item.exe)
  if($entries.Count -ne 1){throw 'Unexpected archive'}
  [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0],"$PSScriptRoot/$stage/$dir/$($item.exe)")
  if($item.exe -eq 'xray.exe'){
   foreach($dat in 'geoip.dat','geosite.dat','wintun.dll','LICENSE-Wintun'){
    $db=@($archive.Entries|Where-Object Name -eq $dat)
    if($db.Count -ne 1){throw "Unexpected archive contents for $dat"}
    [IO.Compression.ZipFileExtensions]::ExtractToFile($db[0],"$PSScriptRoot/$stage/$dir/$dat")
   }
  }
  if($item.exe -eq 'sing-box.exe'){
   $dll=@($archive.Entries | Where-Object Name -eq 'libcronet.dll')
   if($dll.Count -ne 1){throw 'Missing or ambiguous Cronet library'}
   [IO.Compression.ZipFileExtensions]::ExtractToFile($dll[0],"$PSScriptRoot/$stage/$dir/libcronet.dll")
  }
 }finally{$archive.Dispose()}
}
Test-Bundle $stage
Install-Bundle $stage
if($Package){
  $out="packages/v2rayn-rs-$($meta.packages[0].version)-windows-x64-$mode.zip"
  New-Item -ItemType Directory -Force packages | Out-Null
  Compress-Archive -Path dist/* -DestinationPath $out -Force
  "$((Get-FileHash $out).Hash)  $(Split-Path $out -Leaf)" | Set-Content "$out.sha256"
}
