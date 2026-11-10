use crate::{Error, Result};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
#[derive(Default, Clone)]
pub struct OperationRegistry(Arc<Mutex<BTreeMap<String, Arc<AtomicBool>>>>);
pub struct Operation {
    registry: OperationRegistry,
    id: String,
    flag: Arc<AtomicBool>,
}
impl OperationRegistry {
    pub fn begin(&self, id: &str) -> Result<Operation> {
        if id.len() > 128 {
            return Err(Error::Usage("Operation id".into()));
        }
        let flag = Arc::new(AtomicBool::new(false));
        if let Some(old) = self
            .0
            .lock()
            .map_err(|_| Error::Usage("Operation lock".into()))?
            .insert(id.into(), flag.clone())
        {
            old.store(true, Ordering::Release);
        }
        Ok(Operation {
            registry: self.clone(),
            id: id.into(),
            flag,
        })
    }
    pub fn cancel(&self, id: &str) -> Result<bool> {
        let map = self
            .0
            .lock()
            .map_err(|_| Error::Usage("Operation lock".into()))?;
        if let Some(flag) = map.get(id) {
            flag.store(true, Ordering::Release);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
impl Operation {
    pub fn flag(&self) -> &AtomicBool {
        &self.flag
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        if let Ok(mut map) = self.registry.0.lock()
            && map
                .get(&self.id)
                .is_some_and(|f| Arc::ptr_eq(f, &self.flag))
        {
            map.remove(&self.id);
        }
    }
}

pub(crate) fn lock_cancellable<'a, T>(
    lock: &'a Mutex<T>,
    cancel: &AtomicBool,
) -> Result<std::sync::MutexGuard<'a, T>> {
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        match lock.try_lock() {
            Ok(guard) => return Ok(guard),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err(Error::Usage("Operation lock poisoned".into()));
            }
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
        }
    }
}
