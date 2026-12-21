<#
.SYNOPSIS
Opt-in Windows user proxy for the HTTP listener. Default action reads status only.
.DESCRIPTION
Use PowerShell 7. Start the core with {"http_port":17809}, then Enable.
Restore before stopping the core. If a setting changes outside this script,
Restore refuses to overwrite it. Review the saved values manually in that case.
The per-user backup can contain private addresses. Do not share it.
PAC requires an explicit local script endpoint. No WinHTTP, VPN or machine-wide settings are changed. Other apps may
ignore these settings. Use -Action Test to exercise mock data without registry access.
.EXAMPLE
./scripts/network-proxy.ps1 -Action Enable -Port 17809
.EXAMPLE
./scripts/network-proxy.ps1 -Action Restore
#>
#requires -Version 7.0
[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateSet('Status','Enable','Restore','Test','Pac')][string]$Action='Status',
    [ValidateRange(1,65535)][int]$Port=17809,
    [ValidateRange(0,65535)][int]$PacPort=0,
    [string]$Token=''
)
$ErrorActionPreference='Stop'
$path='Software\Microsoft\Windows\CurrentVersion\Internet Settings'
$names=@('ProxyEnable','ProxyServer','ProxyOverride','AutoConfigURL')
function Read-Settings($Key){
    $state=[ordered]@{}
    foreach($name in $names){
        $state[$name]=$null
        if($Key.GetValueNames() -contains $name){
            $kind=$Key.GetValueKind($name).ToString()
            if(($name -eq 'ProxyEnable' -and $kind -ne 'DWord') -or ($name -ne 'ProxyEnable' -and $kind -ne 'String')){
                throw "Unsupported registry type for $name"
            }
            $state[$name]=$Key.GetValue($name)
        }
    }
    return $state
}
function New-ProxyState($Before,[int]$Listener){
    if($Before.AutoConfigURL){throw 'PAC configured. Refusing to override it.'}
    return [ordered]@{ProxyEnable=1;ProxyServer="127.0.0.1:$Listener";ProxyOverride=$Before.ProxyOverride;AutoConfigURL=$Before.AutoConfigURL}
}
function New-PacState($Before,[int]$Listener,[string]$Secret){
    if($Before.AutoConfigURL -or $Listener -lt 1 -or $Secret -cnotmatch '^[a-f0-9]{32}$'){throw 'Invalid PAC or existing configuration'}
    return [ordered]@{ProxyEnable=0;ProxyServer=$Before.ProxyServer;ProxyOverride=$Before.ProxyOverride;AutoConfigURL="http://127.0.0.1:$Listener/$Secret.pac"}
}
function Assert-State($Actual,$Expected){
    foreach($name in $names){
        if(!$Actual.Contains($name) -or !$Expected.Contains($name) -or
            ($Actual[$name] | ConvertTo-Json -Compress) -cne ($Expected[$name] | ConvertTo-Json -Compress)){
            throw "State changed ($name). Refusing to overwrite external changes. Review $backup"
        }
    }
}
function Set-State($Key,$From,$To){
    $order=if($To.ProxyEnable -eq 1){'ProxyServer','ProxyEnable'}else{'ProxyEnable','ProxyServer'}
    if($From.AutoConfigURL -cne $To.AutoConfigURL){$order=@('AutoConfigURL')+$order}
    $expected=([ordered]@{} + $From)
    foreach($name in $order){
        Assert-State (Read-Settings $Key) $expected
        if($null -eq $To[$name]){$Key.DeleteValue($name,$false)}
        elseif($name -eq 'ProxyEnable'){$Key.SetValue($name,[int]$To[$name],[Microsoft.Win32.RegistryValueKind]::DWord)}
        else{$Key.SetValue($name,[string]$To[$name],[Microsoft.Win32.RegistryValueKind]::String)}
        $expected[$name]=$To[$name]
    }
    Assert-State (Read-Settings $Key) $To
    foreach($option in 39,37){
        if(![NativeProxyNotify]::InternetSetOptionW([IntPtr]::Zero,$option,[IntPtr]::Zero,0)){
            throw "WinINet refresh failed. Inspect backup at $backup"
        }
    }
}
if($Action -eq 'Test'){
    $before=[ordered]@{ProxyEnable=$null;ProxyServer='old';ProxyOverride='local';AutoConfigURL=$null}
    $pac=New-PacState $before 23456 ('a'*32)
    if($pac.ProxyEnable -ne 0 -or $pac.ProxyServer -ne 'old' -or $pac.AutoConfigURL -ne ('http://127.0.0.1:23456/'+('a'*32)+'.pac')){throw 'Invalid PAC snapshot'}
    $wanted=New-ProxyState $before 17809
    Assert-State $wanted ($wanted|ConvertTo-Json|ConvertFrom-Json -AsHashtable)
    if($wanted.ProxyServer -ne '127.0.0.1:17809' -or $before.ProxyServer -ne 'old'){throw 'Invalid snapshot'}
    foreach($name in $names){
        $modified=([ordered]@{} + $wanted)
        $modified[$name]='changed'
        $blocked=$false
        try{Assert-State $modified $wanted}catch{$blocked=$true}
        if(!$blocked){throw "Guard failed for $name"}
    }
    Write-Output 'Mock proxy snapshot and conflict checks passed'
    return
}
if(!$IsWindows){throw 'Windows required'}
$folder=Join-Path $env:LOCALAPPDATA 'v2rayN-rs'
$backup=Join-Path $folder 'wininet-backup.json'
if($Action -ne 'Status' -and !$PSCmdlet.ShouldProcess('Current user WinINet proxy',$Action)){return}
$key=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($path,($Action -ne 'Status'))
if(!$key){throw 'Internet Settings key missing'}
try{
    $current=Read-Settings $key
    if($Action -eq 'Status'){
        [pscustomobject]@{ProxyEnabled=($current.ProxyEnable -eq 1);BackupExists=(Test-Path $backup);BackupPath=$backup}
        return
    }
    if(!('NativeProxyNotify' -as [type])){
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class NativeProxyNotify {
 [DllImport("wininet.dll", ExactSpelling=true, SetLastError=true)]
 public static extern bool InternetSetOptionW(IntPtr h, uint option, IntPtr buffer, uint len);
}
"@
    }
    if($Action -in 'Enable','Pac'){
        if(Test-Path $backup){throw "Backup already exists. Restore first. $backup"}
        $wanted=New-ProxyState $current $Port
        if($Action -eq 'Pac'){
            $wanted=New-PacState $current $PacPort $Token
            $pacListener=@(Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $PacPort)
            if($pacListener.Count -ne 1 -or $pacListener[0].OwningProcess -ne (Get-CimInstance Win32_Process -Filter "ProcessId=$PID").ParentProcessId){throw 'Expected parent PAC listener'}
        }
        $listener=@(Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $Port)
        if($listener.Count -ne 1 -or (Get-Process -Id $listener[0].OwningProcess).ProcessName -notin 'xray','sing-box'){
            throw 'Expected one loopback listener belonging to Xray or sing-box'
        }
        [IO.Directory]::CreateDirectory($folder) | Out-Null
        $payload=@{before=$current;applied=$wanted} | ConvertTo-Json -Depth 4
        $stream=[IO.File]::Open($backup,'CreateNew','Write','None')
        try{$bytes=[Text.Encoding]::UTF8.GetBytes($payload);$stream.Write($bytes,0,$bytes.Length);$stream.Flush($true)}
        finally{$stream.Dispose()}
        Set-State $key $current $wanted
    }else{
        $saved=Get-Content -LiteralPath $backup -Raw | ConvertFrom-Json -AsHashtable
        Assert-State $current $saved.applied
        Assert-State $saved.before $saved.before
        Set-State $key $saved.applied $saved.before
        Remove-Item -LiteralPath $backup
    }
}finally{$key.Dispose()}
