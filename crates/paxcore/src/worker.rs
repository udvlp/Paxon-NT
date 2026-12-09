//! What may wait for a device runs here instead of in the core thread: opening a port (a
//! serial port, a TNC that has to answer) and closing one (a TNC that is deinitialised, a
//! device thread that hangs).
//!
//! One thread does the jobs one after the other, in the order the core gave them. A device
//! that is closed and opened again (changed settings) thus has let go of its serial port or
//! socket before the new one asks for it, as when the core did both itself.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// The thread for the jobs; it starts with the first one.
///
/// Without a thread ([`Worker::manual`]) the jobs wait until the driver of the core runs them
/// ([`Worker::run_next`]): tests decide that way when an open or a close is through.
#[derive(Default)]
pub(crate) struct Worker {
    tx: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    manual: Option<VecDeque<Job>>,
}

impl Worker {
    /// A worker without a thread.
    pub(crate) fn manual() -> Worker {
        Worker { manual: Some(VecDeque::new()), ..Worker::default() }
    }

    /// Queues a job. Without a thread (none could be started) it runs at once.
    pub(crate) fn run(&mut self, job: Job) {
        if let Some(q) = &mut self.manual {
            q.push_back(job);
            return;
        }
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel::<Job>();
            let spawned = thread::Builder::new().name("paxcore-ports".into()).spawn(move || {
                for job in rx {
                    // a program error in a device (reported by the panic hook) must not keep
                    // the other ports from being opened and closed
                    let _ = catch_unwind(AssertUnwindSafe(job));
                }
            });
            match spawned {
                Ok(t) => {
                    self.tx = Some(tx);
                    self.thread = Some(t);
                }
                Err(_) => return job(),
            }
        }
        if let Some(tx) = &self.tx
            && let Err(e) = tx.send(job)
        {
            (e.0)();
        }
    }

    /// The jobs of a worker without a thread that have not run yet.
    pub(crate) fn waiting(&self) -> usize {
        self.manual.as_ref().map_or(0, VecDeque::len)
    }

    /// Runs the oldest job of a worker without a thread; false if none waits.
    pub(crate) fn run_next(&mut self) -> bool {
        let Some(job) = self.manual.as_mut().and_then(VecDeque::pop_front) else {
            return false;
        };
        let _ = catch_unwind(AssertUnwindSafe(job));
        true
    }

    /// Waits until all jobs are done and ends the thread.
    pub(crate) fn finish(&mut self) {
        while self.run_next() {}
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_run_in_order_and_survive_a_panic() {
        let (tx, rx) = mpsc::channel();
        let mut w = Worker::default();
        for n in 0..5 {
            let tx = tx.clone();
            w.run(Box::new(move || {
                if n == 2 {
                    // unwinds without a message from the panic hook
                    std::panic::resume_unwind(Box::new(()));
                }
                tx.send(n).unwrap();
            }));
        }
        w.finish();
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [0, 1, 3, 4]);
        // after the end it starts anew
        w.run(Box::new(move || tx.send(9).unwrap()));
        w.finish();
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [9]);
    }

    #[test]
    fn manual_jobs_wait_for_the_driver() {
        let (tx, rx) = mpsc::channel();
        let mut w = Worker::manual();
        for n in 0..3 {
            let tx = tx.clone();
            w.run(Box::new(move || tx.send(n).unwrap()));
        }
        assert_eq!((w.waiting(), rx.try_iter().count()), (3, 0));
        assert!(w.run_next());
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [0]);
        w.finish();
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [1, 2]);
        assert!(!w.run_next());
    }
}
