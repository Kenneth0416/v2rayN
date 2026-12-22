Mark ProfilesView 'ctrl-o ctrl-r ctrl-t' actions 'probe_targets' '僅測試選取項目，空選取不啟動。測試端點及排程差異見選單' $true
Mark ProfilesView 'ctrl-e' actions 'probe_targets' '綜合測試使用所有可見節點，排程差異見選單' $true
Mark ProfilesView 'ctrl-c' actions 'share_lines' '依清單順序複製可分享的選取項，略過無法轉換者，使用 Windows 換行' $true
Mark ProfilesView 'menuExport2ShareUrl menuExport2ShareUrlBase64' actions 'share_lines' '僅匯出可轉換節點，支援混合選取及 Windows 換行'
Mark ProfilesView 'menuShareServer ctrl-f' actions 'QrCode::new' '顯示選中節點的 QR 碼及唯讀分享內容，無法產生分享連結時顯示原因，Esc 關閉' $true
