Mark OptionSettingWindow 'btnSave btnCancel txtlocalPort togDoubleClick2Activate cmbMainGirdOrientation cmbMixedConcurrencyCount cmbSpeedTestTimeout' options 'fn change' '常用設定可編輯、取消及儲存，下次啟動讀取' $true
Mark OptionSettingWindow 'cmbcurrentFontFamily' options 'FONTS' '提供 Windows 字型清單，非全部系統字型'
Mark OptionSettingWindow 'cmbSpeedTestUrl cmbSpeedPingTestUrl' diagnostic 'prefs.target' '提供原版常用 HTTPS 測試目標，未支援自訂網址'
Mark OptionSettingWindow 'togudpEnabled togsniffingEnabled clbdestOverride togrouteOnly togXrayRouteOnly' options 'destOverride' 'Xray SOCKS UDP、嗅探協定及僅路由，提供常用組合'
Mark OptionSettingWindow 'cmbdefFingerprint' options 'fingerprint' '套用至未指定指紋的支援 TLS 節點'
Mark OptionSettingWindow 'togAutoRoute togStrictRoute togEnableIPv6Address cmbStack cmbMtu' options 'auto_route' '套用至明確啟用的 sing-box TUN，僅預設值或預設組合'
Mark OptionSettingWindow 'cmbdefUserAgent' options 'AGENTS' 'WS / HTTP Upgrade 可選預設標頭'
Mark OptionSettingWindow 'txtmux4RayConcurrency txtmux4RayXudpConcurrency cmbmux4RayXudpProxyUDP443 cmbmux4SboxProtocol' options 'xudpConcurrency' '全域 Mux 與 XUDP 參數，部分協定且不套用 Vision'
Mark OptionSettingWindow 'togKeepOlderDedupl' options 'keep_older' '手動去重可保留首筆或末筆'
Mark OptionSettingWindow 'cmbCoreType1 cmbCoreType3 cmbCoreType4 cmbCoreType5 cmbCoreType6 cmbCoreType7' options 'fn preferred' '按節點協定指定啟動核心，支援 Xray 和 sing-box'
Mark OptionSettingWindow 'txtUpMbps txtDownMbps' options 'brutalUp' 'Hysteria2 預設速率，保留節點自訂值，提供常見選項'
Mark OptionSettingWindow 'togenableCacheFile4Sbox' options 'cache_file' 'sing-box 快取儲存於使用者設定目錄' $true
Mark OptionSettingWindow 'cmbIcmpRoutingPolicy' options 'ICMP' 'sing-box TUN 支援全部五種 ICMP 路由策略' $true
Mark OptionSettingWindow 'txtRouteExcludeAddress' options 'route_exclude_address' 'TUN 自動路由可略過三段私有 IPv4 網址'
Mark OptionSettingWindow 'toglogEnabled cmbloglevel' options 'LOG_LEVEL' '核心日誌輸出至使用者設定目錄，可選四種等級，測試期間停用'
Mark OptionSettingWindow 'cmbRootCertificateProvider' options 'CERT' 'sing-box 支援 system、chrome、mozilla 憑證來源'
Mark OptionSettingWindow 'cmbDnsMode' options 'TUN_DNS' 'TUN DNS 模式支援預設、disabled、native 及 hijack' $true
Mark OptionSettingWindow 'togEnableStatistics togDisplayRealTimeSpeed' options 'rate_delta' 'sing-box 工作階段用量及即時上下行速率，可選開啟具隨機認證的本機介面，歷史用量另行啟用，未包含 Xray'
Mark OptionSettingWindow 'togEnableDragDropSort' options 'fn sortable' '停止核心及測試時可拖放排序單一節點'
Mark OptionSettingWindow 'togEnableAutoAdjustMainLvColWidth' options 'fn measure_width' '依篩選結果前 500 筆調整位址欄寬'
Mark ProfilesView 'btnAutofitColumnWidth' options 'fn fit_header' '點擊位址欄標題切換自適應寬度'
Mark ProfilesView 'colTodayUp colTodayDown colTotalUp colTotalDown' 'options/usage' 'fn record' '需開啟 sing-box 統計及儲存用量，點擊流量顯示四欄。依名稱、群組與端點區分，包含直連，取樣間隔約一秒'
