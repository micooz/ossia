//! Share HTTP requests across assets. A file gets one turn at a time,
//! regardless of how many ranges it has queued.
use std::{
    collections::VecDeque,
    sync::{LazyLock, Mutex},
};
use tokio::sync::Notify;

const LIMIT: usize = 12;
/// Process-wide request budget shared by asset and checksum downloads.
pub(crate) static DOWNLOADS: LazyLock<Scheduler> = LazyLock::new(Scheduler::default);

#[derive(Default)]
pub(crate) struct Scheduler {
    state: Mutex<State>,
    changed: Notify,
}

#[derive(Default)]
struct State {
    next_id: usize,
    active: usize,
    files: VecDeque<FileQueue>,
}

struct FileQueue {
    id: usize,
    active: usize,
    waiting: usize,
}

impl State {
    fn file(&mut self, id: usize) -> &mut FileQueue {
        self.files.iter_mut().find(|f| f.id == id).unwrap()
    }

    // Ties go to the least recently served file.
    fn next(&self) -> Option<&FileQueue> {
        self.files
            .iter()
            .filter(|f| f.waiting > 0)
            .min_by_key(|f| f.active)
    }

    fn claim(&mut self, id: usize) -> bool {
        if self.active == LIMIT || self.next().is_none_or(|f| f.id != id) {
            return false;
        }
        let index = self.files.iter().position(|f| f.id == id).unwrap();
        let mut file = self.files.remove(index).unwrap();
        file.waiting -= 1;
        file.active += 1;
        self.files.push_back(file);
        self.active += 1;
        true
    }
}

pub(crate) struct Task<'a> {
    scheduler: &'a Scheduler,
    id: usize,
}

impl Scheduler {
    /// Register one file, including all its ranges and retries.
    pub(crate) fn task(&self) -> Task<'_> {
        let mut state = self.state.lock().unwrap();
        let id = state.next_id;
        state.next_id += 1;
        state.files.push_back(FileQueue {
            id,
            active: 0,
            waiting: 0,
        });
        Task {
            scheduler: self,
            id,
        }
    }
}

impl Drop for Task<'_> {
    fn drop(&mut self) {
        self.scheduler
            .state
            .lock()
            .unwrap()
            .files
            .retain(|file| file.id != self.id);
    }
}

/// The same guard covers queueing and receiving the response body. Dropping
/// a cancelled future removes its waiter or returns its active slot.
pub(crate) struct Slot<'a> {
    task: &'a Task<'a>,
    active: bool,
}

impl Task<'_> {
    /// Reserve capacity before sending a request and hold it through EOF.
    pub(crate) async fn acquire(&self) -> Slot<'_> {
        let pool = self.scheduler;
        pool.state.lock().unwrap().file(self.id).waiting += 1;
        let mut slot = Slot {
            task: self,
            active: false,
        };
        loop {
            // Subscribe before checking the queue to avoid a lost release.
            let changed = pool.changed.notified();
            if pool.state.lock().unwrap().claim(self.id) {
                slot.active = true;
                pool.changed.notify_waiters();
                return slot;
            }
            changed.await;
        }
    }
}

impl Slot<'_> {
    /// A new file should not wait for an entire large range to finish.
    /// A difference of one is already balanced and must not cause churn.
    pub(super) fn should_yield(&self) -> bool {
        let mut state = self.task.scheduler.state.lock().unwrap();
        let active = state.file(self.task.id).active;
        state.active == LIMIT && state.next().is_some_and(|f| active > f.active + 1)
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let pool = self.task.scheduler;
        let mut state = pool.state.lock().unwrap();
        if self.active {
            state.active -= 1;
            state.file(self.task.id).active -= 1;
        } else {
            state.file(self.task.id).waiting -= 1;
        }
        drop(state);
        pool.changed.notify_waiters();
    }
}

#[cfg(test)]
#[path = "../../tests/transfer/scheduler.rs"]
mod tests;
