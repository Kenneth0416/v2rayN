Mark MainWindow 'menuCheckUpdate menuWebsiteItem btnNewUpdate' updates 'fn query' '讀取鎖定清單，查詢原版及核心發行記錄，開啟 GitHub'
Mark MainWindow 'menuClose' actions 'tray::hide(self)' '有系統匣時隱藏'
Mark CheckUpdateView 'togEnableUpdateViaProxy' updates 'socks5h://127.0.0.1' '透過執行中的本機 SOCKS 查詢，代理未啟動會拒絕而不改用直連' $true
Mark CheckUpdateView 'lstCheckUpdates togAutoRefresh' updates 'lstCheckUpdates' '依原版列出 v2rayN、Xray、mihomo、sing_box 及 GeoFiles，逐項勾選、全選與保存' $true
Mark CheckUpdateView 'IsCheckPreRelease' updates 'IsCheckPreRelease' '分別保存原版與 Xray 預發行版偏好，並套用至各自的查詢' $true
Mark CheckUpdateView 'btnCheckOnly' updates 'fn latest' '勾選後檢查最近十個發行版本，顯示鎖定版本及檔案存在狀態，無法辨識任意替換的執行檔版本'
Mark CheckUpdateView 'btnCheckUpdate' updates 'btnCheckUpdate' '僅提供發行版本預覽和手動核對入口，不下載或安裝'
