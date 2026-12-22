Mark AddGroupServerWindow 'ctrl-a t u d b delete backspace' group 'pub(super) fn key' '成員選取、移動與刪除' $true
Mark AddGroupServerWindow 'menuAddChildServer menuRemoveChildServer menuSelectAllChild menuMoveTop menuMoveUp menuMoveDown menuMoveBottom btnSave btnCancel txtRemarks lstChild lstPreviewChild' group 'pub(super) fn render' '成員清單與候選預覽，儲存時驗證核心' $true
Mark AddGroupServerWindow 'cmbPolicyGroupType' group 'choose_strategy' '依核心直接選擇 Xray 五種策略或 sing-box 兩種策略' $true
Mark AddGroupServerWindow 'cmbFilter' group 'filter_presets' '支援四個預設和自訂名稱正規表示式，啟動時篩選訂閱成員，部分 .NET 語法不適用'
Mark MainWindow 'menuAddPolicyGroupServer menuAddProxyChainServer' actions 'group::open' '可建立雙核心策略群組與代理鏈，支援手動成員及動態訂閱來源' $true
