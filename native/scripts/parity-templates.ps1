Mark MainWindow 'menuFullConfigTemplate' actions 'templates.draft' '可從網路設定開啟' $true
Mark FullConfigTemplateWindow 'btnSave btnCancel' templates '確認信任並儲存' '驗證樣本後套用，本次執行有效'
Mark FullConfigTemplateWindow 'rayFullConfigTemplateEnable togAddProxyProtocolOutboundOnly4Ray txtProxyDetour4Ray rayFullConfigTemplate rayFullTunConfigTemplate sbFullConfigTemplateEnable togAddProxyProtocolOutboundOnly4Singbox txtProxyDetour4Singbox sbFullConfigTemplate sbFullTunConfigTemplate' templates 'fn apply' '雙核心 JSON、僅代理出站及上游，限本次啟動及匯出。TUN 目前只支援 sing-box'
