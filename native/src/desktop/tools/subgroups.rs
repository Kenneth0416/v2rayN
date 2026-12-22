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

impl Panel {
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
                    .on_click(cx.listener(move |panel, _, _, cx| {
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
                                panel.tools.next = None;
                            }
                            panel.refresh();
                            panel.status = format!("{} · {} 個節點", g.name, g.count);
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
