Mark AddServerWindow 'btnGUID btnGUID5' editor 'new_v4' '以 UUID v4 產生 ID' $true
Mark AddServerWindow 'togmuxEnabled togmuxEnabled5 togmuxEnabled6' editor 'Mux · Xray' 'Xray 多工固定 8 條，Vision 不支援'
Mark AddServerWindow 'cmbHeaderTypeRaw txtRequestHostRaw txtPathRaw' editor 'TCP 標頭' 'TCP HTTP 標頭、Host、路徑，限 Xray'
Mark AddServerWindow 'cmbHeaderTypeXhttp txtRequestHostXhttp txtPathXhttp' editor 'XHTTP 模式' 'Xray 的 XHTTP 模式、Host 與路徑'
Mark AddServerWindow 'cmbHeaderTypeKcp txtKcpMtu txtKcpSeed' editor 'KCP 標頭' 'Xray KCP 的 MTU、Seed 與封包標頭'
Mark AddServerWindow 'cmbHeaderTypeGrpc txtRequestHostGrpc txtPathGrpc' editor 'gRPC 模式' 'gRPC 服務名稱、模式及 Authority，multi 與 Authority 限 Xray'
Mark AddServerWindow 'txtRequestHostHttpupgrade txtPathHttpupgrade' editor 'HTTPUpgrade Host' '雙核心 HTTPUpgrade 設定' $true
