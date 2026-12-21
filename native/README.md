# v2rayN-rs · Windows x64 開發預覽

非官方 Rust + GPUI 客戶端。此分支保留原版 .NET 原始碼供比對，Rust 工程在 native/。授權沿用倉庫的 GPL-3.0，外部核心依各自授權使用。請勿將個人資料庫、核心設定或訂閱資訊提交至 Git。

## 本機使用

在 native 目錄以 PowerShell 7 執行，需要 Rust stable MSVC、Visual Studio C++ Build Tools 和 Windows SDK。

~~~powershell
./build.ps1
./dist/v2rayn-rs.exe
~~~

首次建置會抓取鎖定版本的官方 Windows x64 壓縮檔，核對 SHA-256，執行單元測試、核心設定檢查及本機雙向傳輸測試。快取存在時可使用 ./build.ps1 -Offline。發行最佳化建置加 -Release。執行檔和旁邊的 cores 目錄須一起保留。

1. 開啟可信任的 guiConfigs/guiNDB.db 副本。建議退出原程式後複製。只讀取 ProfileItem，無需提供帳密給開發者。
2. 選取節點，按右上角 Xray 或 sing-box 名稱可切換核心，再按啟動。
3. 在測試應用程式單獨指定 SOCKS5 127.0.0.1:17808。此埠只監聽本機，無驗證，需確保埠可用。停止後清除該應用程式的代理設定。

支援基本 SOCKS5、HTTP 代理、VLESS UUID TCP+TLS 和 Trojan TCP+TLS。只啟用單節點，不載入原版全域分流、DNS、訂閱、TUN、鏈式代理或系統設定。Reality、WS、Vision、進階傳輸與部分帶額外欄位的節點可能被拒絕。TLS 維持驗證。執行中狀態只表示程序存在。資料庫欄位不符時會拒絕讀取。

核心執行期間，系統暫存目錄會有包含該節點憑證的明文 JSON。正常停止會刪除，異常終止可能留下檔案和核心程序。請先用測試節點。尚未完成正式環境的權限隔離與異常回收。

## 持續跟進上游

- origin 指向個人 fork，upstream 指向 2dust/v2rayN。master 保留上游版本，rust-native 上只改 native/ 與獨立 CI。新 clone 若沒有 upstream，先執行 git remote add upstream https://github.com/2dust/v2rayN.git。
- ./compatibility.ps1 -Audit 比較官方穩定版、master SHA 和兩個核心的最新穩定版。有差異會以非零狀態結束，供維護者檢查。這不會自動安裝新版。GitHub Actions 需在 fork 啟用，工作流程由本分支對應路徑的 push 或 PR 觸發，沒有背景排程。
- git fetch upstream master --tags 後，在新維護分支比對 compatibility.json 的 head 與 upstream/master。若本機是淺層 clone，合併前先補齊歷史。重點看 ServiceLib 的 EConfigType、ProfileItem、SqliteHelper、CoreInfoManager 和核心設定生成程式。先加入匿名化回歸測試，再調整 profile.rs 與 engine.rs。合併 C# 更新不會自動移植功能。
- 核心升級一次只改一列 tag、asset、sha256，對照官方發行頁核實雜湊和破壞性變更。執行 ./build.ps1、cargo fmt --check、cargo clippy --all-targets --locked -- -D warnings，在有桌面的電腦執行 ./dist/v2rayn-rs.exe --ui-smoke。新核心須新增獨立設定生成、檢查與啟動命令及測試。驗證完才更新基準並合併。若失敗，回復上一個已驗證提交並重新建置。
- --check-cores 對四種合成設定各跑 Xray run -test 與 sing-box check。--smoke 在隨機本機埠使用 SOCKS5 用戶端及模擬 HTTP CONNECT 上游，測試兩個核心的 ping/pong 和連接埠回收。此測試並未接入公網節點。

## 研究紀錄

| 對照專案 | 檢查結果與決策 |
|---|---|
| [2dust/v2rayN](https://github.com/2dust/v2rayN) 7.25.6 → c7d4106 (8.0.6) | ProfileItem 差異只有 Serializable 標記，EConfigType 沒變。CoreInfoManager 新增 Git refs 來源。分開追蹤資料格式、核心版本與上游開發進度。 |
| [v2rayN-R](https://github.com/ds0chic/v2rayn-r-flclash-rust) 2a31c9c | Flutter 介面，以 7.25.4 為基準。core_adapters 處理監控，程序管理另置。後續應將 Session 移至獨立服務並加上 Windows Job Object。 |
| [Xrose](https://github.com/zuoxinyu/xrose) 6ad27d8 | 將 app、core、CLI 分開，使用自帶 GPUI 修訂版，核心有獨立 adapters。此版先用 crates.io GPUI 與虛擬清單，減少需要同步的上游分支。 |

下一階段優先做真實版本的匿名資料庫樣本、ProtoExtra / TransportExtra 解析、Reality 與訂閱匯入，再補分流、DNS、托盤、更新回退和 TUN 權限服務。
