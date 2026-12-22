Mark AddServerWindow 'btnGUID btnGUID5' editor 'new_v4' '以 UUID v4 產生 ID' $true
Mark AddServerWindow 'togmuxEnabled togmuxEnabled5 togmuxEnabled6' editor 'Mux · 多工' 'VMess、VLESS、Trojan 支援兩核心多工，與 Vision 互斥' $true
Mark AddServerWindow 'cmbHeaderTypeRaw txtRequestHostRaw txtPathRaw' editor 'TCP 標頭' 'Xray RAW HTTP 支援多個 Host 及路徑、預設 GET 與常用標頭' $true
Mark AddServerWindow 'cmbHeaderTypeXhttp txtRequestHostXhttp txtPathXhttp' editor 'XHTTP 模式' 'Xray 的 XHTTP 模式、Host 與路徑，支援空白清理與 auto 預設' $true
Mark AddServerWindow 'cmbHeaderTypeKcp txtKcpMtu txtKcpSeed' editor 'KCP 標頭' 'Xray KCP 的 MTU、Seed 與封包標頭，空 seed 使用無設定的 mkcp-legacy' $true
Mark AddServerWindow 'cmbHeaderTypeGrpc txtRequestHostGrpc txtPathGrpc' editor 'gRPC 模式' 'gRPC 服務名稱、模式及 Authority，multi 與 Authority 限 Xray，使用原版預設逾時' $true
Mark AddServerWindow 'txtRequestHostHttpupgrade txtPathHttpupgrade' editor 'HTTPUpgrade Host' '雙核心 HTTPUpgrade 設定' $true
Mark MainWindow 'menuAddWireguardServer' editor 'WireGuard' '設定檔直接開啟新增表單並驗證類型。WireGuard 支援 Xray 與 sing-box Endpoint' $true
Mark AddServerWindow 'txtId9 txtPublicKey9 txtPreSharedKey9 txtPath9 txtRequestHost9 txtShortId9' editor/tunnel 'p.kind == 9' '依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280' $true
Mark AddServerWindow 'txtDns' editor 'WireGuard DNS' '多筆遠端 DNS 以 IP 輸入，限 Xray'
Mark AddServerWindow 'txtPath7 txtMinGeckoPacketSize txtMaxGeckoPacketSize txtPorts7' editor/tunnel 'normalize' '混淆密碼、Gecko 封包範圍與跳埠清單下發雙核心，兩端填零使用 Salamander' $true
Mark AddServerWindow 'txtHopInt7 txtUpMbps7 txtDownMbps7' editor '跳埠間隔' '雙核心間隔與限速，跳埠至少 5 秒，0 Mbps 與全域值的優先順序尚待對齊'
Mark AddServerWindow 'txtSpiderX txtMldsa65Verify' editor 'SpiderX' 'Reality 路徑及 ML-DSA-65 驗證金鑰，限 Xray'
Mark MainWindow 'menuAddMasqueServer' editor 'MASQUE' '設定檔直接開啟新增表單並驗證類型。由編輯器建立 MASQUE，限 Xray' $true
Mark AddServerWindow 'txtId14 txtSecurity14 txtPath14 txtHeaders14 txtWarpPrivateKey txtWarpPublicKey txtWarpAddress' editor 'MASQUE 路徑' 'Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR'
Mark AddServerWindow 'togUotEnabled3' editor 'UDP over TCP' 'Shadowsocks 雙核心 UDP over TCP' $true
Mark AddServerWindow 'togmuxEnabled3' editor 'Mux · 多工' 'Shadowsocks 支援兩核心多工，搭配 UDP over TCP 時限 Xray'
Mark MainWindow 'menuAddNaiveServer' editor 'NaïveProxy' '設定檔直接開啟新增表單並驗證類型。由節點編輯器新增，使用附帶 Cronet 的 sing-box' $true
Mark AddServerWindow 'txtId12 txtSecurity12 togNaiveQuic12 cmbCongestionControl12 txtInsecureConcurrency12 togUotEnabled12' editor 'Naive 並行連線數' 'sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP'
Mark AddServerWindow 'txtSecurity5' editor 'VLESS Encryption' 'Xray VLESS 原生 encryption'
Mark AddServerWindow 'txtExtraXhttp' editor 'XHTTP 進階 JSON' 'Xray XHTTP extra，貼上 JSON 物件並檢查格式' $true
Mark AddServerWindow 'txtFinalmask' editor 'Finalmask · Xray' 'VLESS、VMess、Trojan 的 Xray 自訂 JSON'
Mark AddServerWindow 'cmbProviderXdrive' editor 'drive_provider' '六個原版供應商預設，依端點辨認並保留自訂區域，支援 Alt+P' $true
Mark AddServerWindow 'txtRemoteFolderXdrive txtSecretsXdrive txtEndpointXdrive txtBucketXdrive txtRegionXdrive togPathStyleXdrive' editor 'Xdrive 服務' 'Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項' $true
Mark AddServerWindow 'txtExtraXdrive' editor 'Xdrive 進階 JSON' '六項整數參數接受數值或數字字串，對未知欄位或負值會拒絕儲存'
Mark AddServerWindow 'txtAlterId' editor 'Alter ID' 'VMess 連結與雙核心 Alter ID'
Mark AddServerWindow 'txtHttpHeadersJson' editor 'HTTP 自訂標頭' 'JSON 字串與字串陣列，Xray 合併為逗號分隔字串'
Mark AddServerWindow 'txtEchConfigList txtVerifyPeerCertByName txtCertSha256Pinning txtCert' editor '驗證憑證名稱' 'Xray TLS 的 ECH、驗證名稱、SHA-256 或 PEM，PEM 優先'
Mark AddServerWindow 'btnFetchCert btnFetchCertChain' editor '取得憑證鏈' '使用平台信任根驗證 TLS，載入葉憑證或伺服器傳送的鏈及指紋'
Mark AddServerWindow 'txtHy2RealmUrl' editor 'Realm URL' '雙核心 Hysteria2 Realm、重複 STUN 參數、分享與匯入，須與節點位址相符'
Mark MainWindow 'menuAddCustomServer menuAddCustomOutboundServer' custom '自訂出站' '信任確認後保存 JSON 快照，限 Xray 和 sing-box'
Mark AddServer2Window 'txtRemarks btnCancel' custom '請填寫節點名稱' '初始焦點在名稱，必填，取消或 Esc 放棄副本' $true
Mark AddServer2Window 'btnSave' custom '請先檢視設定並確認信任來源' '確定、Ctrl+S 或 Ctrl+Enter 儲存副本。交給核心驗證前需確認來源'
Mark AddServer2Window 'txtAddress btnBrowse' custom 'load_from' '可輸入本機路徑或瀏覽，失敗保留草稿，僅支援 JSON'
Mark AddServer2Window 'btnEdit' custom '重新載入' '內嵌副本編輯、復原、重做、語法檢查與格式化，未開啟外部編輯器'
Mark AddServer2Window 'cmbCoreType' custom '核心 ▾' '下拉選擇 Xray 或 sing-box，未支援其餘自訂核心'
Mark AddServer2Window 'togDisplayLog txtPreSocksPort' custom '前置 SOCKS 埠' '本機 SOCKS 入站、日誌和隨工作階段關閉的前置服務'
Mark AddServer2Window 'togSingBoxEndpoint' custom 'Endpoint' '自訂出站可改為 sing-box Endpoint，切回 Xray 自動清除' $true
Mark ProfilesView 'menuExport2InnerUri' actions 'inner_uri' 'v2rayn:// v4 出站、節點、代理鏈與自動測速群組；不輸出完整設定'
Mark ProfilesView 'menuUdpTestServer' diagnostic 'probe::udp' '透過 SOCKS5 UDP ASSOCIATE 驗證 NTP、DNS 或 STUN 回覆'
Mark ProfilesView 'colIpInfo' diagnostic 'probe::ip' '依要求經核心查詢出口 IP、國別和城市'
Mark ProfilesView 'menuRemoveInsecureServer' diagnostic/safety 'fn insecure' '依原版檢查 Xray 未加密的公網 VLESS 及 Trojan'
Mark ProfilesView 'btnFastRealPing' diagnostic 'FastRealping' '針對目前可見清單執行真實延遲測試'
Mark AddGroupServerWindow 'cmbCoreType' group 'set_core' '直接選擇 Xray 或 sing-box，切換時重設不相容的策略' $true
Mark AddGroupServerWindow 'cmbSubChildItems' group 'sources_open' '依名稱、編號和可用節點數選取單一來源，啟動時加入成員，略過空訂閱'
Mark AddServerWindow 'togAllowInsecure' editor '確認啟用 TLS 驗證' '舊資料庫停用驗證的節點先暫停，改用系統信任或 Xray 憑證釘選，未提供停用驗證'

Mark AddServerWindow 'cmbNetwork' editor/choices 'Self::Network' '傳輸選單以原版順序列出 raw、XHTTP、KCP、gRPC、WS、HTTPUpgrade、Xdrive，Xdrive 限 VLESS' $true
Mark AddServerWindow 'cmbStreamSecurity' editor/choices 'Self::Security' '依協定選擇 TLS 或 Reality，Reality 限 VLESS'
Mark AddServerWindow 'cmbSecurity' editor/choices 'Self::Cipher' 'VMess 依原版順序選擇五種加密方法，Alt+M 開啟' $true
Mark AddServerWindow 'cmbSecurity3' editor/choices 'Self::Cipher' 'Shadowsocks 僅列出已支援的三種加密方法'
Mark AddServerWindow 'cmbHeaderTypeRaw cmbHeaderTypeKcp' editor/choices 'Self::Input(Header)' 'RAW 與 KCP 標頭選單，保留文字輸入，傳輸支援依核心而異' $true
Mark AddServerWindow 'cmbHeaderTypeGrpc cmbHeaderTypeXhttp' editor/choices 'Self::Input(Mode)' 'gRPC 與 XHTTP 模式選單，保留文字輸入，傳輸支援依核心而異' $true
Mark AddServerWindow 'cmbFingerprint cmbFingerprint2 cmbAlpn' editor/choices 'Self::Input(Fp)' 'TLS 與 Reality 指紋、ALPN 可開啟原版選單或自行輸入，F4 或 Alt+下開啟' $true
Mark AddServerWindow 'cmbServiceXdrive' editor/choices 'Self::Input(DriveService)' '依原版順序選擇三種 Xdrive 服務' $true
Mark AddServerWindow 'cmbCongestionControl8 cmbCongestionControl12' editor/choices 'Self::Input(Congestion)' 'TUIC 與 Naive QUIC 依協定選擇擁塞控制' $true
Mark AddServerWindow 'cmbCoreType' editor/choices 'Self::Core' '可設為跟隨預設、Xray 或 sing-box，節點啟動與測試使用保存的偏好。部分協定限制核心'
Mark AddServerWindow 'cmbFlow5' editor/choices 'Self::Flow' 'VLESS TCP 的 TLS 和 Reality 提供空白、Vision 與 Vision UDP443，sing-box 依原版下發 Vision' $true
