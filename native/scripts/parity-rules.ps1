Mark MainWindow 'menuRoutingSetting' rules 'fn render' '設定選單直接進入路由規則與預設出口' $true
Mark RoutingRuleSettingWindow 'menuRuleAdd menuRuleAdd2 menuRuleRemove menuRuleSelectAll menuRuleExportSelected menuMoveTop menuMoveUp menuMoveDown menuMoveBottom lstRules' rules 'fn run' '依序編輯路由，支援多選與輸出 v2rayN JSON' $true
Mark RoutingRuleSettingWindow 'ctrl-a ctrl-c t u d b delete backspace' rules 'pub fn key' '規則清單快捷鍵' $true
Mark RoutingRuleSettingWindow 'menuImportRulesFromFile menuImportRulesFromClipboard' rules 'fn import' '支援 JSON 陣列的網域、IP、連接埠與網路條件，其他條件拒絕'
Mark RoutingRuleSettingWindow 'btnSave btnCancel cmbFinalOutboundTag' rules 'final_tag' '本次套用或重設草稿，支援 proxy / direct / block'
Mark RoutingRuleDetailsWindow 'txtRemarks togEnabled txtPort cmbNetwork btnSave btnCancel' rules 'fn commit' '編輯草稿並檢查條件' $true
Mark RoutingRuleDetailsWindow 'txtDomain txtIP' rules 'fn validate' '多行輸入 domain、full、keyword、IP 或 CIDR，區域條件須獨立成規則'
Mark RoutingRuleDetailsWindow 'cmbOutboundTag' rules 'outboundTag' '可編輯出口名稱、切換三個預設出口或選擇節點' $true
Mark DNSSettingWindow 'btnSave btnCancel cmbRemoteDNS cmbRemoteDNSStrategy' rules 'dns-options' '本次 DNS 及解析策略，提供 5 個原版遠端 IP 預置，未涵蓋 DoH 組合'
Mark DNSSettingWindow 'txtHosts' rules 'clearhosts' '多行編輯或貼上 Hosts 精確網域對應，無萬用字元'
Mark DNSSettingWindow 'togBlockBindingQuery togBlockAAAAQuery' rules 'block_binding' 'sing-box 核心查詢類型封鎖'
Mark RoutingSettingWindow 'menuRoutingAdvancedAdd2 menuRoutingAdvancedAdd menuRoutingAdvancedRemove menuRoutingAdvancedSelectAll lstRoutings ctrl-a delete backspace' rules 'sets-delete' '本機具名規則集，支援多選、載入、刪除與更新' $true
Mark RoutingSettingWindow 'menuRoutingAdvancedSetDefault enter' rules 'sets-use' '與底部選單共用驗證、重載及記住活動規則，完整自訂設定及相容橋接需先停止核心' $true
Mark RoutingSettingWindow 'menuRoutingAdvancedImportRules menuRoutingAdvancedImportRules2' rules 'sets-import' '本機匯入上游 V4 三組及基本範本，區域分類取決於本機檔案'
Mark RoutingRuleSettingWindow 'txtRemarks txtSort' rules 'bundle-sort' '本機規則集名稱及排序' $true
Mark RoutingRuleDetailsWindow 'chkAutoSort' rules 'autosort' '儲存時排序與去除重複網域和 IP' $true
Mark RoutingSettingWindow 'cmbdomainStrategy cmbdomainStrategy4Singbox' rules 'domain-mode' '可編輯本次策略，sing-box 主動解析須指定 DNS'
Mark RoutingRuleSettingWindow 'cmbdomainStrategy cmbdomainStrategy4Singbox' rules 'resolve-mode' '具名規則集保留雙核心策略，sing-box 主動解析須指定 DNS'
Mark RoutingRuleDetailsWindow 'clbProtocol' rules 'bittorrent' '協定多選，自動啟用路由嗅探' $true
Mark RoutingRuleDetailsWindow 'clbInboundTag' rules 'in-socks' '支援 SOCKS、HTTP、TUN 入站，未啟用時拒絕套用'
Mark RoutingRuleDetailsWindow 'txtProcess' rules '程序名稱' '多行輸入 Xray 與 sing-box 精確程序名稱，尚不支援程序路徑'
Mark DNSSettingWindow 'togEnableHappyEyeballs' rules 'happy_eyeballs' 'Xray 使用上游 250 ms、交錯 1、並行 4 的預設值' $true
Mark DNSSettingWindow 'txttunDNSCompatible' rules 'compat.write' 'Xray TUN 另存獨立相容 DNS，僅明確啟用時使用'
Mark DNSSettingWindow 'togUseSystemHosts togAddCommonHosts' rules 'system-hosts' '僅讀取系統 Hosts，上游常用 DNS 主機共 14 組。自訂優先' $true
Mark DNSSettingWindow 'togFakeIP cmbFakeIPRange togFakeIPv6 cmbFakeIPv6Range' rules 'fake-range6' 'sing-box TUN 限上游預設網段，使用上游排除清單'
Mark RoutingRuleSettingWindow 'txtUrl menuImportRulesFromUrl' rules 'fetch-rules' '本次 HTTPS 直連下載與匯入預覽，網址不持久化，支援取代或附加'
Mark DNSSettingWindow 'txtBasicDNSSettingsInvalid txtAdvancedDNSSettingsInvalid' rules '已啟用自訂 DNS' '顯示目前核心自訂模式的優先權' $true
Mark DNSSettingWindow 'togRayCustomDNSEnableCompatible togSBCustomDNSEnableCompatible togUseSystemHostsCompatible txtnormalDNSCompatible txtnormalDNS2Compatible txttunDNS2Compatible' rules 'compat.write' '兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式'
Mark DNSSettingWindow 'btnImportDefConfig4V2rayCompatible btnImportDefConfig4SingboxCompatible' rules 'custom-view' '依原版載入此核心一般與 TUN 兩組預設，另可選基礎範本' $true
Mark DNSSettingWindow 'cmbBootstrapDNS cmbdomainDNSAddressCompatible cmbdomainDNSAddress2Compatible' rules 'bootstrap' '可輸入或從下拉選擇原版兩組啟始 IP，僅 UDP 53'
Mark DNSSettingWindow 'cmbDirectDNSStrategy cmbProxyDialDNSStrategy cmbdomainStrategy4FreedomCompatible cmbdomainStrategy4OutCompatible' rules 'compat.write' '下拉選擇 auto、ipv4 或 ipv6，直連及節點策略跨核心共用'
Mark RoutingRuleSettingWindow 'txtCustomRulesetPath4Singbox btnBrowseCustomRulesetPath4Singbox' rules 'srs-folder' 'sing-box 本機二進位 geoip-*.srs、geosite-*.srs 目錄'
Mark DNSSettingWindow 'cmbDirectDNS' rules 'direct-dns' '提供原版 2 個直連 DNS IP，依網域區分 UDP 直連解析器及預設 DNS'
Mark DNSSettingWindow 'togParallelQuery' rules 'parallel' 'Xray 平行查詢'
Mark DNSSettingWindow 'cmbDirectExpectedIPs' rules 'expected' '下拉可選原版 CN、IR、RU 區域及空值，Xray 需本機 geoip 資料' $true
Mark DNSSettingWindow 'togServeStale' rules 'stale' 'Xray serveStale 與 sing-box optimistic' $true
Mark RoutingRuleDetailsWindow 'cmbRuleType' rules 'rule-kind' '保留空值、路由、DNS 及全部四種狀態，僅 DNS 限網域及直連或代理解析器'
Mark RoutingRuleSettingWindow 'txtCustomIcon btnBrowseCustomIcon' rules 'sets-icon' '輸入路徑或瀏覽 PNG 及 ICO，保存路徑與縮圖並在清單顯示' $true
Mark RoutingRuleDetailsWindow 'btnSelectProfile' rules 'choose-node' '可按名稱、訂閱群組與協定分頁搜尋，僅支援唯一名稱及非群組節點'
Mark BackupAndRestoreView 'menuWebDavCheck menuRemoteBackup menuRemoteRestore' dav 'fn transfer' 'HTTPS WebDAV，確認後傳送 DPAPI 加密的工作區副本，附加還原前須再次確認'
Mark BackupAndRestoreView 'txtMsg txtWebDavUrl txtWebDavUserName txtWebDavPassword txtWebDavDirName' dav 'fn render' 'Tab 與 Shift+Tab 切換、鍵盤編輯、遮罩密碼、顯示結果。可手動加密保存與載入，透過 stdin 傳送認證' $true
Mark MainWindow 'menuRegionalPresets menuRegionalPresetsDefault menuRegionalPresetsRussia menuRegionalPresetsIran' rules 'area-open' '上游 V4、RUv1、IR 路由及核心分區檔案，DNS 為支援的子集'
