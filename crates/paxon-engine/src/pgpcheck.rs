//! Signed messages and public keys in the received text of a connection are checked
//! with gpg (or the keys added to Paxon's key ring of the keys of other stations, TR-7) and the
//! result is shown on the channel. gpg
//! runs in one thread for all connections ([`Worker`]); the core asks for the result in its
//! rounds. A remote station decides how many blocks arrive, so only a few may wait for the
//! worker: a block beyond them is not checked, and the channel says so.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, OnceLock};

use i18n::{pgp as P, tr};
use paxcore::{LineWatcher, ProtocolIo};
use pxtext::wrap_text;
use services::pgp::{Collected, Handled, Imported, PgpCollector, PgpError, SigInfo};
use services::remote::REMOTE_PROMPT;
use services::sounds::SoundEvent;

use crate::state::Shared;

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
    Some(shown(services::pgp::handle_collected(&gpg, c, collect_keys), details))
}

/// What the channel shows and plays for a handled block.
pub fn shown(h: Handled, details: bool) -> (String, Option<SoundEvent>) {
    use i18n::pgp_check as C;
    let failed = |e: &PgpError| (tr!(C::PGP_ERROR, error_text(e)), None);
    match h {
        Handled::TooBig => (tr!(C::PGP_MESSAGE_TOO_BIG).to_string(), None),
        Handled::Checked(r) => (check_text(&r.info, details), Some(r.sound)),
        Handled::Imported(i) => (import_text(&i), None),
        Handled::KeysNotCollected => {
            let t = tr!(C::NO_AUTO_ADD_PUBLIC_KEY);
            (wrap_text(t, "\r", &[], 72 - REMOTE_PROMPT.len()), None)
        }
        Handled::Failed(e) => failed(&e),
    }
}

/// The text of a gpg error, in the language set.
pub fn error_text(e: &PgpError) -> String {
    match e {
        PgpError::NotFound => tr!(P::GPG_NOT_FOUND).to_string(),
        PgpError::NotStarted(e) => tr!(P::GPG_NOT_STARTED, e),
        PgpError::Timeout => tr!(P::GPG_TIMEOUT).to_string(),
        PgpError::Gpg(s) => s.clone(),
        PgpError::Exit(code) => tr!(P::GPG_EXIT_CODE, *code),
        PgpError::SecretKeyRefused => tr!(P::SECRET_KEY_REFUSED).to_string(),
    }
}

/// The text for the channel window after an import.
pub fn import_text(i: &Imported) -> String {
    match i {
        Imported::Added(names) => {
            let mut r = format!("{}\r", tr!(P::KEYS_ADDED));
            for n in names {
                r += &format!("\"{n}\"\r");
            }
            r
        }
        Imported::Known => format!("{}\r", tr!(P::KEYS_KNOWN)),
    }
}

/// The text of a checked signature for the channel window (CR line ends). `details`: the
/// English key/value form.
pub fn check_text(info: &SigInfo, details: bool) -> String {
    let head = if details { "Signer: ".to_string() } else { format!("{} ", tr!(P::SIGNER)) };
    let s = if !info.checked {
        if details {
            format!("Unknown, ID={}", info.key_id)
        } else {
            tr!(P::UNKNOWN_KEY, format!("0x{}", info.key_id))
        }
    } else {
        format!("\"{}\"", info.signer)
    };
    let indent = " ".repeat(head.chars().count() + 1);
    let max = 72usize.saturating_sub(REMOTE_PROMPT.len() + indent.len());
    let mut r = head;
    r.push_str(&wrap_text(&s, &format!("\r{indent}"), &['.', ' ', '\t', '-', '@', ','], max));
    r.push('\r');
    let yes_no = |b: bool| if b { "true" } else { "false" };
    if details || info.checked {
        if details {
            r += &format!(
                "Checked: {}.\rVerified: {}.\rKeyValidity: ",
                yes_no(info.checked),
                yes_no(info.verified)
            );
            r += match info.validity {
                1 => "invalid",
                2 => "marginal",
                3 => "complete",
                _ => "unknown",
            };
            r += ".\r";
        } else {
            // gpg reports the validity of the key only for a correct signature
            if info.verified && info.validity < 2 {
                r += &format!("{}\r", tr!(P::VALIDITY_UNKNOWN));
            }
            r += tr!(if info.verified {
                i18n::pgp::SIGNATURE_VERIFIED
            } else {
                i18n::pgp::SIGNATURE_NOT_VERIFIED
            });
            r.push('\r');
        }
        if info.created > 0
            && let Ok(t) = jiff::Timestamp::from_second(info.created)
        {
            let dt = t.to_zoned_datetime(jiff::tz::TimeZone::UTC).datetime();
            if details {
                r += &dt.strftime("Date/Time: %Y-%m-%d %H:%M:%S UTC.\r").to_string();
            } else {
                r += &dt.strftime(tr!(P::CREATION_TIME)).to_string();
                r.push('\r');
            }
        }
        if details {
            r += &format!(
                "KeyRevoked: {}.\rKeyExpired: {}.\rSignatureExpired: {}.\r",
                yes_no(info.key_revoked),
                yes_no(info.key_expired),
                yes_no(info.sig_expired)
            );
        } else {
            if info.key_revoked {
                r += &format!("{}\r", tr!(P::KEY_REVOKED));
            }
            if info.key_expired {
                r += &format!("{}\r", tr!(P::KEY_EXPIRED));
            }
            if info.sig_expired {
                r += &format!("{}\r", tr!(P::SIGNATURE_EXPIRED));
            }
        }
    } else {
        r += &format!("{}\r", tr!(P::SIGNATURE_NOT_CHECKED));
    }
    r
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
#[derive(Default)]
pub struct Worker {
    /// The way to the thread, started with the first block.
    queue: OnceLock<SyncSender<Job>>,
}

impl Worker {
    /// Starts the thread; it ends when the worker is dropped.
    fn start() -> SyncSender<Job> {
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
        queue
    }

    /// Queues the block; false when too many wait already.
    fn submit(&self, job: Job) -> bool {
        self.queue.get_or_init(Worker::start).try_send(job).is_ok()
    }
}

/// The PGP check of one connection.
pub struct PgpWatcher {
    shared: Arc<Shared>,
    worker: Arc<Worker>,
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
    pub fn new(shared: Arc<Shared>, worker: Arc<Worker>, check: Check) -> PgpWatcher {
        let (tx, rx) = channel();
        PgpWatcher {
            shared,
            worker,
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
        if self.worker.submit(job) {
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
                io.sound(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use portable::time::{Duration, Instant};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use paxcore::{
        Command, CoreHandle, Event, LoopbackPort, MyCall, OutputKind, Settings, TestDevices,
    };
    use services::pgp::PgpBlock;

    use super::*;
    use crate::ext::AppExtensions;
    use crate::state::{ExtSettings, Folders};
    use paxcore::PortId;
    use paxcore::testing::{CON1, ch};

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
        let devices = Arc::new(TestDevices::new());
        let core = CoreHandle::spawn(
            Settings { my_calls: vec![MyCall::new(call, &[0])], ..Settings::default() },
            ext,
            devices.clone(),
            None,
            None,
        );
        let params = ax25::Params { irtt: 100, t2: 10, t3: 0, ..ax25::Params::default() };
        core.send(devices.add_port(PortId(0), Box::new(port), params, Vec::new()));
        core
    }

    /// Waits for `f` among the events of `core`; the text of info outputs of channel 1 is
    /// collected in `info`.
    fn wait(core: &CoreHandle, info: &mut String, f: impl Fn(&Event, &str) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let e = core.events().recv_timeout(left).expect("timeout");
            if let Event::Output { channel: CON1, kind: OutputKind::Info, text } = &e {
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
        ));
        // two connections share the worker
        let worker = Arc::<Worker>::default();
        let mut watchers = [
            PgpWatcher::new(shared.clone(), worker.clone(), gated_check),
            PgpWatcher::new(shared.clone(), worker.clone(), gated_check),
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
        ));
        let mut ext = AppExtensions::new(shared);
        ext.pgp_check = fake_check;
        let b = start("DB0TST", pb, Arc::new(ext));
        a.send(Command::Connect {
            request: paxcore::RequestId::default(),
            channel: None,
            port: PortId(0),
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
        a.send(Command::SendText { channel: ch(1), text: text.into() });
        wait(&b, &mut info, |_, i| i.contains("Signatur gut"));
        // the block from its first line to the end of the signature, CR line ends
        let block = "-----BEGIN PGP SIGNED MESSAGE-----\rHash: SHA256\r\rText\r\
            -----BEGIN PGP SIGNATURE-----\rabc\r-----END PGP SIGNATURE-----\r";
        assert!(
            info.contains(&format!("<Paxon>: Signatur gut ({} Bytes)\n", block.len())),
            "{info:?}"
        );

        a.send(Command::SendText {
            channel: ch(1),
            text: "-----BEGIN PGP PUBLIC KEY BLOCK-----\nxyz\n-----END PGP PUBLIC KEY BLOCK-----\n"
                .into(),
        });
        wait(&b, &mut info, |_, i| i.contains("sammeln false"));
    }

    fn signed(checked: bool, verified: bool, validity: u8) -> SigInfo {
        SigInfo {
            found: true,
            checked,
            verified,
            validity,
            signer: "Test Station <test@example.org>".into(),
            key_id: "C993777AA7B82843".into(),
            created: 1796681066,
            ..Default::default()
        }
    }

    #[test]
    fn signature_texts() {
        let i = signed(true, true, 3);
        assert_eq!(
            check_text(&i, false),
            "Unterzeichner: \"Test Station <test@example.org>\"\r\
             Die Unterschrift ist gültig.\r\
             Unterzeichnet am 07.12.2026 um 22:04:26 UTC.\r"
        );
        assert_eq!(
            check_text(&i, true),
            "Signer: \"Test Station <test@example.org>\"\r\
             Checked: true.\rVerified: true.\rKeyValidity: complete.\r\
             Date/Time: 2026-12-07 22:04:26 UTC.\r\
             KeyRevoked: false.\rKeyExpired: false.\rSignatureExpired: false.\r"
        );
        assert!(
            check_text(&SigInfo { created: 0, ..signed(true, false, 0) }, false)
                .ends_with("Die Unterschrift ist ungültig, die Nachricht wurde verändert.\r")
        );
        assert_eq!(
            check_text(&SigInfo { created: 0, ..signed(false, false, 0) }, false),
            "Unterzeichner: Unbekannt (ID=0xC993777AA7B82843)\rDie Unterschrift wurde nicht überprüft.\r"
        );
        // good signature, unknown validity
        assert!(
            check_text(&signed(true, true, 0), false)
                .contains("Die Echtheit des Unterzeichnerschlüssels ist unbekannt.\r")
        );
        let expired = SigInfo { key_expired: true, ..signed(true, true, 3) };
        assert!(check_text(&expired, false).ends_with("Der Schlüssel ist abgelaufen.\r"));
    }

    #[test]
    fn long_signer_is_wrapped() {
        let i = SigInfo {
            signer: "Someone With A Very Long Name (Packet Radio Station) <someone@example.org>"
                .into(),
            ..signed(true, true, 3)
        };
        let t = check_text(&i, false);
        let first = t.split('\r').next().unwrap();
        assert!(first.len() <= 72 - REMOTE_PROMPT.len());
        assert!(t.contains("\r                ")); // continuation indented under the name
    }

    #[test]
    fn import_and_error_texts() {
        assert_eq!(
            import_text(&Imported::Added(vec!["Test Station <test@example.org>".into()])),
            "Folgende Schlüssel wurden dem Schlüsselring hinzugefügt:\r\"Test Station <test@example.org>\"\r"
        );
        assert_eq!(import_text(&Imported::Known), "Die Schlüssel sind bereits im Schlüsselbund.\r");
        assert_eq!(error_text(&PgpError::Exit(2)), "gpg wurde mit dem Code 2 beendet.");
        assert_eq!(
            error_text(&PgpError::SecretKeyRefused),
            "Der Block enthält einen geheimen Schlüssel und wurde nicht übernommen."
        );
        assert!(
            shown(Handled::KeysNotCollected, false).0.starts_with("Das automatische Hinzufügen")
        );
    }

    #[test]
    fn creation_time_in_every_language() {
        use i18n::Language;
        let t = jiff::Timestamp::from_second(1796681066)
            .unwrap()
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .datetime();
        let f = |l| t.strftime(i18n::pgp::CREATION_TIME.text_in(l)).to_string();
        assert_eq!(f(Language::German), "Unterzeichnet am 07.12.2026 um 22:04:26 UTC.");
        assert_eq!(f(Language::English), "Signed 12/07/2026 22:04:26 UTC.");
        assert_eq!(f(Language::French), "Signé le 07/12/2026 à 22:04:26 UTC.");
    }
}
