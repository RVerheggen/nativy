//! Shared, managed state.

use crate::error::{AppError, AppResult};
use crate::models::{AppEntry, AppStatus, BuildFailure, Library};
use crate::store::{self, Paths};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct ActiveBuild {
    pub app_id: String,
    pub pid: u32,
    pub started_at: u64,
    pub cancelled: Arc<AtomicBool>,
}

pub struct AppState {
    pub paths: Paths,
    pub library: Mutex<Library>,
    /// At most one build runs at a time: builds share the cargo cache, and
    /// pake-cli serialises on its lock anyway.
    pub active: Mutex<Option<ActiveBuild>>,
}

impl AppState {
    pub fn load(paths: Paths) -> AppResult<Self> {
        paths.ensure()?;
        let mut library = store::load(&paths);
        // A build cannot survive a restart of Nativy.
        let mut changed = false;
        for app in library.apps.iter_mut().filter(|a| a.status == AppStatus::Building) {
            app.status = if app.artifacts.is_empty() { AppStatus::Failed } else { AppStatus::Outdated };
            if let Some(record) = app.last_build.as_mut() {
                record.finished_at.get_or_insert(record.started_at);
                record.error.get_or_insert(BuildFailure {
                    code: "INTERRUPTED".into(),
                    message: "Nativy closed while this app was building.".into(),
                    hint: Some("Build it again.".into()),
                });
            }
            changed = true;
        }
        if changed {
            store::save(&paths, &library)?;
        }
        Ok(Self { paths, library: Mutex::new(library), active: Mutex::new(None) })
    }

    pub fn lib(&self) -> MutexGuard<'_, Library> {
        self.library.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn active(&self) -> MutexGuard<'_, Option<ActiveBuild>> {
        self.active.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn app(&self, id: &str) -> AppResult<AppEntry> {
        self.lib().apps.iter().find(|a| a.id == id).cloned().ok_or_else(|| AppError::not_found(id))
    }

    /// Apply a change to one app and persist the library.
    pub fn update_app<F: FnOnce(&mut AppEntry)>(&self, id: &str, f: F) -> AppResult<AppEntry> {
        let mut lib = self.lib();
        let app = lib.apps.iter_mut().find(|a| a.id == id).ok_or_else(|| AppError::not_found(id))?;
        f(app);
        let updated = app.clone();
        store::save(&self.paths, &lib)?;
        Ok(updated)
    }

    pub fn is_building(&self, id: &str) -> bool {
        self.active().as_ref().map(|b| b.app_id == id).unwrap_or(false)
    }
}
