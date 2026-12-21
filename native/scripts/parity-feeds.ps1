Mark SubEditWindow 'btnSave btnCancel txtRemarks txtMemo togEnable txtUserAgent txtSort' tools/feeds 'subsave' '來源偏好加密儲存' $true
Mark SubEditWindow 'txtMoreUrl txtRequestHeaders txtFilter txtAutoUpdateInterval' tools/feeds 'fn run' '附加 HTTPS 來源、主站標頭、名稱正則與本次排程'
Mark SubSettingWindow 'menuSubShare menuSubShare2 menuClose lstSubscription' tools/feeds 'subshare' '複製原始網址、返回及來源選擇'
Mark MainWindow 'menuSubscriptionWorkflow' tools/feeds 'subflow' '訂閱更新工作流程' $true
Mark SubscriptionWorkflowView 'btnRun btnClose chkUseProxy chkAutoTest chkAutoRemove chkAutoSort' tools/feeds 'subrun' '執行更新、真延遲、移除失敗與排序' $true
Mark SubscriptionWorkflowView 'subscriptionList Remarks subscriptionOptions' tools/feeds 'subrun' '每次選取一個來源'
