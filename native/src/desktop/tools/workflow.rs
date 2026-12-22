use super::*;
use std::collections::{BTreeSet, VecDeque};

#[derive(Default)]
pub(super) struct Workflow {
    selected: BTreeSet<usize>,
    queue: VecDeque<usize>,
    active: feeds::Flow,
    results: HashMap<usize, (bool, String)>,
}
impl Workflow {
    pub(super) fn cancel(&mut self) {
        self.queue.clear();
    }
    pub(super) fn running(&self) -> bool {
        !self.queue.is_empty()
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    selected: BTreeSet<usize>,
    flow: feeds::Flow,
}
fn available(t: &Tools) -> Vec<usize> {
    feeds::source_order(t)
        .into_iter()
        .filter(|&i| {
            let u = &t.sources[i];
            valid(u) && !t.prefs.get(u).is_some_and(|p| p.disabled || p.local)
        })
        .collect()
}
pub(super) fn select_all(t: &mut Tools, all: bool) {
    t.workflow.selected = if all {
        available(t).into_iter().collect()
    } else {
        BTreeSet::new()
    };
}
fn save(path: &std::path::Path, t: &Tools) -> Result<(), &'static str> {
    let settings = Saved {
        selected: t.workflow.selected.clone(),
        flow: t.flow,
    };
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("找不到設定目錄")?)
        .map_err(|_| "無法寫入流程選項")?;
    serde_json::to_writer(&mut file, &settings).map_err(|_| "無法寫入流程選項")?;
    file.persist(path).map_err(|_| "無法更新流程選項")?;
    Ok(())
}
fn path() -> Option<PathBuf> {
    location().map(|p| p.with_file_name("subscription-workflow.json"))
}
fn restore(t: &mut Tools, saved: Option<Saved>) {
    let ids = available(t);
    let selection = saved.as_ref().map(|s| &s.selected);
    t.workflow.selected = ids
        .into_iter()
        .filter(|i| selection.is_none_or(|v| v.contains(i)))
        .collect();
    t.flow = saved.map(|s| s.flow).unwrap_or(feeds::Flow {
        via: true,
        test: true,
        sort: true,
        remove: true,
    });
}
pub(super) fn toggle(s: &mut Panel) {
    let t = &mut s.tools;
    if t.flow_open {
        if let Some(path) = path()
            && let Err(e) = save(&path, t)
        {
            s.status = e.into();
        }
    } else {
        let saved = path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|b| serde_json::from_slice(&b).ok());
        restore(t, saved);
        t.workflow.results.clear();
    }
    t.flow_open = !t.flow_open;
}
fn plan(t: &Tools) -> VecDeque<usize> {
    available(t)
        .into_iter()
        .filter(|i| t.workflow.selected.contains(i))
        .collect()
}
fn finish(w: &mut Workflow, failed: bool, message: String) {
    if let Some(i) = w.queue.pop_front() {
        w.results.insert(i, (failed, message));
    }
}
fn update_plan(t: &Tools, act: &str, group: usize) -> (VecDeque<usize>, feeds::Flow) {
    let group_only = matches!(act, "subupdategroup" | "subupdategroupvia") && group != 0;
    let ids = available(t)
        .into_iter()
        .filter(|&i| !group_only || i + 1 == group)
        .collect();
    (
        ids,
        feeds::Flow {
            via: matches!(act, "subupdateallvia" | "subupdategroupvia"),
            ..Default::default()
        },
    )
}
impl Panel {
    pub(super) fn start_subscription_update(&mut self, act: &str) {
        self.sources();
        let t = &mut self.tools;
        if !t.loaded {
            self.status = "未載入訂閱清單".into();
            return;
        }
        if t.feed.is_some() {
            self.status = "已有訂閱正在更新".into();
            return;
        }
        if t.draft.is_some() || !t.pending_delete.is_empty() || t.share_request.is_some() {
            self.status = "請先完成或取消訂閱編輯與確認".into();
            return;
        }
        let (ids, f) = update_plan(t, act, self.group);
        if ids.is_empty() {
            self.status = "沒有可更新的訂閱來源".into();
            return;
        }
        if f.via && self.session.is_none() {
            self.status = "請先啟用代理節點".into();
            return;
        }
        t.workflow.active = f;
        t.workflow.queue = ids;
        t.workflow.results.clear();
        self.next_source();
    }
    pub(super) fn start_workflow(&mut self) {
        let t = &mut self.tools;
        if !t.flow_open || t.feed.is_some() {
            return;
        }
        if !t.loaded {
            self.status = "未載入訂閱清單".into();
            return;
        }
        let ids = plan(t);
        if ids.is_empty() {
            self.status = "請至少勾選一個啟用的訂閱".into();
            return;
        }
        if t.flow.via && self.session.is_none() {
            self.status = "請先啟用節點或取消使用代理".into();
            return;
        }
        if let Some(path) = path()
            && let Err(e) = save(&path, t)
        {
            self.status = e.into();
            return;
        }
        t.workflow.active = t.flow;
        t.workflow.queue = ids;
        t.workflow.results.clear();
        t.next = None;
        self.next_source();
    }
    pub(super) fn advance_workflow(&mut self, failed: bool) {
        if !self.tools.workflow.running() {
            return;
        }
        finish(&mut self.tools.workflow, failed, self.status.clone());
        self.next_source();
    }
    fn next_source(&mut self) {
        while let Some(&i) = self.tools.workflow.queue.front() {
            let f = self.tools.workflow.active;
            self.feed_work(self.tools.sources[i].clone(), f.via, f);
            if self.tools.feed.is_some() {
                self.status = format!(
                    "正在更新訂閱 {} · 尚餘 {} 個",
                    i + 1,
                    self.tools.workflow.queue.len()
                );
                return;
            }
            finish(&mut self.tools.workflow, true, self.status.clone());
        }
        let r = &self.tools.workflow.results;
        let failures = r.values().filter(|v| v.0).count();
        self.status = format!(
            "工作流程完成 · 成功 {} 個，失敗 {} 個",
            r.len() - failures,
            failures
        );
    }
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let t = &s.tools;
    let w = &t.workflow;
    let f = t.flow;
    let ids = available(t);
    let row = || div().flex().items_center().gap_2();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .min_h_0()
        .flex_1()
        .child("訂閱工作流程")
        .child(
            row()
                .child(btn("subvia", "使用代理", f.via, cx))
                .child(btn("subtest", "測試真延遲", f.test, cx))
                .child(btn("subremove", "移除失敗", f.remove, cx))
                .child(btn("subsort", "按延遲排序", f.sort, cx)),
        )
        .child(
            row()
                .child(btn("suball", "全選", false, cx))
                .child(btn("subnone", "清除選取", false, cx))
                .child(format!(
                    "已選 {} / {} 個啟用的訂閱",
                    w.selected.len(),
                    ids.len()
                )),
        )
        .child(
            div()
                .id("workflow-list")
                .overflow_y_scroll()
                .min_h_0()
                .flex_1()
                .children(ids.into_iter().map(|i| {
                    let selected = w.selected.contains(&i);
                    let name = t
                        .prefs
                        .get(&t.sources[i])
                        .map(|p| p.title.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("訂閱 {}", i + 1));
                    let result = w.results.get(&i).map(|r| r.1.clone()).unwrap_or_default();
                    row()
                        .id(("workflow-item", i))
                        .p_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgb(if selected { 0xdceaff } else { 0xf6f9fe }))
                        .child(if selected { "☑" } else { "☐" })
                        .child(div().flex_1().truncate().child(name))
                        .child(div().flex_1().truncate().child(result))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if s.tools.feed.is_none() {
                                let set = &mut s.tools.workflow.selected;
                                if !set.remove(&i) {
                                    set.insert(i);
                                }
                                cx.notify();
                            }
                        }))
                })),
        )
        .child(
            row()
                .child(btn(
                    "subrun",
                    if w.running() {
                        "執行中"
                    } else {
                        "執行選取來源"
                    },
                    true,
                    cx,
                ))
                .when(w.running(), |row| {
                    row.child(btn("subcancelqueue", "取消更新", false, cx))
                })
                .child(btn("subflow", "關閉流程", false, cx)),
        )
}

#[test]
fn enabled_only_in_order_and_continue_after_failure() {
    let mut t = Tools {
        sources: vec![
            "https://one.invalid/key".into(),
            "".into(),
            "https://two.invalid/".into(),
            "https://three.invalid/".into(),
            "https://four.invalid/".into(),
        ],
        ..Default::default()
    };
    t.prefs.insert(
        t.sources[2].clone(),
        feeds::Prefs {
            local: true,
            ..Default::default()
        },
    );
    t.prefs.insert(
        t.sources[3].clone(),
        feeds::Prefs {
            disabled: true,
            ..Default::default()
        },
    );
    t.prefs.insert(
        t.sources[4].clone(),
        feeds::Prefs {
            order: -1,
            ..Default::default()
        },
    );
    restore(&mut t, None);
    assert!(t.flow.test && t.flow.sort && t.flow.remove && t.flow.via);
    assert_eq!(plan(&t), [4, 0]);
    t.workflow.queue = plan(&t);
    finish(&mut t.workflow, true, "error".into());
    assert_eq!(t.workflow.queue, [0]);
    finish(&mut t.workflow, false, "ok".into());
    assert_eq!(t.workflow.results.len(), 2);
    t.workflow.selected.remove(&4);
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("options");
    save(&p, &t).unwrap();
    let raw = std::fs::read_to_string(p).unwrap();
    assert!(!raw.contains("https"));
    restore(&mut t, Some(serde_json::from_str(&raw).unwrap()));
    assert_eq!(plan(&t), [0]);
    select_all(&mut t, false);
    assert!(plan(&t).is_empty());
}

#[test]
fn menu_actions_use_group_not_list_index() {
    let mut t = Tools {
        sources: vec![
            "https://a.invalid".into(),
            "".into(),
            "https://b.invalid".into(),
        ],
        ..Default::default()
    };
    t.flow.test = true;
    for (act, via, group_only) in [
        ("subupdateall", false, false),
        ("subupdateallvia", true, false),
        ("subupdategroup", false, true),
        ("subupdategroupvia", true, true),
    ] {
        let (ids, flow) = update_plan(&t, act, 3);
        assert_eq!(ids, if group_only { vec![2] } else { vec![0, 2] });
        assert_eq!(flow.via, via);
        assert!(!flow.test && !flow.remove && !flow.sort);
        assert_eq!(update_plan(&t, act, 0).0, [0, 2]);
    }
    assert!(update_plan(&t, "subupdategroup", 2).0.is_empty());
    t.workflow.queue = update_plan(&t, "subupdateall", 0).0;
    t.workflow.cancel();
    assert!(!t.workflow.running());
    assert!(t.flow.test);
}
