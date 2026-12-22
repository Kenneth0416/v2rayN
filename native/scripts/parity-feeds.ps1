Mark SubEditWindow 'btnSave btnCancel txtRemarks txtMemo togEnable txtUserAgent txtSort' tools/feeds 'subsave' '來源偏好加密儲存' $true
Mark SubEditWindow 'txtMoreUrl txtRequestHeaders txtFilter txtAutoUpdateInterval' tools/feeds 'fn run' '附加 HTTPS 來源、主站標頭、名稱正則與本次排程'
Mark SubSettingWindow 'menuSubShare menuSubShare2 menuClose lstSubscription' tools/feeds 'subshare' '複製原始網址、返回、列表選取及雙擊編輯，空清單只提供匯入與返回'
Mark MainWindow 'menuSubscriptionWorkflow' tools/feeds 'subflow' '訂閱更新工作流程' $true
Mark SubscriptionWorkflowView 'btnRun btnClose chkUseProxy chkAutoTest chkAutoRemove chkAutoSort' tools/feeds 'subrun' '執行更新、真延遲、移除失敗與排序' $true
Mark SubscriptionWorkflowView 'subscriptionList Remarks subscriptionOptions' tools/feeds 'subrun' '每次選取一個來源'
Mark ProfilesView 'btnEditSub' tools 'editgroup' '跳到目前訂閱組編輯'
Mark SubEditWindow 'cmbSubItemType cmbCustomCoreType txtPreSocksPort txtPrevProfile btnSelectPrevProfile txtNextProfile btnSelectNextProfile' tools/feeds 'subpickprev' '切換已有訂閱為本地組、核心偏好、前置埠與雙向鏈，按名稱選擇'
Mark SubEditWindow 'cmbConvertTarget cmbPreResolve' tools/feeds 'fn convert' '可指定信任的轉換服務，預解析限系統 DNS'
Mark OptionSettingWindow 'cmbSubConvertUrl' tools/feeds 'subconvert' '每個來源的 HTTPS 轉換服務'
