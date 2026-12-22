use std::collections::{HashMap, HashSet, VecDeque};
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Deserialize;

/// How many of the jobs ended before they started are remembered: the calls that overtook the
/// start are at most a moment ahead of it.
const MAX_ENDED_EARLY: usize = 32;

/// Names a request or a socket: the page that asked for it, and its number there (src/job-id.ts).
#[derive(Clone, Deserialize)]
pub struct JobId {
    page: String,
    serial: u32,
}

/// The requests and sockets under way. Each holds the sending half of a channel to its task:
/// dropping it ends the task.
///
/// They are those of one page. The calls of a page may arrive in any order, and those of a page
/// just reloaded after the first ones of the next. So the first call of a new page, whichever it
/// is, ends every job of the page before, whose later calls then do nothing.
pub struct Jobs<H>(Arc<Mutex<Table<H>>>);

struct Table<H> {
    page: String,
    /// The pages before it: one name for each reload.
    left: HashSet<String>,
    handles: HashMap<u32, H>,
    /// Ended before they started, the latest last. Also those that ended by themselves just before
    /// the page ended them.
    ended_early: VecDeque<u32>,
}

/// Held by a job's task: takes the job out of the table once the task is over.
pub struct Running<H> {
    table: Arc<Mutex<Table<H>>>,
    id: JobId,
}

impl<H> Default for Jobs<H> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Table {
            page: String::new(),
            left: HashSet::new(),
            handles: HashMap::new(),
            ended_early: VecDeque::new(),
        })))
    }
}

impl<H> Table<H> {
    /// Whether a call of this page counts; a new page takes the place of the one before.
    fn admits(&mut self, page: &str) -> bool {
        if self.page == page {
            return true;
        }
        if self.left.contains(page) {
            return false;
        }
        self.left
            .insert(mem::replace(&mut self.page, page.to_owned()));
        self.handles.clear();
        self.ended_early.clear();
        true
    }
}

impl<H> Jobs<H> {
    /// A page has loaded: the jobs of the one before end now, even if this one never starts any.
    pub fn open_page(&self, page: &str) {
        lock(&self.0).admits(page);
    }

    /// `None` when the page has ended this job already, or was itself left.
    #[must_use]
    pub fn start(&self, id: JobId, handle: H) -> Option<Running<H>> {
        let mut table = lock(&self.0);
        if !table.admits(&id.page) || table.ended_early.contains(&id.serial) {
            return None;
        }
        table.handles.insert(id.serial, handle);
        Some(Running {
            table: self.0.clone(),
            id,
        })
    }

    pub fn with(&self, id: &JobId, act: impl FnOnce(&H)) {
        let mut table = lock(&self.0);
        if !table.admits(&id.page) {
            return;
        }
        if let Some(handle) = table.handles.get(&id.serial) {
            act(handle);
        }
    }

    pub fn end(&self, id: &JobId) {
        let mut table = lock(&self.0);
        if !table.admits(&id.page) || table.handles.remove(&id.serial).is_some() {
            return;
        }
        table.ended_early.push_back(id.serial);
        if table.ended_early.len() > MAX_ENDED_EARLY {
            table.ended_early.pop_front();
        }
    }
}

impl<H> Drop for Running<H> {
    fn drop(&mut self) {
        let mut table = lock(&self.table);
        // Another page numbers its jobs alike.
        if table.page == self.id.page {
            table.handles.remove(&self.id.serial);
        }
    }
}

fn lock<H>(table: &Mutex<Table<H>>) -> MutexGuard<'_, Table<H>> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(page: &str, serial: u32) -> JobId {
        JobId {
            page: page.into(),
            serial,
        }
    }

    fn is_running(jobs: &Jobs<()>, id: &JobId) -> bool {
        let mut found = false;
        jobs.with(id, |()| found = true);
        found
    }

    #[test]
    fn a_job_leaves_the_table_when_its_task_is_over() {
        let jobs = Jobs::default();
        let running = jobs.start(id("a", 1), ());
        assert!(is_running(&jobs, &id("a", 1)));
        drop(running);
        assert!(!is_running(&jobs, &id("a", 1)));
    }

    #[test]
    fn a_job_ended_before_it_starts_does_not_start() {
        let jobs = Jobs::default();
        jobs.end(&id("a", 1));
        assert!(jobs.start(id("a", 1), ()).is_none());
    }

    #[test]
    fn only_the_latest_early_ends_are_remembered() {
        let jobs: Jobs<()> = Jobs::default();
        for serial in 0..=MAX_ENDED_EARLY {
            jobs.end(&id("a", serial.try_into().unwrap()));
        }
        assert_eq!(lock(&jobs.0).ended_early.len(), MAX_ENDED_EARLY);
    }

    /// Whatever the old page still sends, before or after the first call of the new one.
    #[test]
    fn nothing_of_a_page_outlives_the_next_one() {
        let jobs = Jobs::default();
        let running = jobs.start(id("a", 1), ()).unwrap();
        let _late_but_before = jobs.start(id("a", 2), ()).unwrap();

        jobs.open_page("b");
        assert!(lock(&jobs.0).handles.is_empty());

        let _new = jobs.start(id("b", 1), ()).unwrap();
        assert!(jobs.start(id("a", 3), ()).is_none());
        jobs.end(&id("a", 1));
        jobs.end(&id("a", 2));
        drop(running);
        assert!(is_running(&jobs, &id("b", 1)));
        assert!(!is_running(&jobs, &id("a", 1)));
        assert!(jobs.start(id("b", 2), ()).is_some());
    }

    #[test]
    fn any_call_of_a_new_page_takes_the_place_of_the_one_before() {
        let calls: [fn(&Jobs<()>); 3] = [
            |jobs| drop(jobs.start(id("b", 1), ())),
            |jobs| jobs.end(&id("b", 1)),
            |jobs| jobs.with(&id("b", 1), |()| {}),
        ];
        for call in calls {
            let jobs = Jobs::default();
            let _old = jobs.start(id("a", 1), ()).unwrap();
            call(&jobs);
            assert!(lock(&jobs.0).handles.is_empty());
        }
    }
}
