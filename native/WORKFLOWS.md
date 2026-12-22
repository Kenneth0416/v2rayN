# Windows 主視窗操作驗收表

基準為本分支的 WPF 與 Rust GPUI 原始碼。這份表補充 [逐控制項對照](PARITY.md)，特別檢查多個操作連起來後的差異。「同鍵」和「同入口」僅表示程式有相應分支。以下情境皆待兩個程式並排執行驗收，不能據此宣告操作一致。

## 啟動、版面與托盤

| 原版入口及結果 | Rust 目前行為 | 對齊驗收條件 |
|---|---|---|
| [啟動](../v2rayN/ServiceLib/ViewModels/MainWindowViewModel.cs#L321) → 初始化核心、任務、清單 → Reload | [啟動](src/desktop/workspace.rs#L72) → 復原工作區、原選中節點及可用路由，核心保持停止 | 一般重開與首次隔離匯入分開測。比對核心狀態、使用中節點、代理模式、路由和排程。首次匯入仍須避免接管網路 |
| [主視窗](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L390) → 切換三種版面，部分頁籤受 ShowClashUI 控制 | [右上方版面按鈕](src/desktop/view.rs#L568) → 上下、左右、頁籤。資訊、代理、連線由 [頁籤列](src/desktop/view.rs#L332) 建立 | 三種版面各比對頁籤顯隱、分割比例、縮放、目前選取列和重啟後的位置 |
| [按視窗 X](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L195) → 取消關閉並隱藏 | [關閉時隱藏](src/desktop/tray.rs)，托盤或視窗控制代碼不可用時回退為關閉 | **阻斷替代**。按 X 後托盤、核心與代理須保持，僅明確結束時退出 |
| [左擊托盤圖示](../v2rayN/ServiceLib/ViewModels/StatusBarViewModel.cs#L130) → 切換顯示與隱藏 | [托盤選單 → 顯示主視窗](src/desktop/tray.rs#L48)，已處理托盤左擊切換 | 視窗已開、已隱藏、最小化三種狀態各左擊兩次，比對焦點與工作列 |
| [托盤選單](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L114) → 四種系統代理、貼上、掃描、更新、複製命令、退出 | [托盤](src/desktop/tray.rs#L22) 有相應選項，另有啟停核心、還原與開啟目錄。更新標示為選取的訂閱 | 比對選單次序、勾選狀態、更新涵蓋的群組、關閉視窗後的可用性與退出清理 |

## 伺服器清單與編輯

| 原版入口及結果 | Rust 目前行為 | 對齊驗收條件 |
|---|---|---|
| [設定檔 → 各協定專用選項](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L92) | [設定檔 → 各協定](src/desktop/view.rs#L691) 可直接開啟 12 種協定的編輯器。由其他頁按設定檔先返回清單 | 各協定從相同位置直接開啟對應表單，檢查預設欄位、確認、取消、重開後的資料 |
| [設定檔 → 貼上、螢幕掃描、圖片](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L60) 排在前面 | [設定檔彈窗](src/desktop/view.rs#L691) 前三項已依序列出貼上、螢幕掃描、圖片，另有資料庫和工作區 | 比對順序與項目名稱。混合貼上有效、重複、失敗連結，核對群組、數量及錯誤提示 |
| [清單選取](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L184) → SelectedItems | [Ctrl 點選與 Shift 範圍選取](src/desktop/actions.rs#L160) 以可見列及上次選取列運算。Shift 加方向鍵被提前忽略 | 依序選第 2 列、Shift 點第 5 列、再點第 3 列並保持 Shift。比對選取錨點、Ctrl 取消、Shift 方向鍵、篩選後批次操作 |
| [雙擊節點](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L193) → 依設定啟用或編輯 | [同入口](src/desktop/view.rs#L292)，但 [執行中限制編輯](src/desktop/actions.rs#L224) | 開關雙擊啟用選項，分別在核心停止、執行中測試。核對一般選取與使用中節點不混淆 |
| [按欄標題排序](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L204) → 依欄位派送 | [表頭](src/desktop/view.rs) 支援協定、名稱、位址、埠、傳輸、TLS、分組及 TCP 延遲，限目前可見列 | 逐欄測升序、降序、空值、選取與目前節點是否保持，另測群組內排序 |
| [篩選框 Enter](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L317) → 更新清單 | [搜尋輸入](src/desktop/actions.rs#L107) 每次按鍵刷新，Enter、Esc 結束輸入 | 逐字輸入、中文組字、貼上、清空、Esc 比對刷新時機及焦點 |
| 原版編輯後依節點清單資料庫重載 | [編輯完成](src/desktop/actions.rs#L196) 保留群組與篩選，變更交由[工作區](src/desktop/workspace.rs)自動加密保存 | **阻斷替代**。在特定群組及篩選下新增、修改、刪除後重開，不應要求額外儲存步驟。核對排序及當前群組 |

## 狀態列與快捷鍵

| 原版入口及結果 | Rust 目前行為 | 對齊驗收條件 |
|---|---|---|
| [底部 TUN 開關](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L49) | [獨立 TUN 按鈕](src/desktop/tun_mode.rs) 檢查管理員權限，確認後切換並驗證核心 | **阻斷替代**。從同一位置切換，檢查提權取消、啟動失敗、回復與重開 |
| [底部系統代理下拉選單](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L77) → 清除、自動、不變更、PAC | [底部按鈕 → 彈窗](src/desktop/view.rs#L679) 含四種模式、還原及更多。 [自動或 PAC](src/desktop/tools.rs#L598) 必要時啟動選中節點 | 四模式兩兩切換，核對 Windows 實際設定、托盤、F5、切換節點和退出。特別區分清除與還原，測試埠衝突時不可接管別的核心 |
| [底部路由下拉選單](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L88) | [底部路由選單](src/desktop/rules/quick.rs) 驗證設定後切換，完整自訂或相容橋接仍需先停核心 | 下拉直接切換兩組路由，核對作用中的規則、失敗回退以及重啟後狀態 |
| [按下執行中伺服器或資訊文字](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml.cs#L15) → TestServerAvailability | [狀態文字](src/desktop/view.rs#L637) 未見相應按下事件。清單另有測速 | 選中 A、執行 B 時按狀態文字，確認目標是 B，核對結果位置與重複觸發 |
| [主視窗 Ctrl+V、Ctrl+S、F5](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L213) | [同鍵](src/desktop/actions.rs#L4)，[頁面與輸入焦點](src/desktop/actions.rs#L107) 限制不同 | 在清單、搜尋框、設定頁、彈窗分別執行。文字框貼上不得建立節點，核對 F5 的實際作用對象 |
| [清單鍵盤](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L223) → Ctrl+A/C/D/F、Ctrl+O/R/T/E、Enter、Delete、Backspace、T/U/D/B、Esc | [對應鍵表](src/desktop/actions.rs#L3) 有全選、複製、編輯、分享、四項測試、啟用、刪除、移動、停止 | 單選、多選、無選取、非清單焦點各跑一輪，核對剪貼簿、確認框、測試範圍、重複按鍵及中止結果 |
| [全域熱鍵 ShowForm](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L182) 切換主視窗，另四鍵切換代理 | [顯示主視窗](src/desktop.rs#L360) 切換顯示與隱藏，另四鍵已派送。 [註冊](src/desktop/hotkeys.rs) 支援保存，工作區啟動時還原已確認的設定。原版匯入先讀取草稿，儲存後才註冊 | 重開後測註冊是否保留、衝突提示、重設、連按兩次顯示鍵、與系統代理選單狀態同步 |

## 驗收方式

以兩份相同的合成資料在各自獨立的 Windows 測試環境執行。資料至少包括兩個群組、五個可區分的節點、兩組路由及可控的本機代理端點。系統代理、TUN 與全域熱鍵測試需使用可回復的隔離桌面。每一項記下兩版提交、起始狀態、逐步按鍵與滑鼠位置、畫面結果、核心與持久化結果。相同入口、相同步驟及相同可觀察結果均有證據後才列為通過。需要多按一次按鈕、改用命令列或多一次手動儲存，仍屬操作差異。
