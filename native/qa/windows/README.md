# Windows 客戶端畫面檢查

使用合成資料與隔離工作區。下列截圖來自 Windows 上的 GPUI 視窗，僅涵蓋圖中尺寸與亮色主題。

| 畫面 | 檢查結果 | 暫停步驟 |
| --- | --- | --- |
| [主視窗](main-final.jpg) | 上下分割、選取列、內嵌日誌與底欄可見。尚未啟動核心 | 獨立合成工作區 |
| [分組](groups.jpg) | 左右分割，分組選單顯示全部四筆 | 12 |
| [日誌](logs.jpg) | 排序訊息、篩選與追蹤工具列可見 | 16 |
| [原空清單](subscriptions.jpg) → [修正後](subscriptions-final.jpg) | 無來源時保留匯入與返回，隱藏移除、更新與複製網址 | 17 |
| [參數](settings.jpg) | 六個頁籤與儲存列可見 | 19 |
| [網路](network.jpg) | 系統代理、PAC 與熱鍵入口可見 | 20 |
| [路由](routes.jpg) | 規則操作、預設出口及套用按鈕可見 | 21 |

從 native 目錄執行下列命令。指定步驟時會在下一次派送事件前停留 25 秒。一般回歸測試省略環境變數。

```powershell
$env:V2RAYN_QA_PREVIEW = '17'
cargo run --locked -- --ui-smoke --clicks
Remove-Item Env:V2RAYN_QA_PREVIEW
```

測試透過 GPUI 派送滑鼠與鍵盤事件並核對程式狀態。Windows 桌面點擊兩次未能啟用目標視窗，回報 `failed to activate captured window`。尚需驗證作業系統焦點、實體滑鼠、全域熱鍵、系統代理和 TUN。以上截圖沒有驗證連線結果。
