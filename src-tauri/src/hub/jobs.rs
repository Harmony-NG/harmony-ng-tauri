use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The requests or sockets under way, by the id the page gave them. Each holds the sending half of
/// a channel to its task: dropping it ends the task.
pub struct Jobs<H>(Mutex<HashMap<u32, H>>);

impl<H> Default for Jobs<H> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<H> Jobs<H> {
    pub fn start(&self, id: u32, handle: H) {
        self.lock().insert(id, handle);
    }

    pub fn with(&self, id: u32, act: impl FnOnce(&H)) {
        if let Some(handle) = self.lock().get(&id) {
            act(handle);
        }
    }

    pub fn end(&self, id: u32) {
        self.lock().remove(&id);
    }

    pub fn end_all(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u32, H>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
