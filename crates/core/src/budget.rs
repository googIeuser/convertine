pub(crate) static CPU_PERCENT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(100);
use crate::{Error, Result};
use std::{
    cell::Cell,
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
thread_local! {static CODEC_THREADS:Cell<usize>=const{Cell::new(1)};}
pub fn current_codec_threads() -> usize {
    CODEC_THREADS.with(Cell::get)
}
pub fn logical_cores() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}
pub fn system_thread_budget() -> &'static ThreadBudget {
    static B: OnceLock<ThreadBudget> = OnceLock::new();
    B.get_or_init(|| ThreadBudget {
        inner: Arc::new(Inner {
            cores: logical_cores(),
            available: Mutex::new(logical_cores()),
            wake: Condvar::new(),
        }),
    })
}
struct Inner {
    cores: usize,
    available: Mutex<usize>,
    wake: Condvar,
}
#[derive(Clone)]
pub struct ThreadBudget {
    inner: Arc<Inner>,
}
pub struct ThreadLease {
    inner: Arc<Inner>,
    threads: usize,
    previous: usize,
    _same_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl ThreadBudget {
    pub fn new(cores: usize) -> Result<Self> {
        if cores == 0 {
            return Err(Error::Usage("CPU budget must be at least 1".into()));
        }
        Ok(Self {
            inner: Arc::new(Inner {
                cores,
                available: Mutex::new(cores),
                wake: Condvar::new(),
            }),
        })
    }
    pub fn cores(&self) -> usize {
        self.inner.cores
    }
    pub fn threads_per_job(&self, workers: usize) -> Result<usize> {
        if workers == 0 {
            return Err(Error::Usage("Worker count must be at least 1".into()));
        }
        Ok(
            ((self.inner.cores * CPU_PERCENT.load(Ordering::Acquire) / 100).max(1) / workers)
                .max(1),
        )
    }
    pub fn acquire(&self, workers: usize, cancel: &AtomicBool) -> Result<ThreadLease> {
        let threads = self.threads_per_job(workers)?;
        let mut free = self
            .inner
            .available
            .lock()
            .map_err(|_| Error::Io(std::io::Error::other("CPU budget lock")))?;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            if *free >= threads {
                *free -= threads;
                break;
            }
            free = self
                .inner
                .wake
                .wait_timeout(free, Duration::from_millis(50))
                .map_err(|_| Error::Io(std::io::Error::other("CPU budget lock")))?
                .0;
        }
        let previous = CODEC_THREADS.with(|c| c.replace(threads));
        Ok(ThreadLease {
            inner: self.inner.clone(),
            threads,
            previous,
            _same_thread: std::marker::PhantomData,
        })
    }
}
impl ThreadLease {
    pub fn threads(&self) -> usize {
        self.threads
    }
}
impl Drop for ThreadLease {
    fn drop(&mut self) {
        CODEC_THREADS.with(|c| c.set(self.previous));
        if let Ok(mut free) = self.inner.available.lock() {
            *free += self.threads;
            self.inner.wake.notify_all();
        }
    }
}

pub fn budget_cpu_percent() -> usize {
    CPU_PERCENT.load(Ordering::Acquire)
}
