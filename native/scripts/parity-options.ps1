Mark OptionSettingWindow 'btnSave btnCancel txtlocalPort togDoubleClick2Activate cmbMainGirdOrientation cmbMixedConcurrencyCount cmbSpeedTestTimeout' options 'fn change' '常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項' $true
Mark OptionSettingWindow 'cmbcurrentFontFamily' options/fonts 'all_font_names' '列出系統字型，依名稱匯入及保存，缺少字型時回退' $true
Mark OptionSettingWindow 'cmbSpeedTestUrl cmbSpeedPingTestUrl' options 'fn valid_test_url' '原版 7 個下載及 6 個延遲網址，支援下拉選擇或自訂 HTTP、HTTPS 網址' $true
Mark OptionSettingWindow 'togSecondLocalPortEnabled' options 'fn second_local' '主連接埠加一的本機混合入口 socks2，測試與相容橋接內層不額外開埠' $true
Mark OptionSettingWindow 'togudpEnabled clbdestOverride togrouteOnly togXrayRouteOnly' options 'destOverride' 'Xray 混合入口 UDP，HTTP、TLS、QUIC 獨立選擇，TUN 僅路由另設開關' $true
Mark OptionSettingWindow 'togsniffingEnabled' options 'protocol_route' '支援雙核心。依賴協定的路由仍會啟用嗅探'
Mark OptionSettingWindow 'cmbdefFingerprint' options 'fingerprint' '提供原版十種指紋與預設值，套用至未指定指紋的支援 TLS 節點' $true
Mark OptionSettingWindow 'togAutoRoute togStrictRoute cmbStack' options 'auto_route' '適用於明確啟用的 sing-box TUN'
Mark OptionSettingWindow 'togEnableIPv6Address cmbMtu' options 'MTUS' 'Xray、sing-box TUN 支援原版 MTU 選項及 IPv6 位址開關' $true
Mark OptionSettingWindow 'cmbdefUserAgent' options 'AGENTS' 'WS / HTTP Upgrade 可選原版五種 User-Agent，保留節點明確指定的值'
Mark OptionSettingWindow 'txtmux4RayConcurrency txtmux4RayXudpConcurrency cmbmux4RayXudpProxyUDP443 cmbmux4SboxProtocol' options 'xudpConcurrency' '全域 Mux 與 XUDP 參數，部分協定且不套用 Vision'
Mark OptionSettingWindow 'togKeepOlderDedupl' options 'keep_older' '手動去重可保留首筆或末筆'
Mark OptionSettingWindow 'cmbCoreType1 cmbCoreType3 cmbCoreType4 cmbCoreType5 cmbCoreType6 cmbCoreType7' options 'fn preferred' '依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用' $true
Mark OptionSettingWindow 'txtUpMbps txtDownMbps' options 'brutalUp' 'Hysteria2 預設速率，保留節點自訂值，提供常見選項'
Mark OptionSettingWindow 'togenableCacheFile4Sbox' options 'cache_file' 'sing-box 快取儲存於使用者設定目錄' $true
Mark OptionSettingWindow 'cmbIcmpRoutingPolicy' options 'ICMP' 'sing-box TUN 支援全部五種 ICMP 路由策略' $true
Mark OptionSettingWindow 'txtRouteExcludeAddress' options 'route_exclude_address' 'TUN 自動路由可略過三段私有 IPv4 網址'
Mark OptionSettingWindow 'toglogEnabled cmbloglevel' options 'LOG_LEVEL' '核心日誌輸出至使用者設定目錄，可選四種等級，測試期間停用'
Mark OptionSettingWindow 'cmbRootCertificateProvider' options 'CERT' 'sing-box 支援 system、chrome、mozilla 憑證來源'
Mark OptionSettingWindow 'cmbDnsMode' options 'TUN_DNS' 'TUN DNS 模式支援預設、disabled、native 及 hijack' $true
Mark OptionSettingWindow 'togEnableStatistics togDisplayRealTimeSpeed' options 'rate_delta' 'sing-box 混合與 Xray 分流用量及即時速率，需個別開啟本機統計，Xray 本機 API 沒有認證'
Mark OptionSettingWindow 'togEnableDragDropSort' options 'fn sortable' '停止核心及測試時可拖放排序單一節點'
Mark OptionSettingWindow 'togEnableAutoAdjustMainLvColWidth' options 'fn measure_width' '依篩選結果前 500 筆調整位址欄寬'
Mark ProfilesView 'btnAutofitColumnWidth' options 'fn fit_header' '點擊位址欄標題切換自適應寬度'
Mark ProfilesView 'colTodayUp colTodayDown colTotalUp colTotalDown' 'options/usage' 'fn record' '需開啟核心統計及儲存用量，點擊流量顯示四欄。依名稱、群組與端點區分，sing-box 包含直連，取樣間隔約一秒'
Mark MainWindow 'menuClearServerStatistics' actions 'confirm-clear-usage' '設定選單可確認清除本機節點用量，執行核心時不清除'
Mark OptionSettingWindow 'togAllowLANConn togNewPort4LAN txtuser txtpass' 'options/lan' 'fn endpoint' '需指定私有 IPv4 和獨立帳密，僅本次開啟 SOCKS5，憑證不匯出、不持久化'
Mark OptionSettingWindow 'txtbindInterface txtsendThrough' 'options/lan' 'fn bind' '設定主要代理出站介面與 IPv4 來源，未套用到所有群組'
Mark StatusBarView 'txtInboundLanDisplay' options 'lan_label' '本次啟用後顯示 LAN 入口'
Mark OptionSettingWindow 'togenableFragment togenableFinalFragment' 'options/fragment' 'final_enabled' 'Xray 與 sing-box 支援出站及最終分片，略過部分非 TCP 或既有設定'
Mark OptionSettingWindow 'cmbFragmentPackets txtFragmentLengths txtFragmentDelays txtFragmentMaxSplit' 'options/fragment' 'max_split' 'Xray 依原版提供封包選項、長度與延遲區間、最大分割次數並驗證輸入'
Mark OptionSettingWindow 'cmbUdpTestTarget cmbIPAPIUrl' options 'fn udp_target' '提供原版八種 NTP、DNS、STUN 目標與六種出口 IP 查詢服務'
Mark OptionSettingWindow 'tognotProxyLocalAddress cmbsystemProxyAdvancedProtocol txtsystemProxyExceptions' options 'fn proxy_args' 'Windows 系統代理支援四種協定組合、略過本機名稱及自訂例外，空白保留原例外，僅模擬驗證'
Mark OptionSettingWindow 'togAutoRun' 'options/startup' 'fn transaction' 'Windows 登入時啟動，可在儲存設定時更新本人登錄值，僅 mock 驗證'
Mark OptionSettingWindow 'togAutoHideStartup' options 'fn hide_startup' 'Windows 啟動時隱藏至系統匣，需系統匣可用'
Mark OptionSettingWindow 'cmbCoreType2' options 'core2' 'Custom Pre 可選 Xray 或 sing-box，新增自訂完整設定沿用選擇，既有設定沿用原核心'
Mark StatusBarView 'txtSpeedProxyDisplay txtSpeedDirectDisplay' 'options/xstats' 'fn label' 'Xray 代理與直連分開顯示，sing-box 顯示混合計數；只支援預設出站標記'
Mark OptionSettingWindow 'cmbCoreType9' options 'core9' '下拉及偏好匯入支援 Xray 與 sing-box，指定遠端 DNS 仍需 Xray'
Mark OptionSettingWindow 'txtautoUpdateInterval cmbGetFilesSourceUrl cmbSrsFilesSourceUrl cmbRoutingRulesSourceUrl' 'options/sources' 'fn update' '手動或依時數下載到 rule-downloads，提供原版來源及目前路由的區域 SRS，僅檢查格式，需手動選用'
Mark OptionSettingWindow 'cmbIpv4Address cmbIpv6Address' options 'V4' '雙核心 TUN 可各自選用原版八個 IPv4 和 IPv6 網段' $true
Mark OptionSettingWindow 'togEnableLegacyProtect' 'options/legacy' 'fn start_legacy' 'Xray 一般節點可透過本機驗證 SOCKS 與 sing-box TUN 橋接，尚未實際啟用虛擬網卡驗證'
Mark OptionSettingWindow 'cmbCoreType14' options 'masque_follow' '可選 Xray、sing-box 或跟隨目前核心。內附 sing-box 不支援 masque-client，啟動時提示並保留偏好'
Mark OptionSettingWindow 'togEnableHWA' options 'software_rendering' '硬體加速或 Windows WARP，重啟後生效' $true
