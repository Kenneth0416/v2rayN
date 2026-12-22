Mark MainWindow 'menuFullConfigTemplate' actions 'templates.begin' '可從頂欄設定或網路設定開啟' $true
Mark FullConfigTemplateWindow 'btnSave btnCancel' templates '確認信任並儲存' '確認後核對兩核心設定，以 Windows DPAPI 加密保存；取消與 Esc 還原草稿' $true
Mark FullConfigTemplateWindow 'rayFullConfigTemplateEnable togAddProxyProtocolOutboundOnly4Ray txtProxyDetour4Ray rayFullConfigTemplate rayFullTunConfigTemplate sbFullConfigTemplateEnable togAddProxyProtocolOutboundOnly4Singbox txtProxyDetour4Singbox sbFullConfigTemplate sbFullTunConfigTemplate' templates 'fn apply' 'Xray 與 sing-box 分頁可各編輯一般及 TUN JSON、啟用、僅代理出站和上游標籤' $true
