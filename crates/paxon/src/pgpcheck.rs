//! Signed messages and public keys in the received text of a connection are checked
//! with gpg (or the keys added to Paxon's key ring of the keys of other stations, TR-7) and the
//! result is shown on the channel. gpg
//! runs in one thread for all connections ([`Worker`]); the core asks for the result in its
//! rounds. A remote station decides how many blocks arrive, so only a few may wait for the
//! worker: a block beyond them is not checked, and the channel says so.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};

use paxcore::{LineWatcher, ProtocolIo};
use services::pgp::{Collected, PgpCollector};
use services::sounds::SoundEvent;

use crate::ext::Shared;

/// The check of a collected block (collect keys, detailed output, the key ring folder of the
/// keys of other stations): the text to show and the sound to play; None without gpg (then
/// nothing is collected).
pub type Check = fn(&Collected, bool, bool, &Path) -> Option<(String, Option<SoundEvent>)>;

/// The check with the installed gpg.
pub fn gpg_check(
    c: &Collected,
    collect_keys: bool,
    details: bool,
    stations: &Path,
) -> Option<(String, Option<SoundEvent>)> {
    let gpg = services::pgp::Gpg::new().ok()?.with_stations_home(stations);
    Some(services::pgp::handle_collected(&gpg, c, collect_keys, details))
}

/// What a check gives: the text to show and the sound to play.
type Outcome = Option<(String, Option<SoundEvent>)>;

/// The blocks that may wait for the worker, of all connections together; one more is being
/// checked.
pub const MAX_PENDING: usize = 4;

/// A block to check and where its result goes.
struct Job {
    collected: Collected,
    collect_keys: bool,
    details: bool,
    stations: PathBuf,
    check: Check,
    reply: Sender<Outcome>,
}

/// The one thread that checks the blocks of all connections, one after the other, so that
/// at most one gpg runs for them however many blocks arrive.
pub struct Worker {
    queue: SyncSender<Job>,
}

impl Worker {
    /// Starts the thread; it ends when the worker is dropped.
    pub fn start() -> Worker {
        let (queue, jobs) = sync_channel::<Job>(MAX_PENDING);
        // (a thread that cannot be started closes the queue: every block is skipped)
        let _ = std::thread::Builder::new().name("pgp check".into()).spawn(move || {
            for job in jobs {
                // a check that panics answers nothing; the next block is checked all the same
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    (job.check)(&job.collected, job.collect_keys, job.details, &job.stations)
                }));
                let _ = job.reply.send(result.unwrap_or(None));
            }
        });
        Worker { queue }
    }

    /// Queues the block; false when too many wait already.
    fn submit(&self, job: Job) -> bool {
        self.queue.try_send(job).is_ok()
    }
}

/// The PGP check of one connection.
pub struct PgpWatcher {
    shared: Arc<Shared>,
    check: Check,
    collector: PgpCollector,
    tx: Sender<Outcome>,
    rx: Receiver<Outcome>,
    /// Checks not yet answered.
    pending: usize,
    /// The channel was told that blocks are skipped; told again after the next block that
    /// is checked.
    told: bool,
}

impl PgpWatcher {
    pub fn new(shared: Arc<Shared>, check: Check) -> PgpWatcher {
        let (tx, rx) = channel();
        PgpWatcher {
            shared,
            check,
            collector: PgpCollector::new(),
            tx,
            rx,
            pending: 0,
            told: false,
        }
    }
}

impl LineWatcher for PgpWatcher {
    fn line(&mut self, line: &[u8], io: &mut ProtocolIo) {
        let Some(collected) = self.collector.receive(line) else {
            return;
        };
        let (collect_keys, details, stations) = {
            let s = self.shared.settings();
            (s.pgp_collect_keys, s.pgp_details, s.folders.station_keys.clone())
        };
        let job = Job {
            collected,
            collect_keys,
            details,
            stations,
            check: self.check,
            reply: self.tx.clone(),
        };
        if self.shared.pgp_worker().submit(job) {
            self.pending += 1;
            self.told = false;
        } else if !std::mem::replace(&mut self.told, true) {
            io.prompt(i18n::tr!(i18n::pgp::CHECK_SKIPPED));
        }
    }

    fn busy(&self) -> bool {
        self.pending > 0
    }

    fn poll(&mut self, io: &mut ProtocolIo) {
        while let Ok(r) = self.rx.try_recv() {
            self.pending -= 1;
            let Some((text, sound)) = r else {
                continue;
            };
            io.prompt(&text);
            if let Some(e) = sound {
                let call = io.info().call.clone();
                self.shared.play(e, Some(&call));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use paxcore::{Command, CoreHandle, Event, LoopbackPort, MyCall, OutputKind, Settings};
    use services::pgp::PgpBlock;
    use services::sounds::{NullBackend, Sounds};

    use super::*;
    use crate::ext::{AppExtensions, ExtSettings, Folders};

    fn fake_check(
        c: &Collected,
        keys: bool,
        _: bool,
        _: &Path,
    ) -> Option<(String, Option<SoundEvent>)> {
        std::thread::sleep(Duration::from_millis(200));
        Some(match c {
            Collected::Block(PgpBlock::SignedMessage(d)) => {
                (format!("Signatur gut ({} Bytes)", d.len()), Some(SoundEvent::PgpValid))
            }
            Collected::Block(PgpBlock::PublicKeys(_)) => {
                (format!("Schlüssel, sammeln {keys}"), None)
            }
            Collected::TooBig => ("zu groß".into(), None),
        })
    }

    fn start(call: &str, port: LoopbackPort, ext: Arc<dyn paxcore::Extensions>) -> CoreHandle {
        let core = CoreHandle::spawn(
            Settings { my_calls: vec![MyCall::new(call, &[0])], ..Settings::default() },
            ext,
            None,
        );
        core.send(Command::AddPort {
            port: 0,
            transport: Box::new(port),
            params: ax25::Params { irtt: 100, t2: 10, t3: 0, ..ax25::Params::default() },
            saved: Vec::new(),
        });
        core
    }

    /// Waits for `f` among the events of `core`; the text of info outputs of channel 1 is
    /// collected in `info`.
    fn wait(core: &CoreHandle, info: &mut String, f: impl Fn(&Event, &str) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let e = core.events().recv_timeout(left).expect("timeout");
            if let Event::Output { channel: 1, kind: OutputKind::Info, text } = &e {
                info.push_str(text);
            }
            if f(&e, info) {
                return;
            }
        }
    }

    static GATE: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
    static OPENED: std::sync::Condvar = std::sync::Condvar::new();
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static RUNNING: AtomicUsize = AtomicUsize::new(0);
    static MOST_RUNNING: AtomicUsize = AtomicUsize::new(0);

    /// A check that waits for the gate and counts how many run at once.
    fn gated_check(
        _: &Collected,
        _: bool,
        _: bool,
        _: &Path,
    ) -> Option<(String, Option<SoundEvent>)> {
        CALLS.fetch_add(1, Ordering::SeqCst);
        let now = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
        MOST_RUNNING.fetch_max(now, Ordering::SeqCst);
        let mut open = GATE.lock().unwrap();
        while !*open {
            open = OPENED.wait(open).unwrap();
        }
        drop(open);
        std::thread::sleep(Duration::from_millis(2));
        RUNNING.fetch_sub(1, Ordering::SeqCst);
        None
    }

    /// A station that sends PGP blocks in a loop gets one check at a time and a few waiting;
    /// the rest is dropped, with no thread and no gpg process per block.
    #[test]
    fn a_flood_of_blocks_is_checked_one_at_a_time_and_the_rest_dropped() {
        let c = config::Config::default();
        let shared = Arc::new(Shared::new(
            stationdb::StationDatabase::new(),
            ExtSettings::new(&c, Folders::new(&c.files, Some(&std::env::temp_dir()))),
            Sounds::with_backend(Box::new(NullBackend)),
        ));
        // two connections share the worker
        let mut watchers = [
            PgpWatcher::new(shared.clone(), gated_check),
            PgpWatcher::new(shared.clone(), gated_check),
        ];
        let info = paxcore::ConnectionInfo::default();
        let mut q = std::collections::VecDeque::new();
        // The worker takes the first block and waits at the gate, so no place in the queue
        // frees during the flood (a place freed late would take a block and reset `told`).
        {
            let mut io = ProtocolIo::detached(&info, &mut q);
            watchers[0].line(b"-----BEGIN PGP SIGNED MESSAGE-----\r", &mut io);
            watchers[0].line(b"-----END PGP SIGNATURE-----\r", &mut io);
        }
        let end = Instant::now() + Duration::from_secs(10);
        while RUNNING.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < end, "timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
        for i in 0..100 {
            let mut io = ProtocolIo::detached(&info, &mut q);
            let w = &mut watchers[i % 2];
            w.line(b"-----BEGIN PGP SIGNED MESSAGE-----\r", &mut io);
            w.line(b"-----END PGP SIGNATURE-----\r", &mut io);
        }
        let accepted: usize = watchers.iter().map(|w| w.pending).sum();
        // those waiting, and the one being checked
        assert_eq!(accepted, MAX_PENDING + 1);
        assert!(watchers.iter().all(|w| w.told), "each channel is told once");
        *GATE.lock().unwrap() = true;
        OPENED.notify_all();
        let end = Instant::now() + Duration::from_secs(10);
        while watchers.iter().any(|w| w.busy()) {
            assert!(Instant::now() < end, "timeout");
            std::thread::sleep(Duration::from_millis(5));
            for w in &mut watchers {
                w.poll(&mut ProtocolIo::detached(&info, &mut q));
            }
        }
        assert_eq!(CALLS.load(Ordering::SeqCst), accepted);
        assert_eq!(MOST_RUNNING.load(Ordering::SeqCst), 1);
        // the queue has room again: the next block is checked
        let mut io = ProtocolIo::detached(&info, &mut q);
        watchers[0].line(b"-----BEGIN PGP SIGNED MESSAGE-----\r", &mut io);
        watchers[0].line(b"-----END PGP SIGNATURE-----\r", &mut io);
        assert!(watchers[0].busy() && !watchers[0].told);
    }

    #[test]
    fn signed_messages_in_the_received_text_are_checked() {
        let (pa, pb, _) = LoopbackPort::pair("A", "B");
        let a = start("DG1FAZ", pa, Arc::new(paxcore::NoExtensions));
        let c = config::Config::default();
        let shared = Arc::new(Shared::new(
            stationdb::StationDatabase::new(),
            ExtSettings::new(&c, Folders::new(&c.files, Some(&std::env::temp_dir()))),
            Sounds::with_backend(Box::new(NullBackend)),
        ));
        let mut ext = AppExtensions::new(shared);
        ext.pgp_check = fake_check;
        let b = start("DB0TST", pb, Arc::new(ext));
        a.send(Command::Connect {
            channel: None,
            port: 0,
            radio: None,
            my_call: "DG1FAZ".into(),
            path: "DB0TST".into(),
        });
        let mut info = String::new();
        wait(&b, &mut info, |e, _| matches!(e, Event::Connected { .. }));
        let text = "Hallo\n\
            -----BEGIN PGP SIGNED MESSAGE-----\n\
            Hash: SHA256\n\
            \n\
            Text\n\
            -----BEGIN PGP SIGNATURE-----\n\
            abc\n\
            -----END PGP SIGNATURE-----\n\
            Danach\n";
        a.send(Command::SendText { channel: 1, text: text.into() });
        wait(&b, &mut info, |_, i| i.contains("Signatur gut"));
        // the block from its first line to the end of the signature, CR line ends
        let block = "-----BEGIN PGP SIGNED MESSAGE-----\rHash: SHA256\r\rText\r\
            -----BEGIN PGP SIGNATURE-----\rabc\r-----END PGP SIGNATURE-----\r";
        assert!(
            info.contains(&format!("<Paxon>: Signatur gut ({} Bytes)\n", block.len())),
            "{info:?}"
        );

        a.send(Command::SendText {
            channel: 1,
            text: "-----BEGIN PGP PUBLIC KEY BLOCK-----\nxyz\n-----END PGP PUBLIC KEY BLOCK-----\n"
                .into(),
        });
        wait(&b, &mut info, |_, i| i.contains("sammeln false"));
    }
}
