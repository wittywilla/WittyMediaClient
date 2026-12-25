//! Things that take time, done away from the window's thread.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use witty_shell::Waker;

type Job<T> = Box<dyn FnOnce() -> T + Send>;

/// Enough to fetch a screen of pictures at once, and few enough for a small TV box.
const THREADS: usize = 3;

/// What waits to be done: jobs in the order asked, and then pictures, the newest first.
struct Waiting<T> {
    jobs: VecDeque<Job<T>>,
    pictures: Vec<Job<T>>,
    closed: bool,
}

type Queue<T> = Arc<(Mutex<Waiting<T>>, Condvar)>;

fn locked<T>(queue: &Queue<T>) -> MutexGuard<'_, Waiting<T>> {
    queue.0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The next job, once there is one. Nothing when no more will come and none waits.
fn next<T>(queue: &Queue<T>) -> Option<Job<T>> {
    let mut waiting = locked(queue);
    loop {
        if let Some(job) = waiting.jobs.pop_front().or_else(|| waiting.pictures.pop()) {
            return Some(job);
        }
        if waiting.closed {
            return None;
        }
        waiting = queue.1.wait(waiting).unwrap_or_else(PoisonError::into_inner);
    }
}

pub struct Work<T> {
    queue: Queue<T>,
    done: Receiver<T>,
    results: Sender<T>,
}

impl<T: Send + 'static> Work<T> {
    pub fn new(waker: &Waker) -> Self {
        Self::with(waker, THREADS)
    }

    /// With this many threads: one does the jobs in order.
    pub fn with(waker: &Waker, threads: usize) -> Self {
        let waiting = Waiting { jobs: VecDeque::new(), pictures: Vec::new(), closed: false };
        let queue: Queue<T> = Arc::new((Mutex::new(waiting), Condvar::new()));
        let (results, done) = channel();
        for _ in 0..threads {
            let (queue, results, waker) = (queue.clone(), results.clone(), waker.clone());
            std::thread::spawn(move || {
                while let Some(job) = next(&queue) {
                    if results.send(job()).is_err() {
                        return;
                    }
                    waker.wake();
                }
            });
        }
        Self { queue, done, results }
    }

    /// For a thread of its own that has more than one thing to say. It wakes the window itself.
    pub fn sender(&self) -> Sender<T> {
        self.results.clone()
    }

    pub fn start(&self, job: impl FnOnce() -> T + Send + 'static) {
        locked(&self.queue).jobs.push_back(Box::new(job));
        self.queue.1.notify_one();
    }

    /// A picture: it waits for every other job, and the last asked for is the first fetched, since that is what is on
    /// the screen when a row is run along.
    pub fn picture(&self, job: impl FnOnce() -> T + Send + 'static) {
        locked(&self.queue).pictures.push(Box::new(job));
        self.queue.1.notify_one();
    }

    pub fn finished(&self) -> Option<T> {
        self.done.try_recv().ok()
    }
}

/// The threads end once what was asked has been done.
impl<T> Drop for Work<T> {
    fn drop(&mut self) {
        locked(&self.queue).closed = true;
        self.queue.1.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_go_first_and_in_order_then_pictures_newest_first() {
        let waiting = Waiting { jobs: VecDeque::new(), pictures: Vec::new(), closed: true };
        let queue: Queue<u8> = Arc::new((Mutex::new(waiting), Condvar::new()));
        for number in [1, 2] {
            locked(&queue).pictures.push(Box::new(move || number));
        }
        for number in [3, 4] {
            locked(&queue).jobs.push_back(Box::new(move || number));
        }
        let done: Vec<u8> = std::iter::from_fn(|| next(&queue).map(|job| job())).collect();
        assert_eq!(done, [3, 4, 2, 1]);
    }
}
