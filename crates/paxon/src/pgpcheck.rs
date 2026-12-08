//! Signed messages and public keys in the received text of a connection are checked
//! with gpg (or the keys added to the key ring) and the result is shown on the channel. gpg
//! runs in a thread of its own; the core asks for the result in its rounds.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use paxcore::{LineWatcher, ProtocolIo};
use services::pgp::{Collected, PgpCollector};
use services::sounds::SoundEvent;

use crate::ext::Shared;

/// The check of a collected block: the text to show and the sound to play; None without gpg
/// (then nothing is collected).
pub type Check = fn(&Collected, bool, bool) -> Option<(String, Option<SoundEvent>)>;

/// The check with the installed gpg.
pub fn gpg_check(
    c: &Collected,
    collect_keys: bool,
    details: bool,
) -> Option<(String, Option<SoundEvent>)> {
    let gpg = services::pgp::Gpg::new().ok()?;
    Some(services::pgp::handle_collected(&gpg, c, collect_keys, details))
}

/// The PGP check of one connection.
pub struct PgpWatcher {
    shared: Arc<Shared>,
    check: Check,
    collector: PgpCollector,
    tx: Sender<Option<(String, Option<SoundEvent>)>>,
    rx: Receiver<Option<(String, Option<SoundEvent>)>>,
    /// Checks not yet answered.
    pending: usize,
}

impl PgpWatcher {
    pub fn new(shared: Arc<Shared>, check: Check) -> PgpWatcher {
        let (tx, rx) = channel();
        PgpWatcher { shared, check, collector: PgpCollector::new(), tx, rx, pending: 0 }
    }
}

impl LineWatcher for PgpWatcher {
    fn line(&mut self, line: &[u8], _io: &mut ProtocolIo) {
        let Some(c) = self.collector.receive(line) else {
            return;
        };
        let (collect_keys, details) = {
            let s = self.shared.settings();
            (s.pgp_collect_keys, s.pgp_details)
        };
        let (check, tx) = (self.check, self.tx.clone());
        self.pending += 1;
        let spawned = std::thread::Builder::new().name("pgp check".into()).spawn(move || {
            let _ = tx.send(check(&c, collect_keys, details));
        });
        if spawned.is_err() {
            self.pending -= 1;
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
    use std::time::{Duration, Instant};

    use paxcore::{Command, CoreHandle, Event, LoopbackPort, MyCall, OutputKind, Settings};
    use services::pgp::PgpBlock;
    use services::sounds::{NullBackend, Sounds};

    use super::*;
    use crate::ext::{AppExtensions, ExtSettings, Folders};

    fn fake_check(c: &Collected, keys: bool, _: bool) -> Option<(String, Option<SoundEvent>)> {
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
