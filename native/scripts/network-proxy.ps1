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
.EXAMPLE
./scripts/network-proxy.ps1 -Action SyncLocal -Port 17808 -CorePid 1234
# Opt in only after Enable. Mirror exact local user HTTP proxy variables for new processes.
#>
#requires -Version 7.0
[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateSet('Status','Enable','Clear','Restore','Test','Pac','SyncLocal')][string]$Action='Status',
    [ValidateRange(1,65535)][int]$Port=17809,
    [ValidateRange(0,65535)][int]$PacPort=0,
    [string]$Token='',
    [ValidateRange(0,2147483647)][int]$CorePid=0,
    [ValidateSet('Default','Socks','Split','Http')][string]$Protocol='Default',
    [ValidateRange(0,65535)][int]$SocksPort=0,
    [switch]$BypassLocal,
    [switch]$ReadExceptions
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
function New-ProxyState($Before,[int]$Listener,[string]$Mode='Default',[int]$Socks=0,[bool]$Local=$false,[string]$Exceptions=''){
    if($Before.AutoConfigURL){throw 'PAC configured. Refusing to override it.'}
    if($Mode -in 'Socks','Split' -and ($Socks -lt 1 -or $Socks -gt 65535)){throw 'Invalid SOCKS listener'}
    $server=switch($Mode){
        'Default' {"127.0.0.1:$Listener"}
        'Socks' {"socks=127.0.0.1:$Socks"}
        'Split' {"http=127.0.0.1:$Listener;https=127.0.0.1:$Listener;ftp=127.0.0.1:$Listener;socks=127.0.0.1:$Socks"}
        'Http' {"http=http://127.0.0.1:$Listener;https=http://127.0.0.1:$Listener"}
        default {throw 'Unsupported proxy mode'}
    }
    $override=$Before.ProxyOverride
    if($Exceptions){
        if($Exceptions.Length -gt 2048 -or $Exceptions -match '[^a-zA-Z0-9.*_:\[\];-]'){throw 'Invalid exceptions'}
        $override=$Exceptions
    }
    if($Local -and ($override -split ';') -notcontains '<local>'){
        $override=if($override){"<local>;$override"}else{'<local>'}
    }
    return [ordered]@{ProxyEnable=1;ProxyServer=$server;ProxyOverride=$override;AutoConfigURL=$Before.AutoConfigURL}
}
function New-ClearState($Before){
    return [ordered]@{ProxyEnable=0;ProxyServer=$Before.ProxyServer;ProxyOverride=$Before.ProxyOverride;AutoConfigURL=$null}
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
    if($From.ProxyOverride -cne $To.ProxyOverride -or ($null -eq $From.ProxyOverride) -ne ($null -eq $To.ProxyOverride)){
        $order=if($To.ProxyEnable -eq 1){@('ProxyOverride')+$order}else{$order+@('ProxyOverride')}
    }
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
    if($Action -eq 'Test'){return}
    foreach($option in 39,37){
        if(![NativeProxyNotify]::InternetSetOptionW([IntPtr]::Zero,$option,[IntPtr]::Zero,0)){
            throw "WinINet refresh failed. Inspect backup at $backup"
        }
    }
}
function Get-LocalChanges($Saved,$Variables){
    if($Saved.before.ProxyEnable -ne 1 -or $Saved.applied.ProxyEnable -ne 1){throw 'Expected two active proxies'}
    foreach($server in $Saved.before.ProxyServer,$Saved.applied.ProxyServer){
        if($server -cnotmatch '^127\.0\.0\.1:([1-9][0-9]{0,4})$' -or [int]$Matches[1] -gt 65535){throw 'Expected loopback proxy'}
    }
    $old="http://$($Saved.before.ProxyServer)"
    $new="http://$($Saved.applied.ProxyServer)"
    if($old -ceq $new){throw 'No port change'}
    foreach($name in 'HTTP_PROXY','HTTPS_PROXY','ALL_PROXY'){
        if($Variables[$name] -ceq $old){
            [pscustomobject]@{Name=$name;Before=$old;Applied=$new}
        }
    }
}
if($Action -eq 'Test'){
    $localTest=@{before=@{ProxyEnable=1;ProxyServer='127.0.0.1:10808'};applied=@{ProxyEnable=1;ProxyServer='127.0.0.1:17808'}}
    $changes=@(Get-LocalChanges $localTest @{HTTP_PROXY='http://127.0.0.1:10808';ALL_PROXY='socks5://127.0.0.1:10808';HTTPS_PROXY='http://other.invalid'})
    if($changes.Count -ne 1 -or $changes[0].Name -cne 'HTTP_PROXY' -or $changes[0].Applied -cne 'http://127.0.0.1:17808'){throw 'Local proxy matching failed'}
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
    $mock=[pscustomobject]@{Values=([ordered]@{}+$before)}
    $mock|Add-Member ScriptMethod GetValueNames { @($this.Values.Keys|Where-Object{$null -ne $this.Values[$_]}) }
    $mock|Add-Member ScriptMethod GetValueKind {param($name) if($name -eq 'ProxyEnable'){'DWord'}else{'String'}}
    $mock|Add-Member ScriptMethod GetValue {param($name) $this.Values[$name]}
    $mock|Add-Member ScriptMethod SetValue {param($name,$value,$kind) $this.Values[$name]=$value}
    $mock|Add-Member ScriptMethod DeleteValue {param($name,$ignore) $this.Values[$name]=$null}
    $clear=New-ClearState $before
    Set-State $mock $before $clear
    Assert-State (Read-Settings $mock) $clear
    Set-State $mock $clear $before
    foreach($mode in 'Socks','Split','Http','Default'){
        $next=New-ProxyState $before 17809 $mode 17808 $true 'localhost;*.example.test'
        if($next.ProxyOverride -ne '<local>;localhost;*.example.test'){throw 'Invalid bypass list'}
        if($mode -in 'Socks','Split' -and $next.ProxyServer -notlike '*socks=127.0.0.1:17808'){throw 'Invalid SOCKS mode'}
        Set-State $mock $before $next
        Set-State $mock $next $before
        Assert-State (Read-Settings $mock) $before
    }
    $failed=$false
    try{$null=New-ProxyState $before 17809 'Split' 0}catch{$failed=$true}
    if(!$failed){throw 'Missing listener not rejected'}
    Write-Output 'Mock proxy snapshot, split modes, overrides, restore and conflict checks passed'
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
    if($Action -eq 'SyncLocal'){
        $saved=Get-Content -LiteralPath $backup -Raw | ConvertFrom-Json -AsHashtable
        Assert-State $current $saved.applied
        if(!$CorePid -or $current.ProxyServer -cne "127.0.0.1:$Port" -or $saved.Contains('localVariables')){throw 'Unexpected handoff state'}
        $owner=Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $Port
        if($owner.OwningProcess -ne $CorePid -or (Get-Process -Id $CorePid).ProcessName -notin 'xray','sing-box'){throw 'Core mismatch'}
        $changes=@(Get-LocalChanges $saved ([Environment]::GetEnvironmentVariables('User')))
        if(!$changes.Count){return}
        $saved.localVariables=@($changes.Name)
        $stage="$backup.$([guid]::NewGuid().ToString('N')).tmp"
        [IO.File]::WriteAllText($stage,($saved | ConvertTo-Json -Depth 4))
        [IO.File]::Move($stage,$backup,$true)
        foreach($change in $changes){
            if([Environment]::GetEnvironmentVariable($change.Name,'User') -ceq $change.Before){
                [Environment]::SetEnvironmentVariable($change.Name,$change.Applied,'User')
            }
        }
        return
    }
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
    if($Action -in 'Enable','Pac','Clear'){
        if(Test-Path $backup){throw "Backup already exists. Restore first. $backup"}
        if($Action -eq 'Clear'){ $wanted=New-ClearState $current }else{
        $exceptions=if($ReadExceptions){$env:V2RAYN_RS_EXCEPTIONS}else{''}
        $wanted=New-ProxyState $current $Port $Protocol $SocksPort $BypassLocal.IsPresent $exceptions
        if($Action -eq 'Pac'){
            $wanted=New-PacState $current $PacPort $Token
            $pacListener=@(Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $PacPort)
            if($pacListener.Count -ne 1 -or $pacListener[0].OwningProcess -ne (Get-CimInstance Win32_Process -Filter "ProcessId=$PID").ParentProcessId){throw 'Expected parent PAC listener'}
        }
        $listener=@(Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $Port)
        if($listener.Count -ne 1 -or (Get-Process -Id $listener[0].OwningProcess).ProcessName -notin 'xray','sing-box'){
            throw 'Expected one loopback listener belonging to Xray or sing-box'
        }
        if($CorePid -and $listener[0].OwningProcess -ne $CorePid){throw 'Another core owns this port'}
        if($Action -eq 'Enable' -and $Protocol -in 'Socks','Split'){
            $socks=@(Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $SocksPort)
            if($socks.Count -ne 1 -or $socks[0].OwningProcess -ne $listener[0].OwningProcess){throw 'Expected SOCKS and HTTP listeners on same core'}
        }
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
        if($saved.localVariables){
            $vars=@{}
            foreach($name in $saved.localVariables){$vars[$name]="http://$($saved.before.ProxyServer)"}
            foreach($change in (Get-LocalChanges $saved $vars)){
                if([Environment]::GetEnvironmentVariable($change.Name,'User') -ceq $change.Applied){
                    [Environment]::SetEnvironmentVariable($change.Name,$change.Before,'User')
                }
            }
        }
        Set-State $key $saved.applied $saved.before
        Remove-Item -LiteralPath $backup
    }
}finally{$key.Dispose()}
