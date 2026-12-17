use freedesktop_desktop_entry::{DesktopEntry, Iter as DesktopIter, default_paths};
use lorena_common::{LorenaPaths, read_json_optional, write_json_atomic};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub keywords: String,
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
    pub searchable: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppResultItem {
    pub kind: String,
    pub id: String,
    pub label: String,
    pub subtitle: String,
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
    pub score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FrecencyEntry {
    pub count: u32,
    pub last_used: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FrecencyStore {
    pub entries: HashMap<String, FrecencyEntry>,
}

impl FrecencyStore {
    pub fn load(paths: &LorenaPaths) -> Self {
        read_json_optional(&paths.launcher_frecency_file()).unwrap_or_default()
    }

    pub fn record_in_memory(&mut self, id: &str) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let entry = self.entries.entry(id.to_string()).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_used = now;
    }

    pub fn save(&self, paths: &LorenaPaths) {
        let _ = write_json_atomic(&paths.launcher_frecency_file(), self);
    }

    pub fn record(&mut self, paths: &LorenaPaths, id: &str) {
        self.record_in_memory(id);
        self.save(paths);
    }

    pub fn bonus(&self, id: &str) -> u32 {
        let Some(e) = self.entries.get(id) else {
            return 0;
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let age_hours = now.saturating_sub(e.last_used) / 3600;
        let recency = if age_hours < 4 {
            60
        } else if age_hours < 24 {
            35
        } else if age_hours < 168 {
            15
        } else {
            5
        };
        (e.count.min(30) * 8) + recency
    }
}

pub fn build_app_index() -> Vec<AppEntry> {
    let locales = ["es", "en"];
    let mut seen = HashSet::new();
    let mut apps = Vec::new();

    for path in DesktopIter::new(default_paths()) {
        let Ok(de) = DesktopEntry::from_path(&path, Some(&locales)) else {
            continue;
        };
        if de.no_display() || de.hidden() {
            continue;
        }
        let Some(name) = de.name(&locales).map(|s| s.to_string()) else {
            continue;
        };
        let Some(exec_raw) = de.exec() else {
            continue;
        };
        let id = de.appid.to_string();
        if !seen.insert(id.clone()) {
            continue;
        }
        let generic_name = de.generic_name(&locales).map(|s| s.to_string()).unwrap_or_default();
        let comment = de.comment(&locales).map(|s| s.to_string()).unwrap_or_default();
        let keywords = de.keywords(&locales).map(|k| k.join(" ")).unwrap_or_default();
        let icon = de.icon().unwrap_or("").to_string();
        let terminal = de.terminal();
        let exec = strip_desktop_field_codes(exec_raw);
        let searchable = format!("{name} {id} {generic_name} {keywords} {comment}");

        apps.push(AppEntry { id, name, generic_name, comment, keywords, exec, icon, terminal, searchable });
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

fn strip_desktop_field_codes(exec: &str) -> String {
    exec.split_whitespace()
        .filter(|tok| {
            !matches!(
                *tok,
                "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k" | "%v" | "%m"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn search_apps(
    apps: &[AppEntry],
    frecency: &FrecencyStore,
    query: &str,
    limit: usize,
) -> Vec<AppResultItem> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        let mut ranked: Vec<(u32, &AppEntry)> =
            apps.iter().map(|a| (10 + frecency.bonus(&a.id), a)).collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        return ranked.into_iter().take(limit).map(|(sc, a)| to_result(a, sc)).collect();
    }

    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(trimmed, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &AppEntry)> = Vec::new();

    for a in apps {
        buf.clear();
        let hay = Utf32Str::new(&a.searchable, &mut buf);
        if let Some(mut sc) = pattern.score(hay, &mut matcher) {
            buf.clear();
            let name_hay = Utf32Str::new(&a.name, &mut buf);
            if let Some(nsc) = pattern.score(name_hay, &mut matcher) {
                sc = sc.saturating_add(nsc + 100);
            }
            sc = sc.saturating_add(frecency.bonus(&a.id));
            scored.push((sc, a));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(limit).map(|(sc, a)| to_result(a, sc)).collect()
}

fn to_result(a: &AppEntry, score: u32) -> AppResultItem {
    AppResultItem {
        kind: "app".into(),
        id: a.id.clone(),
        label: a.name.clone(),
        subtitle: a.generic_name.clone(),
        exec: a.exec.clone(),
        icon: a.icon.clone(),
        terminal: a.terminal,
        score,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_field_codes_removes_desktop_placeholders() {
        assert_eq!(strip_desktop_field_codes("firefox --new-window %u"), "firefox --new-window");
        assert_eq!(strip_desktop_field_codes("code %F --reuse-window %i"), "code --reuse-window");
        assert_eq!(strip_desktop_field_codes("foot"), "foot");
    }

    #[test]
    fn frecency_bonus_increases_with_recent_launches() {
        let mut store = FrecencyStore::default();
        assert_eq!(store.bonus("foot"), 0);

        store.record_in_memory("foot");
        let first = store.bonus("foot");
        assert!(first >= 68);

        store.record_in_memory("foot");
        assert!(store.bonus("foot") > first);
    }
}
