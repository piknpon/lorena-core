use crate::apps::{self, AppEntry, AppResultItem, FrecencyStore, build_app_index};
use crate::files::{self, FileEntry, FileResultItem, build_home_index};
use lorena_common::LorenaPaths;
use std::sync::RwLock;

const MAX_HOME_INDEX_ENTRIES: usize = 60_000;

pub struct LauncherEngine {
    paths: LorenaPaths,
    files: RwLock<Vec<FileEntry>>,
    apps: RwLock<Vec<AppEntry>>,
    frecency: RwLock<FrecencyStore>,
}

impl LauncherEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        let frecency = FrecencyStore::load(&paths);
        Self {
            paths,
            files: RwLock::new(Vec::new()),
            apps: RwLock::new(Vec::new()),
            frecency: RwLock::new(frecency),
        }
    }

    pub fn reindex_all(&self) {
        let file_entries = build_home_index(&self.paths.home, MAX_HOME_INDEX_ENTRIES);
        if let Ok(mut guard) = self.files.write() {
            *guard = file_entries;
        }
        let app_entries = build_app_index();
        if let Ok(mut guard) = self.apps.write() {
            *guard = app_entries;
        }
        tracing::info!(
            "Launcher index ready: {} files, {} apps",
            self.files.read().map(|v| v.len()).unwrap_or(0),
            self.apps.read().map(|v| v.len()).unwrap_or(0)
        );
    }

    pub fn search_files(&self, query: &str, limit: usize) -> Vec<FileResultItem> {
        let Ok(guard) = self.files.read() else {
            return Vec::new();
        };
        files::search_files(&guard, query, limit)
    }

    pub fn search_apps(&self, query: &str, limit: usize) -> Vec<AppResultItem> {
        let Ok(apps) = self.apps.read() else {
            return Vec::new();
        };
        let Ok(frec) = self.frecency.read() else {
            return Vec::new();
        };
        apps::search_apps(&apps, &frec, query, limit)
    }

    pub fn record_launch(&self, id: &str) {
        let snapshot = {
            let Ok(mut frec) = self.frecency.write() else {
                return;
            };
            frec.record_in_memory(id);
            frec.clone()
        };
        snapshot.save(&self.paths);
    }
}
