Mark MainWindow 'menuCheckUpdate menuWebsiteItem btnNewUpdate' updates 'fn query' '讀取鎖定清單，查詢原版及核心發行記錄，開啟 GitHub'
Mark MainWindow 'menuClose' actions 'tray::hide(self)' '有系統匣時隱藏'
Mark CheckUpdateView 'btnCheckOnly togEnableUpdateViaProxy lstCheckUpdates togAutoRefresh IsCheckPreRelease' updates 'fn latest' '最近 10 個發行版本，直接或透過 SOCKS 查詢；本頁每小時更新'
