use super::*;

static NAMES: OnceLock<Vec<String>> = OnceLock::new();

pub(super) fn valid(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 256
        && !name.starts_with(['.', '@'])
        && !name.chars().any(char::is_control)
}

fn catalog(mut names: Vec<String>) -> Vec<String> {
    names.retain(|name| valid(name));
    names.sort_by_cached_key(|name| name.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    if names.is_empty() {
        return FONTS.map(String::from).to_vec();
    }
    // Prefer the original families when present; never persist a system list index.
    names.sort_by_key(|name| {
        FONTS
            .iter()
            .position(|s| name.eq_ignore_ascii_case(s))
            .unwrap_or(FONTS.len())
    });
    names
}

pub(super) fn init(cx: &Context<Panel>) {
    NAMES.get_or_init(|| catalog(cx.text_system().all_font_names()));
}

pub(super) fn families() -> &'static [String] {
    static FALLBACK: OnceLock<Vec<String>> = OnceLock::new();
    NAMES
        .get()
        .unwrap_or_else(|| FALLBACK.get_or_init(|| catalog(vec![])))
}

pub(super) fn choose(d: &mut Settings, name: &str) {
    d.font_family.clear();
    if let Some(i) = FONTS.iter().position(|s| s.eq_ignore_ascii_case(name)) {
        d.font = i;
    } else {
        d.font = 0;
        if valid(name) {
            d.font_family = name.into();
        }
    }
}

pub(super) fn resolved<'a>(d: &Settings, names: &'a [String]) -> &'a str {
    let requested = if d.font_family.is_empty() {
        FONTS[d.font]
    } else {
        &d.font_family
    };
    names
        .iter()
        .find(|name| name.eq_ignore_ascii_case(requested))
        .unwrap_or(&names[0])
}

#[test]
fn preserve_family_across_import_reordering_and_missing_fonts() {
    let mut old: Settings = serde_json::from_str(r#"{"font":2}"#).unwrap();
    let names = catalog(
        [
            "Zeta",
            "@Vertical",
            "Segoe UI",
            "zeta",
            ".SystemUIFont",
            "Alpha",
        ]
        .map(String::from)
        .to_vec(),
    );
    assert_eq!(names, ["Segoe UI", "Alpha", "Zeta"]);
    assert_eq!(resolved(&old, &names), "Segoe UI");
    choose(&mut old, "Zeta");
    let saved: Settings = serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(resolved(&saved, &names[..2]), "Segoe UI");
    assert_eq!(resolved(&saved, &names[1..]), "Zeta");
    let imported = Settings::from_v2rayn(br#"{"UiItem":{"CurrentFontFamily":"zeta"}}"#).unwrap();
    assert_eq!(resolved(&imported, &names), "Zeta");
    choose(&mut old, "Segoe UI");
    assert!(old.font_family.is_empty());
    assert_eq!(old.font, 2);
    assert_eq!(catalog(vec![]), FONTS);
}
