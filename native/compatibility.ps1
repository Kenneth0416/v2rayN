param([switch]$FetchCores,[switch]$Audit)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$changed=$false
foreach($item in (Get-Content compatibility.json -Raw | ConvertFrom-Json)){
 $repo=$item.repo
 if($Audit){
  $latest=(Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").tag_name
  Write-Host "$repo pinned=$($item.tag) stable=$latest"
  if($latest -ne $item.tag){$changed=$true}
  if($item.head){
   $tip=(Invoke-RestMethod "https://api.github.com/repos/$repo/commits/master").sha
   if($tip -ne $item.head){$changed=$true; Write-Host "https://github.com/$repo/compare/$($item.head)...$tip"}
  }
 }
 if($FetchCores -and $item.exe){
  $dir="cores/$($item.tag)"
  New-Item -ItemType Directory -Force $dir | Out-Null
  Invoke-WebRequest "https://github.com/$repo/releases/download/$($item.tag)/$($item.asset)" -OutFile "$dir/core.zip"
  if((Get-FileHash "$dir/core.zip").Hash -ne $item.sha256){throw "Digest mismatch $repo"}
  Expand-Archive "$dir/core.zip" "$dir/package" -Force
  $binary=Get-ChildItem "$dir/package" -Recurse -File -Filter $item.exe
  if(@($binary).Count -ne 1){throw "Unexpected archive $repo"}
  Copy-Item $binary.FullName "$dir/$($item.exe)" -Force
  & "$dir/$($item.exe)" version | Select-Object -First 1
 }
}
if($changed){throw 'Compatibility review required'}
