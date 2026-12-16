//! Things that take time, done away from the window's thread.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use witty_shell::Waker;

type Job<T> = Box<dyn FnOnce() -> T + Send>;

/// Enough to fetch a screen of pictures at once, and few enough for a small TV box.
const THREADS: usize = 3;

pub struct Work<T> {
    jobs: Sender<Job<T>>,
    done: Receiver<T>,
}

impl<T: Send + 'static> Work<T> {
    pub fn new(waker: &Waker) -> Self {
        let (jobs, queue) = channel::<Job<T>>();
        let (results, done) = channel();
        let queue = Arc::new(Mutex::new(queue));
        for _ in 0..THREADS {
            let (queue, results, waker) = (queue.clone(), results.clone(), waker.clone());
            std::thread::spawn(move || {
                loop {
                    let job = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv();
                    let Ok(job) = job else { return };
                    if results.send(job()).is_err() {
                        return;
                    }
                    waker.wake();
                }
            });
        }
        Self { jobs, done }
    }

    pub fn start(&self, job: impl FnOnce() -> T + Send + 'static) {
        // The threads only stop when this is dropped.
        let _ = self.jobs.send(Box::new(job));
    }

    pub fn finished(&self) -> Option<T> {
        self.done.try_recv().ok()
    }
}
