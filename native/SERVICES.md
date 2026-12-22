# 核心、資料與 Web 服務對照

依 [固定基準](compatibility.json) 及本分支保留的原始碼檢查，Rust 基準為本分支的 native 目錄。下表以服務職責分組，連結指向比對起點。列出的功能均有差異或待驗收項目。未執行真實網路或系統變更測試。桌面入口另見 [Windows 對照表](PARITY.md)。

| 領域 | 原版行為 | Rust 實作與差距 |
|---|---|---|
| 核心選擇 | [Xray、sing-box、mihomo 等核心註冊與更新能力](../v2rayN/ServiceLib/Manager/CoreInfoManager.cs) | [Rust](src/engine.rs) · 提供 Xray、sing-box 兩種執行引擎。未提供 mihomo 執行器。協定同名不代表可啟動同名外部核心 |
| 核心配置 | [依核心產生設定](../v2rayN/ServiceLib/Handler/CoreConfigHandler.cs) | [Rust](src/engine.rs) · 可產生並呼叫兩核心檢查。仍須逐組驗證傳輸、TLS、分流、版本相容性 |
| 程序生命週期 | [啟停、切換與重載](../v2rayN/ServiceLib/Manager/CoreManager.cs) | [Rust](src/desktop/tools.rs) · 先驗證再啟動，子程序透過 Windows Job 回收。重載失敗後恢復與異常退出需實測 |
| 協定分享 | [依協定解析與輸出分享連結](../v2rayN/ServiceLib/Handler/Fmt/FmtHandler.cs) | [Rust](src/protocols.rs) · 支援 VMess、VLESS、SS、SOCKS、HTTP、Trojan、Hysteria2、TUIC、WireGuard、AnyTLS、Naive、MASQUE 等常用組合。需逐欄比對匯入再匯出結果 |
| 整批匯入 | [辨識原生資料、分享連結、自訂設定與出站](../v2rayN/ServiceLib/Handler/Data/ConfigDbHandler.cs) | [Rust](src/desktop/batch.rs) · 支援文字及 Base64 分享連結、基本 SIP008 JSON 與 WireGuard 多 Peer 設定檔，檔案限制 UTF-8 和 8 MiB。自訂 JSON 需改走專用編輯器 |
| Clash 設定 | [辨識完整 Clash 設定](../v2rayN/ServiceLib/Handler/Fmt/ClashFmt.cs) | [Rust](src/desktop/custom.rs) · 未找到相同 YAML 匯入及 mihomo 執行流程 |
| 自訂 JSON | [區分完整設定與單獨出站](../v2rayN/ServiceLib/Handler/Fmt/SingboxFmt.cs) | [Rust](src/protocols/custom_config.rs) · 另有完整設定、出站及前置埠流程，自訂入站限回環介面。應比對未知欄位及檔案引用 |
| 群組 | [管理策略組與代理鏈](../v2rayN/ServiceLib/Manager/GroupProfileManager.cs) | [Rust](src/groups.rs) · 支援群組解析，另有手動選擇、測速及代理鏈編輯。未證實所有巢狀與循環情境一致 |
| 配置儲存 | [讀寫原生 JSON 設定](../v2rayN/ServiceLib/Handler/Data/ConfigTextHandler.cs) | [Rust](src/desktop/options/import.rs) · 轉換入口、介面、代理、核心偏好及部分測試參數。無法辨識的選項可能回落預設值 |
| 資料庫 | [原生 SQLite 表及設定資料操作](../v2rayN/ServiceLib/Handler/Data/ConfigDbHandler.cs) | [Rust](src/desktop/migration.rs) · 唯讀快照、獨立匯入，DPAPI 保存原始快照。原資料庫無雙向同步，原本能讀回不等於每個欄位都生效 |
| 目前工作區 | [追蹤目前設定與節點](../v2rayN/ServiceLib/Manager/AppManager.cs) | [Rust](src/desktop/workspace.rs) · 可還原選取、佈局、核心和清單。未儲存變更會消失，須驗證關閉、重開與崩潰恢復 |
| 訂閱來源 | [來源管理及更新](../v2rayN/ServiceLib/Handler/SubscriptionHandler.cs) | [Rust](src/desktop/tools/manual.rs) · 手動匯入可混合 HTTPS 來源與分享連結。HTTP 訂閱未對齊，從原始資料庫轉入的來源預設停用 |
| 訂閱更新 | [訂閱更新及後續操作](../v2rayN/ServiceLib/Handler/SubscriptionWorkflowHandler.cs) | [Rust](src/desktop/tools/feeds.rs) · 有過濾、附加網址、轉換及更新後測試排序。需比對失敗回退、附加來源與手動節點保留 |
| 例行工作 | [訂閱、地區資料及版本檢查排程](../v2rayN/ServiceLib/Manager/TaskManager.cs) | [Rust](src/desktop/tools.rs) · 自動訂閱依選取來源與執行狀態觸發。未完整重建全部背景排程 |
| 路由 | [路由清單、活動組與規則](../v2rayN/ServiceLib/Handler/Data/ConfigDbHandler.cs) | [Rust](src/desktop/rules/library.rs) · 標準規則集可匯入並標記活動組，第一條啟用的萬用規則轉成預設出口，保留後續 DNS 規則，無法完整解析的組會略過。自訂路徑與指定本機節點的規則須另核對 |
| 區域資源 | [更新 Geo 資源](../v2rayN/ServiceLib/Services/UpdateService.cs) | [Rust](src/desktop/rules/region_assets.rs) · 區域清單有雜湊檢查，匯入可另複製標準目錄的 .srs。須驗證缺檔與離線更新 |
| DNS | [依核心與運作模式生成 DNS](../v2rayN/ServiceLib/Handler/CoreConfigHandler.cs) | [Rust](src/network.rs) · 有 DNS、Hosts、分流及 TUN 設定。匯入時將原版 DNSItem 支援的欄位存為加密草稿。可在相容 DNS 頁選擇載入，尚未完整支援原版區域預設 |
| 完整範本 | [管理 FullConfigTemplateItem](../v2rayN/ServiceLib/Handler/Data/ConfigDbHandler.cs) | [Rust](src/desktop/templates.rs) · 可編輯雙核心與不同模式範本。原版資料庫匯入獨立加密草稿，確認信任並儲存後才套用 |
| 驗證憑證 | [憑證資料管理](../v2rayN/ServiceLib/Manager/CertPemManager.cs) | [Rust](src/profile.rs) · 部分憑證與釘選欄位可轉入。原節點略過 TLS 驗證時需另行確認，無法直接沿用該操作 |
| 系統代理 | [平台代理操作](../v2rayN/ServiceLib/Handler/SysProxy) | [Rust](src/desktop/tools.rs) · Windows 透過 PowerShell 7 控制，備份及衝突防護會影響切換結果。需檢查其他程式變更、既有 PAC、退出還原 |
| PAC | [本機 PAC 服務](../v2rayN/ServiceLib/Manager/PacManager.cs) | [Rust](src/desktop/tools/pac.rs) · 回環服務支援內建或自選文件。需驗證相同網域的實際決策及連接埠回收 |
| 管理員與 TUN | [提權與核心運作](../v2rayN/ServiceLib/Manager/CoreAdminManager.cs) | [Rust](src/desktop/system.rs) · 支援 Windows 提權入口。管理員可從狀態列切換 TUN，命令列仍需 --allow-tun。匯入支援相容橋接與完整私有網段排除 |
| 開機啟動 | [設定系統自動啟動](../v2rayN/ServiceLib/Handler/AutoStartupHandler.cs) | [Rust](src/desktop/options/startup.rs) · Windows 有啟動選項，匯入不會直接修改系統。需登入後驗收 |
| 測速 | [延遲、下載及綜合測試](../v2rayN/ServiceLib/Services/SpeedtestService.cs) | [Rust](src/desktop/diagnostic.rs) · 有 TCP、真實延遲、下載、UDP 與 IP 診斷。成功解析配置不代表遠端連線成功 |
| 流量統計 | [核心流量及統計資料](../v2rayN/ServiceLib/Manager/StatisticsManager.cs) | [Rust](src/desktop/options/usage.rs) · 有本機統計與歷史紀錄。舊 ServerStatItem 未隨工作區還原，需比對累計及重設 |
| Clash 控制 | [透過核心 API 操作代理及連線](../v2rayN/ServiceLib/Manager/ClashApiManager.cs) | [Rust](src/desktop/clash.rs) · 可透過本機 API 管理部分 sing-box 功能。未提供相同的 Web 管理服務 |
| WebDAV | [遠端備份、檢查及還原](../v2rayN/ServiceLib/Manager/WebDavManager.cs) | [Rust](src/desktop/dav.rs) · 端點操作針對 DPAPI 工作區，含節點、佈局及核心。未提供原版完整備份通用還原，跨帳號不可直接解密 |
| 版本更新 | [版本查詢、下載與更新](../v2rayN/ServiceLib/Services/UpdateService.cs) | [Rust](src/desktop/updates.rs) · 頁面比較最近十個發行版本，定時查詢限此頁。核心安裝另經腳本與相容性檢查，未達原版更新流程 |

## 原版 WebAPI 的 HTTP 合約

下列清單來自原版 WebAPI/Api 中直接註冊的 HTTP 方法和路徑。Rust 版未找到對應的管理服務，所有列均標為缺少。桌面按鈕、PAC 伺服器、核心控制 API 均無法直接取代這些 HTTP 合約。這是獨立的 Web 產品範圍，未併入 Windows 控制項數量。

驗收須逐條比對授權、輸入格式、狀態碼、回應資料、錯誤結果及副作用。事件串流另測訂閱、斷線、重連與結束。

| 方法 | 原版路徑與定義 | Rust HTTP 入口 |
|---|---|---|
| GET | [`/api/health`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L19) | 缺少 |
| GET | [`/api/status`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L21) | 缺少 |
| GET | [`/api/operations`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L22) | 缺少 |
| GET | [`/api/logs`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L23) | 缺少 |
| GET | [`/api/logs/page`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L25) | 缺少 |
| DELETE | [`/api/logs`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L27) | 缺少 |
| GET | [`/api/editor-options`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L36) | 缺少 |
| GET | [`/api/subscriptions`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L43) | 缺少 |
| POST | [`/api/subscriptions`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L45) | 缺少 |
| PUT | [`/api/subscriptions/{id}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L52) | 缺少 |
| DELETE | [`/api/subscriptions/{id}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L57) | 缺少 |
| GET | [`/api/subscriptions/{id}/share`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L62) | 缺少 |
| POST | [`/api/subscriptions/update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L69) | 缺少 |
| POST | [`/api/subscriptions/{id}/update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L74) | 缺少 |
| GET | [`/api/profile-groups`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L83) | 缺少 |
| PUT | [`/api/profile-groups/current`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L85) | 缺少 |
| POST | [`/api/profile-groups/generate/all`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L87) | 缺少 |
| POST | [`/api/profile-groups/generate/regions`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L89) | 缺少 |
| GET | [`/api/profiles`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L92) | 缺少 |
| GET | [`/api/profiles/{id}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L94) | 缺少 |
| POST | [`/api/profiles/import`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L101) | 缺少 |
| POST | [`/api/profiles`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L103) | 缺少 |
| PUT | [`/api/profiles/{id}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L105) | 缺少 |
| DELETE | [`/api/profiles`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L111) | 缺少 |
| POST | [`/api/profiles/copy`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L113) | 缺少 |
| POST | [`/api/profiles/move-to-group`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L115) | 缺少 |
| POST | [`/api/profiles/move`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L117) | 缺少 |
| POST | [`/api/profiles/sort`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L119) | 缺少 |
| POST | [`/api/profiles/deduplicate`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L121) | 缺少 |
| DELETE | [`/api/profiles/invalid-test-results`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L123) | 缺少 |
| POST | [`/api/profiles/export`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L125) | 缺少 |
| POST | [`/api/profiles/{id}/select`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L127) | 缺少 |
| POST | [`/api/profiles/{id}/latency`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L129) | 缺少 |
| POST | [`/api/speedtests`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L131) | 缺少 |
| DELETE | [`/api/speedtests`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L133) | 缺少 |
| POST | [`/api/latency/stop`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L134) | 缺少 |
| GET | [`/api/settings`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L139) | 缺少 |
| PUT | [`/api/settings/apply`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L140) | 缺少 |
| PUT | [`/api/settings/inbound`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L142) | 缺少 |
| PUT | [`/api/settings/core`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L144) | 缺少 |
| PUT | [`/api/settings/application`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L146) | 缺少 |
| PUT | [`/api/settings/speedtest`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L148) | 缺少 |
| PUT | [`/api/settings/core-types`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L150) | 缺少 |
| PUT | [`/api/settings/routing`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L152) | 缺少 |
| GET | [`/api/settings/webdav`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L154) | 缺少 |
| PUT | [`/api/settings/webdav`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L155) | 缺少 |
| GET | [`/api/settings/dns/simple`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L158) | 缺少 |
| PUT | [`/api/settings/dns/simple`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L159) | 缺少 |
| GET | [`/api/settings/dns/profiles`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L161) | 缺少 |
| PUT | [`/api/settings/dns/profiles/{coreType}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L162) | 缺少 |
| GET | [`/api/settings/dns/editor-options`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L164) | 缺少 |
| GET | [`/api/settings/dns/defaults`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L165) | 缺少 |
| GET | [`/api/settings/routing-profiles`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L167) | 缺少 |
| POST | [`/api/settings/routing-profiles`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L168) | 缺少 |
| PUT | [`/api/settings/routing-profiles/{id}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L170) | 缺少 |
| DELETE | [`/api/settings/routing-profiles/{id}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L172) | 缺少 |
| POST | [`/api/settings/routing-profiles/{id}/activate`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L174) | 缺少 |
| GET | [`/api/settings/routing-profiles/{id}/rules`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L176) | 缺少 |
| PUT | [`/api/settings/routing-profiles/{id}/rules`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L178) | 缺少 |
| POST | [`/api/settings/routing-profiles/{id}/rules/import`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L180) | 缺少 |
| POST | [`/api/settings/routing-profiles/{id}/rules/import-url`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L182) | 缺少 |
| DELETE | [`/api/settings/routing-profiles/{id}/rules/{ruleId}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L184) | 缺少 |
| POST | [`/api/settings/routing-profiles/{id}/rules/move`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L186) | 缺少 |
| POST | [`/api/settings/routing-profiles/import`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L188) | 缺少 |
| GET | [`/api/settings/core-templates`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L191) | 缺少 |
| PUT | [`/api/settings/core-templates/{coreType}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L193) | 缺少 |
| POST | [`/api/settings/regional-presets/{preset}`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L195) | 缺少 |
| DELETE | [`/api/statistics`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L197) | 缺少 |
| POST | [`/api/backup/webdav/check`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L199) | 缺少 |
| POST | [`/api/backup/webdav`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L200) | 缺少 |
| POST | [`/api/backup/webdav/restore`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L201) | 缺少 |
| GET | [`/api/backup/download`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L203) | 缺少 |
| POST | [`/api/backup/restore`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L210) | 缺少 |
| GET | [`/api/core-updates`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L229) | 缺少 |
| GET | [`/api/web-updates`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L231) | 缺少 |
| GET | [`/api/web-updates/check`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L233) | 缺少 |
| POST | [`/api/web-updates/update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L235) | 缺少 |
| GET | [`/api/core-updates/progress`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L239) | 缺少 |
| PUT | [`/api/core-updates/settings`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L241) | 缺少 |
| POST | [`/api/core-updates/batch`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L243) | 缺少 |
| GET | [`/api/core-updates/{coreType}/check`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L247) | 缺少 |
| POST | [`/api/core-updates/{coreType}/update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L249) | 缺少 |
| GET | [`/api/core/xray/check-update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L254) | 缺少 |
| POST | [`/api/core/xray/update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L256) | 缺少 |
| POST | [`/api/core/geo/update`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L261) | 缺少 |
| POST | [`/api/core/start`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L267) | 缺少 |
| POST | [`/api/core/stop`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L269) | 缺少 |
| POST | [`/api/core/restart`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L271) | 缺少 |
| GET | [`/api/events`](../v2rayN/v2rayN.WebAPI/Api/WebApiEndpoints.cs#L277) | 缺少 |
| POST | [`/api/auth/login`](../v2rayN/v2rayN.WebAPI/Api/WebAuthEndpoints.cs#L10) | 缺少 |
| POST | [`/api/auth/logout`](../v2rayN/v2rayN.WebAPI/Api/WebAuthEndpoints.cs#L29) | 缺少 |
| POST | [`/api/auth/sse-ticket`](../v2rayN/v2rayN.WebAPI/Api/WebAuthEndpoints.cs#L35) | 缺少 |
| GET | [`/api/setup/status`](../v2rayN/v2rayN.WebAPI/Api/WebSetupEndpoints.cs#L9) | 缺少 |
| POST | [`/api/setup`](../v2rayN/v2rayN.WebAPI/Api/WebSetupEndpoints.cs#L16) | 缺少 |
