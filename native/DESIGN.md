# Windows 介面設計與操作驗收

**三種工作區版面均有對應，但選單層級、分隔線、清單欄位、對話框與部分輸入方式仍有差異。** 下表涵蓋此分支 Windows 版 Views 目錄的 24 份 XAML。比對基準為本分支內的 8.0.6，依原始碼判讀。每列最後一欄都需要雙程式實機複測，尚未判定任何畫面完全相同。細部按鍵與控制項見 [PARITY.md](PARITY.md)。

## 主視窗與監控

| 原版畫面與設計 | Rust 現況與差距 | 對照驗收動作 |
|---|---|---|
| [MainWindow](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml) 初始 1200 × 800、最小寬 800，工具列、可拖動的上下或左右分隔線、頁籤、內嵌提示 | [主視窗](src/desktop.rs) 初始 1200 × 800。[工具列](src/desktop/view.rs) 增設網路、路由、日誌等按鈕。上下監控區預設高 196，左右預設寬 348，兩種分隔線可拖動並雙擊復位，兩種版面分開保存比例，匯入 WPF 的 MainGirdHeight1 與 MainGirdHeight2 | 依序切三種版面，拖動分隔線、縮放、重開，核對尺寸、選中頁與提示位置 |
| [ProfilesView](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml) 分組、搜尋、調欄寬、快速測試、資料表及右鍵選單 | [節點清單](src/desktop/view.rs) 可按欄頭切換升降序，Shift 點擊主機欄頭切換自動寬度。使用虛擬列表，列高 40，可在流量與詳情欄位間切換，延遲與速度合欄 | 依欄排序、調欄寬、跨組搜尋、多選後右鍵，核對焦點、排序與選取範圍 |
| [StatusBarView](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml) 流量、入站、TUN 開關、系統代理與路由下拉、托盤 | [底列](src/desktop/view.rs) 代理按鈕開啟選單，[托盤](src/desktop/tray.rs) 也可切換。TUN 與路由已有各自按鈕，管理員流程仍需驗收 | 用模擬代理後端核對四種模式及選中標記，再比對換路由、切 TUN 所需步驟 |
| [MsgView](../v2rayN/v2rayN.Windows/Views/MsgView.xaml) 過濾、複製、清空、自動更新、跟隨末端及右鍵操作 | [日誌](src/desktop/logs.rs) 可從監控分頁進入，另設頂部入口，需核對清單和右鍵行為 | 暫停後新增訊息、篩選、選取複製、恢復捲動 |
| [ClashProxiesView](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml) 群組與節點雙清單、測試及選用 | [代理](src/desktop/clash.rs) 本機 API 提供四類群組與節點清單，支援 F5 刷新和 Enter 選用，[無端點時](src/desktop/view.rs) 只列核心與活動節點摘要 | 比對無端點、載入中、群組測試、切換失敗及重新整理 |
| [ClashConnectionsView](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml) 主機篩選、排序、中斷、自動欄寬與更新 | [連線](src/desktop/clash.rs) 本機 API 回應上限 2 MiB，虛擬清單支援排序與自動欄寬，匯入 ClashUIItem 的欄位順序、寬度及更新設定，無端點有簡化檢視 | 載入 501 筆合成資料，篩選末筆、中斷單筆及全部，核對排序 |
| [QrcodeView](../v2rayN/v2rayN.Windows/Views/QrcodeView.xaml) QR 圖與內容文字框 | [分享浮層](src/desktop/view.rs) 使用捲動文字及複製按鈕，文字選取體驗需核對 | 以合成長連結測掃碼、部分選取、複製及 Esc 返回 |

## 節點與訂閱

| 原版畫面與設計 | Rust 現況與差距 | 對照驗收動作 |
|---|---|---|
| [AddServerWindow](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml) 分協定表單、核心、GUID、傳輸及安全欄位 | [編輯器](src/desktop/editor.rs) 各協定可直接開啟共用編輯器，TLS 審核增加確認步驟 | 從各協定選單新增，再編輯切換傳輸，核對欄位可見性、預設值與取消 |
| [AddServer2Window](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml) 自訂設定、檔案、日誌和前置埠 | [自訂編輯器](src/desktop/custom.rs) 完整設定與出站分入口，有本機入站限制 | 選檔、編輯、輸入錯誤 JSON、切核心，確認錯誤與草稿保留 |
| [AddGroupServerWindow](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml) 策略、群組、子節點及排序 | [群組建構頁](src/desktop/group.rs) 從策略組或代理鏈進入，取代獨立視窗 | 加入多筆、改順序、移除、取消，核對焦點及重開結果 |
| [ProfilesSelectWindow](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml) 分組、搜尋、可調欄寬選取視窗 | [選取頁](src/desktop/picker.rs) 主視窗內選取，返回路徑不同 | 從路由與群組各呼叫一次，確認取消不改原值 |
| [SubSettingWindow](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml) 訂閱清單、工具列、右鍵新增刪改分享 | [訂閱群組](src/desktop/tools.rs) 有切換來源、剪貼簿加入及移除按鈕，與原清單導覽不同 | 建立三個來源、直接跳到第三筆、分享、刪除並核對選中項 |
| [SubEditWindow](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml) 文字欄位、下拉與開關 | [來源編輯](src/desktop/tools/feeds.rs) 13 個欄位支援逐字編輯、選取與復原，私密欄位遮罩。中文輸入法待驗證 | 只改網址中段、輸入標頭、撤銷、取消，核對資料不外洩 |
| [SubscriptionWorkflowView](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml) 來源列表與代理、測試、移除、排序選項 | [訂閱工作流](src/desktop/tools/feeds.rs) 預設勾選已啟用來源，可多選並依顯示順序執行，單項失敗後繼續 | 選多個模擬來源，核對作用範圍、部分失敗與關閉後的狀態 |

## 設定、路由與維護

| 原版畫面與設計 | Rust 現況與差距 | 對照驗收動作 |
|---|---|---|
| [OptionSettingWindow](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml) 分頁、輸入、切換與儲存取消 | [設定頁](src/desktop/options.rs) 內嵌分類與草稿，選值及輸入元件不同 | 依序 Tab 導覽、填無效埠、取消再開、儲存重啟 |
| [ThemeSettingView](../v2rayN/v2rayN.Windows/Views/ThemeSettingView.xaml) 模式、色票、字級與語言下拉 | [說明 → 外觀](src/desktop/theme.rs) 下拉切換，提供原版 19 色與既有色、8 到 20 級字號及 10 種導覽語言，部分進階頁仍以繁中顯示 | 切深色、系統模式與英文，逐頁檢查混語、截字和重開後外觀 |
| [GlobalHotkeySettingWindow](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml) 五個鍵位欄、重設、儲存和取消 | [網路 → 設定全域熱鍵](src/desktop/tools.rs) 可直接錄製及保存，匯入的隔離工作區不自動註冊 | 比對直接按鍵輸入、重複鍵、衝突提示、重開後註冊狀態 |
| [DNSSettingWindow](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml) 基本 DNS、解析策略與核心設定 | [網路](src/desktop/tools.rs) 與[路由](src/desktop/rules.rs) 分散處理，沒有相同的獨立視窗 | 填直連、遠端和引導解析器，切核心核對錯誤、取消與保存 |
| [FullConfigTemplateWindow](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml) 雙核心分頁及一般、TUN 編輯區 | [設定 → 完整配置範本](src/desktop/templates.rs) 可在兩個核心分頁編輯一般及 TUN 設定，確認後以 Windows DPAPI 保存 | 分別填四份草稿、取消、儲存、重開，檢查是否互相覆寫 |
| [RoutingSettingWindow](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml) 路由清單、匯入、設預設與策略 | [路由規則集](src/desktop/rules/library.rs) 載入草稿和本次套用為不同動作，原活動路由另有標記 | 切換預設、重啟、比對底列與實際使用規則 |
| [RoutingRuleSettingWindow](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml) 規則清單、匯入、排序及網域策略 | [路由頁](src/desktop/rules.rs) 與規則集共用工作區 | 分別用檔案、貼上及模擬網址匯入，確認追加、取代及取消順序 |
| [RoutingRuleDetailsWindow](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml) 出站、節點、協定、入站、網路及埠 | [規則編輯](src/desktop/rules.rs) 內嵌欄位及切換按鈕 | 多選協定與入站，指定節點後返回，檢查空值和停用狀態 |
| [BackupAndRestoreView](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml) 本機與 WebDAV 同頁、連線欄位、結果訊息 | [設定 → 備份與還原](src/desktop/dav.rs) 提供本機 .v2backup 與 HTTPS WebDAV，本機還原經確認後另開工作區，本機快照另見[工作區](src/desktop/workspace.rs) | 使用模擬服務核對覆寫或附加提示、密碼清除與還原範圍 |
| [CheckUpdateView](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml) 代理開關、僅檢查、檢查更新、清單與自動刷新 | [說明 → 檢查更新與核心網站](src/desktop/updates.rs) 可設定查詢代理、元件多選與各別預發版，僅預覽與查詢，不會自動安裝 | 模擬無更新、可更新、斷線，核對版本選擇、進度及離頁行為 |

## 共同驗收條件

- **版面與 DPI**　在同一 Windows 顯示設定下，以 100%、125%、150%、200% 測試兩版，涵蓋 800 寬、預設大小、最大化及跨螢幕移動。檢查選單末端、浮層底部、清單欄頭和儲存按鈕是否有可達路徑。固定尺寸只能指出風險，不能直接判定畫面已截斷。
- **鍵盤與輔助工具**　原版主選單有 AutomationProperties.Name。[Rust 按鈕](src/desktop/view.rs) 多以自繪區塊實作。以 Windows 朗讀程式和 UI Automation 檢查名稱、角色、選取與禁用狀態。全程不用滑鼠測 Tab、Shift+Tab、Enter、Esc、焦點圈和對話框關閉後的焦點還原。
- **元件與配色**　保留原版資訊層級、圖示用途與操作順序。可替換圓角、間距、字體與色票。監控區有固定白底，逐頁核對暗色、高對比、懸停、選中、焦點和停用樣式，確認狀態有文字或圖形提示。
- **判定方式**　每項用相同合成資料記錄兩版起點、觸發手勢、逐步畫面、預設值、最後結果、取消及重開結果。只要多一步、換入口、缺少快捷鍵或持久化結果不同，即記為差異。安全確認若有意保留也需單列。只有兩版同條件實測並保留證據後才能標記一致。
