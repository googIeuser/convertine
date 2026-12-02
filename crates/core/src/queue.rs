mod activity;
mod home;
pub use home::*;
mod retention;
use crate::{Conversion, Error, Request, Result, convert_with_progress};
pub use activity::*;
pub use retention::Retention;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: i64,
    pub state: String,
    pub request: Request,
    pub result: Option<Conversion>,
    pub error: Option<String>,
    pub progress: u8,
}
#[derive(Debug, Clone, Copy, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueView {
    All,
    Active,
    History,
}
#[derive(Debug, Serialize)]
pub struct JobSummary {
    pub id: i64,
    pub state: String,
    pub first_input: String,
    pub input_count: u64,
    pub to: crate::Format,
    pub progress: u8,
    pub output: Option<String>,
    pub input_bytes: Option<u64>,
    pub output_bytes: Option<u64>,
    pub skipped: bool,
    pub message: Option<String>,
    pub error: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct JobPage {
    pub rows: Vec<JobSummary>,
    pub counts: BTreeMap<String, u64>,
    pub total: u64,
    pub offset: u64,
}
pub struct Queue {
    db_path: std::path::PathBuf,
    _process_lock: std::fs::File,
    db: Mutex<Connection>,
    usage_store: Mutex<Option<Arc<crate::profiles::ProfileStore>>>,
    tokens: Mutex<BTreeMap<i64, Arc<AtomicBool>>>,
    wake: Condvar,
}
fn lock<T>(m: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>> {
    m.lock()
        .map_err(|_| Error::Io(std::io::Error::other("Queue lock")))
}
impl Queue {
    pub fn latest_id(&self) -> Result<i64> {
        Ok(
            lock(&self.db)?.query_row("SELECT value FROM queue_sequence WHERE id=1", [], |r| {
                r.get(0)
            })?,
        )
    }
    pub fn owns_path(&self, path: &Path) -> bool {
        crate::file_version::is_database_file(path, &self.db_path)
    }
    pub fn page(&self, view: QueueView, offset: u64, limit: u32) -> Result<JobPage> {
        if !(1..=500).contains(&limit) || offset > i64::MAX as u64 {
            return Err(Error::Usage("Page size must be 1–500".into()));
        }
        let db = lock(&self.db)?;
        let counts = {
            let mut s = db.prepare("SELECT state,COUNT(*) FROM jobs GROUP BY state")?;
            s.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))
            })?
            .collect::<std::result::Result<BTreeMap<_, _>, _>>()?
        };
        let filter = match view {
            QueueView::All => "1",
            QueueView::Active => "state IN ('queued','running','paused')",
            QueueView::History => "state IN ('done','failed','cancelled')",
        };
        let total = counts
            .iter()
            .filter(|(state, _)| match view {
                QueueView::All => true,
                QueueView::Active => matches!(state.as_str(), "queued" | "running" | "paused"),
                QueueView::History => matches!(state.as_str(), "done" | "failed" | "cancelled"),
            })
            .map(|(_, n)| n)
            .sum();
        let sql = format!(
            "SELECT id,state,json_extract(request,'$.inputs[0]'),json_array_length(request,'$.inputs'),json_extract(request,'$.to'),progress,json_extract(result,'$.output'),json_extract(result,'$.input_bytes'),json_extract(result,'$.output_bytes'),COALESCE(json_extract(result,'$.skipped'),0),json_extract(result,'$.message'),error FROM jobs WHERE {filter} ORDER BY id DESC LIMIT ?1 OFFSET ?2"
        );
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt
            .query_map(params![limit, offset as i64], |r| {
                Ok(JobSummary {
                    id: r.get(0)?,
                    state: r.get(1)?,
                    first_input: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    input_count: r.get::<_, i64>(3)? as u64,
                    to: serde_json::from_value(serde_json::Value::String(r.get(4)?)).map_err(
                        |e| {
                            rusqlite::Error::FromSqlConversionFailure(
                                4,
                                rusqlite::types::Type::Text,
                                Box::new(e),
                            )
                        },
                    )?,
                    progress: r.get(5)?,
                    output: r.get(6)?,
                    input_bytes: r.get::<_, Option<i64>>(7)?.map(|n| n as u64),
                    output_bytes: r.get::<_, Option<i64>>(8)?.map(|n| n as u64),
                    skipped: r.get(9)?,
                    message: r.get(10)?,
                    error: r.get(11)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(JobPage {
            rows,
            counts,
            total,
            offset,
        })
    }
    pub fn get(&self, id: i64) -> Result<Job> {
        let db = lock(&self.db)?;
        let (state, request, result, error, progress) = db.query_row(
            "SELECT state,request,result,error,progress FROM jobs WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, u8>(4)?,
                ))
            },
        )?;
        Ok(Job {
            id,
            state,
            request: serde_json::from_str(&request).map_err(|e| Error::Input(e.to_string()))?,
            result: result
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .map_err(|e| Error::Input(e.to_string()))?,
            error,
            progress,
        })
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with_retention(path, Retention::default())
    }
    pub fn open_with_retention(path: &Path, policy: Retention) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let process_lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        fs2::FileExt::try_lock_exclusive(&process_lock)?;
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY,state TEXT NOT NULL,request TEXT NOT NULL,result TEXT,error TEXT,progress INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS items(id INTEGER PRIMARY KEY,job_id INTEGER NOT NULL REFERENCES jobs(id),position INTEGER NOT NULL,source TEXT NOT NULL,state TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS automation_keys(key TEXT PRIMARY KEY,job_id INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS job_outputs(path TEXT PRIMARY KEY);
            CREATE INDEX IF NOT EXISTS jobs_state_id ON jobs(state,id);
            CREATE INDEX IF NOT EXISTS items_job_id ON items(job_id);
            UPDATE jobs SET state='queued',progress=0 WHERE state='running';
            UPDATE items SET state='queued' WHERE state='running';")?;
        retention::migrate(&db)?;
        retention::prune(&mut db, policy)?;
        let dirs = {
            let mut stmt =
                db.prepare("SELECT DISTINCT json_extract(request,'$.output_dir') FROM jobs WHERE state IN ('queued','running','paused') UNION SELECT path FROM recovery_dirs")?;
            stmt.query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        // Historical sources are protected by an indexed identity lookup. Unknown
        // legacy identities conservatively retain partials until history is pruned.
        let legacy: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM items WHERE source_key IS NULL)",
            [],
            |r| r.get(0),
        )?;
        let protected = |path: &Path| -> Result<bool> {
            if legacy {
                return Ok(true);
            }
            Ok(db.query_row(
                "SELECT EXISTS(SELECT 1 FROM items WHERE source_key=?1)",
                [crate::file_version::path_key(path)?],
                |r| r.get(0),
            )?)
        };
        for dir in dirs {
            let deferred = match crate::publish::clean_stale_partials(Path::new(&dir), &protected) {
                Ok(deferred) => deferred,
                Err(e) => {
                    tracing::warn!(error=%e,path=%dir,"partial recovery skipped");
                    true
                }
            };
            if deferred {
                db.execute(
                    "INSERT OR IGNORE INTO recovery_dirs(path) VALUES(?1)",
                    [&dir],
                )?;
            } else {
                db.execute("DELETE FROM recovery_dirs WHERE path=?1", [&dir])?;
            }
        }
        Ok(Self {
            db_path: std::fs::canonicalize(path)?,
            _process_lock: process_lock,
            db: Mutex::new(db),
            tokens: Mutex::new(BTreeMap::new()),
            usage_store: Mutex::new(None),
            wake: Condvar::new(),
        })
    }
    /// The dedupe claim and persisted job are one SQLite transaction, including crash recovery.
    pub fn enqueue_once(&self, key: &str, r: &Request) -> Result<Option<i64>> {
        if key.len() > 300 || r.inputs.len() != 1 {
            return Err(Error::Usage("Automation job key/input".into()));
        }
        r.options.validate()?;
        let mut db = lock(&self.db)?;
        let tx = db.transaction()?;
        if tx
            .query_row(
                "SELECT job_id FROM automation_keys WHERE key=?1",
                [key],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some()
        {
            return Ok(None);
        }
        let id = activity::allocate(&tx)?;
        tx.execute(
            "INSERT INTO jobs(id,state,request,created_at,updated_at) VALUES(?1,'queued',?2,unixepoch(),unixepoch())",
            params![id,serde_json::to_string(r).map_err(|e| Error::Input(e.to_string()))?],
        )?;
        tx.execute(
            "INSERT INTO items(job_id,position,source,source_key,state) VALUES(?1,0,?2,?3,'queued')",
            params![id, r.inputs[0].to_string_lossy(),crate::file_version::path_key(&r.inputs[0])?],
        )?;
        tx.execute(
            "INSERT INTO automation_keys(key,job_id) VALUES(?1,?2)",
            params![key, id],
        )?;
        tx.commit()?;
        self.wake.notify_all();
        Ok(Some(id))
    }
    pub fn is_output(&self, path: &Path) -> Result<bool> {
        let key = crate::file_version::path_key(path)?;
        let version = crate::FileVersion::read(path)?.map(|v| v.key());
        let db = lock(&self.db)?;
        let saved = db
            .query_row("SELECT stamp FROM job_outputs WHERE path=?1", [&key], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten();
        let same = version.is_some() && version == saved;
        // Only an outdated stamp needs a write; ordinary inputs stay read-only.
        if !same && saved.is_some() {
            db.execute("DELETE FROM job_outputs WHERE path=?1", [key])?;
        }
        Ok(same)
    }
    pub fn duplicate_job(&self, key: &str) -> Result<Option<i64>> {
        Ok(self.duplicate_source(key)?.map(|(id, _)| id))
    }
    /// The job already holding an automation key and its first input's
    /// identity, when that history row still exists.
    pub fn duplicate_source(&self, key: &str) -> Result<Option<(i64, Option<String>)>> {
        Ok(lock(&self.db)?
            .query_row(
                "SELECT k.job_id,(SELECT source_key FROM items WHERE job_id=k.job_id AND position=0) FROM automation_keys k WHERE k.key=?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }
    pub fn enqueue(&self, r: &Request) -> Result<i64> {
        self.enqueue_many(std::slice::from_ref(r))?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Usage("Empty request".into()))
    }
    pub fn enqueue_many(&self, requests: &[Request]) -> Result<Vec<i64>> {
        if requests.len() > 100_000 {
            return Err(Error::Limit("100000 jobs".into()));
        }
        let sources = requests
            .iter()
            .flat_map(|r| &r.inputs)
            .filter_map(|p| std::fs::canonicalize(p).ok())
            .collect::<std::collections::HashSet<_>>();
        let mut destinations = std::collections::HashMap::new();
        for r in requests {
            r.options.validate()?;
            if r.inputs.is_empty() || r.inputs.len() > 1000 {
                return Err(Error::Usage("Select 1–1000 inputs".into()));
            }
            let key = crate::file_version::path_key(
                &r.output_dir.join(r.output_name(r.to.extension())?),
            )?;
            if let Some(previous) = destinations.insert(key, r.conflict)
                && (previous == crate::Conflict::Overwrite
                    || r.conflict == crate::Conflict::Overwrite)
            {
                return Err(Error::Usage("Duplicate batch output; choose rename".into()));
            }
            if r.conflict == crate::Conflict::Overwrite {
                let filename = r.output_name(r.to.extension())?;
                if std::fs::canonicalize(r.output_dir.join(filename))
                    .is_ok_and(|p| sources.contains(&p))
                {
                    return Err(Error::Usage(
                        "Output cannot overwrite a selected source file; choose rename".into(),
                    ));
                }
            }
        }
        let mut db = lock(&self.db)?;
        let tx = db.transaction()?;
        let mut ids = Vec::with_capacity(requests.len());
        for r in requests {
            let json = serde_json::to_string(r).map_err(|e| Error::Usage(e.to_string()))?;
            let id = activity::allocate(&tx)?;
            tx.execute(
                "INSERT INTO jobs(id,state,request,created_at,updated_at) VALUES(?1,'queued',?2,unixepoch(),unixepoch())",
                params![id,json],
            )?;
            ids.push(id);
            for (i, p) in r.inputs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO items(job_id,position,source,source_key,state) VALUES(?1,?2,?3,?4,'queued')",
                    params![id, i as i64, p.to_string_lossy(),crate::file_version::path_key(p)?],
                )?;
            }
        }
        tx.commit()?;
        self.wake.notify_all();
        Ok(ids)
    }
    pub fn list(&self) -> Result<Vec<Job>> {
        let db = lock(&self.db)?;
        let mut stmt =
            db.prepare("SELECT id,state,request,result,error,progress FROM jobs ORDER BY id DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, u8>(5)?,
            ))
        })?;
        rows.map(|r| {
            let (id, state, req, res, error, progress) = r?;
            Ok(Job {
                id,
                state,
                request: serde_json::from_str(&req).map_err(|e| Error::Input(e.to_string()))?,
                result: res
                    .map(|v| serde_json::from_str(&v))
                    .transpose()
                    .map_err(|e| Error::Input(e.to_string()))?,
                error,
                progress,
            })
        })
        .collect()
    }
    pub fn action(&self, id: i64, action: &str) -> Result<()> {
        // Always acquire db then tokens: claims and cancellation share this lock order.
        let mut db = lock(&self.db)?;
        let tx = db.transaction()?;
        let state: String =
            tx.query_row("SELECT state FROM jobs WHERE id=?1", [id], |r| r.get(0))?;
        let next = match (action, state.as_str()) {
            ("pause", "queued") => "paused",
            ("resume", "paused") => "queued",
            ("retry", "failed" | "cancelled") => "queued",
            ("cancel", "queued" | "paused") => "cancelled",
            ("cancel", "running") => "running",
            _ => {
                return Err(Error::Usage(
                    "Action unavailable in this state; only queued jobs can be paused".into(),
                ));
            }
        };
        if action == "cancel"
            && let Some(t) = lock(&self.tokens)?.get(&id)
        {
            t.store(true, Ordering::Release);
        }
        tx.execute(
            "UPDATE jobs SET state=?1,progress=0,error=NULL,updated_at=unixepoch() WHERE id=?2",
            params![next, id],
        )?;
        tx.execute(
            "UPDATE items SET state=?1 WHERE job_id=?2",
            params![next, id],
        )?;
        tx.commit()?;
        self.wake.notify_all();
        Ok(())
    }
    fn process_one(
        &self,
        notify: &(dyn Fn() + Send + Sync),
        external_cancel: Option<&AtomicBool>,
        worker_slots: usize,
    ) -> Result<bool> {
        let claim = {
            let mut db = lock(&self.db)?;
            let tx = db.transaction()?;
            let row = tx
                .query_row(
                    "SELECT id,request FROM jobs WHERE state='queued' ORDER BY id LIMIT 1",
                    [],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?;
            if let Some((id, json)) = row {
                let token = Arc::new(AtomicBool::new(false));
                lock(&self.tokens)?.insert(id, token.clone());
                tx.execute(
                    "UPDATE jobs SET state='running',progress=0 WHERE id=?1",
                    [id],
                )?;
                tx.execute("UPDATE items SET state='running' WHERE job_id=?1", [id])?;
                tx.commit()?;
                Some((id, json, token))
            } else {
                None
            }
        };
        let Some((id, json, token)) = claim else {
            return Ok(false);
        };
        // A panic inside a converter must neither leave the job 'running' with
        // its cancellation token held until restart nor kill this worker thread.
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.run_claimed(id, &json, &token, notify, external_cancel, worker_slots)
        }));
        let outcome = match run {
            Ok(Ok(())) => return Ok(true),
            Ok(Err(e)) => {
                self.abandon(id, &e.to_string());
                Err(e)
            }
            Err(payload) => {
                let detail = payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                tracing::error!(id, panic = %detail, "queue worker");
                let error = Error::Io(std::io::Error::other("Conversion stopped unexpectedly"));
                self.abandon(id, &error.to_string());
                Ok(true)
            }
        };
        notify();
        outcome
    }
    /// Fails a claimed job that its worker could not finalize. Terminal states
    /// already written by the worker are kept; poisoned locks are recovered.
    fn abandon(&self, id: i64, error: &str) {
        let db = self.db.lock().unwrap_or_else(|p| {
            self.db.clear_poison();
            p.into_inner()
        });
        if let Err(e) = db.execute(
            "UPDATE jobs SET state='failed',error=?1,progress=0,updated_at=unixepoch() WHERE id=?2 AND state='running'",
            params![error, id],
        ) {
            tracing::error!(error = %e, id, "queue worker");
        }
        let _ = db.execute(
            "UPDATE items SET state='failed' WHERE job_id=?1 AND state='running'",
            [id],
        );
        drop(db);
        self.tokens
            .lock()
            .unwrap_or_else(|p| {
                self.tokens.clear_poison();
                p.into_inner()
            })
            .remove(&id);
    }
    fn run_claimed(
        &self,
        id: i64,
        json: &str,
        token: &Arc<AtomicBool>,
        notify: &(dyn Fn() + Send + Sync),
        external_cancel: Option<&AtomicBool>,
        worker_slots: usize,
    ) -> Result<()> {
        notify();
        let workers = {
            let db = lock(&self.db)?;
            let pending = db.query_row(
                "SELECT COUNT(*) FROM jobs WHERE state IN ('queued','running')",
                [],
                |r| r.get::<_, i64>(0),
            )?;
            worker_slots.min(pending.max(1) as usize).max(1)
        };
        let usage_store = lock(&self.usage_store)?.clone();
        let mut source = None;
        let result = serde_json::from_str::<Request>(&json)
            .map_err(|e| Error::Input(e.to_string()))
            .and_then(|r| {
                {
                    let db = lock(&self.db)?;
                    for (position, path) in r.inputs.iter().enumerate() {
                        db.execute(
                            "UPDATE items SET source_key=?1 WHERE job_id=?2 AND position=?3",
                            params![crate::file_version::path_key(path)?, id, position as i64],
                        )?;
                    }
                }
                #[cfg(test)]
                if r.inputs.iter().any(|p| {
                    p.file_name()
                        .is_some_and(|n| n == "convertine-injected-panic.txt")
                }) {
                    panic!("injected converter panic");
                }
                if usage_store.is_some() {
                    source = r
                        .inputs
                        .first()
                        .and_then(|p| {
                            crate::inspect_cancellable(p, external_cancel.unwrap_or(&token)).ok()
                        })
                        .map(|i| i.format);
                }
                convert_with_progress(
                    &r,
                    external_cancel.unwrap_or(&token),
                    crate::system_thread_budget(),
                    workers,
                    &|progress| {
                        if let Ok(db) = self.db.lock() {
                            let _ = db.execute(
                                "UPDATE jobs SET progress=?1 WHERE id=?2 AND state='running'",
                                params![progress, id],
                            );
                        }
                        notify();
                    },
                )
            });
        let (state, result, error) = match result {
            Ok(r) => (
                "done",
                Some(serde_json::to_string(&r).map_err(|e| Error::Input(e.to_string()))?),
                None,
            ),
            Err(_) if external_cancel.unwrap_or(&token).load(Ordering::Acquire) => {
                ("cancelled", None, None)
            }
            Err(Error::Cancelled) => ("cancelled", None, None),
            Err(e) => ("failed", None, Some(e.to_string())),
        };
        {
            let mut db = lock(&self.db)?;
            let finalized = (|| -> Result<()> {
                let tx = db.transaction()?;
                // A successful publish wins a late cancellation; already published outputs remain valid.
                tx.execute(
                "UPDATE jobs SET state=?1,result=?2,error=?3,progress=?4,updated_at=unixepoch(),source_format=?6 WHERE id=?5",
                params![
                    state,
                    result,
                    error,
                    if state == "done" { 100 } else { 0 },
                    id,source.map(|f|f.extension())
                ],
            )?;
                tx.commit()?;
                Ok(())
            })();
            if let Err(error) = finalized {
                tracing::error!(%error,id,"queue finalization failed");
                db.execute("UPDATE jobs SET state='failed',error=?1,progress=0,updated_at=unixepoch() WHERE id=?2",params![error.to_string(),id])?;
                let _ = db.execute("UPDATE items SET state='failed' WHERE job_id=?1", [id]);
                lock(&self.tokens)?.remove(&id);
                drop(db);
                notify();
                return Ok(());
            }
            if let Err(error) = db.execute(
                "UPDATE items SET state=?1 WHERE job_id=?2",
                params![state, id],
            ) {
                tracing::warn!(%error,id,"item status unavailable");
            }
            // Output identity is advisory loop prevention. A missing/locked file or
            // stamp failure must not prevent the durable terminal job update.
            if let Some(json) = &result {
                let stamp = (|| -> Result<()> {
                    let output: Conversion =
                        serde_json::from_str(json).map_err(|e| Error::Input(e.to_string()))?;
                    if let Some(version) = crate::FileVersion::read(&output.output)? {
                        db.execute("INSERT OR REPLACE INTO job_outputs(path,stamp,job_id) VALUES(?1,?2,?3)",params![crate::file_version::path_key(&output.output)?,version.key(),id])?;
                    }
                    Ok(())
                })();
                if let Err(error) = stamp {
                    tracing::warn!(%error,id,"output identity unavailable");
                }
            }
            lock(&self.tokens)?.remove(&id);
        }
        if state == "done"
            && let (Some(store), Some(source), Some(result)) =
                (usage_store, source, result.as_deref())
        {
            let published: Conversion =
                serde_json::from_str(result).map_err(|e| Error::Input(e.to_string()))?;
            if !published.skipped {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |n| n.as_secs() as i64);
                if let Err(error) = store
                    .record_usage(
                        &format!("{}:{id}", self.db_path.display()),
                        source,
                        serde_json::from_str::<Request>(&json)
                            .map_err(|e| Error::Input(e.to_string()))?
                            .to,
                        now,
                    )
                    .and_then(|_| store.prune_usage(store.preferences()?.retention))
                {
                    tracing::warn!(%error,"Usage recording unavailable");
                }
            }
        }
        notify();
        Ok(())
    }
    pub fn drain(&self, jobs: usize) -> Result<()> {
        self.drain_with_cancel(jobs, &AtomicBool::new(false))
    }
    pub fn cancel_all(&self) -> Result<()> {
        let mut db = lock(&self.db)?;
        let tx = db.transaction()?;
        for token in lock(&self.tokens)?.values() {
            token.store(true, Ordering::Release);
        }
        tx.execute(
            "UPDATE jobs SET state='cancelled' WHERE state IN ('queued','paused')",
            [],
        )?;
        tx.execute(
            "UPDATE items SET state='cancelled' WHERE state IN ('queued','paused')",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn drain_with_cancel(&self, jobs: usize, cancel: &AtomicBool) -> Result<()> {
        let workers = worker_limit(jobs)?;
        let errors = Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..workers {
                let errors = &errors;
                s.spawn(move || {
                    loop {
                        if cancel.load(Ordering::Acquire) {
                            if let Err(e) = self.cancel_all()
                                && let Ok(mut errs) = errors.lock()
                            {
                                errs.push(e);
                            }
                            break;
                        }
                        match self.process_one(&|| {}, Some(cancel), workers) {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(e) => {
                                if let Ok(mut errs) = errors.lock() {
                                    errs.push(e);
                                }
                                break;
                            }
                        }
                    }
                });
            }
        });
        if let Some(e) = lock(&errors)?.pop() {
            return Err(e);
        }
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
    pub fn start(self: &Arc<Self>, jobs: usize, notify: Arc<dyn Fn() + Send + Sync>) -> Runtime {
        let max = max_workers();
        let concurrency = Arc::new(AtomicUsize::new(jobs.clamp(1, max)));
        let stopped = Arc::new(AtomicBool::new(false));
        for index in 0..max {
            let (q, n, c, stop) = (
                self.clone(),
                notify.clone(),
                concurrency.clone(),
                stopped.clone(),
            );
            std::thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    if index < c.load(Ordering::Acquire) {
                        match q.process_one(n.as_ref(), None, c.load(Ordering::Acquire)) {
                            Ok(true) => continue,
                            Ok(false) => {}
                            Err(e) => tracing::error!(error=%e,"queue worker"),
                        }
                    }
                    if let Ok(g) = q.db.lock() {
                        let _unused = q.wake.wait_timeout(g, Duration::from_millis(250));
                    }
                }
            });
        }
        Runtime {
            concurrency,
            stopped,
        }
    }
}
pub fn max_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4)
}
pub fn worker_limit(n: usize) -> Result<usize> {
    if n == 0 || n > max_workers() {
        Err(Error::Usage(format!("jobs must be 1–{}", max_workers())))
    } else {
        Ok(n)
    }
}
pub struct Runtime {
    concurrency: Arc<AtomicUsize>,
    stopped: Arc<AtomicBool>,
}
impl Runtime {
    pub fn set_concurrency(&self, n: usize) -> Result<()> {
        self.concurrency.store(worker_limit(n)?, Ordering::Release);
        Ok(())
    }
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod panic_tests {
    use super::*;
    #[test]
    fn converter_panic_fails_the_job_and_keeps_the_worker_alive() {
        let d = tempfile::tempdir().unwrap();
        let q = Queue::open(&d.path().join("queue.db")).unwrap();
        let bad = d.path().join("convertine-injected-panic.txt");
        let good = d.path().join("data.json");
        std::fs::write(&bad, "x").unwrap();
        std::fs::write(&good, r#"{"a":1}"#).unwrap();
        let request = |input: &Path| Request {
            inputs: vec![input.into()],
            to: crate::Format::Yaml,
            options: Default::default(),
            output_dir: d.path().join("out"),
            conflict: crate::Conflict::Rename,
        };
        let first = q.enqueue(&request(&bad)).unwrap();
        let second = q.enqueue(&request(&good)).unwrap();
        // One worker: the second job only completes if the panic did not kill it.
        q.drain(1).unwrap();
        let jobs = q.list().unwrap();
        let job = |id| jobs.iter().find(|j| j.id == id).unwrap();
        assert_eq!(job(first).state, "failed");
        assert!(
            job(first)
                .error
                .as_deref()
                .is_some_and(|e| e.contains("Conversion stopped unexpectedly"))
        );
        assert_eq!(job(second).state, "done");
        assert!(lock(&q.tokens).unwrap().is_empty());
        // The failed job can be retried instead of staying stuck in 'running'.
        q.action(first, "retry").unwrap();
    }
}
