use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The requests or sockets under way, by the id the page gave them. Each holds the sending half of
/// a channel to its task: dropping it ends the task.
pub struct Jobs<H>(Arc<Mutex<Table<H>>>);

struct Table<H> {
    /// Tells two jobs of the same id apart: a reloaded page counts from the start again.
    started: u64,
    handles: HashMap<u32, (u64, H)>,
    /// Ended before they started: the page's calls may arrive in another order than it made them.
    ended_early: HashSet<u32>,
}

/// Held by a job's task: takes the job out of the table once the task is over.
pub struct Running<H> {
    table: Arc<Mutex<Table<H>>>,
    id: u32,
    serial: u64,
}

impl<H> Default for Jobs<H> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Table {
            started: 0,
            handles: HashMap::new(),
            ended_early: HashSet::new(),
        })))
    }
}

impl<H> Jobs<H> {
    /// `None` when the page has ended this job already.
    #[must_use]
    pub fn start(&self, id: u32, handle: H) -> Option<Running<H>> {
        let mut table = lock(&self.0);
        if table.ended_early.remove(&id) {
            return None;
        }
        table.started += 1;
        let serial = table.started;
        table.handles.insert(id, (serial, handle));
        Some(Running {
            table: self.0.clone(),
            id,
            serial,
        })
    }

    pub fn with(&self, id: u32, act: impl FnOnce(&H)) {
        if let Some((_, handle)) = lock(&self.0).handles.get(&id) {
            act(handle);
        }
    }

    pub fn end(&self, id: u32) {
        let mut table = lock(&self.0);
        if table.handles.remove(&id).is_none() {
            table.ended_early.insert(id);
        }
    }

    pub fn end_all(&self) {
        let mut table = lock(&self.0);
        table.handles.clear();
        table.ended_early.clear();
    }
}

impl<H> Drop for Running<H> {
    fn drop(&mut self) {
        let mut table = lock(&self.table);
        if matches!(table.handles.get(&self.id), Some((serial, _)) if *serial == self.serial) {
            table.handles.remove(&self.id);
        }
    }
}

fn lock<H>(table: &Mutex<Table<H>>) -> MutexGuard<'_, Table<H>> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handle_of(jobs: &Jobs<&'static str>, id: u32) -> Option<&'static str> {
        let mut found = None;
        jobs.with(id, |handle| found = Some(*handle));
        found
    }

    #[test]
    fn a_job_leaves_the_table_when_its_task_is_over() {
        let jobs = Jobs::default();
        let running = jobs.start(1, "socket");
        assert_eq!(handle_of(&jobs, 1), Some("socket"));
        drop(running);
        assert_eq!(handle_of(&jobs, 1), None);
    }

    #[test]
    fn a_job_ended_before_it_starts_does_not_start() {
        let jobs = Jobs::default();
        jobs.end(1);
        assert!(jobs.start(1, "socket").is_none());
        assert_eq!(handle_of(&jobs, 1), None);
        // Of an old page, whose ids a new one uses again.
        jobs.end(2);
        jobs.end_all();
        assert!(jobs.start(2, "new page").is_some());
    }

    #[test]
    fn a_job_that_ends_late_leaves_the_one_that_took_its_id() {
        let jobs = Jobs::default();
        let before_reload = jobs.start(1, "old page");
        jobs.end_all();
        let _after_reload = jobs.start(1, "new page");
        drop(before_reload);
        assert_eq!(handle_of(&jobs, 1), Some("new page"));
    }
}
