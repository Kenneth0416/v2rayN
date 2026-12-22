# v2rayN Windows 功能對照

比較此分支保留的 Windows WPF 原始碼和 native Rust 桌面版。每列對應原版的一個入口、控制項或按鍵處理位置。同一個操作在不同視窗可有不同狀態，列數不能換算為完成百分比。

在 native 目錄執行 <code>pwsh -File scripts/parity.ps1</code> 重新生成，加入 <code>-Check</code> 只比對文件。腳本會檢查對照表中的 Rust 實作片段，新增的原版名稱預設為待做。原版行號以本分支內檔案為準。

**已接上** 表示核心操作已有對應程式路徑。**部分** 表示只支援子集、使用不同入口或有行為差異。**待做** 表示未確認有相對應的完整入口。狀態來自原始碼審核，仍需互動測試驗證。

涵蓋 Windows Views 的 MenuItem、menu 前綴控制項、具名設定與操作控制項、輸入元件、C# 鍵盤處理及全域熱鍵列舉。標題優先使用繁中資源，再使用 ViewModel 綁定或控制項類型。排除純排版、說明、非操作圖示，以及僅阻斷原生按鍵的 NotACommand 綁定。動態網站選單以建立位置列一次。未涵蓋 Avalonia、WebAPI 與未公開在視窗的內部選項。

| 類別 | 已接上 | 部分 | 待做 | 合計 |
|---|---:|---:|---:|---:|
| 快捷鍵 | 43 | 1 | 0 | 44 |
| 全域熱鍵 | 0 | 5 | 0 | 5 |
| 選單 | 89 | 54 | 0 | 143 |
| 設定與操作 | 213 | 169 | 0 | 382 |

## 快捷鍵

### [AddGroupServerWindow.xaml.cs](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ctrl-a (Key.A)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L90) | AddGroupServerWindow_PreviewKeyDown · lstChild.SelectAll() | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |
| [t (Key.T)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L99) | AddGroupServerWindow_PreviewKeyDown · MoveServer(EMove.Top) | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |
| [u (Key.U)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L103) | AddGroupServerWindow_PreviewKeyDown · MoveServer(EMove.Up) | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |
| [d (Key.D)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L107) | AddGroupServerWindow_PreviewKeyDown · MoveServer(EMove.Down) | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |
| [b (Key.B)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L111) | AddGroupServerWindow_PreviewKeyDown · MoveServer(EMove.Bottom) | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |
| [delete (Key.Delete)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L115) | AddGroupServerWindow_PreviewKeyDown · ChildRemoveAsync() | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |
| [backspace (Key.Back)](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml.cs#L116) | AddGroupServerWindow_PreviewKeyDown · ChildRemoveAsync() | 已接上 | [group](src/desktop/group.rs) · 成員選取、移動與刪除 |

### [ClashProxiesView.xaml.cs](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [f5 (Key.F5)](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml.cs#L38) | ProxiesView_KeyDown · ProxiesReload() | 已接上 | [clash](src/desktop/clash.rs) · 重新讀取本機 API 群組與模式，保留仍有效的群組及節點焦點 |
| [enter (Key.Enter)](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml.cs#L42) | ProxiesView_KeyDown · SetActiveProxy() | 已接上 | [clash](src/desktop/clash.rs) · 右鍵選取、雙擊或 Enter 切換目前 Selector 的有效成員，其他群組不送切換命令 |

### [MainWindow.xaml.cs](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ctrl-v (Key.V)](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L219) | MainWindow_PreviewKeyDown · AddServerViaClipboardAsync() | 已接上 | [actions](src/desktop/actions.rs) · 主清單貼上直接加入目前分組，文字欄保留貼上，空白剪貼簿不執行 |
| [ctrl-s (Key.S)](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L228) | MainWindow_PreviewKeyDown · ScanScreenTaskAsync() | 已接上 | [tray](src/desktop/tray.rs) · 暫隱 Windows 主視窗、掃描螢幕 QR 後恢復，搜尋列有焦點時也可使用 |
| [f5 (Key.F5)](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L235) | MainWindow_PreviewKeyDown · Reload() | 已接上 | [actions](src/desktop/actions.rs) · 重新載入核心 |

### [ProfilesSelectWindow.xaml.cs](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ctrl-a (Key.A)](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml.cs#L108) | LstProfiles_PreviewKeyDown · menuSelectAll_Click(null, null) | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |
| [enter (Key.Enter)](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml.cs#L116) | LstProfiles_PreviewKeyDown · SelectFinish() | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |
| [enter (Key.Enter)](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml.cs#L146) | TxtServerFilter_PreviewKeyDown · RefreshServers() | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |

### [ProfilesView.xaml.cs](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ctrl-a (Key.A)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L227) | LstProfiles_PreviewKeyDown · menuSelectAll_Click(null, null) | 已接上 | [actions](src/desktop/actions.rs) · 全選 |
| [ctrl-c (Key.C)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L231) | LstProfiles_PreviewKeyDown · Export2ShareUrlAsync(false) | 已接上 | [actions](src/desktop/actions.rs) · 依清單順序複製可分享的選取項，略過無法轉換者，使用 Windows 換行 |
| [ctrl-d (Key.D)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L235) | LstProfiles_PreviewKeyDown · EditServerAsync() | 部分 | [actions](src/desktop/actions.rs) · 可編輯活動節點，保留目前連線並提示下次啟動時套用，未自動重載 |
| [ctrl-f (Key.F)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L239) | LstProfiles_PreviewKeyDown · ShareServerAsync() | 已接上 | [actions](src/desktop/actions.rs) · 顯示選中節點的 QR 碼及唯讀分享內容，無法產生分享連結時顯示原因，Esc 關閉 |
| [ctrl-o (Key.O)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L243) | LstProfiles_PreviewKeyDown · ServerSpeedtest(ESpeedActionType.Tcping) | 已接上 | [actions](src/desktop/actions.rs) · 僅測試選取項目，空選取不啟動。測試端點及排程差異見選單 |
| [ctrl-r (Key.R)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L247) | LstProfiles_PreviewKeyDown · ServerSpeedtest(ESpeedActionType.Realping) | 已接上 | [actions](src/desktop/actions.rs) · 僅測試選取項目，空選取不啟動。測試端點及排程差異見選單 |
| [ctrl-t (Key.T)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L251) | LstProfiles_PreviewKeyDown · ServerSpeedtest(ESpeedActionType.Speedtest) | 已接上 | [actions](src/desktop/actions.rs) · 僅測試選取項目，空選取不啟動。測試端點及排程差異見選單 |
| [ctrl-e (Key.E)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L255) | LstProfiles_PreviewKeyDown · ServerSpeedtest(ESpeedActionType.Mixedtest) | 已接上 | [actions](src/desktop/actions.rs) · 綜合測試使用所有可見節點，排程差異見選單 |
| [enter (Key.Enter)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L264) | LstProfiles_PreviewKeyDown · SetDefaultServer() | 已接上 | [actions](src/desktop/actions.rs) · 設為使用中 |
| [delete (Key.Delete)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L269) | LstProfiles_PreviewKeyDown · RemoveServerAsync() | 已接上 | [actions](src/desktop/actions.rs) · 刪除 |
| [backspace (Key.Back)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L270) | LstProfiles_PreviewKeyDown · RemoveServerAsync() | 已接上 | [actions](src/desktop/actions.rs) · 刪除 |
| [t (Key.T)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L274) | LstProfiles_PreviewKeyDown · MoveServer(EMove.Top) | 已接上 | [actions](src/desktop/actions.rs) · 移到最上 |
| [u (Key.U)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L278) | LstProfiles_PreviewKeyDown · MoveServer(EMove.Up) | 已接上 | [actions](src/desktop/actions.rs) · 向上移動 |
| [d (Key.D)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L282) | LstProfiles_PreviewKeyDown · MoveServer(EMove.Down) | 已接上 | [actions](src/desktop/actions.rs) · 向下移動 |
| [b (Key.B)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L286) | LstProfiles_PreviewKeyDown · MoveServer(EMove.Bottom) | 已接上 | [actions](src/desktop/actions.rs) · 移到最下 |
| [escape (Key.Escape)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L290) | LstProfiles_PreviewKeyDown · ServerSpeedtestStop() | 已接上 | [actions](src/desktop/actions.rs) · 停止測試 |
| [enter (Key.Enter)](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml.cs#L319) | TxtServerFilter_PreviewKeyDown · RefreshServers() | 已接上 | [actions](src/desktop/actions.rs) · 清空或按 Enter 刷新清單並保留輸入焦點 |

### [RoutingRuleSettingWindow.xaml.cs](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ctrl-a (Key.A)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L98) | RoutingRuleSettingWindow_PreviewKeyDown · lstRules.SelectAll() | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [ctrl-c (Key.C)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L102) | RoutingRuleSettingWindow_PreviewKeyDown · RuleExportSelectedAsync() | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [t (Key.T)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L111) | RoutingRuleSettingWindow_PreviewKeyDown · MoveRule(EMove.Top) | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [u (Key.U)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L115) | RoutingRuleSettingWindow_PreviewKeyDown · MoveRule(EMove.Up) | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [d (Key.D)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L119) | RoutingRuleSettingWindow_PreviewKeyDown · MoveRule(EMove.Down) | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [b (Key.B)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L123) | RoutingRuleSettingWindow_PreviewKeyDown · MoveRule(EMove.Bottom) | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [delete (Key.Delete)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L127) | RoutingRuleSettingWindow_PreviewKeyDown · RuleRemoveAsync() | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |
| [backspace (Key.Back)](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml.cs#L128) | RoutingRuleSettingWindow_PreviewKeyDown · RuleRemoveAsync() | 已接上 | [rules](src/desktop/rules.rs) · 規則清單快捷鍵 |

### [RoutingSettingWindow.xaml.cs](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ctrl-a (Key.A)](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml.cs#L58) | RoutingSettingWindow_PreviewKeyDown · lstRoutings.SelectAll() | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |
| [enter (Key.Enter)](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml.cs#L67) | RoutingSettingWindow_PreviewKeyDown · RoutingAdvancedSetDefault() | 已接上 | [rules](src/desktop/rules.rs) · 與底部選單共用驗證、重載及記住活動規則，完整自訂設定及相容橋接需先停止核心 |
| [delete (Key.Delete)](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml.cs#L72) | RoutingSettingWindow_PreviewKeyDown · RoutingAdvancedRemoveAsync() | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |
| [backspace (Key.Back)](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml.cs#L73) | RoutingSettingWindow_PreviewKeyDown · RoutingAdvancedRemoveAsync() | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |

## 全域熱鍵

### [EGlobalHotkey.cs](../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [ShowForm](../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs#L5) | EGlobalHotkey | 部分 | [熱鍵](src/desktop/hotkeys.rs) · WPF 五種熱鍵匯入為草稿，確認儲存後重開會註冊。支援導覽及功能鍵，同組合依動作順序派送，未支援無修飾字母或保留的 F12 |
| [SystemProxyClear](../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs#L6) | EGlobalHotkey | 部分 | [熱鍵](src/desktop/hotkeys.rs) · WPF 五種熱鍵匯入為草稿，確認儲存後重開會註冊。支援導覽及功能鍵，同組合依動作順序派送，未支援無修飾字母或保留的 F12 |
| [SystemProxySet](../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs#L7) | EGlobalHotkey | 部分 | [熱鍵](src/desktop/hotkeys.rs) · WPF 五種熱鍵匯入為草稿，確認儲存後重開會註冊。支援導覽及功能鍵，同組合依動作順序派送，未支援無修飾字母或保留的 F12 |
| [SystemProxyUnchanged](../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs#L8) | EGlobalHotkey | 部分 | [熱鍵](src/desktop/hotkeys.rs) · WPF 五種熱鍵匯入為草稿，確認儲存後重開會註冊。支援導覽及功能鍵，同組合依動作順序派送，未支援無修飾字母或保留的 F12 |
| [SystemProxyPac](../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs#L9) | EGlobalHotkey | 部分 | [熱鍵](src/desktop/hotkeys.rs) · WPF 五種熱鍵匯入為草稿，確認儲存後重開會註冊。支援導覽及功能鍵，同組合依動作順序派送，未支援無修飾字母或保留的 F12 |

## 選單

### [AddGroupServerWindow.xaml](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuAddChildServer](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L213) | 新增子配置 | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [menuRemoveChildServer](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L217) | 刪除子配置 | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [menuSelectAllChild](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L221) | 全選 · Ctrl+A | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [menuMoveTop](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L227) | 上移至頂部 · T | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [menuMoveUp](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L232) | 上移 · U | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [menuMoveDown](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L237) | 下移 · D | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [menuMoveBottom](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L242) | 下移至底部 · B | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |

### [BackupAndRestoreView.xaml](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuLocalBackup](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L66) | 備份到本地 | 部分 | [dav/local](src/desktop/dav/local.rs) · 同帳戶 DPAPI 工作區備份，還原需預覽確認並另開新工作區，不覆寫既有資料，可匯入原版 ZIP 設定與資料庫，尚無 ZIP 匯出 |
| [menuLocalRestore](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L87) | 從本地恢復 | 部分 | [dav/local](src/desktop/dav/local.rs) · 同帳戶 DPAPI 工作區備份，還原需預覽確認並另開新工作區，不覆寫既有資料，可匯入原版 ZIP 設定與資料庫，尚無 ZIP 匯出 |
| [menuWebDavCheck](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L206) | WebDav 可用檢查 | 部分 | [dav](src/desktop/dav.rs) · HTTPS WebDAV，確認後傳送 DPAPI 加密的工作區副本，附加還原前須再次確認 |
| [menuRemoteBackup](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L226) | 備份到遠端 (WebDAV) | 部分 | [dav](src/desktop/dav.rs) · HTTPS WebDAV，確認後傳送 DPAPI 加密的工作區副本，附加還原前須再次確認 |
| [menuRemoteRestore](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L246) | 從遠端恢復 (WebDAV) | 部分 | [dav](src/desktop/dav.rs) · HTTPS WebDAV，確認後傳送 DPAPI 加密的工作區副本，附加還原前須再次確認 |

### [ClashConnectionsView.xaml](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuConnectionClose](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L77) | 關閉連線 | 已接上 | [clash](src/desktop/clash.rs) · 右鍵選取並按連線 ID 中斷，亦支援行內中斷 |
| [menuConnectionCloseAll](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L78) | 關閉所有連線 | 部分 | [clash](src/desktop/clash.rs) · 工具列與右鍵選單都需再次確認才會中斷全部 |

### [ClashProxiesView.xaml](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuProxiesReload](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L62) | 重新整理 | 已接上 | [clash](src/desktop/clash.rs) · 重新讀取本機 API 群組與模式，保留仍有效的群組及節點焦點 |
| [menuGroupProxiesDelaytest](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L72) | 延遲測試 | 已接上 | [clash](src/desktop/clash.rs) · 依原版同時測試最多四個成員，保留結果順序與失敗項，避免重複啟動 |
| [menuProxyDelaytest](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L146) | 延遲測試 | 已接上 | [clash](src/desktop/clash.rs) · 右鍵選取測試單一出口，支援核心歷史延遲與失敗值 |
| [menuProxiesSelectActivity](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L147) | 設為活動節點 · Enter | 已接上 | [clash](src/desktop/clash.rs) · 右鍵選取、雙擊或 Enter 切換目前 Selector 的有效成員，其他群組不送切換命令 |

### [MainWindow.xaml](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuServers](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L49) | 設定檔 | 已接上 | [view](src/desktop/view.rs) · 設定檔列出匯入、群組、自訂、12 個協定及工作區入口，協定依原版順序排列 |
| [menuAddServerViaClipboard](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L59) | 從剪貼簿匯入分享連結 · Ctrl+V | 部分 | [actions](src/desktop/actions.rs) · 貼上可解析的分享連結或訂閱內容 |
| [menuAddServerViaScan](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L64) | 掃描螢幕上的二維碼 · Ctrl+S | 部分 | [actions](src/desktop/actions.rs) · 螢幕或圖片 QR 匯入，限支援的連結 |
| [menuAddServerViaImage](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L69) | 掃描圖片中的二維碼 | 部分 | [actions](src/desktop/actions.rs) · 螢幕或圖片 QR 匯入，限支援的連結 |
| [menuAddCustomServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L74) | 新增自訂節點 | 部分 | [custom](src/desktop/custom.rs) · 信任確認後保存 JSON 快照，限 Xray 和 sing-box |
| [menuAddPolicyGroupServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L78) | 新增策略組 | 已接上 | [actions](src/desktop/actions.rs) · 可建立雙核心策略群組與代理鏈，支援手動成員及動態訂閱來源 |
| [menuAddProxyChainServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L82) | 新增鏈式代理 | 已接上 | [actions](src/desktop/actions.rs) · 可建立雙核心策略群組與代理鏈，支援手動成員及動態訂閱來源 |
| [menuAddCustomOutboundServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L86) | 新增自訂出站 | 部分 | [custom](src/desktop/custom.rs) · 信任確認後保存 JSON 快照，限 Xray 和 sing-box |
| [menuAddVmessServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L91) | 新增 [VMess] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddVlessServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L95) | 新增 [VLESS] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddShadowsocksServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L99) | 新增 [Shadowsocks] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddTrojanServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L103) | 新增 [Trojan] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddHysteria2Server](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L107) | 新增 [Hysteria2] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddWireguardServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L111) | 新增 [WireGuard] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 設定檔直接開啟新增表單並驗證類型。WireGuard 支援 Xray 與 sing-box Endpoint |
| [menuAddMasqueServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L115) | 新增 [MASQUE] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 設定檔直接開啟新增表單並驗證類型。由編輯器建立 MASQUE，限 Xray |
| [menuAddSocksServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L119) | 新增 [SOCKS] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddHttpServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L123) | 新增 [HTTP] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddTuicServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L128) | 新增 [TUIC] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddAnytlsServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L132) | 新增 [Anytls] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 依原版順序開啟指定協定新增表單，逐一驗證類型及取消。欄位與核心支援另計 |
| [menuAddNaiveServer](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L136) | 新增 [NaïveProxy] 節點 | 已接上 | [editor](src/desktop/editor.rs) · 設定檔直接開啟新增表單並驗證類型。由節點編輯器新增，使用附帶 Cronet 的 sing-box |
| [menuSubscription](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L144) | 訂閱分組 | 已接上 | [view](src/desktop/view.rs) · 頂欄訂閱分組選單提供管理、更新及工作流程 |
| [menuSubSetting](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L154) | 訂閱分組設定 | 已接上 | [view](src/desktop/view.rs) · 頂欄訂閱分組選單提供管理、更新及工作流程 |
| [menuSubUpdate](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L159) | 更新全部訂閱 (不透過代理) | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 全部或目前群組，直接與經代理兩種方式。全部分組下依原版更新所有啟用訂閱 |
| [menuSubUpdateViaProxy](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L163) | 更新全部訂閱 (透過代理) | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 全部或目前群組，直接與經代理兩種方式。全部分組下依原版更新所有啟用訂閱 |
| [menuSubGroupUpdate](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L167) | 更新目前訂閱 (不透過代理) | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 全部或目前群組，直接與經代理兩種方式。全部分組下依原版更新所有啟用訂閱 |
| [menuSubGroupUpdateViaProxy](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L171) | 更新目前訂閱 (透過代理) | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 全部或目前群組，直接與經代理兩種方式。全部分組下依原版更新所有啟用訂閱 |
| [menuSubscriptionWorkflow](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L176) | 訂閱更新工作流程 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 訂閱更新工作流程 |
| [menuSetting](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L184) | 設定 | 已接上 | [view](src/desktop/view.rs) · 頂欄選單含參數、路由、DNS、範本、熱鍵、管理、區域及備份入口 |
| [menuOptionSetting](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L194) | 參數設定 | 已接上 | [view](src/desktop/view.rs) · 設定選單直接開啟 DNS 或參數設定，細項另列 |
| [menuRoutingSetting](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L198) | 路由設定 | 已接上 | [rules](src/desktop/rules.rs) · 設定選單直接進入路由規則與預設出口 |
| [menuDNSSetting](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L202) | DNS設定 | 已接上 | [view](src/desktop/view.rs) · 設定選單直接開啟 DNS 或參數設定，細項另列 |
| [menuFullConfigTemplate](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L206) | 完整設定範本 | 已接上 | [actions](src/desktop/actions.rs) · 可從頂欄設定或網路設定開啟 |
| [menuGlobalHotkeySetting](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L210) | 全域快速鍵設定 | 部分 | [hotkeys](src/desktop/hotkeys.rs) · 五組自訂熱鍵，支援錄製及保存 |
| [menuRebootAsAdmin](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L215) | 以管理員身份重啟 | 部分 | [system](src/desktop/system.rs) · 確認後透過 Windows UAC 啟動同一程式，重新載入已保存工作區，不保留 CLI 參數 |
| [menuSettingsSetUWP](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L219) | 解除 Win10 UWP 應用回環代理限制 | 部分 | [system](src/desktop/system.rs) · 確認套件系列名稱後透過 Windows CheckNetIsolation 加入或撤銷豁免 |
| [menuClearServerStatistics](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L223) | 清除所有服務統計資料 | 部分 | [actions](src/desktop/actions.rs) · 設定選單可確認清除本機節點用量，執行核心時不清除 |
| [menuRegionalPresets](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L228) | 區域預置設定 | 部分 | [rules](src/desktop/rules.rs) · 上游 V4、RUv1、IR 路由及核心分區檔案，DNS 為支援的子集 |
| [menuRegionalPresetsDefault](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L229) | 預設區域 | 部分 | [rules](src/desktop/rules.rs) · 上游 V4、RUv1、IR 路由及核心分區檔案，DNS 為支援的子集 |
| [menuRegionalPresetsRussia](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L233) | 俄羅斯 | 部分 | [rules](src/desktop/rules.rs) · 上游 V4、RUv1、IR 路由及核心分區檔案，DNS 為支援的子集 |
| [menuRegionalPresetsIran](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L237) | 伊朗 | 部分 | [rules](src/desktop/rules.rs) · 上游 V4、RUv1、IR 路由及核心分區檔案，DNS 為支援的子集 |
| [menuBackupAndRestore](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L242) | 備份和還原 | 已接上 | [view](src/desktop/view.rs) · 設定 → 備份與還原，本機與 WebDAV 同頁，格式限制見各操作 |
| [menuOpenTheFileLocation](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L246) | 打開儲存所在的位置 | 已接上 | [actions](src/desktop/actions.rs) · 開啟程式目錄 |
| [menuHelp](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L254) | 說明 | 已接上 | [view](src/desktop/view.rs) · 說明選單含更新、快捷鍵與外觀 |
| [menuCheckUpdate](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L267) | 檢查更新 | 部分 | [updates](src/desktop/updates.rs) · 讀取鎖定清單，查詢原版及核心發行記錄，開啟 GitHub |
| [menuReload](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L273) | 重啟服務 | 已接上 | [actions](src/desktop/actions.rs) · 重新啟動核心 |
| [menuPromotion](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L290) | 推廣 | 已接上 | [system](src/desktop/system.rs) · 顯示原版第三方推廣網址，確認後使用預設瀏覽器開啟 |
| [menuClose](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L307) | 關閉 | 部分 | [actions](src/desktop/actions.rs) · 有系統匣時隱藏 |

### [MainWindow.xaml.cs](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuWebsiteItem](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml.cs#L456) | 依核心清單動態產生的網站連結 | 部分 | [updates](src/desktop/updates.rs) · 讀取鎖定清單，查詢原版及核心發行記錄，開啟 GitHub |

### [MsgView.xaml](../v2rayN/v2rayN.Windows/Views/MsgView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuMsgViewSelectAll](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L92) | 全選 · Ctrl+A | 已接上 | [logs](src/desktop/logs.rs) · 右鍵選單、Ctrl+A 全選、Ctrl+C 複製、拖曳跨行選字與 Ctrl 或 Shift 多選 |
| [menuMsgViewCopy](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L97) | 複製 · Ctrl+C | 已接上 | [logs](src/desktop/logs.rs) · 右鍵選單、Ctrl+A 全選、Ctrl+C 複製、拖曳跨行選字與 Ctrl 或 Shift 多選 |
| [menuMsgViewCopyAll](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L102) | 複製所有 | 已接上 | [logs](src/desktop/logs.rs) · 複製目前顯示的所有記錄 |
| [menuMsgViewClear](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L106) | 清除所有 | 已接上 | [logs](src/desktop/logs.rs) · 清空畫面，不刪除核心日誌檔 |

### [ProfilesView.xaml](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuMixedTestServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L91) | 一鍵延遲與速度測試 (Ctrl+E) | 部分 | [diagnostic](src/desktop/diagnostic.rs) · 背景核心測試，目標及排程不完全相同 |
| [menuSetDefaultServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L124) | 設為活動 · Enter | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuEditServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L129) | 編輯 · Ctrl+D | 部分 | [actions](src/desktop/actions.rs) · 可編輯活動節點，保留目前連線並提示下次啟動時套用，未自動重載 |
| [menuCopyServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L134) | 複製所選 | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuRemoveServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L138) | 移除所選 (多選) · Back | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuRemoveDuplicateServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L143) | 移除重複 | 部分 | [actions](src/desktop/actions.rs) · 僅支援可轉換的節點 |
| [menuRemoveInsecureServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L147) | 移除不安全的配置 | 部分 | [diagnostic/safety](src/desktop/diagnostic/safety.rs) · 依原版檢查 Xray 未加密的公網 VLESS 及 Trojan |
| [menuRemoveInvalidServerResult](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L151) | 按測試結果移除無效 | 部分 | [actions](src/desktop/actions.rs) · 選取失敗結果後 Delete 確認 |
| [menuTcpingServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L156) | 測試延遲 Tcping (多選) · Ctrl+O | 已接上 | [batch](src/desktop/batch.rs) · TCP 測試 |
| [menuRealPingServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L161) | 測試真連線延遲 (多選) · Ctrl+R | 部分 | [diagnostic](src/desktop/diagnostic.rs) · 背景核心測試，目標及排程不完全相同 |
| [menuUdpTestServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L166) | 測試 UDP 延遲（多選） | 部分 | [diagnostic](src/desktop/diagnostic.rs) · 透過 SOCKS5 UDP ASSOCIATE 驗證 NTP、DNS 或 STUN 回覆 |
| [menuSpeedServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L170) | 測試速度 (多選) · Ctrl+T | 部分 | [diagnostic](src/desktop/diagnostic.rs) · 背景核心測試，目標及排程不完全相同 |
| [menuSortServerResult](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L175) | 按測試結果排序 | 部分 | [actions](src/desktop/actions.rs) · 按 TCP 延遲排序 |
| [menuMoveToGroup](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L180) | 移至訂閱分組 | 已接上 | [tools/subgroups](src/desktop/tools/subgroups.rs) · 單選或多選後直接點選目的分組，支援空組與移出分組，維持目前檢視 |
| [cmbMoveToGroup](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L184) | SelectedMoveToGroup | 已接上 | [tools/subgroups](src/desktop/tools/subgroups.rs) · 單選或多選後直接點選目的分組，支援空組與移出分組，維持目前檢視 |
| [menuMoveTo](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L198) | 移至上下 | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuMoveTop](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L199) | 上移至頂部 · T | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuMoveUp](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L204) | 上移 · U | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuMoveDown](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L209) | 下移 · D | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuMoveBottom](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L214) | 下移至底部 · B | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuSelectAll](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L220) | 全選 · Ctrl+A | 已接上 | [actions](src/desktop/actions.rs) · 節點操作，限目前清單 |
| [menuShareServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L226) | 分享 · Ctrl+F | 已接上 | [actions](src/desktop/actions.rs) · 顯示選中節點的 QR 碼及唯讀分享內容，無法產生分享連結時顯示原因，Esc 關閉 |
| [menuExportConfig](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L231) | 匯出 | 部分 | [actions](src/desktop/actions.rs) · 僅支援可轉換的節點 |
| [menuExport2ClientConfig](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L232) | 匯出所選完整設定 | 已接上 | [actions](src/desktop/actions.rs) · 另存所選核心 JSON，以新檔寫入 |
| [menuExport2ClientConfigClipboard](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L236) | 匯出所選完整設定至剪貼簿 | 部分 | [actions](src/desktop/actions.rs) · 僅支援可轉換的節點 |
| [menuExport2ShareUrl](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L241) | 匯出分享連結至剪貼簿 (多選) · Ctrl+C | 部分 | [actions](src/desktop/actions.rs) · 僅匯出可轉換節點，支援混合選取及 Windows 換行 |
| [menuExport2ShareUrlBase64](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L246) | 匯出分享連結至剪貼簿 (多選) Base64 編碼 | 部分 | [actions](src/desktop/actions.rs) · 僅匯出可轉換節點，支援混合選取及 Windows 換行 |
| [menuExport2InnerUri](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L250) | 匯出 v2rayN 內部分享連結至剪貼簿（多選） | 部分 | [actions](src/desktop/actions.rs) · v2rayn:// v4 出站、節點、代理鏈與自動測速群組；不輸出完整設定 |
| [menuGenGroupServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L256) | 生成策略組 | 部分 | [picker](src/desktop/picker.rs) · 依上游 17 組地區過濾或整組生成 sing-box 快照 |
| [menuGenGroupAllServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L257) | 所有配置項 | 部分 | [picker](src/desktop/picker.rs) · 依上游 17 組地區過濾或整組生成 sing-box 快照 |
| [menuGenGroupRegionServer](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L261) | 按區域分組 | 部分 | [picker](src/desktop/picker.rs) · 依上游 17 組地區過濾或整組生成 sing-box 快照 |

### [RoutingRuleSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuRuleAdd](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L28) | RuleAddCmd | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuImportRulesFromFile](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L38) | ImportRulesFromFileCmd | 部分 | [rules](src/desktop/rules.rs) · 支援 JSON 陣列的網域、IP、連接埠與網路條件，其他條件拒絕 |
| [menuImportRulesFromClipboard](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L48) | ImportRulesFromClipboardCmd | 部分 | [rules](src/desktop/rules.rs) · 支援 JSON 陣列的網域、IP、連接埠與網路條件，其他條件拒絕 |
| [menuImportRulesFromUrl](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L58) | ImportRulesFromUrlCmd | 部分 | [rules](src/desktop/rules.rs) · 本次 HTTPS 直連下載與匯入預覽，網址不持久化，支援取代或附加 |
| [menuRuleAdd2](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L284) | 新增規則 | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuRuleRemove](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L288) | 移除所選規則 · Back | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuRuleSelectAll](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L293) | 全選 · Ctrl+A | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuRuleExportSelected](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L298) | 匯出所選規則至剪貼簿 | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuMoveTop](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L303) | 上移至頂部 · T | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuMoveUp](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L308) | 上移 · U | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuMoveDown](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L313) | 下移 · D | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |
| [menuMoveBottom](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L318) | 下移至底部 · B | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |

### [RoutingSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuRoutingAdvancedAdd2](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L33) | RoutingAdvancedAddCmd | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |
| [menuRoutingAdvancedImportRules2](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L43) | RoutingAdvancedImportRulesCmd | 部分 | [rules](src/desktop/rules.rs) · 本機匯入上游 V4 三組及基本範本，區域分類取決於本機檔案 |
| [menuRoutingAdvancedAdd](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L120) | 新增規則集 | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |
| [menuRoutingAdvancedRemove](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L124) | 移除所選規則 · Back | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |
| [menuRoutingAdvancedSelectAll](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L129) | 全選 · Ctrl+A | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |
| [menuRoutingAdvancedSetDefault](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L134) | 設為活動規則 · Enter | 已接上 | [rules](src/desktop/rules.rs) · 與底部選單共用驗證、重載及記住活動規則，完整自訂設定及相容橋接需先停止核心 |
| [menuRoutingAdvancedImportRules](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L140) | 一鍵匯入規則集 | 部分 | [rules](src/desktop/rules.rs) · 本機匯入上游 V4 三組及基本範本，區域分類取決於本機檔案 |

### [StatusBarView.xaml](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuSystemProxyClear](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L113) | 清除系統代理 | 部分 | [tray](src/desktop/tray.rs) · 狀態列與托盤清除、還原及四模式勾選同步，待真機驗證 |
| [menuSystemProxyClear2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L119) | BlSystemProxyClear | 部分 | [tray](src/desktop/tray.rs) · 狀態列與托盤清除、還原及四模式勾選同步，待真機驗證 |
| [menuSystemProxySet](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L128) | 自動設定系統代理 | 部分 | [tools](src/desktop/tools.rs) · 狀態列與托盤提供四種代理模式，支援依選定節點啟動，待真機驗證 |
| [menuSystemProxySet2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L134) | BlSystemProxySet | 部分 | [tools](src/desktop/tools.rs) · 狀態列與托盤提供四種代理模式，支援依選定節點啟動，待真機驗證 |
| [menuSystemProxyNothing](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L143) | 不改變系統代理 | 部分 | [tools](src/desktop/tools.rs) · 保持目前設定，停止核心時還原由此程式啟用的代理 |
| [menuSystemProxyNothing2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L149) | BlSystemProxyNothing | 部分 | [tools](src/desktop/tools.rs) · 保持目前設定，停止核心時還原由此程式啟用的代理 |
| [menuSystemProxyPac](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L158) | PAC 模式 | 部分 | [tools](src/desktop/tools.rs) · 本機 PAC 及 WinINet 還原，尚待真機驗證 |
| [menuSystemProxyPac2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L164) | BlSystemProxyPac | 部分 | [tools](src/desktop/tools.rs) · 本機 PAC 及 WinINet 還原，尚待真機驗證 |
| [menuAddServerViaClipboard2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L174) | 從剪貼簿匯入分享連結 | 部分 | [tray](src/desktop/tray.rs) · 托盤貼上與螢幕 QR 掃描 |
| [menuAddServerViaScan2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L178) | 掃描螢幕上的二維碼 | 部分 | [tray](src/desktop/tray.rs) · 托盤貼上與螢幕 QR 掃描 |
| [menuSubUpdate2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L182) | 更新全部訂閱 (不透過代理) | 已接上 | [tray](src/desktop/tray.rs) · 托盤直接或透過代理更新全部啟用訂閱 |
| [menuSubUpdateViaProxy2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L186) | 更新全部訂閱 (透過代理) | 已接上 | [tray](src/desktop/tray.rs) · 托盤直接或透過代理更新全部啟用訂閱 |
| [menuCopyProxyCmdToClipboard](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L191) | 複製終端代理指令至剪貼簿 | 已接上 | [actions](src/desktop/actions.rs) · 依原版產生 CMD 與 PowerShell 的 HTTP、HTTPS、ALL_PROXY，獨立 HTTP 入口使用自身埠 |
| [menuExit](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L196) | 退出 | 已接上 | [tray](src/desktop/tray.rs) · 托盤結束 |

### [SubSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [menuSubAdd](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L33) | SubAddCmd | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 工具列或右鍵新增與編輯，可不下載先儲存，網址限 HTTPS |
| [menuSubDelete](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L43) | SubDeleteCmd | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 單選或 Ctrl 多選後確認刪除，保留節點 |
| [menuSubEdit](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L53) | SubEditCmd | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 工具列或右鍵新增與編輯，可不下載先儲存，網址限 HTTPS |
| [menuSubShare](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L63) | SubShareCmd | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 工具列與右鍵分享，確認後顯示 QR 碼與原始網址或複製 |
| [menuClose](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L72) | Button | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 返回節點清單 |
| [menuSubAdd2](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L98) | 新增 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 工具列或右鍵新增與編輯，可不下載先儲存，網址限 HTTPS |
| [menuSubDelete2](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L102) | 刪除 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 單選或 Ctrl 多選後確認刪除，保留節點 |
| [menuSubEdit2](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L106) | 編輯 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 工具列或右鍵新增與編輯，可不下載先儲存，網址限 HTTPS |
| [menuSubShare2](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L110) | 分享 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 工具列與右鍵分享，確認後顯示 QR 碼與原始網址或複製 |

## 設定與操作

### [AddGroupServerWindow.xaml](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L28) | 確定 | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L34) | 取消 | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [txtRemarks](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L84) | SelectedSource.Remarks | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [cmbCoreType](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L99) | Core 類型 | 已接上 | [group](src/desktop/group.rs) · 直接選擇 Xray 或 sing-box，切換時重設不相容的策略 |
| [cmbPolicyGroupType](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L125) | 策略組類型 | 已接上 | [group](src/desktop/group.rs) · 依核心直接選擇 Xray 五種策略或 sing-box 兩種策略 |
| [cmbSubChildItems](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L162) | SelectedSubItem | 部分 | [group](src/desktop/group.rs) · 依名稱、編號和可用節點數選取單一來源，啟動時加入成員，略過空訂閱 |
| [cmbFilter](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L186) | Filter | 部分 | [group](src/desktop/group.rs) · 支援四個預設和自訂名稱正規表示式，啟動時篩選訂閱成員，部分 .NET 語法不適用 |
| [lstChild](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L199) | SelectedChild | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |
| [lstPreviewChild](../v2rayN/v2rayN.Windows/Views/AddGroupServerWindow.xaml#L278) | AllProfilePreviewItemsObs | 已接上 | [group](src/desktop/group.rs) · 成員清單與候選預覽，儲存時驗證核心 |

### [AddServer2Window.xaml](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L26) | 確定 | 部分 | [custom](src/desktop/custom.rs) · 確定、Ctrl+S 或 Ctrl+Enter 儲存副本。交給核心驗證前需確認來源 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L32) | 取消 | 已接上 | [custom](src/desktop/custom.rs) · 初始焦點在名稱，必填，取消或 Esc 放棄副本 |
| [txtRemarks](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L77) | SelectedSource.Remarks | 已接上 | [custom](src/desktop/custom.rs) · 初始焦點在名稱，必填，取消或 Esc 放棄副本 |
| [txtAddress](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L94) | SelectedSource.Address | 部分 | [custom](src/desktop/custom.rs) · 可輸入本機路徑或瀏覽，失敗保留草稿，僅支援 JSON |
| [btnBrowse](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L109) | 瀏覽 | 部分 | [custom](src/desktop/custom.rs) · 可輸入本機路徑或瀏覽，失敗保留草稿，僅支援 JSON |
| [btnEdit](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L114) | 編輯 | 部分 | [custom](src/desktop/custom.rs) · 內嵌副本編輯、復原、重做、語法檢查與格式化，未開啟外部編輯器 |
| [cmbCoreType](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L128) | CoreType | 部分 | [custom](src/desktop/custom.rs) · 下拉選擇 Xray 或 sing-box，未支援其餘自訂核心 |
| [togDisplayLog](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L173) | SelectedSource.DisplayLog | 部分 | [custom](src/desktop/custom.rs) · 本機 SOCKS 入站、日誌和隨工作階段關閉的前置服務 |
| [txtPreSocksPort](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L188) | SelectedSource.PreSocksPort | 部分 | [custom](src/desktop/custom.rs) · 本機 SOCKS 入站、日誌和隨工作階段關閉的前置服務 |
| [togSingBoxEndpoint](../v2rayN/v2rayN.Windows/Views/AddServer2Window.xaml#L241) | IsSingboxEndpoint | 已接上 | [custom](src/desktop/custom.rs) · 自訂出站可改為 sing-box Endpoint，切回 Xray 自動清除 |

### [AddServerWindow.xaml](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L34) | 確定 | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L40) | 取消 | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [cmbCoreType](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L90) | Core 類型 | 部分 | [editor/choices](src/desktop/editor/choices.rs) · 可設為跟隨預設、Xray 或 sing-box，節點啟動與測試使用保存的偏好。部分協定限制核心 |
| [txtRemarks](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L105) | SelectedSource.Remarks | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtAddress](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L120) | SelectedSource.Address | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtPort](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L135) | SelectedSource.Port | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtId](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L174) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [btnGUID](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L181) | 生成 | 已接上 | [editor](src/desktop/editor.rs) · 以 UUID v4 產生 ID |
| [txtAlterId](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L196) | AlterId | 部分 | [editor](src/desktop/editor.rs) · VMess 連結與雙核心 Alter ID |
| [cmbSecurity](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L212) | VmessSecurity | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · VMess 依原版順序選擇五種加密方法，Alt+M 開啟 |
| [togmuxEnabled](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L227) | MuxEnabled | 已接上 | [editor](src/desktop/editor.rs) · VMess、VLESS、Trojan 支援兩核心多工，與 Vision 互斥 |
| [txtId3](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L257) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [cmbSecurity3](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L272) | SsMethod | 部分 | [editor/choices](src/desktop/editor/choices.rs) · Shadowsocks 僅列出已支援的三種加密方法 |
| [togUotEnabled3](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L287) | Uot | 已接上 | [editor](src/desktop/editor.rs) · Shadowsocks 雙核心 UDP over TCP |
| [togmuxEnabled3](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L301) | MuxEnabled | 部分 | [editor](src/desktop/editor.rs) · Shadowsocks 支援兩核心多工，搭配 UDP over TCP 時限 Xray |
| [txtSecurity4](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L330) | SelectedSource.Username | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtId4](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L345) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtHttpHeadersJson](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L362) | 自訂 HTTP 出站請求頭，請輸入值為字串或字串陣列的 JSON 物件。 | 部分 | [editor](src/desktop/editor.rs) · JSON 字串與字串陣列，Xray 合併為逗號分隔字串 |
| [txtId5](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L402) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [btnGUID5](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L409) | 生成 | 已接上 | [editor](src/desktop/editor.rs) · 以 UUID v4 產生 ID |
| [cmbFlow5](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L424) | Flow | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · VLESS TCP 的 TLS 和 Reality 提供空白、Vision 與 Vision UDP443，sing-box 依原版下發 Vision |
| [txtSecurity5](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L439) | VlessEncryption | 部分 | [editor](src/desktop/editor.rs) · Xray VLESS 原生 encryption |
| [togmuxEnabled5](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L455) | MuxEnabled | 已接上 | [editor](src/desktop/editor.rs) · VMess、VLESS、Trojan 支援兩核心多工，與 Vision 互斥 |
| [txtId6](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L485) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [togmuxEnabled6](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L500) | MuxEnabled | 已接上 | [editor](src/desktop/editor.rs) · VMess、VLESS、Trojan 支援兩核心多工，與 Vision 互斥 |
| [txtId7](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L533) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtPath7](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L553) | SalamanderPass | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 混淆密碼、Gecko 封包範圍與跳埠清單下發雙核心，兩端填零使用 Salamander |
| [txtMinGeckoPacketSize](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L564) | GeckoMinPacketSize | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 混淆密碼、Gecko 封包範圍與跳埠清單下發雙核心，兩端填零使用 Salamander |
| [txtMaxGeckoPacketSize](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L570) | GeckoMaxPacketSize | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 混淆密碼、Gecko 封包範圍與跳埠清單下發雙核心，兩端填零使用 Salamander |
| [txtHy2RealmUrl](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L582) | Hy2RealmUrl | 部分 | [editor](src/desktop/editor.rs) · 雙核心 Hysteria2 Realm、重複 STUN 參數、分享與匯入，須與節點位址相符 |
| [txtPorts7](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L604) | Ports | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 混淆密碼、Gecko 封包範圍與跳埠清單下發雙核心，兩端填零使用 Salamander |
| [txtHopInt7](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L630) | HopInterval | 部分 | [editor](src/desktop/editor.rs) · 雙核心間隔與限速，跳埠至少 5 秒，0 Mbps 與全域值的優先順序尚待對齊 |
| [txtUpMbps7](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L650) | UpMbps | 部分 | [editor](src/desktop/editor.rs) · 雙核心間隔與限速，跳埠至少 5 秒，0 Mbps 與全域值的優先順序尚待對齊 |
| [txtDownMbps7](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L656) | DownMbps | 部分 | [editor](src/desktop/editor.rs) · 雙核心間隔與限速，跳埠至少 5 秒，0 Mbps 與全域值的優先順序尚待對齊 |
| [txtId8](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L686) | SelectedSource.Username | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtSecurity8](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L701) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [cmbCongestionControl8](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L716) | CongestionControl | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · TUIC 與 Naive QUIC 依協定選擇擁塞控制 |
| [txtId9](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L750) | SelectedSource.Password | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280 |
| [txtPublicKey9](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L765) | WgPublicKey | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280 |
| [txtPreSharedKey9](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L781) | WgPresharedKey | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280 |
| [txtPath9](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L797) | WgReserved | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280 |
| [txtRequestHost9](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L813) | WgInterfaceAddress | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280 |
| [txtShortId9](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L829) | WgMtu | 已接上 | [editor/tunnel](src/desktop/editor/tunnel.rs) · 依原版排列金鑰、保留位、介面與 MTU。雙核心預設 172.16.0.2/32 與 1280 |
| [txtDns](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L846) | WgDns | 部分 | [editor](src/desktop/editor.rs) · 多筆遠端 DNS 以 IP 輸入，限 Xray |
| [txtId11](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L877) | SelectedSource.Password | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtId12](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L909) | SelectedSource.Username | 部分 | [editor](src/desktop/editor.rs) · sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP |
| [txtSecurity12](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L924) | SelectedSource.Password | 部分 | [editor](src/desktop/editor.rs) · sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP |
| [togNaiveQuic12](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L944) | NaiveQuic | 部分 | [editor](src/desktop/editor.rs) · sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP |
| [cmbCongestionControl12](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L948) | 擁塞控制算法 | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · TUIC 與 Naive QUIC 依協定選擇擁塞控制 |
| [txtInsecureConcurrency12](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L964) | InsecureConcurrency | 部分 | [editor](src/desktop/editor.rs) · sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP |
| [togUotEnabled12](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L980) | Uot | 部分 | [editor](src/desktop/editor.rs) · sing-box Naive 帳號密碼、QUIC 擁塞控制、並行連線與 UDP over TCP |
| [txtId14](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1012) | SelectedSource.Username | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [txtSecurity14](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1027) | SelectedSource.Password | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [txtPath14](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1042) | MasquePath | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [txtHeaders14](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1057) | MasqueHeaders | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [txtWarpPrivateKey](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1097) | WarpPrivateKey | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [txtWarpPublicKey](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1107) | WarpPublicKey | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [txtWarpAddress](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1117) | WarpAddress | 部分 | [editor](src/desktop/editor.rs) · Xray MASQUE、Basic 認證、HTTP 標頭及 WARP 金鑰、CIDR |
| [cmbNetwork](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1159) | Network | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · 傳輸選單以原版順序列出 raw、XHTTP、KCP、gRPC、WS、HTTPUpgrade、Xdrive，Xdrive 限 VLESS |
| [cmbHeaderTypeRaw](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1192) | RawHeaderType | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · RAW 與 KCP 標頭選單，保留文字輸入，傳輸支援依核心而異 |
| [txtRequestHostRaw](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1220) | Host | 已接上 | [editor](src/desktop/editor.rs) · Xray RAW HTTP 支援多個 Host 及路徑、預設 GET 與常用標頭 |
| [txtPathRaw](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1234) | Path | 已接上 | [editor](src/desktop/editor.rs) · Xray RAW HTTP 支援多個 Host 及路徑、預設 GET 與常用標頭 |
| [cmbHeaderTypeXhttp](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1262) | XhttpMode | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · gRPC 與 XHTTP 模式選單，保留文字輸入，傳輸支援依核心而異 |
| [txtRequestHostXhttp](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1276) | Host | 已接上 | [editor](src/desktop/editor.rs) · Xray 的 XHTTP 模式、Host 與路徑，支援空白清理與 auto 預設 |
| [txtPathXhttp](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1290) | Path | 已接上 | [editor](src/desktop/editor.rs) · Xray 的 XHTTP 模式、Host 與路徑，支援空白清理與 auto 預設 |
| [txtExtraXhttp](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1305) | 原始 JSON，格式： { XHTTPObject } | 已接上 | [editor](src/desktop/editor.rs) · Xray XHTTP extra，貼上 JSON 物件並檢查格式 |
| [cmbProviderXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1343) | XdriveProvider | 已接上 | [editor](src/desktop/editor.rs) · 六個原版供應商預設，依端點辨認並保留自訂區域，支援 Alt+P |
| [cmbServiceXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1357) | XdriveService | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · 依原版順序選擇三種 Xdrive 服務 |
| [txtRemoteFolderXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1371) | XdriveRemoteFolder | 已接上 | [editor](src/desktop/editor.rs) · Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項 |
| [txtSecretsXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1385) | XdriveSecrets | 已接上 | [editor](src/desktop/editor.rs) · Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項 |
| [txtEndpointXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1399) | XdriveS3Endpoint | 已接上 | [editor](src/desktop/editor.rs) · Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項 |
| [txtBucketXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1413) | XdriveS3Bucket | 已接上 | [editor](src/desktop/editor.rs) · Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項 |
| [txtRegionXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1427) | XdriveS3Region | 已接上 | [editor](src/desktop/editor.rs) · Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項 |
| [togPathStyleXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1441) | XdriveS3PathStyle | 已接上 | [editor](src/desktop/editor.rs) · Xray VLESS Encryption + Mux，支援資料夾、密鑰及 S3 端點、儲存桶、區域與路徑選項 |
| [txtExtraXdrive](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1455) | 原始 JSON，格式： { XdriveObject } | 部分 | [editor](src/desktop/editor.rs) · 六項整數參數接受數值或數字字串，對未知欄位或負值會拒絕儲存 |
| [cmbHeaderTypeKcp](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1487) | KcpHeaderType | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · RAW 與 KCP 標頭選單，保留文字輸入，傳輸支援依核心而異 |
| [txtKcpMtu](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1502) | KcpMtu | 已接上 | [editor](src/desktop/editor.rs) · Xray KCP 的 MTU、Seed 與封包標頭，空 seed 使用無設定的 mkcp-legacy |
| [txtKcpSeed](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1517) | KcpSeed | 已接上 | [editor](src/desktop/editor.rs) · Xray KCP 的 MTU、Seed 與封包標頭，空 seed 使用無設定的 mkcp-legacy |
| [cmbHeaderTypeGrpc](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1544) | GrpcMode | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · gRPC 與 XHTTP 模式選單，保留文字輸入，傳輸支援依核心而異 |
| [txtRequestHostGrpc](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1558) | GrpcAuthority | 已接上 | [editor](src/desktop/editor.rs) · gRPC 服務名稱、模式及 Authority，multi 與 Authority 限 Xray，使用原版預設逾時 |
| [txtPathGrpc](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1572) | GrpcServiceName | 已接上 | [editor](src/desktop/editor.rs) · gRPC 服務名稱、模式及 Authority，multi 與 Authority 限 Xray，使用原版預設逾時 |
| [txtRequestHostWs](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1597) | Host | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtPathWs](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1611) | Path | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtRequestHostHttpupgrade](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1636) | Host | 已接上 | [editor](src/desktop/editor.rs) · 雙核心 HTTPUpgrade 設定 |
| [txtPathHttpupgrade](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1650) | Path | 已接上 | [editor](src/desktop/editor.rs) · 雙核心 HTTPUpgrade 設定 |
| [txtFinalmask](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1681) | SelectedSource.Finalmask | 部分 | [editor](src/desktop/editor.rs) · VLESS、VMess、Trojan 的 Xray 自訂 JSON |
| [cmbStreamSecurity](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1721) | SelectedSource.StreamSecurity | 部分 | [editor/choices](src/desktop/editor/choices.rs) · 依協定選擇 TLS 或 Reality，Reality 限 VLESS |
| [txtSNI](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1756) | SelectedSource.Sni | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [cmbFingerprint](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1772) | SelectedSource.Fingerprint | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · TLS 與 Reality 指紋、ALPN 可開啟原版選單或自行輸入，F4 或 Alt+下開啟 |
| [cmbAlpn](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1788) | SelectedSource.Alpn | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · TLS 與 Reality 指紋、ALPN 可開啟原版選單或自行輸入，F4 或 Alt+下開啟 |
| [togAllowInsecure](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1804) | AllowInsecure | 部分 | [editor](src/desktop/editor.rs) · 舊資料庫停用驗證的節點先暫停，改用系統信任或 Xray 憑證釘選，未提供停用驗證 |
| [txtEchConfigList](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1818) | SelectedSource.EchConfigList | 部分 | [editor](src/desktop/editor.rs) · Xray TLS 的 ECH、驗證名稱、SHA-256 或 PEM，PEM 優先 |
| [txtVerifyPeerCertByName](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1834) | SelectedSource.VerifyPeerCertByName | 部分 | [editor](src/desktop/editor.rs) · Xray TLS 的 ECH、驗證名稱、SHA-256 或 PEM，PEM 優先 |
| [btnFetchCert](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1874) | 獲取憑證 | 部分 | [editor](src/desktop/editor.rs) · 使用平台信任根驗證 TLS，載入葉憑證或伺服器傳送的鏈及指紋 |
| [btnFetchCertChain](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1879) | 獲取憑證鏈 | 部分 | [editor](src/desktop/editor.rs) · 使用平台信任根驗證 TLS，載入葉憑證或伺服器傳送的鏈及指紋 |
| [txtCertSha256Pinning](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1894) | CertSha | 部分 | [editor](src/desktop/editor.rs) · Xray TLS 的 ECH、驗證名稱、SHA-256 或 PEM，PEM 優先 |
| [txtCert](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1907) | Cert | 部分 | [editor](src/desktop/editor.rs) · Xray TLS 的 ECH、驗證名稱、SHA-256 或 PEM，PEM 優先 |
| [txtSNI2](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1946) | SelectedSource.Sni | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [cmbFingerprint2](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1962) | SelectedSource.Fingerprint | 已接上 | [editor/choices](src/desktop/editor/choices.rs) · TLS 與 Reality 指紋、ALPN 可開啟原版選單或自行輸入，F4 或 Alt+下開啟 |
| [txtPublicKey](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1978) | SelectedSource.PublicKey | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtShortId](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L1994) | SelectedSource.ShortId | 已接上 | [editor](src/desktop/editor.rs) · 節點編輯器 |
| [txtSpiderX](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L2010) | SelectedSource.SpiderX | 部分 | [editor](src/desktop/editor.rs) · Reality 路徑及 ML-DSA-65 驗證金鑰，限 Xray |
| [txtMldsa65Verify](../v2rayN/v2rayN.Windows/Views/AddServerWindow.xaml#L2026) | SelectedSource.Mldsa65Verify | 部分 | [editor](src/desktop/editor.rs) · Reality 路徑及 ML-DSA-65 驗證金鑰，限 Xray |

### [BackupAndRestoreView.xaml](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [txtMsg](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L26) | OperationMsg | 已接上 | [dav](src/desktop/dav.rs) · Tab 與 Shift+Tab 切換、鍵盤編輯、遮罩密碼、顯示結果。可手動加密保存與載入，透過 stdin 傳送認證 |
| [txtWebDavUrl](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L149) | SelectedSource.Url | 已接上 | [dav](src/desktop/dav.rs) · Tab 與 Shift+Tab 切換、鍵盤編輯、遮罩密碼、顯示結果。可手動加密保存與載入，透過 stdin 傳送認證 |
| [txtWebDavUserName](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L166) | SelectedSource.UserName | 已接上 | [dav](src/desktop/dav.rs) · Tab 與 Shift+Tab 切換、鍵盤編輯、遮罩密碼、顯示結果。可手動加密保存與載入，透過 stdin 傳送認證 |
| [txtWebDavPassword](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L182) | SelectedSource.Password | 已接上 | [dav](src/desktop/dav.rs) · Tab 與 Shift+Tab 切換、鍵盤編輯、遮罩密碼、顯示結果。可手動加密保存與載入，透過 stdin 傳送認證 |
| [txtWebDavDirName](../v2rayN/v2rayN.Windows/Views/BackupAndRestoreView.xaml#L198) | SelectedSource.DirName | 已接上 | [dav](src/desktop/dav.rs) · Tab 與 Shift+Tab 切換、鍵盤編輯、遮罩密碼、顯示結果。可手動加密保存與載入，透過 stdin 傳送認證 |

### [CheckUpdateView.xaml](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [togEnableUpdateViaProxy](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml#L32) | EnableUpdateViaProxy | 已接上 | [updates](src/desktop/updates.rs) · 透過執行中的本機 SOCKS 查詢，代理未啟動會拒絕而不改用直連 |
| [btnCheckOnly](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml#L37) | 僅檢查 | 部分 | [updates](src/desktop/updates.rs) · 勾選後檢查最近十個發行版本，顯示鎖定版本及檔案存在狀態，無法辨識任意替換的執行檔版本 |
| [btnCheckUpdate](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml#L44) | 檢查並更新 | 部分 | [updates](src/desktop/updates.rs) · 僅提供發行版本預覽和手動核對入口，不下載或安裝 |
| [lstCheckUpdates](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml#L54) | CheckUpdateModels | 已接上 | [updates](src/desktop/updates.rs) · 依原版列出 v2rayN、Xray、mihomo、sing_box 及 GeoFiles，逐項勾選、全選與保存 |
| [togAutoRefresh](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml#L80) | ToggleButton | 已接上 | [updates](src/desktop/updates.rs) · 依原版列出 v2rayN、Xray、mihomo、sing_box 及 GeoFiles，逐項勾選、全選與保存 |
| [IsCheckPreRelease](../v2rayN/v2rayN.Windows/Views/CheckUpdateView.xaml#L92) | ToggleButton | 已接上 | [updates](src/desktop/updates.rs) · 分別保存原版與 Xray 預發行版偏好，並套用至各自的查詢 |

### [ClashConnectionsView.xaml](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [txtHostFilter](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L24) | 主機過濾 | 已接上 | [clash](src/desktop/clash.rs) · 依原版比對主機、連接埠與嗅探名稱，區分大小寫 |
| [btnConnectionCloseAll](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L33) | 關閉所有連線 | 部分 | [clash](src/desktop/clash.rs) · 工具列與右鍵選單都需再次確認才會中斷全部 |
| [btnAutofitColumnWidth](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L43) | 自動調整列寬 | 已接上 | [clash](src/desktop/clash.rs) · 按可見內容估算各欄寬度，可復原預設值 |
| [togAutoRefresh](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L58) | AutoRefresh | 已接上 | [clash](src/desktop/clash.rs) · 可切換自動刷新與秒數，預設兩秒，獨立保存連線頁偏好 |
| [lstConnections](../v2rayN/v2rayN.Windows/Views/ClashConnectionsView.xaml#L64) | SelectedSource | 部分 | [clash](src/desktop/clash.rs) · 完整虛擬列表，按欄排序，含規則、代理鏈、傳輸、類型、程序、經過時間及流量，右鍵調整欄寬與欄位順序，重新開啟會保留，未支援拖曳調整 |

### [ClashProxiesView.xaml](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [cmbRulemode](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L35) | RuleModeSelected | 已接上 | [clash](src/desktop/clash.rs) · 依本機 API 提供的清單以模式下拉選單切換 |
| [cmbSorting](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L52) | SortingSelected | 已接上 | [clash](src/desktop/clash.rs) · 以排序下拉選單切換延遲、名稱或原始順序，保存排序偏好 |
| [togAutoRefresh](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L87) | AutoRefresh | 已接上 | [clash](src/desktop/clash.rs) · 可切換自動刷新與秒數，預設兩秒，獨立保存代理頁偏好 |
| [lstProxyGroups](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L93) | SelectedGroup | 已接上 | [clash](src/desktop/clash.rs) · 支援 Selector、URLTest、LoadBalance、Fallback，GLOBAL 置後 |
| [lstProxyDetails](../v2rayN/v2rayN.Windows/Views/ClashProxiesView.xaml#L137) | SelectedDetail | 已接上 | [clash](src/desktop/clash.rs) · 顯示群組成員、類型、最新延遲與活動出口，雙擊可選用 |

### [DNSSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L26) | 確定 | 部分 | [rules](src/desktop/rules.rs) · 本次 DNS 及解析策略，提供 5 個原版遠端 IP 預置，未涵蓋 DoH 組合 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L32) | 取消 | 部分 | [rules](src/desktop/rules.rs) · 本次 DNS 及解析策略，提供 5 個原版遠端 IP 預置，未涵蓋 DoH 組合 |
| [txtBasicDNSSettingsInvalid](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L64) | 已啟用自訂 DNS，此頁面的設定將不會生效 | 已接上 | [rules](src/desktop/rules.rs) · 顯示目前核心自訂模式的優先權 |
| [cmbDirectDNS](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L81) | DirectDNS | 部分 | [rules](src/desktop/rules.rs) · 提供原版 2 個直連 DNS IP，依網域區分 UDP 直連解析器及預設 DNS |
| [cmbRemoteDNS](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L105) | RemoteDNS | 部分 | [rules](src/desktop/rules.rs) · 本次 DNS 及解析策略，提供 5 個原版遠端 IP 預置，未涵蓋 DoH 組合 |
| [cmbBootstrapDNS](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L129) | BootstrapDNS | 部分 | [rules](src/desktop/rules.rs) · 可輸入或從下拉選擇原版兩組啟始 IP，僅 UDP 53 |
| [cmbDirectDNSStrategy](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L153) | Strategy4Freedom | 部分 | [rules](src/desktop/rules.rs) · 下拉選擇 auto、ipv4 或 ipv6，直連及節點策略跨核心共用 |
| [cmbRemoteDNSStrategy](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L177) | Strategy4Proxy | 部分 | [rules](src/desktop/rules.rs) · 本次 DNS 及解析策略，提供 5 個原版遠端 IP 預置，未涵蓋 DoH 組合 |
| [cmbProxyDialDNSStrategy](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L201) | Strategy4ProxyDial | 部分 | [rules](src/desktop/rules.rs) · 下拉選擇 auto、ipv4 或 ipv6，直連及節點策略跨核心共用 |
| [togParallelQuery](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L225) | ParallelQuery | 部分 | [rules](src/desktop/rules.rs) · Xray 平行查詢 |
| [togServeStale](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L239) | ServeStale | 已接上 | [rules](src/desktop/rules.rs) · Xray serveStale 與 sing-box optimistic |
| [togEnableHappyEyeballs](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L253) | EnableHappyEyeballs | 已接上 | [rules](src/desktop/rules.rs) · Xray 使用上游 250 ms、交錯 1、並行 4 的預設值 |
| [txtAdvancedDNSSettingsInvalid](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L291) | 已啟用自訂 DNS，此頁面的設定將不會生效 | 已接上 | [rules](src/desktop/rules.rs) · 顯示目前核心自訂模式的優先權 |
| [togUseSystemHosts](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L308) | UseSystemHosts | 已接上 | [rules](src/desktop/rules.rs) · 僅讀取系統 Hosts，上游常用 DNS 主機共 14 組。自訂優先 |
| [togAddCommonHosts](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L322) | AddCommonHosts | 已接上 | [rules](src/desktop/rules.rs) · 僅讀取系統 Hosts，上游常用 DNS 主機共 14 組。自訂優先 |
| [togFakeIP](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L342) | FakeIP | 部分 | [rules](src/desktop/rules.rs) · sing-box TUN 限上游預設網段，使用上游排除清單 |
| [cmbFakeIPRange](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L347) | FakeIPRange | 部分 | [rules](src/desktop/rules.rs) · sing-box TUN 限上游預設網段，使用上游排除清單 |
| [togFakeIPv6](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L376) | FakeIPv6 | 部分 | [rules](src/desktop/rules.rs) · sing-box TUN 限上游預設網段，使用上游排除清單 |
| [cmbFakeIPv6Range](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L382) | FakeIPv6Range | 部分 | [rules](src/desktop/rules.rs) · sing-box TUN 限上游預設網段，使用上游排除清單 |
| [togBlockBindingQuery](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L407) | BlockBindingQuery | 部分 | [rules](src/desktop/rules.rs) · sing-box 核心查詢類型封鎖 |
| [togBlockAAAAQuery](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L429) | BlockAAAAQuery | 部分 | [rules](src/desktop/rules.rs) · sing-box 核心查詢類型封鎖 |
| [cmbDirectExpectedIPs](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L451) | DirectExpectedIPs | 已接上 | [rules](src/desktop/rules.rs) · 下拉可選原版 CN、IR、RU 區域及空值，Xray 需本機 geoip 資料 |
| [txtHosts](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L476) | DNS 主機對應：（每行一組「網域名稱1 ip1 ip2」） | 部分 | [rules](src/desktop/rules.rs) · 多行編輯或貼上 Hosts 精確網域對應，無萬用字元 |
| [togRayCustomDNSEnableCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L507) | RayCustomDNSEnableCompatible | 部分 | [rules](src/desktop/rules.rs) · 兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式 |
| [btnImportDefConfig4V2rayCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L523) | 點擊匯入預設 DNS 設定 | 已接上 | [rules](src/desktop/rules.rs) · 依原版載入此核心一般與 TUN 兩組預設，另可選基礎範本 |
| [togUseSystemHostsCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L538) | UseSystemHostsCompatible | 部分 | [rules](src/desktop/rules.rs) · 兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式 |
| [cmbdomainStrategy4FreedomCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L550) | DomainStrategy4FreedomCompatible | 部分 | [rules](src/desktop/rules.rs) · 下拉選擇 auto、ipv4 或 ipv6，直連及節點策略跨核心共用 |
| [cmbdomainDNSAddressCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L563) | DomainDNSAddressCompatible | 部分 | [rules](src/desktop/rules.rs) · 可輸入或從下拉選擇原版兩組啟始 IP，僅 UDP 53 |
| [txtnormalDNSCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L579) | NormalDNSCompatible | 部分 | [rules](src/desktop/rules.rs) · 兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式 |
| [txttunDNSCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L592) | Tun 模式設定 | 部分 | [rules](src/desktop/rules.rs) · Xray TUN 另存獨立相容 DNS，僅明確啟用時使用 |
| [togSBCustomDNSEnableCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L620) | SBCustomDNSEnableCompatible | 部分 | [rules](src/desktop/rules.rs) · 兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式 |
| [btnImportDefConfig4SingboxCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L636) | 點擊匯入預設 DNS 設定 | 已接上 | [rules](src/desktop/rules.rs) · 依原版載入此核心一般與 TUN 兩組預設，另可選基礎範本 |
| [cmbdomainStrategy4OutCompatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L651) | DomainStrategy4Freedom2Compatible | 部分 | [rules](src/desktop/rules.rs) · 下拉選擇 auto、ipv4 或 ipv6，直連及節點策略跨核心共用 |
| [cmbdomainDNSAddress2Compatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L664) | DomainDNSAddress2Compatible | 部分 | [rules](src/desktop/rules.rs) · 可輸入或從下拉選擇原版兩組啟始 IP，僅 UDP 53 |
| [txtnormalDNS2Compatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L680) | NormalDNS2Compatible | 部分 | [rules](src/desktop/rules.rs) · 兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式 |
| [txttunDNS2Compatible](../v2rayN/v2rayN.Windows/Views/DNSSettingWindow.xaml#L693) | Tun 模式設定 | 部分 | [rules](src/desktop/rules.rs) · 兩核心可載入原版 DNSItem 加密草稿，分別編輯一般與 TUN JSON，僅支援部分格式 |

### [FullConfigTemplateWindow.xaml](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L26) | 確定 | 已接上 | [templates](src/desktop/templates.rs) · 確認後核對兩核心設定，以 Windows DPAPI 加密保存；取消與 Esc 還原草稿 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L32) | 取消 | 已接上 | [templates](src/desktop/templates.rs) · 確認後核對兩核心設定，以 Windows DPAPI 加密保存；取消與 Esc 還原草稿 |
| [rayFullConfigTemplateEnable](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L76) | EnableFullConfigTemplate4Ray | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [togAddProxyProtocolOutboundOnly4Ray](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L90) | AddProxyOnly4Ray | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [txtProxyDetour4Ray](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L102) | ProxyDetour4Ray | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [rayFullConfigTemplate](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L117) | FullConfigTemplate4Ray | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [rayFullTunConfigTemplate](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L130) | FullTunConfigTemplate4Ray | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [sbFullConfigTemplateEnable](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L177) | EnableFullConfigTemplate4Singbox | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [togAddProxyProtocolOutboundOnly4Singbox](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L191) | AddProxyOnly4Singbox | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [txtProxyDetour4Singbox](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L203) | ProxyDetour4Singbox | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [sbFullConfigTemplate](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L218) | FullConfigTemplate4Singbox | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |
| [sbFullTunConfigTemplate](../v2rayN/v2rayN.Windows/Views/FullConfigTemplateWindow.xaml#L231) | FullTunConfigTemplate4Singbox | 已接上 | [templates](src/desktop/templates.rs) · Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤 |

### [GlobalHotkeySettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnReset](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L26) | 重設 | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [btnSave](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L32) | 確定 | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L38) | 取消 | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [txtGlobalHotkey0](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L85) | TextBox | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [txtGlobalHotkey1](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L102) | TextBox | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [txtGlobalHotkey2](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L119) | TextBox | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [txtGlobalHotkey3](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L135) | TextBox | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |
| [txtGlobalHotkey4](../v2rayN/v2rayN.Windows/Views/GlobalHotkeySettingWindow.xaml#L151) | TextBox | 已接上 | [tools](src/desktop/tools.rs) · 五項錄製及持久化，支援相同組合依順序觸發，匯入後先顯示草稿 |

### [MainWindow.xaml](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnNewUpdate](../v2rayN/v2rayN.Windows/Views/MainWindow.xaml#L331) | 有更新 | 部分 | [updates](src/desktop/updates.rs) · 讀取鎖定清單，查詢原版及核心發行記錄，開啟 GitHub |

### [MsgView.xaml](../v2rayN/v2rayN.Windows/Views/MsgView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [cmbMsgFilter](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L23) | 過濾 (允許正則) | 已接上 | [logs](src/desktop/logs.rs) · 原版預設清單、自訂正規表示式、偏好匯入與保存 |
| [btnCopy](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L33) | 複製所有 | 已接上 | [logs](src/desktop/logs.rs) · 複製目前顯示的所有記錄 |
| [btnClear](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L43) | 清除所有 | 已接上 | [logs](src/desktop/logs.rs) · 清空畫面，不刪除核心日誌檔 |
| [togAutoRefresh](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L58) | 自動重新整理 | 已接上 | [logs](src/desktop/logs.rs) · 暫停及恢復更新，可自動捲至末行 |
| [togScrollToEnd](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L69) | 自動滾動到末尾 | 已接上 | [logs](src/desktop/logs.rs) · 暫停及恢復更新，可自動捲至末行 |
| [txtMsg](../v2rayN/v2rayN.Windows/Views/MsgView.xaml#L76) | TextBox | 部分 | [logs](src/desktop/logs.rs) · 切換應用與兩種核心日誌，讀取末 96 KiB、最多 500 行，點選後可用 Shift 搭配左右鍵或 Home、End 選字 |

### [OptionSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L33) | 確定 | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L39) | 取消 | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [txtlocalPort](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L92) | LocalPort | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [togSecondLocalPortEnabled](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L115) | SecondLocalPortEnabled | 已接上 | [options](src/desktop/options.rs) · 主連接埠加一的本機混合入口 socks2，測試與相容橋接內層不額外開埠 |
| [togudpEnabled](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L129) | UdpEnabled | 已接上 | [options](src/desktop/options.rs) · Xray 混合入口 UDP，HTTP、TLS、QUIC 獨立選擇，TUN 僅路由另設開關 |
| [togsniffingEnabled](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L143) | SniffingEnabled | 部分 | [options](src/desktop/options.rs) · 支援雙核心。依賴協定的路由仍會啟用嗅探 |
| [clbdestOverride](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L157) | ListBox | 已接上 | [options](src/desktop/options.rs) · Xray 混合入口 UDP，HTTP、TLS、QUIC 獨立選擇，TUN 僅路由另設開關 |
| [togrouteOnly](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L174) | RouteOnly | 已接上 | [options](src/desktop/options.rs) · Xray 混合入口 UDP，HTTP、TLS、QUIC 獨立選擇，TUN 僅路由另設開關 |
| [togAllowLANConn](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L188) | AllowLANConn | 部分 | [options/lan](src/desktop/options/lan.rs) · 需指定私有 IPv4 和獨立帳密，僅本次開啟 SOCKS5，憑證不匯出、不持久化 |
| [togNewPort4LAN](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L202) | NewPort4LAN | 部分 | [options/lan](src/desktop/options/lan.rs) · 需指定私有 IPv4 和獨立帳密，僅本次開啟 SOCKS5，憑證不匯出、不持久化 |
| [txtuser](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L216) | User | 部分 | [options/lan](src/desktop/options/lan.rs) · 需指定私有 IPv4 和獨立帳密，僅本次開啟 SOCKS5，憑證不匯出、不持久化 |
| [txtpass](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L231) | Pass | 部分 | [options/lan](src/desktop/options/lan.rs) · 需指定私有 IPv4 和獨立帳密，僅本次開啟 SOCKS5，憑證不匯出、不持久化 |
| [toglogEnabled](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L246) | LogEnabled | 部分 | [options](src/desktop/options.rs) · 核心日誌輸出至使用者設定目錄，可選四種等級，測試期間停用 |
| [cmbloglevel](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L260) | Loglevel | 部分 | [options](src/desktop/options.rs) · 核心日誌輸出至使用者設定目錄，可選四種等級，測試期間停用 |
| [cmbdefFingerprint](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L276) | DefFingerprint | 已接上 | [options](src/desktop/options.rs) · 提供原版十種指紋與預設值，套用至未指定指紋的支援 TLS 節點 |
| [cmbdefUserAgent](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L292) | DefUserAgent | 部分 | [options](src/desktop/options.rs) · WS / HTTP Upgrade 可選原版五種 User-Agent，保留節點明確指定的值 |
| [cmbmux4SboxProtocol](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L314) | Mux4SboxProtocol | 部分 | [options](src/desktop/options.rs) · 全域 Mux 與 XUDP 參數，部分協定且不套用 Vision |
| [togenableCacheFile4Sbox](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L329) | EnableCacheFile4Sbox | 已接上 | [options](src/desktop/options.rs) · sing-box 快取儲存於使用者設定目錄 |
| [txtUpMbps](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L349) | HyUpMbps | 部分 | [options](src/desktop/options.rs) · Hysteria2 預設速率，保留節點自訂值，提供常見選項 |
| [txtDownMbps](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L355) | HyDownMbps | 部分 | [options](src/desktop/options.rs) · Hysteria2 預設速率，保留節點自訂值，提供常見選項 |
| [togenableFragment](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L370) | EnableFragment | 部分 | [options/fragment](src/desktop/options/fragment.rs) · Xray 與 sing-box 支援出站及最終分片，略過部分非 TCP 或既有設定 |
| [cmbFragmentPackets](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L406) | FragmentPackets | 部分 | [options/fragment](src/desktop/options/fragment.rs) · Xray 依原版提供封包選項、長度與延遲區間、最大分割次數並驗證輸入 |
| [txtFragmentLengths](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L422) | FragmentLengths | 部分 | [options/fragment](src/desktop/options/fragment.rs) · Xray 依原版提供封包選項、長度與延遲區間、最大分割次數並驗證輸入 |
| [txtFragmentDelays](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L440) | FragmentDelays | 部分 | [options/fragment](src/desktop/options/fragment.rs) · Xray 依原版提供封包選項、長度與延遲區間、最大分割次數並驗證輸入 |
| [txtFragmentMaxSplit](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L458) | FragmentMaxSplit | 部分 | [options/fragment](src/desktop/options/fragment.rs) · Xray 依原版提供封包選項、長度與延遲區間、最大分割次數並驗證輸入 |
| [togenableFinalFragment](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L478) | EnableFinalFragment | 部分 | [options/fragment](src/desktop/options/fragment.rs) · Xray 與 sing-box 支援出站及最終分片，略過部分非 TCP 或既有設定 |
| [txtbindInterface](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L500) | BindInterface | 部分 | [options/lan](src/desktop/options/lan.rs) · 設定主要代理出站介面與 IPv4 來源，未套用到所有群組 |
| [txtsendThrough](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L524) | SendThrough | 部分 | [options/lan](src/desktop/options/lan.rs) · 設定主要代理出站介面與 IPv4 來源，未套用到所有群組 |
| [txtmux4RayConcurrency](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L574) | Mux4RayConcurrency | 部分 | [options](src/desktop/options.rs) · 全域 Mux 與 XUDP 參數，部分協定且不套用 Vision |
| [txtmux4RayXudpConcurrency](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L590) | Mux4RayXudpConcurrency | 部分 | [options](src/desktop/options.rs) · 全域 Mux 與 XUDP 參數，部分協定且不套用 Vision |
| [cmbmux4RayXudpProxyUDP443](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L606) | Mux4RayXudpProxyUDP443 | 部分 | [options](src/desktop/options.rs) · 全域 Mux 與 XUDP 參數，部分協定且不套用 Vision |
| [togAutoRun](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L657) | AutoRun | 部分 | [options/startup](src/desktop/options/startup.rs) · Windows 登入時啟動，可在儲存設定時更新本人登錄值，僅 mock 驗證 |
| [togEnableStatistics](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L679) | EnableStatistics | 部分 | [options](src/desktop/options.rs) · sing-box 混合與 Xray 分流用量及即時速率，需個別開啟本機統計，Xray 本機 API 沒有認證 |
| [togDisplayRealTimeSpeed](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L693) | DisplayRealTimeSpeed | 部分 | [options](src/desktop/options.rs) · sing-box 混合與 Xray 分流用量及即時速率，需個別開啟本機統計，Xray 本機 API 沒有認證 |
| [togKeepOlderDedupl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L707) | KeepOlderDedupl | 部分 | [options](src/desktop/options.rs) · 手動去重可保留首筆或末筆 |
| [togEnableAutoAdjustMainLvColWidth](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L721) | EnableAutoAdjustMainLvColWidth | 部分 | [options](src/desktop/options.rs) · 依篩選結果前 500 筆調整位址欄寬 |
| [togAutoHideStartup](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L735) | AutoHideStartup | 部分 | [options](src/desktop/options.rs) · Windows 啟動時隱藏至系統匣，需系統匣可用 |
| [togEnableDragDropSort](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L749) | EnableDragDropSort | 部分 | [options](src/desktop/options.rs) · 停止核心及測試時可拖放排序單一節點 |
| [togDoubleClick2Activate](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L763) | DoubleClick2Activate | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [togEnableHWA](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L777) | EnableHWA | 已接上 | [options](src/desktop/options.rs) · 硬體加速或 Windows WARP，重啟後生效 |
| [cmbRootCertificateProvider](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L791) | RootCertProvider | 部分 | [options](src/desktop/options.rs) · sing-box 支援 system、chrome、mozilla 憑證來源 |
| [cmbcurrentFontFamily](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L815) | CurrentFontFamily | 已接上 | [options/fonts](src/desktop/options/fonts.rs) · 列出系統字型，依名稱匯入及保存，缺少字型時回退 |
| [cmbSubConvertUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L839) | SubConvertUrl | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 每個來源自訂 HTTPS 服務，支援 url={0} 範本，僅傳送主訂閱 |
| [cmbMainGirdOrientation](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L856) | MainGirdOrientation | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [txtautoUpdateInterval](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L871) | AutoUpdateInterval | 部分 | [options/sources](src/desktop/options/sources.rs) · 手動或依時數下載到 rule-downloads，提供原版來源及目前路由的區域 SRS，僅檢查格式，需手動選用 |
| [cmbGetFilesSourceUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L887) | GeoFileSourceUrl | 部分 | [options/sources](src/desktop/options/sources.rs) · 手動或依時數下載到 rule-downloads，提供原版來源及目前路由的區域 SRS，僅檢查格式，需手動選用 |
| [cmbSrsFilesSourceUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L911) | SrsFileSourceUrl | 部分 | [options/sources](src/desktop/options/sources.rs) · 手動或依時數下載到 rule-downloads，提供原版來源及目前路由的區域 SRS，僅檢查格式，需手動選用 |
| [cmbRoutingRulesSourceUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L935) | RoutingRulesSourceUrl | 部分 | [options/sources](src/desktop/options/sources.rs) · 手動或依時數下載到 rule-downloads，提供原版來源及目前路由的區域 SRS，僅檢查格式，需手動選用 |
| [cmbMixedConcurrencyCount](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L980) | MixedConcurrencyCount | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [cmbSpeedTestTimeout](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L995) | SpeedTestTimeout | 已接上 | [options](src/desktop/options.rs) · 常用設定可編輯、取消及儲存，測試下拉包含原版 10 至 29 併發與 10 至 30 秒選項 |
| [cmbSpeedTestUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1010) | SpeedTestUrl | 已接上 | [options](src/desktop/options.rs) · 原版 7 個下載及 6 個延遲網址，支援下拉選擇或自訂 HTTP、HTTPS 網址 |
| [cmbSpeedPingTestUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1026) | SpeedPingTestUrl | 已接上 | [options](src/desktop/options.rs) · 原版 7 個下載及 6 個延遲網址，支援下拉選擇或自訂 HTTP、HTTPS 網址 |
| [cmbUdpTestTarget](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1042) | UdpTestTarget | 部分 | [options](src/desktop/options.rs) · 提供原版八種 NTP、DNS、STUN 目標與六種出口 IP 查詢服務 |
| [cmbIPAPIUrl](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1058) | IPAPIUrl | 部分 | [options](src/desktop/options.rs) · 提供原版八種 NTP、DNS、STUN 目標與六種出口 IP 查詢服務 |
| [tognotProxyLocalAddress](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1079) | NotProxyLocalAddress | 部分 | [options](src/desktop/options.rs) · Windows 系統代理支援四種協定組合、略過本機名稱及自訂例外，空白保留原例外，僅模擬驗證 |
| [cmbsystemProxyAdvancedProtocol](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1091) | SystemProxyAdvancedProtocol | 部分 | [options](src/desktop/options.rs) · Windows 系統代理支援四種協定組合、略過本機名稱及自訂例外，空白保留原例外，僅模擬驗證 |
| [txtCustomSystemProxyPacPath](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1106) | CustomSystemProxyPacPath | 部分 | [tools](src/desktop/tools.rs) · 選取自訂 PAC 檔案，限本次執行 |
| [btnBrowseCustomSystemProxyPacPath](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1114) | 瀏覽 | 部分 | [tools](src/desktop/tools.rs) · 選取自訂 PAC 檔案，限本次執行 |
| [txtsystemProxyExceptions](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1129) | SystemProxyExceptions | 部分 | [options](src/desktop/options.rs) · Windows 系統代理支援四種協定組合、略過本機名稱及自訂例外，空白保留原例外，僅模擬驗證 |
| [togXrayRouteOnly](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1174) | XrayRouteOnly | 已接上 | [options](src/desktop/options.rs) · Xray 混合入口 UDP，HTTP、TLS、QUIC 獨立選擇，TUN 僅路由另設開關 |
| [togAutoRoute](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1188) | TunAutoRoute | 部分 | [options](src/desktop/options.rs) · 適用於明確啟用的 sing-box TUN |
| [togStrictRoute](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1202) | TunStrictRoute | 部分 | [options](src/desktop/options.rs) · 適用於明確啟用的 sing-box TUN |
| [cmbStack](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1216) | TunStack | 部分 | [options](src/desktop/options.rs) · 適用於明確啟用的 sing-box TUN |
| [cmbMtu](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1232) | TunMtu | 已接上 | [options](src/desktop/options.rs) · Xray、sing-box TUN 支援原版 MTU 選項及 IPv6 位址開關 |
| [cmbIcmpRoutingPolicy](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1249) | TunIcmpRouting | 已接上 | [options](src/desktop/options.rs) · sing-box TUN 支援全部五種 ICMP 路由策略 |
| [togEnableIPv6Address](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1265) | TunEnableIPv6Address | 已接上 | [options](src/desktop/options.rs) · Xray、sing-box TUN 支援原版 MTU 選項及 IPv6 位址開關 |
| [togEnableLegacyProtect](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1279) | TunEnableLegacyProtect | 部分 | [options/legacy](src/desktop/options/legacy.rs) · Xray 一般節點可透過本機驗證 SOCKS 與 sing-box TUN 橋接，尚未實際啟用虛擬網卡驗證 |
| [txtRouteExcludeAddress](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1302) | TunRouteExcludeAddress | 部分 | [options](src/desktop/options.rs) · TUN 自動路由可略過三段私有 IPv4 網址 |
| [cmbIpv4Address](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1330) | TunIPv4Address | 已接上 | [options](src/desktop/options.rs) · 雙核心 TUN 可各自選用原版八個 IPv4 和 IPv6 網段 |
| [cmbIpv6Address](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1346) | TunIPv6Address | 已接上 | [options](src/desktop/options.rs) · 雙核心 TUN 可各自選用原版八個 IPv4 和 IPv6 網段 |
| [cmbDnsMode](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1362) | TunDnsMode | 已接上 | [options](src/desktop/options.rs) · TUN DNS 模式支援預設、disabled、native 及 hijack |
| [cmbCoreType1](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1399) | CoreType1 | 已接上 | [options](src/desktop/options.rs) · 依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用 |
| [cmbCoreType2](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1414) | CoreType2 | 部分 | [options](src/desktop/options.rs) · Custom Pre 可選 Xray 或 sing-box，新增自訂完整設定沿用選擇，既有設定沿用原核心 |
| [cmbCoreType3](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1429) | CoreType3 | 已接上 | [options](src/desktop/options.rs) · 依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用 |
| [cmbCoreType4](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1444) | CoreType4 | 已接上 | [options](src/desktop/options.rs) · 依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用 |
| [cmbCoreType5](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1459) | CoreType5 | 已接上 | [options](src/desktop/options.rs) · 依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用 |
| [cmbCoreType6](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1474) | CoreType6 | 已接上 | [options](src/desktop/options.rs) · 依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用 |
| [cmbCoreType7](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1489) | CoreType7 | 已接上 | [options](src/desktop/options.rs) · 依原版下拉選取 Xray、sing_box，支援數字及文字偏好匯入，節點啟動與測試套用 |
| [cmbCoreType9](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1504) | CoreType9 | 部分 | [options](src/desktop/options.rs) · 下拉及偏好匯入支援 Xray 與 sing-box，指定遠端 DNS 仍需 Xray |
| [cmbCoreType14](../v2rayN/v2rayN.Windows/Views/OptionSettingWindow.xaml#L1519) | CoreType14 | 部分 | [options](src/desktop/options.rs) · 可選 Xray、sing-box 或跟隨目前核心。內附 sing-box 不支援 masque-client，啟動時提示並保留偏好 |

### [ProfilesSelectWindow.xaml](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml#L31) | 確定 | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml#L37) | 取消 | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |
| [lstGroup](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml#L48) | 訂閱分組 | 部分 | [picker](src/desktop/picker.rs) · 循環選取已有分組 |
| [btnAutofitColumnWidth](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml#L62) | 自動調整列寬 | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |
| [txtServerFilter](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml#L72) | 過濾器，按 Enter 執行 | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |
| [lstProfiles](../v2rayN/v2rayN.Windows/Views/ProfilesSelectWindow.xaml#L83) | SelectedProfile | 已接上 | [picker](src/desktop/picker.rs) · 跨組候選、全選、篩選確認與自動列寬 |

### [ProfilesView.xaml](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [lstGroup](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L25) | 訂閱分組 | 已接上 | [tools/subgroups](src/desktop/tools/subgroups.rs) · 按排序列出空組與本機分組，點選切換，雙擊編輯訂閱分組 |
| [btnEditSub](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L39) | 編輯 | 已接上 | [tools](src/desktop/tools.rs) · 直接編輯目前訂閱分組，儲存或取消後返回節點頁 |
| [btnAddSub](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L49) | 新增 | 已接上 | [actions](src/desktop/actions.rs) · 加號直接開啟新增訂閱草稿，取消不建立來源 |
| [txtServerFilter](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L60) | 過濾器，按 Enter 執行 | 已接上 | [actions](src/desktop/actions.rs) · 文字篩選 |
| [btnAutofitColumnWidth](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L71) | 自動調整列寬 | 部分 | [options](src/desktop/options.rs) · 點擊位址欄標題切換自適應寬度 |
| [btnFastRealPing](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L82) | 一鍵測試真連線延遲 | 部分 | [diagnostic](src/desktop/diagnostic.rs) · 針對目前可見清單執行真實延遲測試 |
| [lstProfiles](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L101) | SelectedProfile | 部分 | [view](src/desktop/view.rs) · 分組列與選單直接切換，顯示節點數 |
| [cmbMoveToGroup](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L187) | 訂閱分組 | 已接上 | [tools/subgroups](src/desktop/tools/subgroups.rs) · 單選或多選後直接點選目的分組，支援空組與移出分組，維持目前檢視 |
| [colTodayUp](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L348) | 今日上傳 | 部分 | [options/usage](src/desktop/options/usage.rs) · 需開啟核心統計及儲存用量，點擊流量顯示四欄。依名稱、群組與端點區分，sing-box 包含直連，取樣間隔約一秒 |
| [colIpInfo](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L355) | IP 資訊 | 部分 | [diagnostic](src/desktop/diagnostic.rs) · 依要求經核心查詢出口 IP、國別和城市 |
| [colTodayDown](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L362) | 今日下載 | 部分 | [options/usage](src/desktop/options/usage.rs) · 需開啟核心統計及儲存用量，點擊流量顯示四欄。依名稱、群組與端點區分，sing-box 包含直連，取樣間隔約一秒 |
| [colTotalUp](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L368) | 總上傳 | 部分 | [options/usage](src/desktop/options/usage.rs) · 需開啟核心統計及儲存用量，點擊流量顯示四欄。依名稱、群組與端點區分，sing-box 包含直連，取樣間隔約一秒 |
| [colTotalDown](../v2rayN/v2rayN.Windows/Views/ProfilesView.xaml#L374) | 總下載 | 部分 | [options/usage](src/desktop/options/usage.rs) · 需開啟核心統計及儲存用量，點擊流量顯示四欄。依名稱、群組與端點區分，sing-box 包含直連，取樣間隔約一秒 |

### [QrcodeView.xaml](../v2rayN/v2rayN.Windows/Views/QrcodeView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [imgQrcode](../v2rayN/v2rayN.Windows/Views/QrcodeView.xaml#L25) | Image | 已接上 | [diagnostic](src/desktop/diagnostic.rs) · 分享 QR 碼 |
| [txtContent](../v2rayN/v2rayN.Windows/Views/QrcodeView.xaml#L32) | TextBox | 部分 | [view](src/desktop/view.rs) · QR 原文與剪貼簿 |

### [RoutingRuleDetailsWindow.xaml](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [txtRemarks](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L44) | Remarks | 已接上 | [rules](src/desktop/rules.rs) · 編輯草稿並檢查條件 |
| [togEnabled](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L59) | Enabled | 已接上 | [rules](src/desktop/rules.rs) · 編輯草稿並檢查條件 |
| [cmbRuleType](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L73) | RuleType | 部分 | [rules](src/desktop/rules.rs) · 保留空值、路由、DNS 及全部四種狀態，僅 DNS 限網域及直連或代理解析器 |
| [cmbOutboundTag](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L97) | OutboundTag | 已接上 | [rules](src/desktop/rules.rs) · 可編輯出口名稱、切換三個預設出口或選擇節點 |
| [btnSelectProfile](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L113) | 選擇節點 | 部分 | [rules](src/desktop/rules.rs) · 可按名稱、訂閱群組與協定分頁搜尋，僅支援唯一名稱及非群組節點 |
| [txtPort](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L132) | Port | 已接上 | [rules](src/desktop/rules.rs) · 編輯草稿並檢查條件 |
| [clbProtocol](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L156) | ListBox | 已接上 | [rules](src/desktop/rules.rs) · 協定多選，自動啟用路由嗅探 |
| [clbInboundTag](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L183) | ListBox | 部分 | [rules](src/desktop/rules.rs) · 支援 SOCKS、HTTP、TUN 入站，未啟用時拒絕套用 |
| [cmbNetwork](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L206) | Network | 已接上 | [rules](src/desktop/rules.rs) · 編輯草稿並檢查條件 |
| [chkAutoSort](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L234) | AutoSort | 已接上 | [rules](src/desktop/rules.rs) · 儲存時排序與去除重複網域和 IP |
| [btnSave](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L238) | 確定 | 已接上 | [rules](src/desktop/rules.rs) · 編輯草稿並檢查條件 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L244) | 取消 | 已接上 | [rules](src/desktop/rules.rs) · 編輯草稿並檢查條件 |
| [txtDomain](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L265) | Domain | 部分 | [rules](src/desktop/rules.rs) · 多行輸入 domain、full、keyword、IP 或 CIDR，區域條件須獨立成規則 |
| [txtIP](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L277) | IP | 部分 | [rules](src/desktop/rules.rs) · 多行輸入 domain、full、keyword、IP 或 CIDR，區域條件須獨立成規則 |
| [txtProcess](../v2rayN/v2rayN.Windows/Views/RoutingRuleDetailsWindow.xaml#L289) | Process | 部分 | [rules](src/desktop/rules.rs) · 多行輸入 Xray 與 sing-box 精確程序名稱，尚不支援程序路徑 |

### [RoutingRuleSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L75) | 確定 | 部分 | [rules](src/desktop/rules.rs) · 本次套用或重設草稿，支援 proxy / direct / block |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L81) | 取消 | 部分 | [rules](src/desktop/rules.rs) · 本次套用或重設草稿，支援 proxy / direct / block |
| [txtRemarks](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L116) | SelectedRouting.Remarks | 已接上 | [rules](src/desktop/rules.rs) · 本機規則集名稱及排序 |
| [txtSort](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L133) | SelectedRouting.Sort | 已接上 | [rules](src/desktop/rules.rs) · 本機規則集名稱及排序 |
| [cmbdomainStrategy](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L153) | SelectedRouting.DomainStrategy | 部分 | [rules](src/desktop/rules.rs) · 具名規則集保留雙核心策略，sing-box 主動解析須指定 DNS |
| [cmbdomainStrategy4Singbox](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L163) | SelectedRouting.DomainStrategy4Singbox | 部分 | [rules](src/desktop/rules.rs) · 具名規則集保留雙核心策略，sing-box 主動解析須指定 DNS |
| [txtUrl](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L177) | SelectedRouting.Url | 部分 | [rules](src/desktop/rules.rs) · 本次 HTTPS 直連下載與匯入預覽，網址不持久化，支援取代或附加 |
| [txtCustomIcon](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L195) | SelectedRouting.CustomIcon | 已接上 | [rules](src/desktop/rules.rs) · 輸入路徑或瀏覽 PNG 及 ICO，保存路徑與縮圖並在清單顯示 |
| [btnBrowseCustomIcon](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L205) | 瀏覽 | 已接上 | [rules](src/desktop/rules.rs) · 輸入路徑或瀏覽 PNG 及 ICO，保存路徑與縮圖並在清單顯示 |
| [txtCustomRulesetPath4Singbox](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L224) | SelectedRouting.CustomRulesetPath4Singbox | 部分 | [rules](src/desktop/rules.rs) · sing-box 本機二進位 geoip-*.srs、geosite-*.srs 目錄 |
| [btnBrowseCustomRulesetPath4Singbox](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L234) | 瀏覽 | 部分 | [rules](src/desktop/rules.rs) · sing-box 本機二進位 geoip-*.srs、geosite-*.srs 目錄 |
| [cmbFinalOutboundTag](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L253) | FinalOutboundTag | 部分 | [rules](src/desktop/rules.rs) · 本次套用或重設草稿，支援 proxy / direct / block |
| [lstRules](../v2rayN/v2rayN.Windows/Views/RoutingRuleSettingWindow.xaml#L270) | SelectedSource | 已接上 | [rules](src/desktop/rules.rs) · 依序編輯路由，支援多選與輸出 v2rayN JSON |

### [RoutingSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [cmbdomainStrategy](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L76) | DomainStrategy | 部分 | [rules](src/desktop/rules.rs) · 可編輯本次策略，sing-box 主動解析須指定 DNS |
| [cmbdomainStrategy4Singbox](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L95) | DomainStrategy4Singbox | 部分 | [rules](src/desktop/rules.rs) · 可編輯本次策略，sing-box 主動解析須指定 DNS |
| [lstRoutings](../v2rayN/v2rayN.Windows/Views/RoutingSettingWindow.xaml#L106) | SelectedSource | 已接上 | [rules](src/desktop/rules.rs) · 本機具名規則集，支援多選、載入、刪除與更新 |

### [StatusBarView.xaml](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [txtSpeedProxyDisplay](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L27) | SpeedProxyDisplay | 部分 | [options/xstats](src/desktop/options/xstats.rs) · Xray 代理與直連分開顯示，sing-box 顯示混合計數；只支援預設出站標記 |
| [txtSpeedDirectDisplay](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L32) | SpeedDirectDisplay | 部分 | [options/xstats](src/desktop/options/xstats.rs) · Xray 代理與直連分開顯示，sing-box 顯示混合計數；只支援預設出站標記 |
| [txtInboundDisplay](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L43) | InboundDisplay | 部分 | [view](src/desktop/view.rs) · 顯示部分執行狀態 |
| [txtInboundLanDisplay](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L45) | InboundLanDisplay | 部分 | [options](src/desktop/options.rs) · 本次啟用後顯示 LAN 入口 |
| [togEnableTun](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L60) | 啟用 Tun | 部分 | [tun_mode](src/desktop/tun_mode.rs) · 狀態列切換、驗證及回復，尚未實測管理員模式與系統路由 |
| [cmbSystemProxy](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L73) | 系統代理 | 部分 | [tools](src/desktop/tools.rs) · 狀態列與托盤提供四種代理模式，支援依選定節點啟動，待真機驗證 |
| [cmbRoutings2](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L87) | 路由 | 部分 | [view](src/desktop/view.rs) · 底部直接切換路由，部分自訂設定須先停止核心 |
| [txtRunningServerDisplay](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L99) | RunningServerDisplay | 部分 | [view](src/desktop/view.rs) · 顯示部分執行狀態 |
| [txtRunningInfoDisplay](../v2rayN/v2rayN.Windows/Views/StatusBarView.xaml#L101) | RunningInfoDisplay | 部分 | [view](src/desktop/view.rs) · 顯示部分執行狀態 |

### [SubEditWindow.xaml](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnSave](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L33) | 確定 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |
| [btnCancel](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L39) | 取消 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |
| [txtRemarks](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L80) | SelectedSource.Remarks | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |
| [cmbSubItemType](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L97) | SubItemType | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 可新增、匯入或編輯不含網址的本機分組，更新佇列排除本機分組 |
| [txtUrl](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L134) | 普通分組此處請留空 | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入或貼上 HTTPS 網址，編輯時遮罩，平時只顯示主機 |
| [txtMoreUrl](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L157) | 普通分組此處請留空 | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 逗號及空白分隔的附加 HTTPS 網址，上限八項 |
| [togEnable](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L182) | SelectedSource.Enabled | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |
| [txtAutoUpdateInterval](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L188) | 普通分組此處請留空 | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 原版分鐘數與零值停用，手動開啟單來源排程後按上次更新時間計算，成功後保存時間 |
| [txtFilter](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L214) | 普通分組此處請留空 | 已接上 | [tools/feed_input](src/desktop/tools/feed_input.rs) · 標頭遮罩、Shift+Enter 換行及名稱正則輸入，儲存時驗證 |
| [cmbConvertTarget](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L231) | 不需要轉換時請留空 | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 可指定信任的轉換服務，預解析限系統 DNS |
| [txtUserAgent](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L246) | 普通分組此處請留空 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |
| [cmbPreResolve](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L263) | 普通分組此處請留空 | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 可指定信任的轉換服務，預解析限系統 DNS |
| [txtRequestHeaders](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L281) | SelectedSource.RequestHeaders | 已接上 | [tools/feed_input](src/desktop/tools/feed_input.rs) · 標頭遮罩、Shift+Enter 換行及名稱正則輸入，儲存時驗證 |
| [txtSort](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L303) | SelectedSource.Sort | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |
| [cmbCustomCoreType](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L336) | CustomCoreType | 部分 | [tools/feeds](src/desktop/tools/feeds.rs) · 保留原始列舉，支援 Xray 與 sing-box |
| [txtPreSocksPort](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L351) | *自訂設定的 Socks 埠值，可留空；當設定此值後，將使用 Xray/sing-box (Tun) 額外啟動一個前置 Socks 服務，提供分流和速度顯示等功能 | 已接上 | [tools/feed_input](src/desktop/tools/feed_input.rs) · 逐字輸入前置埠與前後置名稱，沿用原版別名匹配並保留自訂設定埠 |
| [txtPrevProfile](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L369) | 請確保節點別名存在並且唯一 | 已接上 | [tools/feed_input](src/desktop/tools/feed_input.rs) · 逐字輸入前置埠與前後置名稱，沿用原版別名匹配並保留自訂設定埠 |
| [btnSelectPrevProfile](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L379) | 選擇節點 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 選擇名稱唯一的前後置節點，支援清除與取消 |
| [txtNextProfile](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L395) | 請確保節點別名存在並且唯一 | 已接上 | [tools/feed_input](src/desktop/tools/feed_input.rs) · 逐字輸入前置埠與前後置名稱，沿用原版別名匹配並保留自訂設定埠 |
| [btnSelectNextProfile](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L405) | 選擇節點 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 選擇名稱唯一的前後置節點，支援清除與取消 |
| [txtMemo](../v2rayN/v2rayN.Windows/Views/SubEditWindow.xaml#L421) | SelectedSource.Memo | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 逐字輸入、選取、復原與加密儲存 |

### [SubscriptionWorkflowView.xaml](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [btnRun](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L25) | 運行工作流程 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 執行更新、真延遲、移除失敗與排序 |
| [btnClose](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L31) | 關閉 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 執行更新、真延遲、移除失敗與排序 |
| [subscriptionList](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L56) | IsBusy | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 勾選多個啟用的訂閱，依列表順序逐組更新與測試，逐項顯示結果，儲存選取與流程選項 |
| [Remarks](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L64) | ToggleButton | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 勾選多個啟用的訂閱，依列表順序逐組更新與測試，逐項顯示結果，儲存選取與流程選項 |
| [subscriptionOptions](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L101) | IsBusy | 已接上 | [tools/workflow](src/desktop/tools/workflow.rs) · 勾選多個啟用的訂閱，依列表順序逐組更新與測試，逐項顯示結果，儲存選取與流程選項 |
| [chkUseProxy](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L113) | 通过代理更新 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 執行更新、真延遲、移除失敗與排序 |
| [chkAutoTest](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L128) | 更新後測試真連線延遲 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 執行更新、真延遲、移除失敗與排序 |
| [chkAutoRemove](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L143) | 按測試結果移除無效 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 執行更新、真延遲、移除失敗與排序 |
| [chkAutoSort](../v2rayN/v2rayN.Windows/Views/SubscriptionWorkflowView.xaml#L158) | 按測試結果排序 | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 執行更新、真延遲、移除失敗與排序 |

### [SubSettingWindow.xaml](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [lstSubscription](../v2rayN/v2rayN.Windows/Views/SubSettingWindow.xaml#L84) | SelectedSource | 已接上 | [tools/feeds](src/desktop/tools/feeds.rs) · 單選、Ctrl 多選、Shift 範圍、右鍵選單及雙擊編輯 |

### [ThemeSettingView.xaml](../v2rayN/v2rayN.Windows/Views/ThemeSettingView.xaml)

| 原名與位置 | 原版標題或綁定 | 狀態 | Rust 入口與範圍 |
|---|---|---|---|
| [cmbCurrentTheme](../v2rayN/v2rayN.Windows/Views/ThemeSettingView.xaml#L35) | CurrentTheme | 已接上 | [theme](src/desktop/theme.rs) · 下拉選取跟隨系統、深色或淺色，19 種 Material 色系及 5 種舊版顏色，字號 8 到 20，支援匯入及保存 |
| [cmbSwatches](../v2rayN/v2rayN.Windows/Views/ThemeSettingView.xaml#L49) | SelectedSwatch | 已接上 | [theme](src/desktop/theme.rs) · 下拉選取跟隨系統、深色或淺色，19 種 Material 色系及 5 種舊版顏色，字號 8 到 20，支援匯入及保存 |
| [cmbCurrentFontSize](../v2rayN/v2rayN.Windows/Views/ThemeSettingView.xaml#L64) | CurrentFontSize | 已接上 | [theme](src/desktop/theme.rs) · 下拉選取跟隨系統、深色或淺色，19 種 Material 色系及 5 種舊版顏色，字號 8 到 20，支援匯入及保存 |
| [cmbCurrentLanguage](../v2rayN/v2rayN.Windows/Views/ThemeSettingView.xaml#L78) | CurrentLanguage | 部分 | [theme](src/desktop/theme.rs) · 原版 10 種語言選單與保存，導覽及常用操作翻譯，部分面板仍為繁體中文 |
