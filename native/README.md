# v2rayN-rs 0.3.0 · Windows x64 預覽版

非官方 Rust + GPUI 桌面客戶端。原始碼位於 [rust-native 分支](https://github.com/Kenneth0416/v2rayN/tree/rust-native/native)。保留原版 .NET 程式供比對。倉庫採 GPL-3.0，另附核心原始授權。此為未簽署的測試版本，請保留原版設定備份。

## 0.3.0 操作與限制

本版保留頂部選單、訂閱分組、節點清單、資訊／代理／連線與底部狀態列。右上方可依序切換上下、左右及頁籤。預設不接管網路。此版仍未完整替代官方版本，請以 [Windows 原版對照表](https://github.com/Kenneth0416/v2rayN/blob/rust-native/native/PARITY.md) 查核各入口。數量包含重複控制項，不能當成完成百分比。

- 伺服器選單或「＋」新增節點。支援九種協定的常用欄位，Hysteria2、TUIC、AnyTLS 請切換 sing-box。原版資料庫的 Subid 會連同 SubItem 群組名稱匯入，但不會自動下載其中的網址。
- 點擊「記住工作區」將清單、佈局及核心存入目前帳號的加密快照，下次開啟自動載入，不會自動啟動代理。替換前保留上一份，可由「更多」附加。此功能不會同步每次變更。資料位於 %LOCALAPPDATA%\v2rayN-rs。請勿用測試資料覆寫常用快照。
- 「說明」列出主視窗／節點列表的 19 個鍵位。Ctrl+S 主動擷取螢幕到記憶體，僅在本機解碼 QR，不會保存截圖。Ctrl+F 顯示分享 QR。Ctrl+C 複製的分享連結內含憑證。Ctrl+D 編輯，Enter 啟動，Delete 或 Backspace 移除前需確認。測試無選取時使用所有可見節點。
- Ctrl+O 直接 TCP 測試。Ctrl+R 透過測試核心請求 www.gstatic.com/generate_204。Ctrl+T 透過測試核心從 speed.cloudflare.com 下載每節點 10 MB。Ctrl+E 依次執行後兩項，Esc 取消。測試會產生實際流量，可向測試服務揭露出口 IP，使用獨立核心，不啟用 TUN。需要 Windows curl.exe。
- 訂閱群組可從剪貼簿加入 HTTPS URL、替換或忘記來源、直接或經代理更新。來源以 DPAPI 保存。自動更新需手動開啟，每六小時檢查目前來源，僅在程式執行且核心已停時生效。僅保留能解析的節點，更新會替換同一群組。請先備份。忘記來源不會刪除節點。
- 「設定」可貼入 DNS IP 與直連或封鎖網域、載入 JSON 及啟用 HTTP。系統代理開啟後，正常停止時會嘗試還原；異常退出或外部變更時須自行確認。三組自訂全域熱鍵只在這次開啟期間生效。PAC 尚未支援。TUN 仍需命令列明確啟用。
- 資訊頁顯示應用操作歷史。代理頁顯示目前單一核心，連線頁在 Windows 顯示核心 TCP 連線，尚未實作完整 Clash 控制台。缺少部分原版進階功能，包括 WebDAV、完整路由規則、WireGuard、MASQUE、Naive、代理鏈與政策群組。請保留官方版。
- 可用 ./v2rayn-rs.exe --demo 查看合成資料。程式未自動啟動這些節點，請勿把範例用於實際連線。

## 第一次使用

解壓縮整個 ZIP 後執行 v2rayn-rs.exe，保留旁邊的 cores/。從原始碼建置時，執行檔在 dist/。

1. 退出原版後，從「開啟」選擇可信的 guiConfigs/guiNDB.db 副本，或貼上分享連結、匯入 UTF-8 訂閱檔。支援純文字與 Base64，每次最多 8 MiB 或 20,000 筆。只會加入成功解析的項目。重複匯入會附加到現有清單。
2. 使用「全部協定」篩選。測試延遲時會直接連線可見節點的 TCP 埠並解析其網域，使用最多六個工作執行緒，可取消。延遲無法證明節點認證或外網可用。
3. 選取節點，點擊底部核心名稱切換 Xray 或 sing-box，再按啟動。測試應用程式可設定 SOCKS5 127.0.0.1:17808。本機入口不要求認證。程式預設不改系統代理、DNS 或路由。托盤可顯示視窗、啟停或退出。
4. 按「更多 → 另存加密清單」將完整清單寫入新的 .v2vault。Windows DPAPI 以目前使用者身分加密，需同一帳號環境才能開啟。未儲存的修改在結束後消失。移除只影響本次清單。原始資料庫不會改動。

[進階說明](scripts/README.md)涵蓋 HTTPS 訂閱更新與回退、域名規則、DNS、HTTP 入口、系統代理備份還原及 TUN。解壓縮版請在執行檔旁運行 scripts/ 內的腳本，將文件中的 ./dist/v2rayn-rs.exe 改為 ./v2rayn-rs.exe。若以腳本啟用系統代理，必須在停止核心前執行 Restore。

## 支援範圍

- 基本 SOCKS5 與 HTTP 可從資料庫匯入。分享連結支援 VLESS、Trojan、VMess 及部分 Shadowsocks。支援 TCP、WS、TLS、部分 VLESS Reality 與 Vision 組合，依協定而異。未實作的傳輸、加密或進階欄位可能使節點被略過或拒絕啟動。
- 唯讀解析 ProfileItem、ProtoExtra 與 TransportExtra 的已知欄位。只轉換節點。未保留的原版設定包括 guiNConfig.json、訂閱來源與完整群組屬性、全域分流、DNS、代理鏈和外部自訂設定。加密清單無法還原完整資料庫。
- 單一核心程序使用標準輸入接收設定，Windows Job Object 在主程式退出時回收子程序。系統代理腳本和 TUN 都需要使用者明確啟用。尚未在真實遠端服務、實機 TUN 或實際系統代理變更下驗證。
- 核心來源為 [Xray-core](https://github.com/XTLS/Xray-core) 與 [sing-box](https://github.com/SagerNet/sing-box)。版本與 SHA-256 見 compatibility.json。預覽包供本機測試，對外再發行前須核對相應來源、授權、簽章與所需驅動。

## 開發與驗證

在 native 目錄以 PowerShell 7.2+ 執行，需要 Rust stable MSVC、C++ Build Tools 及 Windows SDK。

~~~powershell
./build.ps1 -Release -Package
./dist/v2rayn-rs.exe --ui-smoke
./dist/v2rayn-rs.exe --benchmark
./scripts/network-proxy.ps1 -Action Test
./scripts/subscription.ps1 -Action Test
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
~~~

使用 -Offline 可重用既有核心壓縮檔，Cargo 依賴仍需事先快取。建置會核對核心 ZIP 雜湊、測試 Rust、以兩個核心檢查合成設定、用本機模擬 HTTP CONNECT 上游測試 SOCKS5 雙向傳輸和連接埠回收。全部通過才將暫存目錄換入 dist/。若需回退，先關閉程式再執行 ./build.ps1 -Rollback。它會重新測試最近一次保留的套件再交換目錄，不改原始碼或版本清單。請勿將個人資料放入 dist/ 或 history/。

~~~powershell
./dist/v2rayn-rs.exe --inspect-db ./guiConfigs/guiNDB.db
./dist/v2rayn-rs.exe --migrate ./guiConfigs/guiNDB.db ./profiles.v2vault
~~~

第一行顯示總筆數與可轉換數，第二行會建立新檔並讀回驗證。檔案已存在時拒絕覆寫。請勿將節點與憑證提交至 Git。

## 維護與版本更新

- origin 為個人 fork，upstream 為 2dust/v2rayN。master 保留原版，rust-native 分支維護 native/ 與獨立 CI。另行 clone 時請先加入 upstream。
- ./compatibility.ps1 -Audit 分別比對官方穩定版、master SHA、兩核心最新穩定版，差異會觸發非零退出。GitHub Actions 在 fork 啟用後由分支 push 或 PR 觸發。沒有背景排程。
- ./scripts/update-core.ps1 -Core xray 或 -Core sing-box 預覽最新版和 SHA-256。審閱官方發行說明後加 -Apply，以新版鎖檔重建和測試。無唯一資產或摘要、同版摘要變動、降版都會中止。建置失敗時恢復鎖檔，成功後由維護者提交變更。新增第三方核心仍需另外實作適配和測試。
- git fetch upstream master --tags 後從維護分支比對 compatibility.json 的 head 與 upstream/master。淺層 clone 合併前先補足歷史。重點審核 ServiceLib 的 EConfigType、ProfileItem、SqliteHelper、CoreInfoManager 及設定生成邏輯。用匿名樣本增加回歸測試，分別修改 profile.rs、protocols/、engine.rs 和 network.rs，再推進基準。合併上游不會自動翻譯 C#。
- Linux、macOS 的 CI 目標為 cargo test --locked --no-default-features 及 CLI 基準測試。桌面打包、托盤與加密清單只在 Windows 實作或驗證。

## 研究紀錄

| 來源 | 本次採用的決策 |
|---|---|
| [2dust/v2rayN](https://github.com/2dust/v2rayN) 7.25.6 → c7d4106 (8.0.6) | ProfileItem 差異只有 Serializable 標記，EConfigType 相同。CoreInfoManager 新增 Git refs 來源。分開追蹤資料格式、核心與開發分支。 |
| [v2rayN-R](https://github.com/ds0chic/v2rayn-r-flclash-rust) 2a31c9c | 參考其 7.25.4 相容基準與核心程序管理分工，使用獨立 Session 與 Windows Job Object。 |
| [Xrose](https://github.com/zuoxinyu/xrose) 6ad27d8 | 參考 GPUI 及核心適配分層，使用 crates.io 版本與虛擬清單，將核心功能與 GUI 特性分開編譯。 |
