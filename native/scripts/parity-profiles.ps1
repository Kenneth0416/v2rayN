Mark AddServerWindow 'btnGUID btnGUID5' editor 'new_v4' '以 UUID v4 產生 ID' $true
Mark AddServerWindow 'togmuxEnabled togmuxEnabled5 togmuxEnabled6' editor 'Mux · Xray' 'Xray 多工固定 8 條，Vision 不支援'
Mark AddServerWindow 'cmbHeaderTypeRaw txtRequestHostRaw txtPathRaw' editor 'TCP 標頭' 'TCP HTTP 標頭、Host、路徑，限 Xray'
Mark AddServerWindow 'cmbHeaderTypeXhttp txtRequestHostXhttp txtPathXhttp' editor 'XHTTP 模式' 'Xray 的 XHTTP 模式、Host 與路徑'
Mark AddServerWindow 'cmbHeaderTypeKcp txtKcpMtu txtKcpSeed' editor 'KCP 標頭' 'Xray KCP 的 MTU、Seed 與封包標頭'
Mark AddServerWindow 'cmbHeaderTypeGrpc txtRequestHostGrpc txtPathGrpc' editor 'gRPC 模式' 'gRPC 服務名稱、模式及 Authority，multi 與 Authority 限 Xray'
Mark AddServerWindow 'txtRequestHostHttpupgrade txtPathHttpupgrade' editor 'HTTPUpgrade Host' '雙核心 HTTPUpgrade 設定' $true
Mark MainWindow 'menuAddWireguardServer' editor 'WireGuard' '由節點編輯器新增 WireGuard，限 Xray'
Mark AddServerWindow 'txtId9 txtPublicKey9 txtPreSharedKey9 txtPath9 txtRequestHost9 txtShortId9 txtDns' editor 'WireGuard MTU' 'Xray WireGuard 金鑰、保留位、介面、MTU 和 DNS'
Mark AddServerWindow 'txtPath7 txtMinGeckoPacketSize txtMaxGeckoPacketSize txtPorts7 txtHopInt7 txtUpMbps7 txtDownMbps7' editor 'Gecko 最小封包' '雙核心混淆、跳埠及頻寬，跳埠間隔至少 5 秒'
Mark AddServerWindow 'txtSpiderX txtMldsa65Verify' editor 'SpiderX' 'Reality 路徑及 ML-DSA-65 驗證金鑰，限 Xray'
Mark MainWindow 'menuAddMasqueServer' editor 'MASQUE' '由編輯器建立 MASQUE，限 Xray'
Mark AddServerWindow 'txtId14 txtSecurity14 txtPath14 txtHeaders14 txtWarpPrivateKey txtWarpPublicKey txtWarpAddress' editor 'MASQUE 路徑' 'Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR'
Mark AddServerWindow 'togUotEnabled3' editor 'UDP over TCP' 'Shadowsocks 雙核心 UDP over TCP' $true
Mark AddServerWindow 'togmuxEnabled3' editor 'Mux · Xray' 'Shadowsocks 多工，限 Xray'
Mark MainWindow 'menuAddNaiveServer' editor 'NaïveProxy' '由節點編輯器新增，使用附帶 Cronet 的 sing-box'
Mark AddServerWindow 'txtId12 txtSecurity12 togNaiveQuic12 cmbCongestionControl12 txtInsecureConcurrency12 togUotEnabled12' editor 'Naive 並行連線數' 'sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP'
