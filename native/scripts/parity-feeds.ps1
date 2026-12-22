Mark SubEditWindow 'btnSave btnCancel txtRemarks txtMemo togEnable txtUserAgent txtSort' tools/feeds 'subsave' '逐字輸入、選取、復原與加密儲存' $true
Mark SubEditWindow 'txtMoreUrl txtFilter txtAutoUpdateInterval' tools/feeds 'fn run' '附加 HTTPS 來源、名稱正則與本次排程'
Mark SubEditWindow 'txtRequestHeaders' tools/feeds 'fn request_headers' '支援原版 JSON 字串物件與逐行標頭，限主站，拒絕重複及不安全的標頭'
Mark SubSettingWindow 'menuSubShare menuSubShare2' tools/feeds 'subshare' '工具列與右鍵分享，確認後顯示 QR 碼與原始網址或複製' $true
Mark MainWindow 'menuSubscriptionWorkflow' tools/feeds 'subflow' '訂閱更新工作流程' $true
Mark SubscriptionWorkflowView 'btnRun btnClose chkUseProxy chkAutoTest chkAutoRemove chkAutoSort' tools/feeds 'subrun' '執行更新、真延遲、移除失敗與排序' $true
Mark SubscriptionWorkflowView 'subscriptionList Remarks subscriptionOptions' tools/workflow 'workflow-item' '勾選多個啟用的訂閱，依列表順序逐組更新與測試，逐項顯示結果，儲存選取與流程選項' $true
Mark ProfilesView 'btnEditSub' tools 'editgroup' '直接編輯目前訂閱分組，儲存或取消後返回節點頁' $true
Mark SubEditWindow 'cmbSubItemType cmbCustomCoreType txtPreSocksPort txtPrevProfile btnSelectPrevProfile txtNextProfile btnSelectNextProfile' tools/feeds 'subpickprev' '切換已有訂閱為本地組、核心偏好、前置埠與雙向鏈，按名稱選擇'
Mark SubEditWindow 'cmbConvertTarget cmbPreResolve' tools/feeds 'fn convert' '可指定信任的轉換服務，預解析限系統 DNS'
Mark OptionSettingWindow 'cmbSubConvertUrl' tools/feeds 'subconvert' '每個來源自訂 HTTPS 服務，支援 url={0} 範本，僅傳送主訂閱'

Mark SubSettingWindow 'menuSubAdd menuSubAdd2 menuSubEdit menuSubEdit2' tools/feeds 'stage_source' '工具列或右鍵新增與編輯，可不下載先儲存，網址限 HTTPS' $true
Mark SubSettingWindow 'menuSubDelete menuSubDelete2' tools/feeds 'remove_selected' '單選或 Ctrl 多選後確認刪除，保留節點' $true
Mark SubSettingWindow 'menuClose' tools/feeds 'feeds-back' '返回節點清單' $true
Mark SubSettingWindow 'lstSubscription' tools/feeds 'feed_selection' '單選、Ctrl 多選、Shift 範圍、右鍵選單及雙擊編輯' $true
Mark SubEditWindow 'txtUrl' tools/feeds 'suburl' '逐字輸入或貼上 HTTPS 網址，編輯時遮罩，平時只顯示主機'

Mark SubEditWindow 'txtRequestHeaders txtFilter' tools/feed_input 'subheaders' '標頭遮罩、Shift+Enter 換行及名稱正則輸入，儲存時驗證' $true
Mark SubEditWindow 'txtPreSocksPort txtPrevProfile txtNextProfile' tools/feed_input 'subport' '逐字輸入前置埠與前後置名稱，沿用原版別名匹配並保留自訂設定埠' $true

Mark MainWindow 'menuSubUpdate menuSubUpdateViaProxy menuSubGroupUpdate menuSubGroupUpdateViaProxy' tools/workflow 'update_plan' '全部或目前群組，直接與經代理兩種方式。全部分組下依原版更新所有啟用訂閱' $true

Mark ProfilesView 'lstGroup' tools/subgroups 'group_items' '按排序列出空組與本機分組，點選切換，雙擊編輯訂閱分組' $true
Mark ProfilesView 'menuMoveToGroup MenuItem cmbMoveToGroup' tools/subgroups 'move_group_picker' '單選或多選後直接點選目的分組，支援空組與移出分組，維持目前檢視' $true

Mark SubEditWindow 'btnSelectPrevProfile btnSelectNextProfile' tools/feeds 'fn candidates' '選擇名稱唯一的前後置節點，支援清除與取消' $true
Mark SubEditWindow 'cmbSubItemType' tools/feeds 'local_key' '可新增、匯入或編輯不含網址的本機分組，更新佇列排除本機分組' $true
Mark SubEditWindow 'txtAutoUpdateInterval' tools/feeds 'AutoUpdateInterval' '原版分鐘數與零值停用，手動開啟單來源排程後按上次更新時間計算，成功後保存時間'
Mark SubEditWindow 'txtMoreUrl' tools/feeds 'MoreUrl' '逗號及空白分隔的附加 HTTPS 網址，上限八項'
Mark SubEditWindow 'cmbCustomCoreType' tools/feeds 'CustomCoreType' '保留原始列舉，支援 Xray 與 sing-box'
