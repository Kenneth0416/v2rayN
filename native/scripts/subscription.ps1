#requires -Version 7.2
# Run -Action Test for local-only verification. URLs are entered at a masked prompt.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Update','Rollback','Test')][string]$Action,
    [ValidatePattern('^[a-zA-Z0-9_-]{1,48}$')][string]$Name='default'
)
$ErrorActionPreference='Stop'
$limit=8MB
$exe=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../dist/v2rayn-rs.exe'))
if(!(Test-Path $exe)){$exe=Join-Path $PSScriptRoot "../v2rayn-rs.exe"}
function Write-EncryptedSubscription([byte[]]$Data,[string]$Temp){
    if(!$Data.Length -or $Data.Length -gt $limit){throw 'Invalid size'}
    $psi=[Diagnostics.ProcessStartInfo]::new($exe)
    $psi.ArgumentList.Add("--save-links");$psi.ArgumentList.Add($Temp)
    $psi.UseShellExecute=$false
    $psi.CreateNoWindow=$true
    $psi.RedirectStandardInput=$true
    $psi.RedirectStandardError=$true
    $psi.RedirectStandardOutput=$true
    $p=[Diagnostics.Process]::Start($psi)
    try{
        $p.StandardInput.BaseStream.Write($Data,0,$Data.Length)
        $p.StandardInput.Close()
        if(!$p.WaitForExit(20000) -or $p.ExitCode -ne 0){throw 'Validation failed'}
        if($p.StandardOutput.ReadToEnd().Trim() -notmatch '^[1-9][0-9]* supported profiles$'){throw 'Unexpected validator'}
    }finally{$p.Dispose()}
}
function Read-Limited([IO.Stream]$Stream,[Threading.CancellationToken]$Token){
    $output=[IO.MemoryStream]::new()
    try{
        $buf=[byte[]]::new(65536)
        while(($n=$Stream.ReadAsync($buf,0,$buf.Length,$Token).GetAwaiter().GetResult()) -gt 0){
            if($output.Length+$n -gt $limit){throw 'Too large'}
            $output.Write($buf,0,$n)
        }
        return ,$output.ToArray()
    }finally{$output.Dispose()}
}
function Get-Subscription{
    $secret=Read-Host 'HTTPS subscription URL' -AsSecureString
    $handler=[Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect=$false
    $handler.UseCookies=$false
    $http=[Net.Http.HttpClient]::new($handler)
    $timeout=[Threading.CancellationTokenSource]::new(30000)
    $response=$null
    try{
        $uri=[uri]([Net.NetworkCredential]::new('',$secret).Password)
        if(!$uri.IsAbsoluteUri -or $uri.Scheme -ne 'https' -or !$uri.Host -or $uri.UserInfo -or $uri.Fragment){throw 'Invalid subscription URL'}
        $response=$http.GetAsync($uri,[Net.Http.HttpCompletionOption]::ResponseHeadersRead,$timeout.Token).GetAwaiter().GetResult()
        if([int]$response.StatusCode -ne 200 -or $response.Content.Headers.ContentLength -gt $limit){throw 'Subscription rejected'}
        $stream=$response.Content.ReadAsStream()
        try{return ,(Read-Limited $stream $timeout.Token)}finally{$stream.Dispose()}
    }finally{
        if($response){$response.Dispose()}
        $timeout.Dispose()
        $http.Dispose()
        $secret.Dispose()
    }
}
function Save-Subscription([string]$File,[byte[]]$Data){

    $temp=$File+'.'+[Guid]::NewGuid().ToString('N')+'.tmp'
    try{
        Write-EncryptedSubscription $Data $temp
        if([IO.File]::Exists($File)){
            [IO.File]::Replace($temp,$File,"$File.previous")
        }else{[IO.File]::Move($temp,$File)}
    }finally{[IO.File]::Delete($temp)}
}
function Restore-Subscription([string]$File){
    $backup="$File.previous"
    if(![IO.File]::Exists($File) -or [IO.FileInfo]::new($backup).Length -gt 32MB){throw 'No valid backup'}
    & $exe --inspect-vault $backup | Out-Null
    if($LASTEXITCODE){throw 'Invalid backup'}
    $copy="$File.$([guid]::NewGuid()).tmp"
    [IO.File]::Copy($backup,$copy)
    try{[IO.File]::Replace($copy,$File,$backup)}finally{[IO.File]::Delete($copy)}
}
function Test-Subscription{
    $dir=Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($dir) | Out-Null
    $file=Join-Path $dir 'synthetic.txt'
    try{
        $link='trojan://test@example.invalid:443?security=tls'
        $first=[Text.Encoding]::UTF8.GetBytes($link)
        $second=[Text.Encoding]::UTF8.GetBytes([Convert]::ToBase64String($first))
        Save-Subscription $file $first
        $firstHash=(Get-FileHash $file).Hash
        if([IO.File]::ReadAllText($file).Contains('trojan://')){throw 'Plaintext subscription'}
        Save-Subscription $file $second
        $secondHash=(Get-FileHash $file).Hash
        $rejected=$false
        try{Save-Subscription $file ([Text.Encoding]::UTF8.GetBytes('malformed'))}catch{$rejected=$true}
        if(!$rejected -or (Get-FileHash $file).Hash -ne $secondHash){throw 'Invalid update replaced data'}
        Restore-Subscription $file
        if((Get-FileHash $file).Hash -ne $firstHash){throw 'Rollback failed'}
        $rejected=$false
        $big=[IO.MemoryStream]::new([byte[]]::new($limit+1))
        try{Read-Limited $big ([Threading.CancellationToken]::None) | Out-Null}catch{$rejected=$true}finally{$big.Dispose()}
        if(!$rejected){throw 'Size check failed'}
        Write-Output 'Offline subscription checks passed'
    }finally{
        [IO.File]::Delete($file)
        [IO.File]::Delete("$file.previous")
        [IO.Directory]::Delete($dir)
    }
}
if($Action -eq 'Test'){Test-Subscription;return}
$dir=Join-Path $env:LOCALAPPDATA 'v2rayN-rs/subscriptions'
[IO.Directory]::CreateDirectory($dir) | Out-Null
$file=Join-Path $dir "feed-$Name.v2vault"
$lock=[IO.File]::Open("$file.lock",'OpenOrCreate','Write','None')
try{
    if($Action -eq 'Update'){Save-Subscription $file (Get-Subscription)}
    else{Restore-Subscription $file}
    Write-Output "Validated subscription saved to $file"
}catch{
    throw 'Subscription operation failed. Check HTTPS URL, supported profiles, backup and validator. Details suppressed to protect credentials.'
}finally{$lock.Dispose()}
