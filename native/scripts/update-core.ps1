#requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('xray','sing-box')][string]$Core,[switch]$Apply)
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot/.."
$original=[IO.File]::ReadAllBytes("$PWD/compatibility.json")
$locks=Get-Content compatibility.json -Raw | ConvertFrom-Json
$entry=@($locks | Where-Object exe -eq "$Core.exe")
if($entry.Count -ne 1){throw 'Manifest mismatch'}
$entry=$entry[0]
$repo=if($Core -eq 'xray'){'XTLS/Xray-core'}else{'SagerNet/sing-box'}
if($entry.repo -ne $repo){throw 'Unexpected repository'}
$release=Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
$tag=$release.tag_name
if($release.draft -or $release.prerelease -or $tag -notmatch '^v\d+\.\d+\.\d+$'){throw 'Unexpected tag'}
$name=if($Core -eq 'xray'){'Xray-windows-64.zip'}else{"sing-box-$($tag.Substring(1))-windows-amd64.zip"}
$asset=@($release.assets | Where-Object name -eq $name)
if($asset.Count -ne 1 -or $asset[0].digest -notmatch '^sha256:([a-f0-9]{64})$'){throw 'No unique SHA-256 digest'}
$hash=$Matches[1]
Write-Host "$repo $($entry.tag) -> $tag  $hash"
if($entry.tag -eq $tag){
 if($entry.sha256 -ne $hash){throw 'Published digest changed for pinned tag. Review manually.'}
 Write-Host 'Already pinned';return
}
if(!$Apply){Write-Host 'Preview only. Review release notes before using -Apply.';return}
if([version]$tag.Substring(1) -le [version]$entry.tag.Substring(1)){throw 'Refusing automatic downgrade'}
$entry.tag=$tag
$entry.asset=$name
$entry.sha256=$hash
$manifest="$PWD/compatibility.json"
try{
 $locks | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifest -Encoding utf8NoBOM
 & ./build.ps1 -Release
}catch{
 [IO.File]::WriteAllBytes($manifest,$original)
 throw
}
Write-Host 'Validated and activated locally. Review and commit compatibility.json separately.'
