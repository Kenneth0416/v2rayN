use super::*;

#[derive(Debug, Eq, PartialEq)]
struct Group {
    id: usize,
    name: String,
    count: usize,
    source: Option<usize>,
}

fn choices(rows: &[Profile], t: &Tools) -> Vec<Group> {
    let mut local = std::collections::BTreeMap::new();
    for p in rows.iter().filter(|r| r.group != 0) {
        let entry = local.entry(p.group).or_insert(("", 0));
        if entry.0.is_empty() {
            entry.0 = p.group_name.as_str();
        }
        entry.1 += 1;
    }
    let mut result = vec![Group {
        id: 0,
        name: "全部".into(),
        count: rows.len(),
        source: None,
    }];
    let mut live = t
        .sources
        .iter()
        .enumerate()
        .filter(|(_, url)| !url.is_empty())
        .collect::<Vec<_>>();
    live.sort_by_key(|(_, url)| t.prefs.get(*url).map_or(0, |p| p.order));
    for (index, url) in live {
        let id = index + 1;
        let (fallback, count) = local.remove(&id).unwrap_or_default();
        let name = t
            .prefs
            .get(url)
            .map(|p| p.title.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback);
        result.push(Group {
            id,
            name: if name.is_empty() {
                format!("訂閱 {id}")
            } else {
                name.to_owned()
            },
            count,
            source: Some(index),
        });
    }
    for (id, (name, count)) in local {
        result.push(Group {
            id,
            name: if name.is_empty() {
                format!("本機分組 {id}")
            } else {
                name.to_owned()
            },
            count,
            source: None,
        });
    }
    result
}

// Match ConfigDbHandler.MoveToGroup: reassign only the group. Preserve the
// profile's manual/subscription origin so future refreshes treat it consistently.
fn reassign(rows: &mut [Profile], ids: &[usize], g: &Group) -> Result<(), &'static str> {
    if ids.is_empty() || ids.iter().any(|i| *i >= rows.len()) {
        return Err("選取已變更，請重新選擇節點");
    }
    for &i in ids {
        let p = &mut rows[i];
        p.group = g.id;
        if g.id == 0 {
            p.group_name.clear();
        } else {
            p.group_name.clone_from(&g.name);
        }
    }
    Ok(())
}
impl Panel {
    pub(in crate::desktop) fn current_group_title(&self) -> String {
        self.group
            .checked_sub(1)
            .and_then(|i| self.tools.sources.get(i))
            .and_then(|s| self.tools.prefs.get(s))
            .map(|p| p.title.trim())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.rows
                    .iter()
                    .find(|p| p.group == self.group && !p.group_name.is_empty())
                    .map(|p| p.group_name.as_str())
            })
            .map(|s| s.chars().take(8).collect())
            .unwrap_or_else(|| format!("訂閱 {}", self.group))
    }
    pub(in crate::desktop) fn open_move_group(&mut self, ids: &[usize]) {
        if ids.is_empty() {
            self.status = "請先選取節點".into();
            return;
        }
        self.sources();
        self.tools.move_rows = ids.to_vec();
        self.popup = "move-group";
    }
    pub(in crate::desktop) fn move_group_picker(&self, cx: &Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(format!(
                "移至訂閱分組 · 已選 {} 個節點",
                self.tools.move_rows.len()
            ))
            .child(
                div()
                    .id("move-to-group")
                    .max_h(px(340.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(choices(&self.rows, &self.tools).into_iter().map(|g| {
                        let name = if g.id == 0 {
                            "全部 · 移出分組".into()
                        } else {
                            format!("{} · {} 個節點", g.name, g.count)
                        };
                        div()
                            .id(("move-destination", g.id))
                            .flex_none()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .text_sm()
                            .truncate()
                            .bg(rgb(if g.id == self.group {
                                0xdceaff
                            } else {
                                0xe9eff9
                            }))
                            .text_color(rgb(0x213956))
                            .child(name)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let ids = std::mem::take(&mut s.tools.move_rows);
                                s.popup = "";
                                match reassign(&mut s.rows, &ids, &g) {
                                    Ok(()) => {
                                        s.sorted = None;
                                        s.refresh();
                                        s.status =
                                            format!("已移動 {} 個節點 · {}", ids.len(), g.name);
                                    }
                                    Err(e) => s.status = e.into(),
                                }
                                cx.notify()
                            }))
                    })),
            )
    }
    fn group_items(&self, cx: &Context<Self>) -> Vec<gpui::Stateful<gpui::Div>> {
        choices(&self.rows, &self.tools)
            .into_iter()
            .map(|g| {
                let active = self.group == g.id;
                div()
                    .id(("subscription-group", g.id))
                    .flex_none()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .max_w(px(320.))
                    .truncate()
                    .bg(rgb(if active { 0x1464ea } else { 0xe9eff9 }))
                    .text_color(rgb(if active { 0xffffff } else { 0x213956 }))
                    .child(format!("{}  ·  {}", g.name, g.count))
                    .on_click(cx.listener(move |panel, ev: &gpui::ClickEvent, _, cx| {
                        panel.popup = "";
                        if panel.tools.draft.is_some() {
                            panel.page = "feeds";
                            panel.status = "請先儲存或取消訂閱編輯".into();
                        } else {
                            panel.group = g.id;
                            if let Some(index) = g.source
                                && panel.tools.index != index
                            {
                                panel.tools.index = index;
                                panel.tools.feed_selection.clear();
                                panel.tools.feed_anchor = None;
                                panel.tools.next = None;
                            }
                            panel.refresh();
                            panel.status = format!("{} · {} 個節點", g.name, g.count);
                            if ev.click_count() == 2 && g.source.is_some() {
                                panel.service_action("editgroup", cx);
                            }
                        }
                        cx.notify();
                    }))
            })
            .collect()
    }

    pub(in crate::desktop) fn group_picker(&self, cx: &Context<Self>) -> gpui::Div {
        div().flex().flex_col().gap_2().child("訂閱分組").child(
            div()
                .id("subscription-picker")
                .overflow_y_scroll()
                .max_h(px(340.))
                .flex()
                .flex_col()
                .gap_2()
                .children(self.group_items(cx)),
        )
    }

    pub(in crate::desktop) fn group_chips(&self, cx: &Context<Self>) -> gpui::Div {
        let items = self.group_items(cx);
        if items.len() < 2 {
            return div();
        }
        div().flex_none().child(
            div()
                .id("subscription-chips")
                .overflow_y_scroll()
                .max_h(px(108.))
                .flex()
                .flex_wrap()
                .gap_2()
                .px_3()
                .pt_2()
                .children(items),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_single_and_multiple_without_changing_origin() {
        let t = Tools {
            sources: vec!["https://example.invalid/token".into()],
            ..Default::default()
        };
        let mut rows = vec![Profile::demo(1); 3];
        rows[1].manual = true;
        rows[2].group = 100001;
        rows[2].group_name = "本機".into();
        let groups = choices(&rows, &t);
        let target = &groups[1];
        assert_eq!(target.count, 0);
        assert!(reassign(&mut rows, &[1, 3], target).is_err());
        assert_eq!(rows[1].group, 0);
        reassign(&mut rows, &[0, 1], target).unwrap();
        assert_eq!(rows[0].group, 1);
        assert_eq!(rows[1].group_name, target.name);
        assert!(rows[1].manual);
        assert_eq!(rows[2].group, 100001);
        reassign(&mut rows, &[0], &groups[0]).unwrap();
        assert_eq!(rows[0].group, 0);
        assert!(rows[0].group_name.is_empty());
        assert_eq!(rows[1].group, 1);
    }
    #[test]
    fn hides_urls_and_preserves_source_ids_after_removal_and_sort() {
        let mut t = Tools {
            sources: vec![
                "https://example.invalid/token".into(),
                String::new(),
                "https://example.invalid/secret".into(),
            ],
            ..Default::default()
        };
        t.prefs.insert(
            t.sources[2].clone(),
            feeds::Prefs {
                title: "Empty".into(),
                order: -1,
                ..Default::default()
            },
        );
        let mut rows = vec![Profile::demo(1); 5];
        rows[0].group = 1;
        rows[1].group = 1;
        rows[2].group = 2;
        rows[3].group = 100001;
        rows[3].group_name = "Local".into();
        let result = choices(&rows, &t);
        assert_eq!(
            result
                .iter()
                .map(|g| (g.id, g.count, g.source))
                .collect::<Vec<_>>(),
            [
                (0, 5, None),
                (3, 0, Some(2)),
                (1, 2, Some(0)),
                (2, 1, None),
                (100001, 1, None)
            ]
        );
        assert_eq!(result[1].name, "Empty");
        assert_eq!(result[4].name, "Local");
        assert!(!format!("{result:?}").contains("https"));
    }
}
