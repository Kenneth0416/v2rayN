#requires -Version 7.2
[CmdletBinding()]
param([switch]$Check)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$up=Join-Path $root '../v2rayN'
$views="$up/v2rayN.Windows/Views"
$rows=[Collections.Generic.List[object]]::new()
$labels=@{}
foreach($lang in 'ResUI','ResUI.zh-Hant'){
    $xml=[xml](Get-Content "$up/ServiceLib/Resx/$lang.resx" -Raw)
    foreach($item in $xml.root.data){ $labels[$item.name]=[string]$item.value }
}
$rust=@{}
Get-ChildItem "$root/src" -File -Recurse -Filter '*.rs' | ForEach-Object {
    $rust[[IO.Path]::GetRelativePath($root,$_.FullName).Replace('\','/')]=Get-Content $_ -Raw
}
# Labels in this map are deliberately reviewed by hand. Unknown upstream names stay pending.
$map=@{}
function Mark([string]$view,[string]$names,[string]$source,[string]$needle,[string]$note,[bool]$complete=$false){
    $file="src/desktop/$source.rs"
    if(!$rust[$file].Contains($needle)){throw "Review mapping $file / $needle"}
    foreach($name in $names.Split(' ',[StringSplitOptions]::RemoveEmptyEntries)){
        $map["$view/$name"]=@($(if($complete){'已接上'}else{'部分'}),"[$source]($file) · $note")
    }
}
Mark MainWindow 'menuAddServerViaClipboard' actions '"paste"' '貼上可解析的分享連結或訂閱內容'
Mark MainWindow 'menuAddServerViaScan menuAddServerViaImage' actions '"scan"' '螢幕或圖片 QR 匯入，限支援的連結'
Mark MainWindow 'menuAddVmessServer menuAddVlessServer menuAddShadowsocksServer menuAddTrojanServer menuAddHysteria2Server menuAddSocksServer menuAddHttpServer menuAddTuicServer menuAddAnytlsServer' editor 'fn direct' '依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計' $true
Mark MainWindow 'menuServers' view 'server-actions' '設定檔列出匯入、群組、自訂、12 個協定及工作區入口，協定依原版順序排列' $true
Mark MainWindow 'menuSetting' view 'nodes' '設定直接開啟參數頁，原版另有分層選單'
Mark MainWindow 'menuSubscription menuSubSetting menuSubUpdate menuSubUpdateViaProxy menuSubGroupUpdate menuSubGroupUpdateViaProxy' tools 'feed_start' '直接或經代理更新目前 HTTPS 來源，未實作完整群組管理'
Mark MainWindow 'menuRoutingSetting menuDNSSetting menuOptionSetting' tools 'load_policy' '載入 JSON 網路政策，未涵蓋全部欄位'
Mark MainWindow 'menuBackupAndRestore' view '"dav"' '說明 → 備份與還原，WebDAV 工作區不含完整原版設定'
Mark MainWindow 'menuReload' actions '"reload"' '重新啟動核心' $true
Mark MainWindow 'menuHelp' actions '"help"' '快捷鍵說明'
$map['MainWindow/menuCheckUpdate']=@('部分','[更新腳本](scripts/update-core.ps1) · 可檢查核心版本，未接入 GUI')
$map['CheckUpdateView/btnCheckOnly']=@('部分','[版本檢查](compatibility.ps1) · 命令列檢查')
$map['CheckUpdateView/btnCheckUpdate']=@('部分','[更新腳本](scripts/update-core.ps1) · 限兩個核心')
Mark AddServerWindow 'txtRemarks txtAddress txtPort txtId txtId3 txtSecurity4 txtId4 txtId5 txtId6 txtId7 txtId8 txtSecurity8 txtId11 txtRequestHostWs txtPathWs txtSNI cmbFingerprint cmbAlpn txtSNI2 cmbFingerprint2 txtPublicKey txtShortId cmbCongestionControl8 btnSave btnCancel' editor 'fn profile' '節點編輯器' $true
Mark AddServerWindow 'cmbSecurity cmbSecurity3 cmbFlow5 cmbNetwork cmbStreamSecurity' editor 'fn profile' '限定可通過設定驗證的選項'
Mark AddServerWindow 'cmbCoreType' actions '"engine"' '全域切換核心'
Mark ProfilesView 'menuSetDefaultServer menuCopyServer menuRemoveServer menuSelectAll menuMoveTop menuMoveUp menuMoveDown menuMoveBottom menuMoveTo' actions '"activate"' '節點操作，限目前清單' $true
Mark ProfilesView 'menuEditServer menuShareServer menuExportConfig menuExport2ClientConfigClipboard menuExport2ShareUrl menuExport2ShareUrlBase64 menuRemoveDuplicateServer' actions '"export"' '僅支援可轉換的節點'
Mark ProfilesView 'menuTcpingServer' batch 'connect_timeout' 'TCP 測試' $true
Mark ProfilesView 'menuMixedTestServer menuRealPingServer menuSpeedServer' diagnostic 'background' '背景核心測試，目標及排程不完全相同'
Mark ProfilesView 'txtServerFilter' actions 'self.query' '文字篩選' $true
Mark ProfilesView 'btnAddSub' actions 'group-add' '加號直接開啟新增訂閱草稿，取消不建立來源' $true
Mark QrcodeView 'imgQrcode' diagnostic 'fn code' '分享 QR 碼' $true
Mark StatusBarView 'txtInboundDisplay txtRunningServerDisplay txtRunningInfoDisplay' view 'self.status' '顯示部分執行狀態'
Mark StatusBarView 'menuExit' tray 'quit' '托盤結束' $true
Mark StatusBarView 'menuSystemProxySet menuSystemProxySet2 cmbSystemProxy' tools 'proxy_action' '狀態列與托盤提供四種代理模式，支援依選定節點啟動，待真機驗證'
Mark StatusBarView 'togEnableTun' tun_mode 'switch_tun' '狀態列切換、驗證及回復，尚未實測管理員模式與系統路由'
Mark StatusBarView 'cmbRoutings2' view 'quick-routes' '底部直接切換路由，部分自訂設定須先停止核心'
Mark OptionSettingWindow 'togAutoRoute togStrictRoute cmbIpv4Address cmbIpv6Address' tools 'load_policy' '核心設定有固定值，無獨立選項'
Mark OptionSettingWindow 'togSecondLocalPortEnabled' tools '"http"' '可切換 HTTP 入口'
Mark DNSSettingWindow 'cmbRemoteDNS' tools 'load_policy' '網路政策單一 DNS'
Mark RoutingRuleDetailsWindow 'txtDomain cmbOutboundTag' tools 'load_policy' '僅網域直連及封鎖清單'
Mark BackupAndRestoreView 'menuLocalBackup menuLocalRestore' actions '"save"' '僅加密節點清單'
Mark SubSettingWindow 'menuSubAdd menuSubAdd2' tools 'subscribe' '從剪貼簿新增 HTTPS 來源'
Mark SubEditWindow 'txtUrl txtAutoUpdateInterval' tools 'feed_start' 'HTTPS 來源與固定更新週期'
Mark SubscriptionWorkflowView 'chkUseProxy' tools '"via"' '可經代理更新，無工作流'
Mark MainWindow 'menuGlobalHotkeySetting' hotkeys 'RegisterHotKey' '五組自訂熱鍵，支援錄製及保存'
Mark ProfilesView 'menuSortServerResult' actions '"sort"' '按 TCP 延遲排序'
Mark SubSettingWindow 'menuSubDelete menuSubDelete2 menuSubEdit menuSubEdit2' tools '"forget"' '更換網址及移除訂閱來源'
Mark MainWindow 'gridMain gridMain1 gridMain2' view 'self.layout' '三種佈局切換'
foreach($extension in Get-ChildItem "$PSScriptRoot/parity-*.ps1" | Sort-Object Name){. $extension.FullName}
function AddRow($section,$file,$line,$id,$title,$state){
    if(!$state){$state=@('待做','—')}
    $rows.Add([pscustomobject]@{section=$section;file=$file;line=$line;id=$id;title=$title;status=$state[0];evidence=$state[1]})
}
function Attr($element,$name){
    ($element.Attributes() | Where-Object {$_.Name.LocalName -eq $name} | Select-Object -First 1).Value
}
foreach($file in Get-ChildItem "$views/*.xaml" | Sort-Object Name){
    $v=$file.BaseName
    $doc=[Xml.Linq.XDocument]::Load($file.FullName,[Xml.Linq.LoadOptions]::SetLineInfo)
    $cs=Get-Content "$($file.FullName).cs" -Raw
    $bind=@{}
    foreach($m in [regex]::Matches($cs,'vm\s*=>\s*vm\.([\w.]+),\s*v\s*=>\s*v\.(\w+)')){
        $bind[$m.Groups[2].Value]=$m.Groups[1].Value
    }
    foreach($tag in $doc.Descendants()){
        $kind=$tag.Name.LocalName
        $name=Attr $tag Name
        $line=([Xml.IXmlLineInfo]$tag).LineNumber
        $isMenu=$kind -eq 'MenuItem' -or $name -like 'menu*'
        if(!$isMenu -and $kind -notmatch 'Button$|Box$|Editor$|ListView$|DataGrid$|Slider|Password|Switch|TextArea' -and $name -notmatch '^(txt|cmb|tog|chk|clb|lst|btn|img|ray|sb|subscription|col)'){continue}
        if($kind -in 'GroupBox','PopupBox'){continue}
        $key=''
        $attr=($tag.Attributes() | ForEach-Object {$_.Value}) -join ' '
        if($attr -match 'ResUI\.(\w+)'){$key=$Matches[1]}
        if(!$name){$name=$key}
        if(!$name -and $attr -match 'Binding\s+([\w.]+)'){$name=$Matches[1]; if($name -eq "System"){continue}}
        if(!$name -and $v -eq "ProfilesView" -and $kind -eq "MenuItem"){$name="cmbMoveToGroup"};if(!$name){$name="$kind #$line"}
        $title=if($key -and $labels[$key]){$labels[$key]}elseif($bind[$name]){$bind[$name]}else{$kind}
        $gesture=Attr $tag InputGestureText
        if($gesture){$title+=" · $gesture"}
        AddRow $(if($isMenu){'選單'}else{'設定與操作'}) "v2rayN.Windows/Views/$($file.Name)" $line $name $title $map["$v/$name"]
    }
}

# Resolve actual C# key handlers independently of localized XAML hints.
$keys=@{}
foreach($m in [regex]::Matches($rust['src/desktop/actions.rs'],'\("([a-z0-9-]+)",\s*"([^"]+)",\s*"([a-z_]+)"\)')){
    $keys[$m.Groups[1].Value]=$m.Groups[2].Value
}
foreach($file in Get-ChildItem "$views/*.xaml.cs" | Sort-Object Name){
    $lines=Get-Content $file.FullName
    $ctrl=$false
    $method=''
    for($i=0;$i -lt $lines.Length;$i++){
        $s=$lines[$i].Trim()
        if($s.StartsWith('//')){continue}
        if($s -match '^(?:public|private|protected) .*? (\w+)\('){$method=$Matches[1];$ctrl=$false}
        if($s -like '*Keyboard.IsKeyDown(Key.LeftCtrl)*'){$ctrl=$true}
        if($s -eq 'else'){$ctrl=$false}
        if($s -match 'new MenuItem\('){
            AddRow '選單' "v2rayN.Windows/Views/$($file.Name)" ($i+1) 'menuWebsiteItem' '依核心清單動態產生的網站連結' $map['MainWindow/menuWebsiteItem']
        }
        if($s -notmatch '(?:case |e\.Key (?:==|is) )Key\.(\w+)'){continue}
        $name=$Matches[1]; if($name -eq "System"){continue}
        $key=if($name -eq 'Back'){'backspace'}else{$name.ToLowerInvariant()}
        if($ctrl){$key="ctrl-$key"}
        $title=$method
        for($j=$i+1;$j -lt [Math]::Min($i+9,$lines.Length);$j++){
            $next=$lines[$j].Trim()
            if($next -match "^else"){break}; if($next -match "^(\w+\.SelectAll\(\))"){ $title+=" · $($Matches[1])";break }; if($next -match '^(?:ViewModel\?\.|this\.)?(\w+)\(([^)]*)\)'){
                $title+=" · $($Matches[1])($($Matches[2]))"
                break
            }
        }
        $state=$null
        if($file.Name -in 'MainWindow.xaml.cs','ProfilesView.xaml.cs'){
            if($method -like '*Filter*'){
                $state=@('已接上','[actions](src/desktop/actions.rs) · 清空或按 Enter 刷新清單並保留輸入焦點')
            }elseif($keys.ContainsKey($key)){
                $level=if($key -in 'ctrl-v','ctrl-s','ctrl-c','ctrl-d','ctrl-f','ctrl-r','ctrl-t','ctrl-e'){'部分'}else{'已接上'}
                $state=@($level,"[actions](src/desktop/actions.rs) · $($keys[$key])")
            }
        }
        if($map["$($file.Name.Split('.')[0])/$key"]){$state=$map["$($file.Name.Split('.')[0])/$key"]}; AddRow '快捷鍵' "v2rayN.Windows/Views/$($file.Name)" ($i+1) "$key (Key.$name)" $title $state
    }
}
$ln=0
foreach($s in Get-Content "$up/ServiceLib/Enums/EGlobalHotkey.cs"){
    $ln++
    if($s -match '^\s*(\w+)\s*=\s*\d+'){
        $binding=$null
        if($Matches[1] -in 'ShowForm','SystemProxySet','SystemProxyClear','SystemProxyUnchanged','SystemProxyPac'){$binding=@('部分','[熱鍵](src/desktop/hotkeys.rs) · WPF 五種熱鍵匯入為草稿，確認儲存後重開會註冊。僅支援 Ctrl 或 Alt 搭配英數或功能鍵，不含 F12 與重複組合')}
        AddRow '全域熱鍵' 'ServiceLib/Enums/EGlobalHotkey.cs' $ln $Matches[1] 'EGlobalHotkey' $binding
    }
}
function Safe([string]$text){($text -replace '[\r\n]+',' ').Replace('|','&#124;')}
$out=[Collections.Generic.List[string]]::new()
$out.AddRange([string[]]@(
'# v2rayN Windows 功能對照',
'',
'比較此分支保留的 Windows WPF 原始碼和 native Rust 桌面版。每列對應原版的一個入口、控制項或按鍵處理位置。同一個操作在不同視窗可有不同狀態，列數不能換算為完成百分比。',
'',
'在 native 目錄執行 <code>pwsh -File scripts/parity.ps1</code> 重新生成，加入 <code>-Check</code> 只比對文件。腳本會檢查對照表中的 Rust 實作片段，新增的原版名稱預設為待做。原版行號以本分支內檔案為準。',
'',
'**已接上** 表示核心操作已有對應程式路徑。**部分** 表示只支援子集、使用不同入口或有行為差異。**待做** 表示未確認有相對應的完整入口。狀態來自原始碼審核，仍需互動測試驗證。',
'',
'涵蓋 Windows Views 的 MenuItem、menu 前綴控制項、具名設定與操作控制項、輸入元件、C# 鍵盤處理及全域熱鍵列舉。標題優先使用繁中資源，再使用 ViewModel 綁定或控制項類型。排除純排版、說明、非操作圖示，以及僅阻斷原生按鍵的 NotACommand 綁定。動態網站選單以建立位置列一次。未涵蓋 Avalonia、WebAPI 與未公開在視窗的內部選項。',
'',
'| 類別 | 已接上 | 部分 | 待做 | 合計 |',
'|---|---:|---:|---:|---:|'))
$sections='快捷鍵','全域熱鍵','選單','設定與操作'
foreach($section in $sections){
    $set=@($rows.Where({$_.section -eq $section}))
    $out.Add("| $section | $($set.Where({$_.status -eq '已接上'}).Count) | $($set.Where({$_.status -eq '部分'}).Count) | $($set.Where({$_.status -eq '待做'}).Count) | $($set.Count) |")
}
foreach($section in $sections){
    $out.Add("")
    $out.Add("## $section")
    foreach($group in $rows.Where({$_.section -eq $section}) | Group-Object file | Sort-Object Name){
        $file=$group.Name
        $out.Add("")
        $out.Add("### [$([IO.Path]::GetFileName($file))](../v2rayN/$file)")
        $out.Add("")
        $out.Add('| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |')
        $out.Add('|---|---|---|---|')
        foreach($r in $group.Group){
            $out.Add("| [$(Safe $r.id)](../v2rayN/$file#L$($r.line)) | $(Safe $r.title) | $($r.status) | $($r.evidence) |")
        }
    }
}
$dest=Join-Path $root PARITY.md
$text=($out -join "`n")+"`n"
if($Check){
    if(!(Test-Path $dest) -or ((Get-Content $dest -Raw).Replace("`r`n","`n") -cne $text)){throw 'PARITY.md 已過期，請執行 scripts/parity.ps1 並審核差異'}
}else{[IO.File]::WriteAllText($dest,$text)}
Write-Host "PARITY.md $($rows.Count) rows"
