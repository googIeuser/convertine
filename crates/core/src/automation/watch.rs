use super::*;
use crate::{FileVersion, Queue, profiles::Profile};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
const FILE_LIMIT: usize = 100000;
pub struct WatchRuntime {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
struct Pending {
    version: FileVersion,
    stable_since: Instant,
    next: Instant,
    failures: u8,
}
struct Root {
    watching: bool,
    next: Instant,
    failures: u8,
}
impl WatchRuntime {
    pub fn start(
        store: Arc<AutomationStore>,
        profiles: Arc<ProfileStore>,
        queue: Arc<Queue>,
        stable: Duration,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::sync_channel(512);
        let overflow = Arc::new(AtomicBool::new(false));
        let flag = overflow.clone();
        let watcher = RecommendedWatcher::new(
            move |event| {
                if tx.try_send(event).is_err() {
                    flag.store(true, Ordering::Release);
                }
            },
            notify::Config::default(),
        )
        .map_err(|e| Error::Io(std::io::Error::other(e)))?;
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let context = WatchContext {
            store,
            profiles,
            queue,
            done,
            stable,
        };
        let handle = thread::Builder::new()
            .name("folder-automation".into())
            .spawn(move || watch_loop(watcher, rx, overflow, context))?;
        Ok(Self {
            stop,
            thread: Some(handle),
        })
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Drop for WatchRuntime {
    fn drop(&mut self) {
        self.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
struct WatchContext {
    store: Arc<AutomationStore>,
    profiles: Arc<ProfileStore>,
    queue: Arc<Queue>,
    done: Arc<AtomicBool>,
    stable: Duration,
}
fn watch_loop(
    watcher: RecommendedWatcher,
    rx: mpsc::Receiver<notify::Result<notify::Event>>,
    overflow: Arc<AtomicBool>,
    context: WatchContext,
) {
    let WatchContext {
        store,
        profiles,
        queue,
        done,
        stable,
    } = context;
    let mut watcher = watcher;
    let mut roots = BTreeMap::<PathBuf, Root>::new();
    let mut pending = BTreeMap::<PathBuf, Pending>::new();
    let mut signatures = BTreeMap::<i64, String>::new();
    let mut rules: Vec<Rule> = vec![];
    let mut reload = Instant::now() - Duration::from_secs(1);
    let mut maintenance = Instant::now();
    while !done.load(Ordering::Acquire) {
        if reload.elapsed() >= Duration::from_millis(400) {
            match store.list() {
                Ok(current) => {
                    for old in rules
                        .iter()
                        .filter(|old| !current.iter().any(|r| r.id == old.id))
                    {
                        if let Err(error) = queue.forget_automation_rule(old.id) {
                            tracing::warn!(%error,"deleted rule dedupe cleanup");
                        }
                    }
                    rules = current;
                }
                Err(e) => tracing::warn!(error=%e,"watch rules reload; keeping existing watches"),
            }
            let wanted = rules
                .iter()
                .filter(|r| r.enabled)
                .map(|r| r.folder.clone())
                .collect::<BTreeSet<_>>();
            roots.retain(|p, _| {
                if !wanted.contains(p) {
                    let _ = watcher.unwatch(p);
                    false
                } else {
                    true
                }
            });
            for path in wanted {
                let root = roots.entry(path.clone()).or_insert(Root {
                    watching: false,
                    next: Instant::now(),
                    failures: 0,
                });
                if root.watching && !path.is_dir() {
                    let _ = watcher.unwatch(&path);
                    root.watching = false;
                    root.next = Instant::now();
                }
                if !root.watching && Instant::now() >= root.next {
                    match watcher.watch(&path, RecursiveMode::Recursive) {
                        Ok(()) => {
                            root.watching = true;
                            root.failures = 0;
                            for r in rules.iter().filter(|r| r.enabled && r.folder == path) {
                                let _ = store.status(r.id, "watching", "watching");
                                collect(r, &profiles, &store, &queue, &mut pending, true);
                            }
                        }
                        Err(e) => {
                            root.failures = root.failures.saturating_add(1);
                            root.next = Instant::now() + backoff(root.failures);
                            for r in rules.iter().filter(|r| r.enabled && r.folder == path) {
                                let message = format!("root unavailable; retrying: {e}");
                                let _ = store.status(r.id, "retrying", &message);
                                let _ = store.log(r.id, &path, &message, None);
                            }
                        }
                    }
                }
            }
            let active = rules
                .iter()
                .filter(|r| r.enabled)
                .map(|r| r.id)
                .collect::<BTreeSet<_>>();
            signatures.retain(|id, _| active.contains(id));
            for r in rules.iter().filter(|r| r.enabled) {
                let signature = serde_json::to_string(r).unwrap_or_default();
                if signatures.get(&r.id) != Some(&signature)
                    && roots.get(&r.folder).is_some_and(|s| s.watching)
                {
                    collect(r, &profiles, &store, &queue, &mut pending, true);
                    signatures.insert(r.id, signature);
                }
            }
            for r in &rules {
                if !r.enabled {
                    let _ = store.status(r.id, "paused", "paused");
                } else if roots.get(&r.folder).is_some_and(|root| root.watching)
                    && pending.len() < FILE_LIMIT
                {
                    let _ = store.status(r.id, "watching", "watching");
                }
            }
            reload = Instant::now();
        }
        if overflow.swap(false, Ordering::AcqRel) {
            for r in rules.iter().filter(|r| r.enabled) {
                collect(r, &profiles, &store, &queue, &mut pending, false);
            }
        }
        while let Ok(event) = rx.try_recv() {
            match event {
                Ok(event) => {
                    if matches!(
                        event.kind,
                        notify::EventKind::Create(_) | notify::EventKind::Modify(_)
                    ) {
                        for p in event.paths {
                            add(&p, &rules, &store, &queue, &mut pending, false);
                        }
                    }
                }
                Err(e) => {
                    for (path, root) in &mut roots {
                        if e.paths.is_empty()
                            || e.paths.iter().any(|p| p.starts_with(path.as_path()))
                        {
                            let _ = watcher.unwatch(path);
                            root.watching = false;
                            root.next = Instant::now() + backoff(root.failures);
                            for r in rules.iter().filter(|r| r.enabled && r.folder == *path) {
                                let message = format!("notify error; rearming: {e}");
                                let _ = store.log(r.id, path, &message, None);
                                let _ = store.status(r.id, "retrying", &message);
                            }
                        }
                    }
                }
            }
        }
        let now = Instant::now();
        // Stability is sampled at a bounded rate rather than on every 50 ms
        // tick, so large pending sets do not stat every file continuously.
        let poll = (stable / 4).clamp(Duration::from_millis(50), Duration::from_millis(500));
        let mut removed = vec![];
        let ready = pending
            .iter_mut()
            .filter_map(|(p, state)| {
                if now < state.next {
                    return None;
                }
                let version = match FileVersion::read(p) {
                    Ok(Some(v)) => v,
                    Ok(None) => {
                        removed.push(p.clone());
                        return None;
                    }
                    Err(_) => {
                        state.next = now + backoff(state.failures);
                        return None;
                    }
                };
                if state.version != version {
                    state.version = version;
                    state.stable_since = now;
                    state.failures = 0;
                }
                if state.stable_since.elapsed() >= stable {
                    Some(p.clone())
                } else {
                    state.next =
                        now + poll.min(stable.saturating_sub(state.stable_since.elapsed()));
                    None
                }
            })
            .take(100)
            .collect::<Vec<_>>();
        for p in removed {
            pending.remove(&p);
        }
        for path in ready {
            let candidates = rules
                .iter()
                .filter(|r| r.enabled && path.starts_with(&r.folder))
                .collect::<Vec<_>>();
            let mut retry = false;
            for rule in candidates {
                if done.load(Ordering::Acquire) {
                    break;
                }
                match process(&path, rule, &profiles, &store, &queue, &done) {
                    Ok(()) => {}
                    Err(Error::Io(e)) => {
                        retry = true;
                        if let Some(p) = pending.get_mut(&path) {
                            p.failures = p.failures.saturating_add(1);
                            p.next = Instant::now() + backoff(p.failures);
                            // Report when backoff starts and once when the delay
                            // caps; a file locked for hours must not log every 30 s.
                            if matches!(p.failures, 3 | 6) {
                                let message = format!(
                                    "busy/readiness failure {}: {e}; {}",
                                    p.failures,
                                    if p.failures >= 6 {
                                        "retry delay capped; retrying"
                                    } else {
                                        "backoff"
                                    }
                                );
                                let _ = store.log(rule.id, &path, &message, None);
                            }
                        }
                    }
                    Err(e) => {
                        let _ = store.log(rule.id, &path, &e.to_string(), None);
                    }
                }
            }
            if !retry {
                pending.remove(&path);
            }
        }
        if maintenance.elapsed() > Duration::from_secs(60) {
            let _ = store.prune_hash_cache();
            maintenance = Instant::now();
        }
        thread::sleep(Duration::from_millis(50));
    }
}
fn backoff(failures: u8) -> Duration {
    Duration::from_millis(100u64.saturating_mul(1u64 << failures.min(8)))
        .min(Duration::from_secs(30))
}
fn process(
    path: &Path,
    rule: &Rule,
    profiles: &ProfileStore,
    store: &AutomationStore,
    queue: &Queue,
    done: &AtomicBool,
) -> Result<()> {
    let profile = profiles.get(&rule.profile)?;
    let skip = if let Some(reason) = ignored(path, &profile) {
        Some(reason)
    } else if queue.is_output(path)? {
        Some("known output version")
    } else if !fs::canonicalize(path)?.starts_with(fs::canonicalize(&rule.folder)?) {
        Some("outside watched root")
    } else {
        None
    };
    if let Some(reason) = skip {
        store.log(rule.id, path, &format!("skip: {reason}"), None)?;
        return Ok(());
    }
    // Exclusive-open is a readiness probe only, never the hash handle.
    drop(open_read(path, false)?);
    let info = match crate::inspect_cancellable(path, done) {
        Ok(i) => i,
        Err(Error::Unsupported(reason)) => {
            store.log(
                rule.id,
                path,
                &format!("skip: unsupported format: {reason}"),
                None,
            )?;
            return Ok(());
        }
        other => other?,
    };
    if !profile.filters.contains(&info.format) {
        store.log(
            rule.id,
            path,
            &format!("skip: profile filter {:?}", info.format),
            None,
        )?;
        return Ok(());
    }
    let version = FileVersion::read(path)?
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
    let hash = if let Some(hash) = store.cached_hash(path, &version)? {
        hash
    } else {
        let mut file = open_read(path, true)?;
        let mut h = Sha256::new();
        let mut bytes = 0u64;
        let mut b = [0; 65536];
        loop {
            if done.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let n = file.read(&mut b)?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            if bytes > 128 * 1024 * 1024 * 1024 {
                return Err(Error::Limit("Automation input 128 GiB".into()));
            }
            h.update(&b[..n]);
        }
        if FileVersion::read(path)?.as_ref() != Some(&version) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "file changed during hash",
            )
            .into());
        }
        let hash = format!("{:x}", h.finalize());
        store.cache_hash(path, &version, &hash)?;
        hash
    };
    let request = profile.request_for_info(path, &info)?;
    let key = format!("{}:{hash}", rule.id);
    if let Some(id) = queue.enqueue_once(&key, &request)? {
        store.log(rule.id, path, "queued", Some(id))?;
    } else {
        let (id, source) = queue.duplicate_source(&key)?.unwrap_or((0, None));
        // Rescans (startup, rule edits, watcher overflow) revisit files that
        // were already queued. Only a different file with the same content is
        // worth an activity entry; the same unchanged file is silently done.
        if source.as_deref() != Some(crate::file_version::path_key(path)?.as_str()) {
            store.log(
                rule.id,
                path,
                &format!("skip: duplicate of #{id}"),
                Some(id),
            )?;
        }
    }
    Ok(())
}
fn open_read(path: &Path, shared: bool) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(if shared { 1 } else { 0 });
    }
    options.open(path)
}
fn ignored(path: &Path, p: &Profile) -> Option<&'static str> {
    if path.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s.starts_with(crate::TEMP_PREFIX) || s == crate::DEFAULT_OUTPUT_DIR
    }) {
        return Some("temporary/default output path");
    }
    if p.output_dir.as_ref().is_some_and(|o| {
        path.starts_with(o)
            || fs::canonicalize(path)
                .ok()
                .zip(fs::canonicalize(o).ok())
                .is_some_and(|(p, o)| p.starts_with(o))
    }) {
        return Some("profile output folder");
    }
    None
}
fn add(
    path: &Path,
    rules: &[Rule],
    store: &AutomationStore,
    queue: &Queue,
    pending: &mut BTreeMap<PathBuf, Pending>,
    reset: bool,
) {
    if crate::file_version::is_database_file(path, &store.db_path) || queue.owns_path(path) {
        return;
    }
    if pending.len() >= FILE_LIMIT && !pending.contains_key(path) {
        for r in rules
            .iter()
            .filter(|r| r.enabled && path.starts_with(&r.folder))
        {
            let _ = store.status(
                r.id,
                "limited",
                "100000 pending-file limit; some files not inspected",
            );
            let _ = store.log(r.id, path, "skip: 100000 pending-file limit", None);
        }
        return;
    }
    if path.is_file()
        && let Ok(Some(version)) = FileVersion::read(path)
    {
        let now = Instant::now();
        let item = pending.entry(path.into()).or_insert(Pending {
            version,
            stable_since: now,
            next: now,
            failures: 0,
        });
        if reset {
            item.failures = 0;
            item.next = now;
        }
    }
}
fn collect(
    rule: &Rule,
    profiles: &ProfileStore,
    store: &AutomationStore,
    queue: &Queue,
    pending: &mut BTreeMap<PathBuf, Pending>,
    reset: bool,
) {
    let profile = match profiles.get(&rule.profile) {
        Ok(p) => p,
        Err(e) => {
            let _ = store.log(rule.id, &rule.folder, &e.to_string(), None);
            return;
        }
    };
    let mut count = 0;
    for entry in walkdir::WalkDir::new(&rule.folder)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() > 0
                && e.file_type().is_dir()
                && let Some(reason) = ignored(e.path(), &profile)
            {
                let _ = store.log(rule.id, e.path(), &format!("skip: {reason}"), None);
                return false;
            }
            true
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                let _ = store.log(
                    rule.id,
                    e.path().unwrap_or(&rule.folder),
                    &format!("skip: scan error: {e}"),
                    None,
                );
                continue;
            }
        };
        if entry.file_type().is_file() {
            count += 1;
            if count > FILE_LIMIT {
                let _ = store.status(
                    rule.id,
                    "limited",
                    "100000 scan limit; more files not inspected",
                );
                let _ = store.log(
                    rule.id,
                    &rule.folder,
                    "skip: scan truncated at 100000 files",
                    None,
                );
                break;
            }
            add(
                entry.path(),
                std::slice::from_ref(rule),
                store,
                queue,
                pending,
                reset,
            );
        }
    }
}
