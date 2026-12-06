//! Shared, managed state.

use crate::error::{AppError, AppResult};
use crate::models::{AppEntry, AppStatus, BuildFailure, Library};
use crate::store::{self, Paths};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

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
    /// Apps waiting for their turn, in order. Not kept across restarts.
    pub queue: Mutex<VecDeque<String>>,
    /// Set while a task works through the queue, so only one does.
    pub pumping: AtomicBool,
    /// Signalled when a build has fully finished (result saved, cleanup done).
    build_ended: Condvar,
    /// Set once the user confirmed quitting during a build, so the close and
    /// exit hooks let it through.
    pub quitting: AtomicBool,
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
        Ok(Self {
            paths,
            library: Mutex::new(library),
            active: Mutex::new(None),
            queue: Mutex::new(VecDeque::new()),
            pumping: AtomicBool::new(false),
            build_ended: Condvar::new(),
            quitting: AtomicBool::new(false),
        })
    }

    pub fn lib(&self) -> MutexGuard<'_, Library> {
        self.library.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn active(&self) -> MutexGuard<'_, Option<ActiveBuild>> {
        self.active.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn queue(&self) -> MutexGuard<'_, VecDeque<String>> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn queued_ids(&self) -> Vec<String> {
        self.queue().iter().cloned().collect()
    }

    pub fn is_queued(&self, id: &str) -> bool {
        self.queue().iter().any(|q| q == id)
    }

    /// Whether a build runs or waits, which quitting would stop.
    pub fn has_build_work(&self) -> bool {
        self.any_building() || !self.queue().is_empty() || self.pumping.load(Ordering::SeqCst)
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

    /// Whether any build is running.
    pub fn any_building(&self) -> bool {
        self.active().is_some()
    }

    /// Release the build slot and wake anyone waiting for it.
    pub fn end_build(&self) {
        *self.active() = None;
        self.build_ended.notify_all();
    }

    /// Wait until no build is running. Returns false on timeout.
    pub fn wait_until_idle(&self, timeout: Duration) -> bool {
        let guard = self.active();
        let (guard, _) = self
            .build_ended
            .wait_timeout_while(guard, timeout, |a| a.is_some())
            .unwrap_or_else(|p| p.into_inner());
        guard.is_none()
    }

    pub fn is_building(&self, id: &str) -> bool {
        self.active().as_ref().map(|b| b.app_id == id).unwrap_or(false)
    }
}
