# v2rayN-rs 0.4.0 · Windows x64 預覽版

非官方 Rust + GPUI 桌面客戶端。原始碼位於 [rust-native 分支](https://github.com/Kenneth0416/v2rayN/tree/rust-native/native)。保留原版 .NET 程式供比對。倉庫採 GPL-3.0，另附核心原始授權。此為未簽署的測試版本，請保留原版設定備份。

## 功能與操作對照

以本分支保留的 v2rayN 8.0.6 為基準。下載倉庫後用瀏覽器開啟 [可搜尋清單](INVENTORY.html)。已加入關窗收至托盤、編輯後自動保存及狀態列 TUN 開關，仍需實機比對。原始碼有對應分支仍需逐項實測。

- [Windows 控制項與按鍵](PARITY.md) · [操作驗收步驟](WORKFLOWS.md) · [畫面設計與 DPI](DESIGN.md) · [核心服務及 WebAPI](SERVICES.md)
- 在 native 目錄執行 pwsh -File scripts/parity.ps1，再用 Python 3.10 以上執行 python scripts/inventory.py。CI 會檢查產物、畫面清單和 HTTP 端點差異。上游改動後要重新核對每個動作的實際處理與驗收結果。
- 原版 Windows 的全域熱鍵會匯入為草稿。請在「網路」的「設定全域熱鍵」確認後儲存，之後開啟此工作區會自動註冊。支援 Ctrl 或 Alt 搭配英數字、方向鍵或導覽鍵，也可用 F1 至 F24（F12 除外），可加 Shift。同一熱鍵對應多個動作時會依列表順序執行。
- 這批修改把全域熱鍵的第二、三個位置調整為清除、自動設定。若沿用舊版的逗號分隔快捷鍵清單，請交換這兩個位置以保留原鍵位的功能。

## 並行測試與切換（Windows、Xray）

1. 在新的 `LOCALAPPDATA` 工作區匯入原版設定，先確認活動路由已轉換。原版與 Rust 不可共用監聽埠。原版若使用 10808 和 10809，請先將 Rust 的本機埠改成 17808，保留第二個入口並退出 Rust。
2. 若使用原版的地區資料，將可信的 `geoip.dat` 和 `geosite.dat` 一起複製到該工作區的 `v2rayN-rs/xray-assets`。預設地區的 Xray 驗證和執行都會使用這一對檔案。自選地區仍以已驗證的清單為準。sing-box 另需相符的 SRS 檔。
3. 僅對本人信任的原版執行設定使用 `v2rayn-rs.exe --stage-xray-handoff <原版的binConfigs/config.json>`。本功能只支援所選 VLESS 節點、標準三個出站和兩個本機 mixed 入口。它會核對伺服器與使用者識別碼、調整埠及日誌、驗證核心，再把完整設定另存為 DPAPI 加密的自訂節點。請勿分享原始 JSON。快照不會跟隨原版或 Rust 的路由編輯器更新。
4. 以相同工作區執行 `v2rayn-rs.exe --start-selected`。此參數啟動選中節點，不變更系統代理。分別指定兩個代理測試直連、代理與封鎖行為，確認後才在 Rust 選「自動設定系統代理」。保持原版核心運作以便回退。
5. 如果使用者的 HTTP_PROXY、HTTPS_PROXY 或 ALL_PROXY 是原本的本機 HTTP 代理，可在相同工作區選擇執行 `pwsh -File scripts/network-proxy.ps1 -Action SyncLocal -Port 17808 -CorePid <新核心PID>`。僅同步與舊地址完全相符的值，新程序才會讀取。選「還原先前設定」時會一併還原未被其他程式變更的值。執行前先確認舊核心仍在監聽。

## 0.4.0 操作與限制

本版保留頂部選單、訂閱分組、節點清單、資訊／代理／連線與底部狀態列。右上方可依序切換上下、左右及頁籤。預設不接管網路。此版仍未完整替代官方版本，請以 [Windows 原版對照表](https://github.com/Kenneth0416/v2rayN/blob/rust-native/native/PARITY.md) 查核各入口。數量包含重複控制項，不能當成完成百分比。

### 主要操作

- 在「設定檔」新增、匯入、編輯節點或建立策略組與代理鏈。訂閱更新前保留每組最近一次節點備份。從加密清單或 WebDAV 附加的群組會重新編號，避免被同編號訂閱替換。
- 「說明」提供快捷鍵、外觀、版本查詢、WebDAV 和 Windows 工具。淺色、深色和跟隨系統適用於主視窗。進階面板仍使用淺色，導覽以外的文字多為繁體中文。
- 「設定」可選核心偏好、調整入口、測試與流量統計。sing-box 的連線及策略控制需要啟用本機 API。Xray 統計可選擇開啟，其他本機程式可能讀取或清零計數。
- 自訂測速及延遲測試網址會以明文保存在工作區，測試時傳給 curl。請勿使用含私密金鑰或權杖的網址。
- 「網路」包括系統代理、PAC、全域熱鍵及完整範本。只載入可信的設定和 PAC。狀態列可在管理員模式切換 TUN，未指定 DNS 時，確認視窗會提示暫用 1.1.1.1。命令列啟用仍需指定 DNS 與 --allow-tun。請先在隔離環境驗證。
- 選取正在使用的節點，按 Ctrl+D 可直接編輯。儲存後目前連線沿用舊設定，重新啟動該節點才會套用變更。
- 在「應用程式」頁籤選擇系統字型。PageUp、PageDown 可翻頁，Enter 選取後仍需儲存。移至缺少該字型的電腦時會使用替代字型。
- 「訂閱群組」提供更新後測試、排序及選擇性移除。超過 20,000 個節點的更新會整批取消。開啟單一來源的本次排程時，已到期的來源會在核心停止後更新。
- 主訂閱的請求標頭支援 JSON 字串物件或每行一項，例如 `{"X-Client":"desktop"}`。附加網址與轉換服務不會收到主站標頭。啟用轉換時只處理主訂閱，可信 HTTPS 服務可使用 `?url={0}&target=mixed` 範本。服務會收到完整主訂閱網址，可能包含權杖。
- DPAPI 備份需要原 Windows 使用者環境才能解密。備份前會檢查 JSON 格式和訂閱庫可讀性。

### 替代前的限制

[Windows 原版對照表](https://github.com/Kenneth0416/v2rayN/blob/rust-native/native/PARITY.md) 列出 574 個入口，含重複項。各類已接上及部分支援的數量會隨程式碼重新產生，見對照表開頭的統計。Windows 版可在設定切換硬體加速，關閉後重啟改用 WARP 軟體繪製。若無法開啟，可用 --demo 以預設繪圖模式啟動。不能把已接入的入口數視為驗收通過率。

實際系統代理、TUN、開機啟動、UWP、UAC 和外部 WebDAV 尚未完成端到端驗收。核心設定檢查無法確認遠端節點連線或訂閱更新。區域預置的 DNS 只支援部分原版設定，預設區域使用 UDP，俄羅斯預置只取第一個上游。尚未驗證支援所有語言、核心與資料庫版本。

## 第一次使用

解壓縮整個 ZIP 後執行 v2rayn-rs.exe，保留旁邊的 cores/。從原始碼建置時，執行檔在 dist/。

1. 退出原版後，從「開啟」選擇可信的 guiConfigs/guiNDB.db 副本，或貼上分享連結、匯入 UTF-8 訂閱檔。支援純文字與 Base64，也可開啟 SIP008 JSON（不含外掛）及 WireGuard 多 Peer 的 .conf 檔。匯入不執行設定中的系統指令。每次最多 8 MiB 或 20,000 筆。只會加入成功解析的項目。重複匯入會附加到現有清單。
2. 使用「全部協定」篩選。測試延遲時會直接連線可見節點的 TCP 埠並解析其網域，可取消。延遲無法證明節點認證或外網可用。
3. 選取節點，點擊底部核心名稱切換 Xray 或 sing-box，再按啟動。測試應用程式可設定 HTTP 或 SOCKS5，預設共用 127.0.0.1:17808。本機入口不要求認證。程式預設不改系統代理、DNS 或路由。托盤可顯示視窗、啟停或退出。
4. 按「更多 → 另存加密清單」將完整清單寫入新的 .v2vault。Windows DPAPI 以目前使用者身分加密，需同一帳號環境才能開啟。一般工作區自動儲存新增、修改、移除與順序，另保留上一份快照。按 X 會收至托盤，請用托盤選單結束程式。原始資料庫不會改動。

[進階說明](scripts/README.md)涵蓋 HTTPS 訂閱更新與回退、域名規則、DNS、HTTP 入口、系統代理備份還原及 TUN。解壓縮版請在執行檔旁運行 scripts/ 內的腳本，將文件中的 ./dist/v2rayn-rs.exe 改為 ./v2rayn-rs.exe。若以腳本啟用系統代理，必須在停止核心前執行 Restore。

## 支援範圍

- 支援 SOCKS、HTTP、VMess、VLESS、Trojan、Shadowsocks、Hysteria2、TUIC、WireGuard、AnyTLS、Naive、MASQUE 的常用組合。各核心支援的傳輸與安全選項不同。MASQUE 需要 Xray。Naive 使用隨包附帶的 Cronet。原版停用憑證驗證的節點須重新審核，建議使用可信憑證或憑證釘選。
- 唯讀解析 ProfileItem、ProtoExtra 與 TransportExtra 的已知欄位。直接開啟資料庫只轉換節點。需要連同設定搬移時，請使用「匯入原版 guiConfigs 至獨立視窗」。
- 核心程序使用標準輸入接收設定，Windows Job Object 在主程式退出時回收子程序。系統代理腳本和 TUN 都需要使用者明確啟用。尚未在真實遠端服務、實機 TUN 或實際系統代理變更下驗證。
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

## 從 Windows 版匯入

在「設定檔」選「匯入原版 guiConfigs 至獨立視窗」，選擇同時含 guiNDB.db 和 guiNConfig.json 的資料夾。程式會在本機應用程式資料目錄的 v2rayN-rs-imports 下建立新工作區。每次匯入都會建立獨立副本，不會修改原始資料或預設工作區。也可使用命令列匯入並逐筆執行兩個核心的設定檢查。

~~~powershell
$dest = Join-Path $env:LOCALAPPDATA "v2rayN-test"
./dist/v2rayn-rs.exe --import-config "C:\path\to\guiConfigs" $dest
if ($LASTEXITCODE -eq 0) {
    Start-Process ./dist/v2rayn-rs.exe -Environment @{LOCALAPPDATA=$dest}
}
~~~

- 目的地必須是新目錄。上述 Start-Process 參數適用於 PowerShell 7.4 以上。再次開啟副本時只需執行啟動步驟。
- 匯入保留選中的節點、可轉換的路由與原活動路由，並複製相鄰 bin/srss 下的地區規則。可辨識的 HTTPS 訂閱先停用，手動加入的節點會在訂閱更新時保留。剪貼簿、檔案與 QR 碼可混合加入連結和 HTTPS 訂閱。
- WebDAV 使用 HTTPS。只有按「加密儲存帳密」才將設定保存至目前 Windows 帳戶的 dav-credentials.dpapi，使用「讀取已存設定」載入。「忘記帳密」會移除該檔案。WebDAV 帳密不包含在新建立的工作區備份設定檔中。
- 「設定 → 備份與還原」可產生同一 Windows 帳戶使用的 .v2backup，保存現有節點與已寫入磁碟的偏好、訂閱、路由及範本。單檔最多 128 MiB，合計 768 MiB。還原後開啟獨立工作區，熱鍵先停用。備份不含核心程式或未儲存的編輯草稿，另可選擇原版 ZIP 或以 --import-config 匯入其中 guiConfigs 的設定與 SQLite 資料庫，未匯入其他附檔。
- 原版 DNSItem 會先轉成加密草稿。可在「設定 → DNS 設定 → 相容 DNS 與解析策略」選擇「載入原版 DNS」核對。目前「subscriptions」計數包含本地分組。
- 匯入原版完整配置範本時，Xray 和 sing-box 的一般與 TUN 設定會先存為加密草稿。到「設定 → 完整配置範本」核對後再確認儲存。草稿不會自動啟用。
- 原始 SQLite 快照及 JSON 以目前 Windows 使用者的 DPAPI 保存在 original.dpapi。節點和訂閱庫同樣加密。轉換後的 options.json、routes.json 與規則檔為一般本機檔案，請勿分享工作區。完整 DNS、自訂核心範本、WebDAV、排程與各項平台設定仍有轉換限制。
- 匯入不會啟動核心或變更系統代理。請先關閉佔用相同本機埠的舊核心。選取節點後，用底部系統代理選單或托盤選「自動設定系統代理」或「PAC 模式」。切換使用中的節點或按 F5 重載時會嘗試沿用這次的模式。清除會停用 Windows 手動代理及 PAC，還原則會回復備份。若其他程式已修改設定，還原會中止。
- tls_review 代表原版停用憑證驗證的節點。strict_preview 只在記憶體中測試啟用驗證的設定。請在節點編輯器核對伺服器名稱和憑證後再確認。核心檢查不會測試對外連線。
