Mark MainWindow 'menuRoutingSetting' rules 'fn render' '本次原生路由、預設出口及 DNS IP'
Mark RoutingRuleSettingWindow 'menuRuleAdd menuRuleAdd2 menuRuleRemove menuRuleSelectAll menuRuleExportSelected menuMoveTop menuMoveUp menuMoveDown menuMoveBottom lstRules' rules 'fn run' '依序編輯路由，支援多選與輸出 v2rayN JSON' $true
Mark RoutingRuleSettingWindow 'ctrl-a ctrl-c t u d b delete backspace' rules 'pub fn key' '規則清單快捷鍵' $true
Mark RoutingRuleSettingWindow 'menuImportRulesFromFile menuImportRulesFromClipboard' rules 'fn import' '支援 JSON 陣列的網域、IP、連接埠與網路條件，其他條件拒絕'
Mark RoutingRuleSettingWindow 'btnSave btnCancel cmbFinalOutboundTag' rules 'final_tag' '本次套用或重設草稿，支援 proxy / direct / block'
Mark RoutingRuleDetailsWindow 'txtRemarks togEnabled txtPort cmbNetwork btnSave btnCancel' rules 'fn commit' '編輯草稿並檢查條件' $true
Mark RoutingRuleDetailsWindow 'txtDomain txtIP cmbOutboundTag' rules 'fn validate' 'domain、full、keyword、IP 或 CIDR，僅限三種基本出口'
Mark DNSSettingWindow 'btnSave btnCancel cmbRemoteDNS cmbRemoteDNSStrategy' rules 'dns-options' '本次 DNS IP 及 IPv4 / IPv6 解析策略'
Mark DNSSettingWindow 'txtHosts' rules 'clearhosts' '貼上 Hosts 精確網域對應，無萬用字元'
Mark DNSSettingWindow 'togBlockBindingQuery togBlockAAAAQuery' rules 'block_binding' 'sing-box 核心查詢類型封鎖'
