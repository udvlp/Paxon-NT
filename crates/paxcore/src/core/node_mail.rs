//! The messages of the node's mailbox ([`node::Action::Mail`]): what is to be read and written is
//! done by the store of the program ([`crate::Extensions::mail_store`]) in a thread of its own,
//! as a disk may be slow. Without one they are kept in memory.

use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use node::mailbox::{Done, Memory, Store, Task};

use super::{Core, Input};

/// Does the tasks one after the other; dropped, it waits until all are done.
pub(super) enum MailKeeper {
    Here(Memory),
    Thread { tasks: Option<Sender<Task>>, thread: Option<JoinHandle<()>> },
}

impl MailKeeper {
    /// `generation`: of the node's port, for [`Input::NodeMail`].
    pub(super) fn new(store: Option<Box<dyn Store>>, generation: u64, tx: Sender<Input>) -> Self {
        let Some(mut store) = store else { return MailKeeper::Here(Memory::default()) };
        let (tasks, rx) = channel::<Task>();
        let run = move || {
            for task in rx {
                if let Some(done) = store.perform(task) {
                    // (without the core nobody waits for it)
                    let _ = tx.send(Input::NodeMail { generation, done });
                }
            }
        };
        let thread = std::thread::Builder::new().name("paxon-mail".into()).spawn(run).ok();
        MailKeeper::Thread { tasks: Some(tasks), thread }
    }

    /// The answer, if it is there at once.
    fn perform(&mut self, task: Task) -> Option<Done> {
        match self {
            MailKeeper::Here(m) => m.perform(task),
            MailKeeper::Thread { tasks, .. } => match tasks.as_ref()?.send(task) {
                Ok(()) => None,
                // (the thread has not started, or a program error has ended it)
                Err(e) => e.0.failed(),
            },
        }
    }
}

impl Drop for MailKeeper {
    fn drop(&mut self) {
        if let MailKeeper::Thread { tasks, thread } = self {
            tasks.take();
            if let Some(t) = thread.take() {
                let _ = t.join();
            }
        }
    }
}

impl Core {
    pub(super) fn node_mail(&mut self, task: Task) {
        let now = self.clock();
        let Some(h) = &mut self.node else { return };
        if let Some(done) = h.mail.perform(task) {
            h.input(now, node::Input::Mail(done));
        }
    }

    pub(super) fn node_mail_done(&mut self, generation: u64, done: Done) {
        let now = self.clock();
        let Some(h) = &mut self.node else { return };
        let no = h.port();
        // (else it is for a node before this one)
        if self.ports.iter().any(|p| p.no == no && p.generation == generation) {
            h.input(now, node::Input::Mail(done));
        }
    }
}
