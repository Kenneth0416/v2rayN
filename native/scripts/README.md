# Windows 網路與訂閱工具

使用 PowerShell 7.2 以上。在 native 目錄執行 ./build.ps1 取得最新 dist 程式。這兩個腳本不會自動隨應用程式啟動。

## 訂閱更新與回退

~~~powershell
./scripts/subscription.ps1 -Action Test
./scripts/subscription.ps1 -Action Update -Name office
./scripts/subscription.ps1 -Action Rollback -Name office
~~~

Test 以合成資料測試純文字、Base64、拒絕無效更新、回退及 8 MiB 上限，全程離線。Update 會在遮蔽輸入的提示中要求完整 HTTPS 網址，請勿把網址放入命令列或日誌。禁止網址內嵌使用者名稱、密碼及片段。請使用可信來源，HTTP 重新導向、非 200 回應、超過 30 秒或 8 MiB 都會失敗。未支援需特別請求標頭或壓縮的來源。

腳本透過標準輸入呼叫 dist/v2rayn-rs.exe --save-links，至少一個節點可解析才會將支援的節點加密並替換檔案。部分不支援的節點可能在匯入時略過。檔案位置為 %LOCALAPPDATA%\v2rayN-rs\subscriptions\feed-office.v2vault。每次更新保留前一版 .previous，Rollback 再次驗證並交換兩版。檔案以 DPAPI 綁定 Windows 帳號，未支援的節點不會保存。請在客戶端使用「開啟」載入新版清單，避免重複匯入造成節點重複。腳本不儲存來源網址，也沒有設定排程。

## DNS、路由與 TUN

將下列範例存為本機 network.json，按需要刪除欄位。

~~~json
{
  "dns": "1.1.1.1",
  "block": ["ads.example.org"],
  "direct": ["example.org"],
  "http_port": 17809,
  "tun": false
}
~~~

~~~powershell
./dist/v2rayn-rs.exe --network ./network.json
~~~

dns 使用指定 IP 作為核心 DNS，查詢可能走明文 UDP。這項設定不會更改 Windows DNS。block 先於 direct，比對核心可讀的網域及其子網域，僅有 IP 的連線無法保證匹配。direct 代表直接連線，其他流量交給所選節點。http_port 在本機回環位址開啟無認證 HTTP 代理，不需要時應移除欄位。

TUN 預設使用 sing-box，設定 "tun_engine": "xray" 可選用 Xray。必須指定 DNS、將 tun 設為 true，並在命令最後明確加上 --allow-tun。啟動後可能需要管理權限、驅動程式並變更系統路由。範例採用 172.19.0.1/30 及 fdfe:dcba:9876::1/126，使用前請確認沒有網段衝突。目前僅驗證核心設定格式，尚未在真實系統上啟用 TUN。建議先在隔離環境測試。

## Windows 使用者系統代理

請先以 http_port 設定啟動節點。啟用前確認指定埠確實為本程式的 HTTP 入口。單獨使用系統代理即可，無須開啟 TUN。

~~~powershell
./scripts/network-proxy.ps1 -Action Test
./scripts/network-proxy.ps1
./scripts/network-proxy.ps1 -Action Enable -Port 17809 -WhatIf
./scripts/network-proxy.ps1 -Action Enable -Port 17809
./scripts/network-proxy.ps1 -Action Restore
~~~

Test 僅模擬資料。預設顯示狀態。Enable 會檢查回環監聽程序，備份目前使用者的 WinINet 設定，再套用 HTTP 代理。腳本無法自行確認監聽埠使用的協定。保留既有略過清單，拒絕覆寫 PAC 或既有備份。WinHTTP、VPN 和自行管理代理的應用程式可能不使用此設定。

**停止核心前請先執行 Restore。** 意外退出時也可執行此命令。若偵測到外部變更或先前操作中斷，腳本會拒絕強制覆蓋。請比對 %LOCALAPPDATA%\v2rayN-rs\wininet-backup.json 的 before 與 Windows 使用者代理設定，手動確認並還原後才移走備份。請勿將備份傳給他人。
