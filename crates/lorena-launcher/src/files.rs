use ignore::WalkBuilder;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use serde::{Deserialize, Serialize};
use std::path::Path;

const EXCLUDES: &[&str] = &[
    ".git",
    "node_modules",
    ".cache",
    ".nix-defexpr",
    ".cargo",
    ".rustup",
    ".steam",
    ".wine",
    ".mozilla",
    ".gemini",
    "target",
];

const IMAGE_EXTS: &[&str] =
    &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg", "avif", "tiff", "tif", "ico", "jxl", "heic", "heif"];

const MEDIA_EXTS: &[&str] = &[
    "mp4", "mkv", "webm", "mov", "avi", "flv", "wmv", "m4v", "mp3", "flac", "ogg", "opus", "wav", "m4a",
    "aac", "wma",
];

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub rel: String,
    pub base_name: String,
    pub parent_hint: String,
    pub depth: usize,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub tag: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileResultItem {
    pub kind: String,
    pub name: String,
    pub label: String,
    pub subtitle: String,
    pub path: String,
    pub rel: String,
    pub is_dir: bool,
    pub tag: String,
    pub score: u32,
}

fn file_tag(path: &Path, is_dir: bool) -> &'static str {
    if is_dir {
        return "dir";
    }
    let ext = path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase());
    match ext.as_deref() {
        Some(e) if IMAGE_EXTS.contains(&e) => "img",
        Some(e) if MEDIA_EXTS.contains(&e) => "media",
        Some("pdf" | "md" | "txt" | "org") => "doc",
        Some("rs" | "qml" | "nix" | "js" | "ts" | "py" | "sh" | "toml" | "json" | "yaml" | "yml") => "code",
        Some("zip" | "tar" | "gz" | "zst" | "xz" | "7z" | "rar") => "arc",
        _ => "file",
    }
}

pub fn build_home_index(home_dir: &Path, max_entries: usize) -> Vec<FileEntry> {
    let mut entries = Vec::with_capacity(4096);
    let home_prefix = format!("{}/", home_dir.to_string_lossy().trim_end_matches('/'));

    let walker = WalkBuilder::new(home_dir)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(false)
        .max_depth(Some(6))
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            if EXCLUDES.contains(&name.as_ref()) {
                return false;
            }
            let p = e.path().to_string_lossy();
            if p.contains(".local/share/Trash") || p.contains(".local/share/Steam") {
                return false;
            }
            true
        })
        .build();

    for dent in walker.flatten() {
        if dent.depth() == 0 {
            continue;
        }
        let path = dent.path();
        let is_dir = dent.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
        let full = path.to_string_lossy().to_string();
        let rel = full.strip_prefix(&home_prefix).unwrap_or(&full).to_string();
        let base_name = path.file_name().and_then(|n| n.to_str()).unwrap_or(&rel).to_string();
        let parent_hint = path
            .parent()
            .and_then(|p| p.strip_prefix(home_dir).ok())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let is_hidden = rel.starts_with('.') || rel.contains("/.");

        entries.push(FileEntry {
            path: full,
            rel,
            base_name,
            parent_hint,
            depth: dent.depth(),
            is_dir,
            is_hidden,
            tag: file_tag(path, is_dir),
        });

        if entries.len() >= max_entries {
            break;
        }
    }

    entries
}

pub fn search_files(entries: &[FileEntry], query: &str, limit: usize) -> Vec<FileResultItem> {
    let trimmed = query.trim();
    let wants_hidden = trimmed.starts_with('.') || trimmed.contains("/.");
    let dirs_only = trimmed.ends_with('/');
    let clean_q = trimmed.trim_end_matches('/');

    if clean_q.is_empty() {
        let mut top: Vec<(i32, &FileEntry)> = entries
            .iter()
            .filter(|e| (!e.is_hidden || wants_hidden) && (!dirs_only || e.is_dir))
            .map(|e| {
                let mut sc = 100 - (e.depth as i32 * 18);
                if e.is_dir {
                    sc += 12;
                }
                if e.is_hidden {
                    sc -= 50;
                }
                (sc, e)
            })
            .collect();
        top.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.base_name.cmp(&b.1.base_name)));
        return top.into_iter().take(limit).map(|(sc, e)| to_result(e, sc.max(0) as u32)).collect();
    }

    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let pattern = Pattern::parse(clean_q, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &FileEntry)> = Vec::new();

    for e in entries {
        if e.is_hidden && !wants_hidden {
            continue;
        }
        if dirs_only && !e.is_dir {
            continue;
        }
        buf.clear();
        let hay = Utf32Str::new(&e.rel, &mut buf);
        if let Some(mut score) = pattern.score(hay, &mut matcher) {
            // Bonus si el basename coincide directamente
            buf.clear();
            let base_hay = Utf32Str::new(&e.base_name, &mut buf);
            if let Some(base_sc) = pattern.score(base_hay, &mut matcher) {
                score = score.saturating_add(base_sc / 2 + 80);
            }
            if e.is_dir {
                score = score.saturating_add(15);
            }
            score = score.saturating_sub((e.depth as u32) * 4);
            scored.push((score, e));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.depth.cmp(&b.1.depth)));
    scored.into_iter().take(limit).map(|(sc, e)| to_result(e, sc)).collect()
}

fn to_result(e: &FileEntry, score: u32) -> FileResultItem {
    FileResultItem {
        kind: "file".into(),
        name: e.base_name.clone(),
        label: e.base_name.clone(),
        subtitle: e.parent_hint.clone(),
        path: e.path.clone(),
        rel: e.rel.clone(),
        is_dir: e.is_dir,
        tag: e.tag.to_string(),
        score,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entries() -> Vec<FileEntry> {
        vec![
            FileEntry {
                path: "/home/u/Projects/lorena-core/Cargo.toml".into(),
                rel: "Projects/lorena-core/Cargo.toml".into(),
                base_name: "Cargo.toml".into(),
                parent_hint: "lorena-core".into(),
                depth: 3,
                is_dir: false,
                is_hidden: false,
                tag: "code",
            },
            FileEntry {
                path: "/home/u/Projects".into(),
                rel: "Projects".into(),
                base_name: "Projects".into(),
                parent_hint: String::new(),
                depth: 1,
                is_dir: true,
                is_hidden: false,
                tag: "dir",
            },
            FileEntry {
                path: "/home/u/.config/hypr".into(),
                rel: ".config/hypr".into(),
                base_name: "hypr".into(),
                parent_hint: ".config".into(),
                depth: 2,
                is_dir: true,
                is_hidden: true,
                tag: "dir",
            },
        ]
    }

    #[test]
    fn search_files_filters_hidden_by_default_and_matches_fuzzy() {
        let entries = sample_entries();

        let empty = search_files(&entries, "", 10);
        assert_eq!(empty.len(), 2);
        assert_eq!(empty[0].name, "Projects");

        let fuzzy = search_files(&entries, "cargo", 10);
        assert_eq!(fuzzy.len(), 1);
        assert_eq!(fuzzy[0].name, "Cargo.toml");

        let hidden = search_files(&entries, ".config", 10);
        assert_eq!(hidden.len(), 1);
        assert_eq!(hidden[0].name, "hypr");

        let dirs = search_files(&entries, "proj/", 10);
        assert_eq!(dirs.len(), 1);
        assert!(dirs[0].is_dir);
    }
}
