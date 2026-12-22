# Windows 客戶端畫面檢查

使用合成資料與隔離工作區。下列截圖來自 Windows 上的 GPUI 視窗，涵蓋圖中尺寸，深色主題僅核對外觀頁。

| 畫面 | 檢查結果 | 暫停步驟 |
| --- | --- | --- |
| [主視窗](main-final.jpg) | 上下分割、選取列、內嵌日誌與底欄可見。尚未啟動核心 | 獨立合成工作區 |
| [設定檔](protocol-menu.jpg) | 12 個協定依原版順序排列，每個入口均已測試新增與 Esc 取消，未連接遠端服務 | 3 |
| [分組](groups.jpg) | 左右分割，分組選單顯示全部四筆 | 12 |
| [備份與還原](backup-restore.jpg) | 核對本機及 WebDAV 入口、Tab 導覽與密碼遮罩 | 128 |
| [深色外觀](theme-dark.jpg) | 核對深色模式、語言提示及主題色盤 | 137 |
| [完整配置範本](templates.jpg) | 一般與 TUN 輸入區、核心及取消按鈕均可見 | 109 |
| [日誌](logs.jpg) | 排序訊息、篩選與追蹤工具列可見 | 16 |
| [原空清單](subscriptions.jpg) → [修正後](subscriptions-final.jpg) | 無來源時保留匯入與返回，隱藏移除、更新與複製網址 | 18 |
| [設定選單](settings-menu.jpg) | 核對頂欄選單與 11 個設定入口 | 22 |
| [參數](settings.jpg) | 六個頁籤與儲存列可見 | 23 |
| [網路](network.jpg) | 系統代理、PAC 與熱鍵入口可見 | 24 |
| [路由](routes.jpg) | 規則操作、預設出口及套用按鈕可見 | 29 |
| [相容 DNS](dns-before.jpg) | 四個核心模式、JSON 預覽和返回按鈕可見 | 31 |
| [訂閱驗證](subscription-validation.jpg) | 輸入合成無效網址，欄位顯示遮罩，下方提示需要有效的 HTTPS 網址 | 46 |

從 native 目錄執行下列命令。指定步驟時會在下一次派送事件前預設停留 25 秒，亦可用 `V2RAYN_QA_SECONDS` 指定 1 到 300 秒。一般回歸測試省略環境變數。

```powershell
$env:V2RAYN_QA_PREVIEW = '17'
cargo run --locked -- --ui-smoke --clicks
Remove-Item Env:V2RAYN_QA_PREVIEW
```

測試透過 GPUI 派送滑鼠與鍵盤事件並核對程式狀態。本次兩種渲染模式各通過 22 個畫面、104 個滑鼠步驟（含拖動和雙擊）及 36 個鍵盤步驟。原有 Windows 視窗回報 `failed to activate captured window`。新啟動的測試視窗可啟用，但兩次點擊 sing-box 分頁都被 USBCrossShare 覆蓋層攔截。尚需驗證作業系統焦點、實體滑鼠、全域熱鍵、系統代理和 TUN。以上截圖沒有驗證連線結果。
