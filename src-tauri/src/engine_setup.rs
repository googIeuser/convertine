//! Installs missing conversion engines in the background at startup so users
//! never have to set engines up by hand. Failures (offline, disk) are shown
//! in the UI and retried on the next launch or from the retry button.
use convertine_core::{
    Error,
    external::{EngineId, EngineManager},
};
use serde::Serialize;
use std::{
    cell::Cell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Default, Serialize)]
pub struct SetupStatus {
    pub running: bool,
    pub current: Option<EngineId>,
    /// 1-based position of `current` among `count` engines in this run.
    pub index: usize,
    pub count: usize,
    pub downloaded: u64,
    pub total: u64,
    pub installed: Vec<EngineId>,
    pub failed: Vec<SetupFailure>,
}
#[derive(Clone, Serialize)]
pub struct SetupFailure {
    pub id: EngineId,
    pub error: String,
}
#[derive(Default)]
pub struct EngineSetup {
    status: Mutex<SetupStatus>,
    cancel: Arc<AtomicBool>,
}
impl EngineSetup {
    fn snapshot(&self) -> SetupStatus {
        self.status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    fn update(&self, app: &AppHandle, change: impl FnOnce(&mut SetupStatus)) {
        let status = {
            let mut status = self
                .status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            change(&mut status);
            status.clone()
        };
        let _ = app.emit("engine-setup", status);
    }
    /// Stops the running setup at the next chunk; the interrupted stage is
    /// removed by the next installation.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }
}

/// Starts the background installation when engines are missing. A no-op while
/// a run is active or when `CONVERTINE_NO_AUTO_ENGINES` is set.
pub fn start(app: AppHandle) {
    if std::env::var_os("CONVERTINE_NO_AUTO_ENGINES").is_some() {
        return;
    }
    let setup = app.state::<EngineSetup>();
    {
        let mut status = setup
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if status.running {
            return;
        }
        *status = SetupStatus {
            running: true,
            ..SetupStatus::default()
        };
    }
    setup.cancel.store(false, Ordering::Release);
    let manager = app.state::<crate::Backend>().engines.clone();
    let worker = app.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("engine-setup".into())
        .spawn(move || run(&worker, &manager))
    {
        tracing::warn!(%error, "engine setup");
        setup.update(&app, |s| s.running = false);
    }
}

fn run(app: &AppHandle, manager: &EngineManager) {
    let setup = app.state::<EngineSetup>();
    let missing = match manager.missing_engines() {
        Ok(missing) => missing,
        Err(error) => {
            tracing::warn!(%error, "engine setup");
            setup.update(app, |s| s.running = false);
            return;
        }
    };
    setup.update(app, |s| s.count = missing.len());
    for (index, &id) in missing.iter().enumerate() {
        if setup.cancel.load(Ordering::Acquire) {
            break;
        }
        setup.update(app, |s| {
            s.current = Some(id);
            s.index = index + 1;
            s.downloaded = 0;
            s.total = 0;
        });
        // Emit at most once per percent: a 376 MB download has many chunks.
        let last = Cell::new(u64::MAX);
        let result = manager.install(id, true, &setup.cancel, &|downloaded, total| {
            let percent = downloaded.saturating_mul(100) / total.max(1);
            if percent != last.get() {
                last.set(percent);
                setup.update(app, |s| {
                    s.downloaded = downloaded;
                    s.total = total;
                });
            }
        });
        match result {
            Ok(_) => setup.update(app, |s| s.installed.push(id)),
            Err(Error::Cancelled) => break,
            Err(error) => {
                tracing::warn!(%error, engine = id.key(), "engine setup");
                let error = error.to_string();
                setup.update(app, |s| s.failed.push(SetupFailure { id, error }));
            }
        }
    }
    setup.update(app, |s| {
        s.running = false;
        s.current = None;
    });
}

#[tauri::command]
pub fn engine_setup_status(setup: State<'_, EngineSetup>) -> SetupStatus {
    setup.snapshot()
}
#[tauri::command]
pub fn engine_setup_retry(app: AppHandle) {
    start(app);
}
