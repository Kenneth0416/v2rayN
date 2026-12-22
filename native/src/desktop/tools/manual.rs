use super::*;

pub(super) fn replace_on_refresh(p: &Profile, group: usize) -> bool {
    !p.manual && p.group == group
}

// Only user-initiated imports may add subscriptions. Never follow URLs from a feed.
fn subscriptions(text: &str, existing: &[String]) -> Result<Vec<String>, &'static str> {
    if text.len() > 8 * 1024 * 1024 {
        return Err("訂閱內容超過 8 MiB");
    }
    let input = text.trim().trim_start_matches('\u{feff}');
    let decoded;
    let lines = if input.contains("://") {
        input
    } else {
        decoded = crate::protocols::plain(&input.split_ascii_whitespace().collect::<String>())
            .unwrap_or_default();
        &decoded
    };
    let mut seen = existing
        .iter()
        .map(String::as_str)
        .collect::<std::collections::HashSet<_>>();
    let mut added = Vec::new();
    for line in lines.lines().map(str::trim) {
        if line.len() <= 65536
            && line
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
            && valid(line)
            && seen.insert(line)
        {
            if existing.len() + added.len() >= 100000 {
                return Err("訂閱來源過多");
            }
            added.push(line.to_owned());
        }
    }
    Ok(added)
}

fn assign_group(rows: &mut [Profile], group: usize, current: &[Profile]) {
    let name = current
        .iter()
        .find(|p| p.group == group && !p.group_name.is_empty())
        .map_or("", |p| p.group_name.as_str());
    for p in rows {
        p.manual = true;
        if group != 0 {
            p.group = group;
            p.group_name = name.to_owned();
        }
    }
}

impl Panel {
    pub(in crate::desktop) fn import_manual(&mut self, text: &str) {
        let urls = match subscriptions(text, &[]) {
            Ok(v) => v,
            Err(e) => {
                self.status = e.into();
                return;
            }
        };
        let has_sources = !urls.is_empty();
        let mut count = 0;
        if has_sources {
            self.sources();
            if !self.tools.loaded {
                return;
            }
            let known = self
                .tools
                .sources
                .iter()
                .collect::<std::collections::HashSet<_>>();
            let mut sources = self.tools.sources.clone();
            sources.extend(urls.into_iter().filter(|u| !known.contains(u)));
            count = sources.len() - self.tools.sources.len();
            if count > 0 {
                if let Err(e) = save_sources(&sources, &self.tools.prefs) {
                    self.status = format!("訂閱儲存失敗，未匯入 · {e}");
                    return;
                }
                if self.tools.next.is_none() && self.tools.draft.is_none() {
                    self.tools.index = self.tools.sources.len();
                }
                self.tools.sources = sources;
            }
            self.status = format!("已新增 {count} 個訂閱來源，略過重複項目。請至訂閱頁更新");
        }
        match batch::parse_text(text) {
            Ok(mut rows) => {
                let group = self.group;
                assign_group(&mut rows, group, &self.rows);
                self.append(rows);
                self.group = group;
                self.refresh();
                if count > 0 {
                    self.status
                        .push_str(&format!(" 已另存 {count} 個訂閱來源，尚未下載。"));
                }
            }
            Err(e) if !has_sources => self.status = e.into(),
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    #[test]
    fn mixed_subscription_and_node() {
        let input = "https://example.invalid/feed\r\ntrojan://p@x:443?type=grpc\nhttps://example.invalid/feed";
        for text in [input.to_owned(), STANDARD.encode(input)] {
            let urls = subscriptions(&text, &[]).unwrap();
            assert_eq!(urls, ["https://example.invalid/feed"]);
            assert!(subscriptions(&text, &urls).unwrap().is_empty());
            assert_eq!(batch::parse_text(&text).unwrap().len(), 1);
        }
        assert!(
            subscriptions(
                "https://user@example.invalid\nhttp://example.invalid\nhttps://example.invalid/ x",
                &[]
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn grouped_manual_nodes_survive_refresh() {
        let mut feed = Profile::demo(6);
        feed.group = 3;
        feed.group_name = "test".into();
        let mut rows = [Profile::demo(6)];
        assign_group(&mut rows, 3, &[feed.clone()]);
        assert_eq!(rows[0].group, 3);
        assert_eq!(rows[0].group_name, "test");
        assert!(!replace_on_refresh(&rows[0], 3));
        assert!(replace_on_refresh(&feed, 3));
        assert!(!replace_on_refresh(&feed, 4));
    }
}
