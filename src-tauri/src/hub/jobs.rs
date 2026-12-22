use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many of the jobs ended before they started are remembered: the calls that overtook the
/// start are at most a moment ahead of it.
const MAX_ENDED_EARLY: usize = 32;

/// The requests or sockets under way, by the id the page gave them, which no other page gives
/// (src/job-id.ts). Each holds the sending half of a channel to its task: dropping it ends the task.
pub struct Jobs<H>(Arc<Mutex<Table<H>>>);

struct Table<H> {
    handles: HashMap<String, H>,
    /// Ended before they started, the latest last: the page's calls may arrive in another order
    /// than it made them. Also those that ended by themselves just before the page ended them.
    ended_early: VecDeque<String>,
}

/// Held by a job's task: takes the job out of the table once the task is over.
pub struct Running<H> {
    table: Arc<Mutex<Table<H>>>,
    id: String,
}

impl<H> Default for Jobs<H> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Table {
            handles: HashMap::new(),
            ended_early: VecDeque::new(),
        })))
    }
}

impl<H> Jobs<H> {
    /// `None` when the page has ended this job already.
    #[must_use]
    pub fn start(&self, id: String, handle: H) -> Option<Running<H>> {
        let mut table = lock(&self.0);
        if table.ended_early.contains(&id) {
            return None;
        }
        table.handles.insert(id.clone(), handle);
        Some(Running {
            table: self.0.clone(),
            id,
        })
    }

    pub fn with(&self, id: &str, act: impl FnOnce(&H)) {
        if let Some(handle) = lock(&self.0).handles.get(id) {
            act(handle);
        }
    }

    pub fn end(&self, id: &str) {
        let mut table = lock(&self.0);
        if table.handles.remove(id).is_some() {
            return;
        }
        table.ended_early.push_back(id.to_owned());
        if table.ended_early.len() > MAX_ENDED_EARLY {
            table.ended_early.pop_front();
        }
    }

    pub fn end_all(&self) {
        lock(&self.0).handles.clear();
    }
}

impl<H> Drop for Running<H> {
    fn drop(&mut self) {
        lock(&self.table).handles.remove(&self.id);
    }
}

fn lock<H>(table: &Mutex<Table<H>>) -> MutexGuard<'_, Table<H>> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_running(jobs: &Jobs<()>, id: &str) -> bool {
        let mut found = false;
        jobs.with(id, |()| found = true);
        found
    }

    #[test]
    fn a_job_leaves_the_table_when_its_task_is_over() {
        let jobs = Jobs::default();
        let running = jobs.start("a-1".into(), ());
        assert!(is_running(&jobs, "a-1"));
        drop(running);
        assert!(!is_running(&jobs, "a-1"));
    }

    #[test]
    fn a_job_ended_before_it_starts_does_not_start() {
        let jobs = Jobs::default();
        jobs.end("a-1");
        assert!(jobs.start("a-1".into(), ()).is_none());
        assert!(!is_running(&jobs, "a-1"));
    }

    #[test]
    fn the_last_calls_of_a_page_leave_the_next_one_alone() {
        let jobs = Jobs::default();
        let _before_reload = jobs.start("a-1".into(), ());
        jobs.end_all();
        jobs.end("a-1");
        assert!(jobs.start("b-1".into(), ()).is_some());
    }

    #[test]
    fn only_the_latest_early_ends_are_remembered() {
        let jobs: Jobs<()> = Jobs::default();
        for job in 0..=MAX_ENDED_EARLY {
            jobs.end(&format!("a-{job}"));
        }
        assert_eq!(lock(&jobs.0).ended_early.len(), MAX_ENDED_EARLY);
        assert!(jobs.start(format!("a-{MAX_ENDED_EARLY}"), ()).is_none());
    }
}
