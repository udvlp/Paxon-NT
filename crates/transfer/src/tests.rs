//! Round trips sender to receiver over a simulated link, with temporary folders.

use portable::time::{Duration, Instant};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::*;

/// A unique temporary folder, removed on drop.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "paxon-transfer-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = portable::fs::remove_dir_all(&p);
        portable::fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = portable::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn ctx(root: &Path, call: &str) -> Context {
    Context {
        call: call.into(),
        remote_terminal: false,
        remote_box: false,
        remote_paxon: false,
        stream: false,
        incomplete_dir: root.join("incomplete"),
        reception_dir: root.join("reception"),
        frack: 4,
    }
}

fn test_data(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2654435761).wrapping_add(12345);
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) as u8
        })
        .collect()
}

/// One end of the simulated connection.
struct Side {
    ctx: Context,
    transfer: Option<Box<dyn Transfer>>,
    /// Takes the rest of a file whose reception this side has ended.
    drain: Option<Drain>,
    detector: Detector,
    inbound: VecDeque<Vec<u8>>,
    text: Vec<u8>,
    prompts: Vec<Notice>,
    saved: Vec<PathBuf>,
    ends: Vec<End>,
    sounds: Vec<Sound>,
    sent: Vec<Vec<u8>>,
    /// Every action and end, described (see `sequences`).
    log: Vec<String>,
    /// Work the transfer asked for; done at once, as by a fast thread.
    work: Option<Work>,
}

impl Side {
    fn new(ctx: Context) -> Self {
        Self {
            log: Vec::new(),
            work: None,
            ctx,
            transfer: None,
            drain: None,
            detector: Detector::new(),
            inbound: VecDeque::new(),
            text: Vec::new(),
            prompts: Vec::new(),
            saved: Vec::new(),
            ends: Vec::new(),
            sounds: Vec::new(),
            sent: Vec::new(),
        }
    }

    /// Executes the actions; returns the packets for the other side.
    fn apply(&mut self, mut out: Output) -> Vec<Vec<u8>> {
        if let Some(w) = out.work.take() {
            assert!(self.work.is_none(), "work asked for twice");
            self.work = Some(w);
        }
        let mut packets = Vec::new();
        let root = self.ctx.incomplete_dir.parent().unwrap_or(Path::new("")).to_path_buf();
        for a in out.actions {
            self.log.push(sequences::describe(&a, &root));
            match a {
                Action::Send(p) => {
                    assert!(p.len() <= PACK_LEN);
                    packets.push(p);
                }
                Action::SendText { text, .. } => {
                    packets.extend(text.chunks(PACK_LEN).map(<[u8]>::to_vec))
                }
                Action::ShowReceived(t) => self.text.extend_from_slice(&t),
                Action::Prompt(p) => self.prompts.push(p),
                Action::Saved(p) => self.saved.push(p),
                Action::Sound(s) => self.sounds.push(s),
                _ => {}
            }
        }
        if let Some(end) = out.end {
            let rest = match &end.drain {
                Some(_) => "draining".into(),
                None => sequences::esc(&end.leftover),
            };
            self.log.push(format!("End {:?} {rest}", end.reason));
            self.transfer = None;
            self.drain = end.drain.clone();
            self.work = None;
            self.detector.reset();
            let left = end.leftover.clone();
            self.ends.push(end);
            if !left.is_empty() {
                self.inbound.push_front(left);
            }
        }
        self.sent.extend(packets.iter().cloned());
        packets.extend(self.run_work(Instant::now()));
        packets
    }

    /// Does the work the transfer asked for, and what the result asks for; the packets for
    /// the other side.
    fn run_work(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        while let Some(w) = self.work.take() {
            let Some(t) = self.transfer.as_mut() else { break };
            let out = t.work_done(w.run(), now);
            packets.extend(self.apply(out));
        }
        packets
    }

    /// Ids of the Didadit blocks this side sent in single packets.
    fn sent_blocks(&self) -> Vec<u16> {
        self.sent
            .iter()
            .filter(|p| p.len() > 2 && p[0] == 0xC0 && *p.last().unwrap() == 0xC0)
            .filter_map(|p| didadit_decode_block(&p[1..p.len() - 1]).map(|b| b.id))
            .collect()
    }

    fn deliver(&mut self, packet: Vec<u8>, now: Instant) -> Vec<Vec<u8>> {
        if let Some(t) = self.transfer.as_mut() {
            let out = t.receive(&packet, now);
            return self.apply(out);
        }
        let packet = match self.drain.as_mut().map(|d| d.receive(&packet, now)) {
            None => packet,
            Some(Drained::More) => return Vec::new(),
            Some(Drained::Typed(t)) => t,
            Some(Drained::Over(rest)) => {
                self.drain = None;
                rest
            }
        };
        let (text, det) = self.detector.feed(&packet);
        self.text.extend_from_slice(&text);
        match det {
            Some(d) => {
                let (t, out) = start_receive(d, self.ctx.clone(), now);
                self.transfer = Some(t);
                self.apply(out)
            }
            None => Vec::new(),
        }
    }
}

/// Runs the link until nothing moves. `drop` decides per packet from A to B whether it is lost.
fn pump(a: &mut Side, b: &mut Side, mut drop: impl FnMut(usize, &[u8]) -> bool, max_steps: usize) {
    let mut now = Instant::now();
    let mut sent_ab = 0;
    for _ in 0..max_steps {
        now += Duration::from_millis(10);
        if let Some(p) = a.inbound.pop_front() {
            let out = a.deliver(p, now);
            b.inbound.extend(out);
            continue;
        }
        if let Some(p) = b.inbound.pop_front() {
            let out = b.deliver(p, now);
            a.inbound.extend(out);
            continue;
        }
        if let Some(packets) = try_send(a, now) {
            for p in packets {
                sent_ab += 1;
                if !drop(sent_ab, &p) {
                    b.inbound.push_back(p);
                }
            }
        } else if let Some(packets) = try_send(b, now) {
            a.inbound.extend(packets);
        } else {
            return;
        }
    }
}

/// Sending possible (empty link queue): the packets of the side's transfer, if it wants to send.
fn try_send(x: &mut Side, now: Instant) -> Option<Vec<Vec<u8>>> {
    let t = x.transfer.as_mut()?;
    let _ = t.poll(now);
    if !t.wants_send_ready() {
        return None;
    }
    let out = t.send_ready(now);
    Some(x.apply(out))
}

fn start_sender(a: &mut Side, b: &mut Side, job: SendJob) {
    let (t, out) = start_send(job, a.ctx.clone()).unwrap();
    a.transfer = Some(t);
    let p = a.apply(out);
    b.inbound.extend(p);
}

/// The parts of a [`Notice::Joined`].
fn joined(n: Option<&Notice>) -> &[Notice] {
    match n {
        Some(Notice::Joined(v)) => v,
        _ => &[],
    }
}

fn only_file(dir: &Path) -> PathBuf {
    let v: Vec<PathBuf> = portable::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(v.len(), 1, "{v:?}");
    v[0].clone()
}

////////////////////////////////////////////////////////////////////////////////////////////////
// YAPP

/// The file with its date, checksums asked for by the date of the header.
#[test]
fn yapp_round_trip() {
    for size in [0, 1, 250, 251, 20_000] {
        let dir = TempDir::new("yapp");
        let src = dir.path().join("Bild.jpg");
        let data = test_data(size, 5);
        portable::fs::write(&src, &data).unwrap();
        let date = portable::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        portable::fs::File::options().write(true).open(&src).unwrap().set_modified(date).unwrap();
        let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
        let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
        start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Yapp));
        pump(&mut a, &mut b, |_, _| false, 10_000);
        assert_eq!(a.ends[0], End { reason: EndReason::Finished, leftover: vec![], drain: None });
        assert_eq!(b.ends[0].reason, EndReason::Finished);
        assert_eq!(b.sent[1], b"\x06\x06");
        assert_eq!(b.saved[0].file_name().unwrap(), "Bild.jpg");
        assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), data);
        assert_eq!(portable::fs::metadata(&b.saved[0]).unwrap().modified().unwrap(), date);
        assert_eq!(file_names(&b.ctx.incomplete_dir), Vec::<String>::new());
        assert_eq!((a.sounds, b.sounds.len()), (vec![Sound::Start, Sound::Success], 2));
    }
}

/// A receiver without extensions, a mailbox with its text around the transfer.
#[test]
fn yapp_to_a_plain_receiver() {
    let dir = TempDir::new("yappp");
    let src = dir.path().join("a.txt");
    portable::fs::write(&src, b"hello").unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut none = Side::new(ctx(&dir.path().join("b"), "X"));
    let mut job = SendJob::new(&src, Protocol::Yapp);
    job.text_before = b"yput a.txt\r".to_vec();
    start_sender(&mut a, &mut none, job);
    let now = Instant::now();
    assert_eq!(a.sent, [&b"yput a.txt\r"[..], b"\x05\x01"]);
    a.deliver(b"ready\r".to_vec(), now);
    assert_eq!(a.text, b"ready\r");
    let header = a.deliver(b"\x06\x01".to_vec(), now);
    assert!(header[0].starts_with(b"\x01\x11a.txt\x005\0"), "{header:?}");
    // the answer to a Send_Init that was repeated
    assert!(a.deliver(b"\x06\x01".to_vec(), now).is_empty());
    a.deliver(b"\x06\x02".to_vec(), now);
    assert_eq!(try_send(&mut a, now).unwrap(), [&b"\x02\x05hello"[..], b"\x03\x01"]);
    assert_eq!(a.deliver(b"\x06\x03".to_vec(), now), [b"\x04\x01"]);
    a.deliver(b"\x06\x04DB0RX>\r".to_vec(), now);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(a.ends[0].leftover, b"DB0RX>\r");
}

/// Send_Init is repeated while nothing answers, then the sender gives up.
#[test]
fn yapp_sender_repeats_its_start() {
    let dir = TempDir::new("yappi");
    let src = dir.path().join("a.txt");
    portable::fs::write(&src, b"hello").unwrap();
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::Yapp), ctx(dir.path(), "X")).unwrap();
    let mut now = Instant::now();
    let mut sent = Vec::new();
    loop {
        let out = t.poll(now);
        sent.extend(out.packets());
        if let Some(end) = out.end {
            assert_eq!(end.reason, EndReason::Aborted);
            break;
        }
        now += Duration::from_secs(1);
    }
    assert_eq!(sent, [&b"\x05\x01"[..], b"\x05\x01", b"\x05\x01", b"\x05\x01", b"\x18\x07Timeout"]);
}

/// A link that breaks leaves the beginning of the file: the next transfer goes on there.
#[test]
fn yapp_resumes_after_a_disconnect() {
    let dir = TempDir::new("yappr");
    let src = dir.path().join("big.bin");
    let data = test_data(30_000, 3);
    portable::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Yapp));
    pump(&mut a, &mut b, |_, _| false, 60);
    let got = b.transfer.as_ref().unwrap().progress().0;
    assert!(got > 5000 && got < 30_000, "{got}");
    for s in [&mut a, &mut b] {
        let o = s.transfer.as_mut().unwrap().disconnected();
        s.apply(o);
        s.inbound.clear();
        s.sent.clear();
    }
    assert_eq!(file_names(&b.ctx.incomplete_dir).len(), 2);

    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Yapp));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    let resume = [b"R\0", got.to_string().as_bytes(), b"\0C\0"].concat();
    assert_eq!(b.sent[1], [&[0x15, resume.len() as u8][..], &resume].concat());
    let packets = a.sent.iter().filter(|p| p[0] == 2).count() as u64;
    assert_eq!(packets, (30_000 - got).div_ceil(250));
    assert_eq!(b.ends.last().unwrap().reason, EndReason::Finished);
    assert_eq!(portable::fs::read(b.saved.last().unwrap()).unwrap(), data);
    assert_eq!(file_names(&b.ctx.incomplete_dir), Vec::<String>::new());
}

/// A sender that does not know how to resume gives up; the next time it is asked for all.
#[test]
fn yapp_sender_that_cannot_resume_sends_all_the_next_time() {
    let dir = TempDir::new("yappn");
    let mut b = Side::new(ctx(dir.path(), "DL1ABC"));
    let now = Instant::now();
    let header = b"\x01\x08a.txt\x005\0";
    b.deliver(b"\n\x05\x01".to_vec(), now);
    assert_eq!(b.deliver(header.to_vec(), now), [b"\x06\x02"]);
    b.deliver(b"\x02\x02he".to_vec(), now);
    let o = b.transfer.as_mut().unwrap().disconnected();
    b.apply(o);

    b.deliver(b"\x05\x01".to_vec(), now);
    assert_eq!(b.deliver(header.to_vec(), now), [b"\x15\x04R\x002\0"]);
    assert_eq!(b.deliver(b"\x18\x00".to_vec(), now), [b"\x06\x05"]);
    assert_eq!(b.ends.last().unwrap().reason, EndReason::Aborted);

    b.deliver(b"\x05\x01".to_vec(), now);
    assert_eq!(b.deliver(header.to_vec(), now), [b"\x06\x02"]);
    // in pieces that have nothing to do with the packets of the link
    b.deliver(b"\x02\x05he".to_vec(), now);
    assert_eq!(b.deliver(b"llo\x03\x01".to_vec(), now), [b"\x06\x03"]);
    assert_eq!(b.deliver(b"\x04\x01DB0RX>\r".to_vec(), now), [b"\x06\x04"]);
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), b"hello");
    assert_eq!(b.ends.last().unwrap().leftover, b"DB0RX>\r");
}

/// Several files in one transfer; one without its end keeps those before it.
#[test]
fn yapp_receives_several_files() {
    let dir = TempDir::new("yappm");
    let mut b = Side::new(ctx(dir.path(), "DL1ABC"));
    let now = Instant::now();
    b.deliver(b"\x05\x01".to_vec(), now);
    b.deliver(b"\x01\x04a\x001\0\x02\x01A\x03\x01".to_vec(), now);
    b.deliver(b"\x01\x04b\x002\0\x02\x01B\x18\x03end".to_vec(), now);
    assert_eq!(b.ends[0].reason, EndReason::Aborted);
    assert!(b.prompts.contains(&Notice::YappReason("end".into())), "{:?}", b.prompts);
    assert_eq!(b.saved.len(), 1);
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), b"A");
}

/// The files of a transfer stay open until its end: it takes only so many, and they are kept.
#[test]
fn yapp_receives_only_so_many_files() {
    let dir = TempDir::new("yappn");
    let mut b = Side::new(ctx(dir.path(), "DL1ABC"));
    let now = Instant::now();
    b.deliver(b"\x05\x01".to_vec(), now);
    for i in 0..100 {
        let file = format!("\x01\x06f{i:02}\x001\0\x02\x01A\x03\x01").into_bytes();
        let sent = b.deliver(file, now);
        assert_eq!(sent, [b"\x06\x02", b"\x06\x03"], "{i}");
    }
    let sent = b.deliver(b"\x01\x06end\x001\0".to_vec(), now);
    assert_eq!(sent, [b"\x15\x0eToo many files"]);
    assert_eq!(b.ends[0].reason, EndReason::Aborted);
    assert_eq!(b.saved.len(), 100);
}

/// What does not fit ends the reception, and the rest of the file is no text.
#[test]
fn yapp_receiver_refuses_what_does_not_fit() {
    for (bad, reason) in [
        (&b"\x02\x01a\x00"[..], "Checksum error"),
        (b"\x02\x05hello\x14", "File longer than announced"),
        (b"\x03\x01", "File shorter than announced"),
        (b"\x05\x01", "Protocol error"),
        (b"text\r", "Protocol error"),
    ] {
        let dir = TempDir::new("yappx");
        let mut b = Side::new(ctx(dir.path(), "DL1ABC"));
        let now = Instant::now();
        b.deliver(b"\x05\x01".to_vec(), now);
        assert_eq!(b.deliver(b"\x01\x0Dx\x003\x005A3B1C2D\0".to_vec(), now), [b"\x06\x06"]);
        let sent = b.deliver(bad.to_vec(), now);
        assert_eq!(sent, [[&[0x18, reason.len() as u8], reason.as_bytes()].concat()]);
        assert!(b.saved.is_empty());
        if bad != b"text\r" {
            b.deliver(b"\x02\x01a\x61\x06\x05DB0RX>\r".to_vec(), now);
            assert_eq!(b.text, b"DB0RX>\r", "{reason}");
        }
        assert!(b.drain.is_none(), "{reason}");
    }
}

/// The start of a transfer in a text that is none: the text goes on.
#[test]
fn yapp_start_without_a_transfer() {
    let dir = TempDir::new("yappt");
    let mut b = Side::new(ctx(dir.path(), "DL1ABC"));
    let now = Instant::now();
    b.deliver(b"\x05\x01".to_vec(), now);
    b.deliver(b"hello\r".to_vec(), now);
    assert_eq!(b.ends[0].leftover, b"hello\r");
    assert!(b.prompts.is_empty() && b.sounds.is_empty());
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Didadit

#[test]
fn didadit_round_trip() {
    let dir = TempDir::new("did");
    let src = dir.path().join("source.bin");
    let data = test_data(10_000, 1);
    portable::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends.len(), 1);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(b.saved.len(), 1);
    assert_eq!(b.saved[0].file_name().unwrap(), "source.bin");
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), data);
    // Nothing left in the incomplete folder, no index file.
    assert_eq!(portable::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);
    assert!(a.sounds.contains(&Sound::Success) && b.sounds.contains(&Sound::Success));
}

#[test]
fn didadit_wire_format() {
    let dir = TempDir::new("didw");
    let src = dir.path().join("a b.txt");
    portable::fs::write(&src, b"hello").unwrap();
    let (_t, out) =
        start_send(SendJob::new(&src, Protocol::Didadit), ctx(dir.path(), "X")).unwrap();
    let p = out.packets();
    assert_eq!(p[0], b"#DIDADIT#\r");
    let frame = &p[1];
    assert_eq!(frame[0], 0xC0);
    let b = didadit_decode_block(&frame[1..frame.len() - 1]).unwrap();
    assert_eq!(b.id, didadit_proto::BLOCK_INFO);
    let text = String::from_utf8(b.data).unwrap();
    assert!(
        text.starts_with("FILENAME=a b.txt\rSIZE=5\rMD5=5D41402ABC4B2A76B9719D911017C592\rTIME="),
        "{text}"
    );
    assert!(text.ends_with("BLOCKSIZE=1750\rVERSION=0.9.1\rFEATURES=CHAT\r"), "{text}");
}

#[test]
fn didadit_lost_packets_are_requested() {
    let dir = TempDir::new("didl");
    let src = dir.path().join("lossy.dat");
    let data = test_data(20_000, 2);
    portable::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    // Lose some packets of the first pass of DATA blocks.
    pump(&mut a, &mut b, |n, _| matches!(n, 5 | 17 | 18 | 40), 20_000);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), data);
    let blocks = b.sent_blocks();
    assert_eq!(blocks.first(), Some(&didadit_proto::BLOCK_START));
    assert!(blocks.contains(&didadit_proto::BLOCK_REQ), "{blocks:?}");
    assert_eq!(blocks.last(), Some(&didadit_proto::BLOCK_FINACK));
    // FIN after the first pass and after the requested blocks.
    assert_eq!(a.sent_blocks().iter().filter(|&&id| id == didadit_proto::BLOCK_FIN).count(), 2);
}

#[test]
fn didadit_resume_after_disconnect() {
    let dir = TempDir::new("didr");
    let src = dir.path().join("big.bin");
    let data = test_data(30_000, 3);
    portable::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    // Run until about half is received, then the link breaks.
    for _ in 0..200 {
        pump(&mut a, &mut b, |_, _| false, 10);
        if b.transfer.as_ref().is_some_and(|t| t.progress().0 >= 15_000) {
            break;
        }
    }
    let got = b.transfer.as_ref().unwrap().progress().0;
    assert!((15_000..30_000).contains(&got), "{got}");
    let o = a.transfer.as_mut().unwrap().disconnected();
    a.apply(o);
    let o = b.transfer.as_mut().unwrap().disconnected();
    b.apply(o);
    assert_eq!(b.ends[0].reason, EndReason::Disconnected);
    let index: Vec<_> = portable::fs::read_dir(&b.ctx.incomplete_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(index.len(), 2, "{index:?}");
    assert!(index.iter().any(|n| n.ends_with("_DL1ABC.pxi")));

    // Second attempt resumes at the end of the received part.
    a.inbound.clear();
    b.inbound.clear();
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    let mut start_offset = None;
    let mut now = Instant::now();
    // Deliver header, INFO and the START answer by hand to look at the offset.
    while let Some(p) = b.inbound.pop_front() {
        now += Duration::from_millis(1);
        let out = b.deliver(p, now);
        for q in out {
            if q.first() == Some(&0xC0)
                && let Some(bl) = didadit_decode_block(&q[1..q.len() - 1])
                && bl.id == didadit_proto::BLOCK_START
            {
                start_offset = Some(String::from_utf8(bl.data.clone()).unwrap());
            }
            a.inbound.push_back(q);
        }
    }
    let start = start_offset.unwrap();
    let off: u64 =
        start.strip_prefix("OFFSET=").unwrap().split('\r').next().unwrap().parse().unwrap();
    assert!(off > 0 && off <= got, "resume offset {off}, received {got}");
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(b.ends.last().unwrap().reason, EndReason::Finished);
    assert_eq!(portable::fs::read(b.saved.last().unwrap()).unwrap(), data);
    assert_eq!(portable::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);
}

#[test]
fn didadit_resume_needs_same_call() {
    let dir = TempDir::new("didc");
    let src = dir.path().join("f.bin");
    let data = test_data(8_000, 4);
    portable::fs::write(&src, &data).unwrap();
    let b_root = dir.path().join("b");
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&b_root, "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    // until the first data is there (a partial file without data does not stay)
    for _ in 0..100 {
        pump(&mut a, &mut b, |_, _| false, 4);
        if b.transfer.as_ref().is_some_and(|t| t.progress().0 > 0) {
            break;
        }
    }
    let got = b.transfer.as_ref().unwrap().progress().0;
    assert!(got > 0 && got < 8_000, "{got}");
    let o = b.transfer.as_mut().unwrap().disconnected();
    b.apply(o);
    // Another station sends the same file: its own partial file, from 0.
    let mut a2 = Side::new(ctx(&dir.path().join("a2"), "DB0XY"));
    let mut b2 = Side::new(ctx(&b_root, "DL9ZZZ"));
    start_sender(&mut a2, &mut b2, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a2, &mut b2, |_, _| false, 10_000);
    assert_eq!(b2.ends[0].reason, EndReason::Finished);
    assert_eq!(portable::fs::read(&b2.saved[0]).unwrap(), data);
    // The partial file of the first station is still there.
    let names: Vec<_> = portable::fs::read_dir(&b.ctx.incomplete_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(names.iter().any(|n| n.ends_with("_DL1ABC.pxf")), "{names:?}");
}

#[test]
fn didadit_cancel_by_receiver() {
    let dir = TempDir::new("didx");
    let src = dir.path().join("c.bin");
    portable::fs::write(&src, test_data(20_000, 5)).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a, &mut b, |_, _| false, 10);
    let o = b.transfer.as_mut().unwrap().cancel();
    let p = b.apply(o);
    assert_eq!(b.ends[0].reason, EndReason::Cancelled);
    a.inbound.extend(p);
    pump(&mut a, &mut b, |_, _| false, 1000);
    assert_eq!(a.ends[0].reason, EndReason::Aborted);
    assert!(a.prompts.contains(&Notice::DidaditSendAborted), "{:?}", a.prompts);
}

/// After the own end of a reception the rest of the file is no text, whether the sender takes
/// notice of the abort or not; what follows the file is.
#[test]
fn the_rest_after_a_cancel_is_no_text() {
    let lines = b"//q\r#BIN#5#x\r".repeat(1500);
    for (protocol, data) in [
        (Protocol::Didadit, test_data(20_000, 5)),
        (Protocol::Didadit, lines.clone()),
        (Protocol::AutoBin, test_data(20_000, 5)),
        (Protocol::AutoBin, lines),
    ] {
        for listens in [true, false] {
            let at = format!("{protocol:?}, {} bytes, listens: {listens}", data.len());
            let dir = TempDir::new("rest");
            let src = dir.path().join("c.bin");
            portable::fs::write(&src, &data).unwrap();
            let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
            let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
            start_sender(&mut a, &mut b, SendJob::new(&src, protocol));
            pump(&mut a, &mut b, |_, _| false, 15);
            let o = b.transfer.as_mut().unwrap().cancel();
            let p = b.apply(o);
            assert_eq!(b.ends[0].reason, EndReason::Cancelled, "{at}");
            assert!(b.drain.is_some(), "{at}");
            // (the header line)
            b.text.clear();
            if listens {
                a.inbound.extend(p);
            }
            pump(&mut a, &mut b, |_, _| false, 1000);
            // the sender tells the end, then its prompt comes
            if protocol == Protocol::Didadit && !listens {
                let code = didadit_proto::BLOCK_ERR;
                b.inbound.push_back(didadit_encode_block(code, &[1; 16], b"100 Unexpected"));
            }
            b.inbound.push_back(b"DB0RX>\r".to_vec());
            pump(&mut a, &mut b, |_, _| false, 1000);
            assert_eq!(b.text, b"DB0RX>\r", "{at}");
            assert!(b.drain.is_none(), "{at}");
            assert_eq!(b.ends.len(), 1, "{at}: a line of the file started a transfer");
        }
    }
}

/// A write error of the receiver ends a reception as well: the rest goes to the drain. After
/// the abort of the sender, or the time without data, there is none.
#[test]
fn only_an_own_end_drains() {
    let dir = TempDir::new("own");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let md5 = md5_of(b"abc");
    let start = || {
        let mut t = didadit_receiver(&c);
        assert!(t.receive(&didadit_info("a.txt", 3, &md5), now).end.is_none());
        t
    };
    // an own fatal error
    let start_block = didadit_encode_block(didadit_proto::BLOCK_START, &md5, b"OFFSET=0\r");
    let end = start().receive(&start_block, now).end.unwrap();
    assert_eq!((end.reason, end.drain.is_some()), (EndReason::Aborted, true));
    // text behind the block that ended it: nothing to wait for
    let end = start().receive(&[&start_block[..], b"text\r"].concat(), now).end.unwrap();
    assert_eq!((end.leftover.as_slice(), end.drain.is_some()), (&b"text\r"[..], false));
    // the errors and the abort of the other station, with and without its MD5
    let err = didadit_encode_block(didadit_proto::BLOCK_ERR, &md5, b"102 MD5 validation error");
    let abort = didadit_encode_block(didadit_proto::BLOCK_ABORT, &md5, b"");
    for block in [err, abort, vec![0xC0, 0x0B, 0x00, 0x00, 0x0B, 0xC0]] {
        let end = start().receive(&block, now).end.unwrap();
        assert_eq!((end.reason, end.drain.is_some()), (EndReason::Aborted, false));
    }

    let autobin = || {
        let header = b"#BIN#1000#|1#x.bin\r".to_vec();
        start_receive(Detected { kind: Kind::AutoBin, header, rest: Vec::new() }, c.clone(), now).0
    };
    assert!(autobin().cancel().end.unwrap().drain.is_some());
    assert!(autobin().receive(b"#ABORT#\r", now).end.unwrap().drain.is_none());
    assert!(autobin().poll(now + Duration::from_secs(600)).end.unwrap().drain.is_none());
    assert!(autobin().disconnected().end.unwrap().drain.is_none());
}

/// What the other station says instead of `#OK#` is shown as it comes: it may not know Didadit.
#[test]
fn didadit_sender_shows_text_before_ok() {
    let dir = TempDir::new("didt");
    let src = dir.path().join("f.bin");
    portable::fs::write(&src, b"abc").unwrap();
    let (mut t, _) =
        start_send(SendJob::new(&src, Protocol::Didadit), ctx(dir.path(), "X")).unwrap();
    let now = Instant::now();
    let shown = |out: Output| -> Vec<u8> {
        assert!(out.end.is_none());
        let of = |a| if let Action::ShowReceived(t) = a { t } else { Vec::new() };
        out.actions.into_iter().flat_map(of).collect()
    };
    assert_eq!(shown(t.receive(b"Hello\rInvalid command\r#O", now)), b"Hello\rInvalid command\r");
    // the answer in two packets, with what follows it
    let start = didadit_encode_block(didadit_proto::BLOCK_START, &md5_of(b"abc"), b"OFFSET=0\r");
    assert_eq!(shown(t.receive(&[&b"K#\r"[..], &start].concat(), now)), b"#OK#\r");
    assert!(t.wants_send_ready());
}

#[test]
fn didadit_chat_and_echo() {
    let dir = TempDir::new("didch");
    let src = dir.path().join("c.bin");
    portable::fs::write(&src, test_data(5_000, 6)).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a, &mut b, |_, _| false, 6);
    let o = b.transfer.as_mut().unwrap().user_text(b"hi there\r").expect("chat");
    let p = b.apply(o);
    a.inbound.extend(p);
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert!(a.text.ends_with(b"hi there\r") || a.text.windows(9).any(|w| w == b"hi there\r"));
    assert_eq!(b.ends[0].reason, EndReason::Finished);
}

/// After FIN typed text waits (no CHAT) until a REQ asks for more data.
#[test]
fn didadit_typed_text_waits_after_fin_until_a_req() {
    use crate::didadit_proto::{BLOCK_FIN, BLOCK_REQ};
    let dir = TempDir::new("didfin");
    let src = dir.path().join("f.bin");
    portable::fs::write(&src, test_data(3_000, 8)).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    // the FIN gets lost: A waits for FINACK
    let is_fin = |p: &[u8]| {
        p.len() > 2
            && p[0] == 0xC0
            && didadit_decode_block(&p[1..p.len() - 1]).is_some_and(|b| b.id == BLOCK_FIN)
    };
    pump(&mut a, &mut b, |_, p| is_fin(p), 10_000);
    assert!(a.sent_blocks().contains(&BLOCK_FIN));
    let t = a.transfer.as_mut().expect("waits for FINACK");
    assert!(t.user_text(b"later\r").is_none());
    // a REQ: typed text goes out as CHAT again
    let mut req = 0i32.to_le_bytes().to_vec();
    req.extend_from_slice(&10i32.to_le_bytes());
    let out = a.deliver(didadit_encode_block(BLOCK_REQ, &[0; 16], &req), Instant::now());
    drop(out);
    let t = a.transfer.as_mut().unwrap();
    assert!(t.user_text(b"now\r").is_some());
}

////////////////////////////////////////////////////////////////////////////////////////////////
// AutoBin

/// The received file has the date of the header, also after the data written into it.
#[test]
fn autobin_keeps_the_file_date() {
    let dir = TempDir::new("abd");
    let src = dir.path().join("alt.txt");
    portable::fs::write(&src, test_data(2_000, 11)).unwrap();
    let t = portable::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    portable::fs::OpenOptions::new().write(true).open(&src).unwrap().set_modified(t).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::AutoBin));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    let got = portable::fs::metadata(&b.saved[0]).unwrap().modified().unwrap();
    let diff = t.duration_since(got).unwrap_or_else(|e| e.duration());
    assert!(diff <= Duration::from_secs(2), "{got:?}");
}

#[test]
fn part_files_are_deleted_with_their_jobs() {
    let dir = TempDir::new("bstmp");
    let src = dir.path().join("x.bin");
    portable::fs::write(&src, test_data(3_000, 12)).unwrap();
    let mut pre = Preprocessor::new(&src, Protocol::Didadit);
    pre.size_per_part = 1;
    pre.temp_dir = dir.path().join("tmp");
    let count = || portable::fs::read_dir(dir.path().join("tmp")).unwrap().count();
    let mut jobs = pre.prepare().unwrap();
    assert_eq!(count(), 3);
    assert!(jobs[0].is_temporary());
    // a start given up (the connection ended during the MD5): the part file goes
    let stop = std::sync::atomic::AtomicBool::new(true);
    let r = start_send_until(jobs.remove(0), ctx(dir.path(), "X"), &stop);
    assert_eq!(r.err().map(|e| e.kind()), Some(std::io::ErrorKind::Interrupted));
    assert_eq!(count(), 2);
    // jobs never sent
    drop(jobs);
    assert_eq!(count(), 0);
}

#[test]
fn autobin_round_trip_with_trailing_text() {
    let dir = TempDir::new("ab");
    let src = dir.path().join("pic.jpg");
    let data = test_data(3_000, 7);
    portable::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    let mut job = SendJob::new(&src, Protocol::AutoBin);
    job.text_after = text_after(b"/EX");
    start_sender(&mut a, &mut b, job);
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), data);
    assert_eq!(b.saved[0].file_name().unwrap(), "pic.jpg");
    // The text after the file arrives as text at the receiver.
    assert!(b.text.ends_with(b"/EX\r"), "{:?}", String::from_utf8_lossy(&b.text));
}

#[test]
fn autobin_leftover_in_last_packet() {
    let dir = TempDir::new("abl");
    let c = ctx(dir.path(), "DL1ABC");
    let mut d = Detector::new();
    let (_, det) = d.feed(b"#BIN#5#|0#$00000000#x.bin\rhel");
    let det = det.unwrap();
    let now = Instant::now();
    let (mut t, out) = start_receive(det, c, now);
    assert!(out.end.is_none());
    assert!(out.packets().contains(&b"#OK#\r".to_vec()));
    let out = t.receive(b"lo\rnext line\r", now);
    let end = out.end.unwrap();
    assert_eq!(end.leftover, b"\rnext line\r");
    // CRC 0 announced, CRC of "hello" differs: CRC error, not stored.
    assert!(!out.actions.iter().any(|a| matches!(a, Action::Saved(_))));
    assert!(out.actions.contains(&Action::Prompt(Notice::AutoBinCrcError)));
}

#[test]
fn autobin_zero_length_and_bad_header() {
    let dir = TempDir::new("ab0");
    let now = Instant::now();
    let det = Detected {
        kind: Kind::AutoBin,
        header: b"#BIN#0#|0#empty.txt\r".to_vec(),
        rest: b"x".to_vec(),
    };
    let (mut t, out) = start_receive(det, ctx(dir.path(), "DL1ABC"), now);
    // the file is stored by the caller; the end comes with that
    assert!(!t.is_done() && out.end.is_none() && out.work.is_some());
    let out = finish_check(t.as_mut(), out);
    assert!(t.is_done());
    let end = out.end.as_ref().unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Finished, b"x".as_slice()));
    let saved: Vec<_> = out
        .actions
        .iter()
        .filter_map(|a| if let Action::Saved(p) = a { Some(p) } else { None })
        .collect();
    assert_eq!(portable::fs::read(saved[0]).unwrap(), b"");

    let det = Detected { kind: Kind::AutoBin, header: b"#BIN#abc\r".to_vec(), rest: Vec::new() };
    let (_, out) = start_receive(det, ctx(dir.path(), "DL1ABC"), now);
    assert!(out.packets().contains(&b"#NO#\r".to_vec()));
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
}

#[test]
fn autobin_abort_by_receiver_and_refusal() {
    let dir = TempDir::new("abx");
    let src = dir.path().join("f.bin");
    portable::fs::write(&src, test_data(5_000, 8)).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::AutoBin));
    pump(&mut a, &mut b, |_, _| false, 6);
    let o = b.transfer.as_mut().unwrap().cancel();
    let p = b.apply(o);
    assert_eq!(p, vec![b"#ABORT#\r".to_vec()]);
    a.inbound.extend(p);
    pump(&mut a, &mut b, |_, _| false, 100);
    assert_eq!(a.ends[0].reason, EndReason::Aborted);
    // The partial file is gone.
    assert_eq!(portable::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);

    // #NO# before the start.
    let (mut t, _) =
        start_send(SendJob::new(&src, Protocol::AutoBin), ctx(dir.path(), "X")).unwrap();
    let out = t.receive(b"#NO#\r", Instant::now());
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    // No #ABORT# for a refused transfer.
    assert!(!out.actions.iter().any(|a| matches!(a, Action::Send(p) if p == b"#ABORT#\r")));
}

/// What comes behind the line that ends a file sent is text again (the prompt of a box).
#[test]
fn text_behind_an_abort_is_handed_back() {
    let dir = TempDir::new("abr");
    let src = dir.path().join("f.txt");
    portable::fs::write(&src, b"x\n".repeat(1000)).unwrap();
    let now = Instant::now();
    for (protocol, first, abort) in [
        (Protocol::AutoBin, &b""[..], &b"#NO#\r"[..]),
        (Protocol::AutoBin, b"", b"#ABORT#\r"),
        (Protocol::AutoBin, b"#OK#\r", b"#ABORT#\r"),
        (Protocol::Text, b"", b"//ABORT\r"),
        (Protocol::GoText, b"hello\r", b"#abort#\r"),
    ] {
        let (mut t, _) = start_send(SendJob::new(&src, protocol), ctx(dir.path(), "X")).unwrap();
        let out = t.receive(&[first, abort, b"DB0RX>\rhel"].concat(), now);
        let end = out.end.unwrap();
        assert_eq!((end.reason, &end.leftover[..]), (EndReason::Aborted, &b"DB0RX>\rhel"[..]));
        // and is not shown here as well
        let shown = |a: &Action| matches!(a, Action::ShowReceived(t) if t.starts_with(b"DB0RX"));
        assert!(!out.actions.iter().any(shown));
    }
}

/// `#ABORT#` and `SP\-` count only in a packet of their own: behind the header in its packet
/// they are of the file, and so is a last packet that makes the CRC right.
#[test]
fn autobin_file_that_reads_like_an_abort() {
    let dir = TempDir::new("abf");
    let now = Instant::now();
    let start = |file: &[u8], rest: &[u8]| {
        let crc = crate::crc::crc16(file, 0);
        let header = format!("#BIN#{}#|{crc}#f.bin\r", file.len()).into_bytes();
        let det = Detected { kind: Kind::AutoBin, header, rest: rest.to_vec() };
        start_receive(det, ctx(dir.path(), "DL1ABC"), now)
    };
    let stored = |t: &mut dyn Transfer, out: Output| {
        let out = finish_check(t, out);
        assert_eq!(out.end.as_ref().unwrap().reason, EndReason::Finished);
        let saved = out.actions.iter().find_map(|a| match a {
            Action::Saved(p) => Some(portable::fs::read(p).unwrap()),
            _ => None,
        });
        saved.unwrap()
    };
    for mark in [&b"#ABORT#\r"[..], b"SP\\-hello\r"] {
        // the whole file behind the header
        let (mut t, out) = start(mark, mark);
        assert_eq!(stored(t.as_mut(), out), mark);
        // its beginning
        let file = [mark, b"more"].concat();
        let (mut t, out) = start(&file, mark);
        assert!(out.end.is_none() && !t.is_done());
        let out = t.receive(b"more", now);
        assert_eq!(stored(t.as_mut(), out), file);
        // its last packet
        let file = [b"more", mark].concat();
        let (mut t, _) = start(&file, b"");
        assert!(t.receive(b"more", now).end.is_none());
        let out = t.receive(mark, now);
        assert_eq!(stored(t.as_mut(), out), file);
    }
    // An abort all the same: right after the header's packet, and with as many bytes missing
    // as it has, but another CRC.
    let (mut t, _) = start(b"0123456789", b"01");
    let end = t.receive(b"#ABORT#\r", now).end.unwrap();
    assert_eq!((end.reason, end.drain.is_some()), (EndReason::Aborted, false));
}

/// A link that does not keep the bounds of the packets: an `#ABORT#` counts behind data too, and
/// there is no text amid the file.
#[test]
fn autobin_over_a_stream() {
    let dir = TempDir::new("abst");
    let now = Instant::now();
    let c =
        Context { remote_terminal: true, remote_paxon: true, stream: true, ..ctx(dir.path(), "X") };
    let start = |file: &[u8]| {
        let crc = crate::crc::crc16(file, 0);
        let header = format!("#BIN#{}#|{crc}#f.bin\r", file.len()).into_bytes();
        start_receive(Detected { kind: Kind::AutoBin, header, rest: vec![] }, c.clone(), now).0
    };
    let mut t = start(&[7; 5000]);
    assert!(t.receive(&[7; 700], now).end.is_none());
    let end = t.receive(&[&[7; 300][..], b"#ABORT#\r"].concat(), now).end.unwrap();
    assert_eq!((end.reason, end.drain.is_some()), (EndReason::Aborted, false));
    let file = b"one\rSP\\-two\r#ABORT#\r";
    let mut t = start(file);
    assert!(t.receive(&file[..4], now).end.is_none());
    let out = t.receive(&[&file[4..], b"=> "].concat(), now);
    let out = finish_check(t.as_mut(), out);
    let end = out.end.unwrap();
    assert_eq!((end.reason, end.leftover), (EndReason::Finished, b"=> ".to_vec()));
    let src = dir.path().join("a.bin");
    portable::fs::write(&src, file).unwrap();
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::AutoBin), c).unwrap();
    assert!(t.user_text(b"hello\r").is_none());
}

#[test]
fn autobin_sender_text_is_marked() {
    let dir = TempDir::new("abt");
    let src = dir.path().join("f.bin");
    portable::fs::write(&src, b"abc").unwrap();
    let mut c = ctx(dir.path(), "X");
    c.remote_terminal = true;
    // only Paxon knows the mark: for any other program the text would be a part of the file
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::AutoBin), c.clone()).unwrap();
    assert!(t.user_text(b"line one\r").is_none());
    c.remote_paxon = true;
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::AutoBin), c).unwrap();
    let out = t.user_text(b"line one\rline two\r").unwrap();
    assert_eq!(out.packets(), vec![b"SP\\-line one\r".to_vec(), b"SP\\-line two\r".to_vec()]);
    // The receiver shows such packets instead of storing them.
    let det = Detected { kind: Kind::AutoBin, header: b"#BIN#3#|0#f\r".to_vec(), rest: Vec::new() };
    let (mut r, _) = start_receive(det, ctx(dir.path(), "Y"), Instant::now());
    let out = r.receive(b"SP\\-hello\r", Instant::now());
    assert_eq!(out.actions, vec![Action::ShowReceived(b"hello\r".to_vec())]);
}

////////////////////////////////////////////////////////////////////////////////////////////////
// BinSplit

#[test]
fn binsplit_parts_over_autobin_and_didadit() {
    for protocol in [Protocol::AutoBin, Protocol::Didadit] {
        let dir = TempDir::new("bs");
        let src = dir.path().join("archive.zip");
        let data = test_data(2_500, 9);
        portable::fs::write(&src, &data).unwrap();
        let mut pre = Preprocessor::new(&src, protocol);
        pre.size_per_part = 1;
        pre.temp_dir = dir.path().join("tmp");
        pre.app_version = "Paxon 3.7.0".into();
        pre.text_before = b"Teil %P/%Q: %N".to_vec();
        let jobs = pre.prepare().unwrap();
        assert_eq!(jobs.len(), 3);
        assert_eq!(jobs[1].target_name, b"archive.b02");
        assert_eq!(jobs[1].text_before, b"Teil 02/03: archive.b02\r");
        let part = BinSplitPart::open(match &jobs[2].source {
            Source::File(p) => p,
            Source::Memory(_) => unreachable!(),
        })
        .unwrap();
        assert_eq!((part.part_number, part.part_count, part.bytes_in_part), (3, 3, 2_500 - 2_048));
        assert_eq!(part.file_name, b"archive.zip");

        let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
        let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
        // Last part first: the set is combined when the last missing part arrives.
        let order = [2, 0, 1];
        let mut jobs: Vec<Option<SendJob>> = jobs.into_iter().map(Some).collect();
        for (k, &i) in order.iter().enumerate() {
            start_sender(&mut a, &mut b, jobs[i].take().unwrap());
            pump(&mut a, &mut b, |_, _| false, 10_000);
            assert_eq!(b.ends[k].reason, EndReason::Finished);
            if k < 2 {
                assert!(
                    joined(b.prompts.last())
                        .iter()
                        .any(|n| matches!(n, Notice::BinSplitPartsMissing(_))),
                    "{:?}",
                    b.prompts
                );
            }
        }
        let last = joined(b.prompts.last());
        assert!(last.contains(&Notice::BinSplitAllParts), "{:?}", b.prompts);
        assert!(matches!(last.last(), Some(Notice::BinSplitSaved(_))), "{:?}", b.prompts);
        let f = only_file(&b.ctx.reception_dir);
        assert_eq!(f.file_name().unwrap(), "archive.zip");
        assert_eq!(portable::fs::read(&f).unwrap(), data);
        // Parts deleted, temporary part files of the sender deleted.
        assert_eq!(portable::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);
        assert_eq!(portable::fs::read_dir(dir.path().join("tmp")).unwrap().count(), 0);
    }
}

#[test]
fn binsplit_selected_parts() {
    let dir = TempDir::new("bss");
    let src = dir.path().join("x.bin");
    portable::fs::write(&src, test_data(5_000, 10)).unwrap();
    let mut pre = Preprocessor::new(&src, Protocol::AutoBin);
    pre.size_per_part = 1;
    pre.temp_dir = dir.path().join("tmp");
    pre.selected_parts = Some(vec![false, true, false, false, true]);
    let jobs = pre.prepare().unwrap();
    assert_eq!(
        jobs.iter().map(|j| j.target_name.clone()).collect::<Vec<_>>(),
        vec![b"x.b02".to_vec(), b"x.b05".to_vec()]
    );
    // The accumulated CRC of part 5 covers all parts before.
    let mut p = BinSplitPart::open(match &jobs[1].source {
        Source::File(p) => p,
        Source::Memory(_) => unreachable!(),
    })
    .unwrap();
    assert!(p.check_part_crc());
    let all = portable::fs::read(&src).unwrap();
    let mut acc = crc32_update(&all[..4096], 0xFFFF_FFFF);
    assert!(p.check_accumulated_crc(&mut acc));
    // the part files go with their jobs
    drop(jobs);
    assert_eq!(portable::fs::read_dir(dir.path().join("tmp")).unwrap().count(), 0);
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Text, 7Plus, GoText

#[test]
fn text_send_converts_line_ends() {
    let dir = TempDir::new("txt");
    let src = dir.path().join("msg.txt");
    let mut body = Vec::new();
    for i in 0..60 {
        body.extend_from_slice(format!("line {i}\r\nsecond {i}\n").as_bytes());
    }
    portable::fs::write(&src, &body).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    let mut job = SendJob::new(&src, Protocol::Text);
    job.text_before = text_before(b"SP DL1ABC^Z");
    job.text_after = text_after(b"nnnn^Z");
    start_sender(&mut a, &mut b, job);
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    let mut expected = b"SP DL1ABC\x1A\r".to_vec();
    for i in 0..60 {
        expected.extend_from_slice(format!("line {i}\rsecond {i}\r").as_bytes());
    }
    expected.extend_from_slice(b"nnnn\x1A\r");
    assert_eq!(b.text, expected);
}

/// TR-18: which text files are converted for the air.
#[test]
fn text_files_go_as_windows_1252() {
    // UTF-8 with umlauts: Windows-1252; what it lacks becomes '?'
    assert_eq!(text_file_to_ansi("Grüße € ✓\n".as_bytes()), Some(b"Gr\xFC\xDFe \x80 ?\n".to_vec()));
    // a BOM goes, also before plain ASCII
    assert_eq!(text_file_to_ansi(b"\xEF\xBB\xBFabc"), Some(b"abc".to_vec()));
    assert_eq!(text_file_to_ansi("\u{FEFF}ä".as_bytes()), Some(b"\xE4".to_vec()));
    // a BOM before text that is no UTF-8: only the BOM goes
    assert_eq!(text_file_to_ansi(b"\xEF\xBB\xBFGr\xFC\xDFe"), Some(b"Gr\xFC\xDFe".to_vec()));
    // ASCII and 8-bit text stay as they are
    assert_eq!(text_file_to_ansi(b"plain\r\n"), None);
    assert_eq!(text_file_to_ansi(b"Gr\xFC\xDFe"), None);
    assert_eq!(text_file_to_ansi(b"\x84quoted\x93 \xE4"), None);
}

/// TR-18: a UTF-8 text file arrives as Windows-1252, its BOM left out.
#[test]
fn text_send_converts_utf8() {
    let dir = TempDir::new("txu");
    let src = dir.path().join("msg.txt");
    portable::fs::write(&src, "\u{FEFF}Grüße\r\nÄnderung\n".as_bytes()).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Text));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(b.text, b"Gr\xFC\xDFe\r\xC4nderung\r");

    // 8-bit text goes byte for byte
    portable::fs::write(&src, b"Gr\xFC\xDFe\n").unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Text));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(b.text, b"Gr\xFC\xDFe\r");
}

/// K-17: a file sent with 7Plus arrives as its parts, which decode to the file.
#[test]
fn seven_plus_send() {
    let dir = TempDir::new("7ps");
    let src = dir.path().join("bild.jpg");
    let data: Vec<u8> = (0..40_000u32).map(|i| (i * 13 + i / 251) as u8).collect();
    portable::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::SevenPlus));
    pump(&mut a, &mut b, |_, _| false, 100_000);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert!(b.text.starts_with(b" go_7+. 001 of 002 bild.jpg "));
    // the receiver stored both parts
    assert_eq!(b.saved.len(), 2, "{:?}", b.saved);
    let outcome = decode_7plus(&b.saved[1], true);
    let Some(SevenPlusOutcome::Decoded { file, .. }) = outcome else {
        panic!("not decoded: {outcome:?}");
    };
    assert_eq!(portable::fs::read(file).unwrap(), data);
}

/// K-17: a file sent with GoText goes between its header and end line, as Windows-1252.
#[test]
fn gotext_send() {
    let dir = TempDir::new("gts");
    let src = dir.path().join("mein text.txt");
    portable::fs::write(&src, "Grüße\nletzte Zeile".as_bytes()).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::GoText));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(b.saved.len(), 1);
    assert!(b.saved[0].ends_with("mein_text.txt"), "{:?}", b.saved);
    let le = crate::common::LINE_END.as_bytes();
    let expected = [&b"Gr\xFC\xDFe"[..], le, b"letzte Zeile", le].concat();
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), expected);
}

#[test]
fn text_send_abort_by_remote() {
    let dir = TempDir::new("txa");
    let src = dir.path().join("msg.txt");
    portable::fs::write(&src, b"x\n".repeat(1000)).unwrap();
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::Text), ctx(dir.path(), "X")).unwrap();
    let now = Instant::now();
    t.send_ready(now);
    let out = t.receive(b"//abort\r", now);
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
}

/// Lines that begin as an abort does and are none are shown as they came.
#[test]
fn text_send_shows_lines_with_their_end() {
    let dir = TempDir::new("txl");
    let src = dir.path().join("msg.txt");
    portable::fs::write(&src, b"x\n".repeat(1000)).unwrap();
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::Text), ctx(dir.path(), "X")).unwrap();
    let out = t.receive(b"//w\r#1\rhello\r", Instant::now());
    let shown = [&b"//w\r"[..], b"#1\r", b"hello\r"].map(|l| Action::ShowReceived(l.to_vec()));
    assert_eq!(out.actions, shown);
}

#[test]
fn seven_plus_receive() {
    let dir = TempDir::new("7p");
    let c = ctx(dir.path(), "DL1ABC");
    let mut d = Detector::new();
    let mut stream =
        b"some text\r go_7+. 001 of 002 TEST.ZIP     0012345 0080 (7PLUS v2.2)\r".to_vec();
    stream.extend_from_slice(b"line one\rline two\r stop_7+. (TEST.P01/02)\rnormal text\r");
    let (shown, det) = d.feed(&stream[..40]);
    assert!(det.is_none());
    assert_eq!(shown, &stream[..40]);
    let (_, det) = d.feed(&stream[40..80]);
    let det = det.unwrap();
    assert_eq!(det.kind, Kind::SevenPlus);
    let (mut t, out) = start_receive(det, c.clone(), Instant::now());
    assert!(out.end.is_none());
    let out = t.receive(&stream[80..], Instant::now());
    let end = out.end.clone().unwrap();
    assert_eq!(end.reason, EndReason::Finished);
    assert_eq!(end.leftover, b"normal text\r");
    let f = only_file(&c.reception_dir);
    assert_eq!(f.file_name().unwrap(), "TEST.p01");
    let content = String::from_utf8(portable::fs::read(&f).unwrap()).unwrap();
    assert_eq!(
        content,
        " go_7+. 001 of 002 TEST.ZIP     0012345 0080 (7PLUS v2.2)\nline one\nline two\n stop_7+. (TEST.P01/02)\n"
            .replace('\n', crate::common::LINE_END)
    );
    // Single part: .7pl; the end line is shown.
    assert!(out.actions.contains(&Action::ShowReceived(b" stop_7+. (TEST.P01/02)\r".to_vec())));
}

#[test]
fn seven_plus_cancel_removes_file() {
    let dir = TempDir::new("7pc");
    let c = ctx(dir.path(), "DL1ABC");
    let det = Detected {
        kind: Kind::SevenPlus,
        header: b" go_7+. 001 of 001 A.ZIP        0000100 0040 (7PLUS v2.2)\r".to_vec(),
        rest: b"abc\r".to_vec(),
    };
    let (mut t, _) = start_receive(det, c.clone(), Instant::now());
    assert_eq!(only_file(&c.reception_dir).file_name().unwrap(), "A.7pl");
    let out = t.cancel();
    assert_eq!(out.end.unwrap().reason, EndReason::Cancelled);
    assert_eq!(portable::fs::read_dir(&c.reception_dir).unwrap().count(), 0);
}

#[test]
fn gotext_receive() {
    let dir = TempDir::new("gt");
    let c = ctx(dir.path(), "DL1ABC");
    let det = Detected {
        kind: Kind::GoText,
        header: b" go_text. notes.txt\r".to_vec(),
        rest: b"first\rsec".to_vec(),
    };
    let (mut t, out) = start_receive(det, c.clone(), Instant::now());
    assert!(out.actions.contains(&Action::ShowReceived(b"first\r".to_vec())));
    let out = t.receive(b"ond\r stop_text.\rrest", Instant::now());
    let end = out.end.unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Finished, b"rest".as_slice()));
    let f = only_file(&c.reception_dir);
    assert_eq!(f.file_name().unwrap(), "notes.txt");
    assert_eq!(
        portable::fs::read(&f).unwrap(),
        "first\nsecond\n".replace('\n', crate::common::LINE_END).as_bytes()
    );

    // COR files are not echoed; the end line is.
    let det =
        Detected { kind: Kind::GoText, header: b" go_info. fix.cor\r".to_vec(), rest: Vec::new() };
    let (mut t, _) = start_receive(det, c.clone(), Instant::now());
    let out = t.receive(b"data\r*** end\r", Instant::now());
    assert_eq!(out.actions.iter().filter(|a| matches!(a, Action::ShowReceived(_))).count(), 1);
    assert!(out.actions.contains(&Action::ShowReceived(b"*** end\r".to_vec())));
    // A second file of the same name gets a unique name.
    let det = Detected {
        kind: Kind::GoText,
        header: b" go_text. notes.txt\r".to_vec(),
        rest: b" stop_text.\r".to_vec(),
    };
    let (_, out) = start_receive(det, c.clone(), Instant::now());
    assert!(
        out.actions
            .iter()
            .any(|a| matches!(a, Action::Saved(p) if p.file_name().unwrap() == "notes (1).txt"))
    );
}

#[test]
fn rate_meter() {
    let mut m = RateMeter::default();
    let t0 = Instant::now();
    m.transfer(4000, t0);
    for s in 0..30 {
        m.transfer(120, t0 + Duration::from_secs(s));
    }
    let r = m.rate(t0 + Duration::from_secs(29), 4).unwrap();
    // 120 bytes per second over the window.
    assert_eq!(r, 960);
}

/// Nothing has come for a minute: the rate is 0, not that of five minutes before.
#[test]
fn rate_meter_of_a_stalled_transfer() {
    let mut m = RateMeter::default();
    let t0 = Instant::now();
    m.transfer(4000, t0);
    for s in 0..400 {
        m.transfer(120, t0 + Duration::from_secs(s));
    }
    assert_eq!(m.rate(t0 + Duration::from_secs(409), 4), Some(480));
    assert_eq!(m.rate(t0 + Duration::from_secs(460), 4), Some(0));
}

/// A file that cannot be created or written: why is told here as well, not only to the sender.
#[test]
fn receivers_tell_why_nothing_is_written() {
    let dir = TempDir::new("full");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let starts = [
        (Kind::AutoBin, b"#BIN#5#x.bin\r".to_vec(), b"hello".to_vec()),
        (
            Kind::Didadit,
            b"#DIDADIT#\r".to_vec(),
            [didadit_info("x.bin", 5, &[1; 16]), didadit_data(&[1; 16], 0, b"hello")].concat(),
        ),
        (Kind::Yapp, b"\x05\x01".to_vec(), b"\x01\x08x.bin\x005\0\x02\x05hello".to_vec()),
    ];
    fn notices(out: &Output) -> Vec<&Notice> {
        out.actions
            .iter()
            .filter_map(|a| if let Action::Prompt(n) = a { Some(n) } else { None })
            .collect()
    }
    for (kind, header, rest) in &starts {
        let start = || Detected { kind: *kind, header: header.clone(), rest: rest.clone() };
        // the drive gets full
        let full = MemStorage::new(&c).with_file_max(3);
        let (_, out) = start_receive_in(start(), c.clone(), Limits::default(), full, now);
        assert_eq!(out.end.as_ref().unwrap().reason, EndReason::Aborted, "{kind:?}");
        let error = Notice::WriteError("memory storage full".into());
        assert_eq!(notices(&out).first(), Some(&&error), "{kind:?}");
        assert_eq!(notices(&out).len(), 2, "{kind:?}: {:?}", notices(&out));
        // no folder for incomplete files: a file has its name
        portable::fs::write(&c.incomplete_dir, b"").unwrap();
        let (_, out) = start_receive(start(), c.clone(), now);
        assert_eq!(out.end.as_ref().unwrap().reason, EndReason::Aborted, "{kind:?}");
        let first = notices(&out)[0];
        assert!(matches!(first, Notice::WriteError(_)), "{kind:?}: {first:?}");
        portable::fs::remove_file(&c.incomplete_dir).unwrap();
        // the folder would hold too much (AutoBIN has no such limit)
        if *kind != Kind::AutoBin {
            let small = DiskStorage::new(&c).with_incomplete_max(3);
            let (_, out) = start_receive_in(start(), c.clone(), Limits::default(), small, now);
            assert_eq!(out.end.as_ref().unwrap().reason, EndReason::Aborted, "{kind:?}");
            let no_space = Notice::NoSpace(c.incomplete_dir.clone());
            assert_eq!(notices(&out).first(), Some(&&no_space), "{kind:?}");
            portable::fs::remove_dir_all(&c.incomplete_dir).unwrap();
        }
    }
}

/// The same for what comes line by line: the reception folder cannot be made, as a file has
/// its name.
#[test]
fn line_receivers_tell_why_nothing_is_written() {
    let dir = TempDir::new("no-folder");
    let c = ctx(dir.path(), "DL1ABC");
    let _ = portable::fs::remove_dir_all(&c.reception_dir);
    portable::fs::write(&c.reception_dir, b"").unwrap();
    let header = b" go_7+. 001 of 001 test.txt     0000100 0040 001 (7PLUS v2.0)\r".to_vec();
    for (kind, header) in [(Kind::GoText, b" go_text. x.txt\r".to_vec()), (Kind::SevenPlus, header)]
    {
        let start = Detected { kind, header, rest: Vec::new() };
        let (_, out) = start_receive(start, c.clone(), Instant::now());
        let told = |a: &Action| matches!(a, Action::Prompt(Notice::WriteError(_)));
        assert_eq!(out.actions.iter().filter(|a| told(a)).count(), 1, "{kind:?}: {out:?}");
    }
}

/// The receivers name their file for the status bar as soon as its header is read.
#[test]
fn receivers_name_their_file() {
    let dir = TempDir::new("names");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let start = |kind, header: &[u8]| {
        let det = Detected { kind, header: header.to_vec(), rest: Vec::new() };
        start_receive(det, c.clone(), now).0.file_name()
    };
    assert_eq!(start(Kind::AutoBin, b"#BIN#5#|0#$00000000#C:/tmp/bild.jpg\r"), b"bild.jpg");
    assert_eq!(start(Kind::AutoBin, b"#BIN#5\r"), b"DL1ABC.dat");
    assert_eq!(
        start(Kind::SevenPlus, b" go_7+. 001 of 001 A.ZIP        0000100 0040 (7PLUS v2.2)\r"),
        b"A.7pl"
    );
    assert_eq!(start(Kind::GoText, b" go_text. notes.txt\r"), b"notes.txt");
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Limits and hardening

fn md5_of(data: &[u8]) -> [u8; 16] {
    use md5::{Digest, Md5};
    Md5::digest(data).into()
}

fn didadit_info(name: &str, size: i64, md5: &[u8; 16]) -> Vec<u8> {
    let s = format!(
        "FILENAME={name}\rSIZE={size}\rMD5={}\rBLOCKSIZE=1750\rVERSION=0.9.1\r",
        didadit_proto::md5_to_string(md5)
    );
    didadit_encode_block(didadit_proto::BLOCK_INFO, md5, s.as_bytes())
}

fn didadit_data(md5: &[u8; 16], offset: i32, bytes: &[u8]) -> Vec<u8> {
    let mut d = offset.to_le_bytes().to_vec();
    d.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
    d.extend_from_slice(bytes);
    didadit_encode_block(didadit_proto::BLOCK_DATA, md5, &d)
}

/// A Didadit receiver after `#DIDADIT#`.
fn didadit_receiver(c: &Context) -> Box<dyn Transfer> {
    let det = Detected { kind: Kind::Didadit, header: b"#DIDADIT#\r".to_vec(), rest: Vec::new() };
    start_receive(det, c.clone(), Instant::now()).0
}

/// The Didadit blocks in the packets of `out` (each block in one piece).
fn blocks_of(out: &Output) -> Vec<didadit_proto::Block> {
    let all: Vec<u8> = out.packets().concat();
    all.split(|&b| b == 0xC0).filter_map(didadit_decode_block).collect()
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = match portable::fs::read_dir(dir) {
        Ok(rd) => rd.map(|e| e.unwrap().file_name().into_string().unwrap()).collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

/// Does the work `out` asks for (the MD5 check of a receiver, storing the file) and what the
/// results ask for; their actions and end.
fn finish_check(t: &mut dyn Transfer, mut out: Output) -> Output {
    let mut all = Output::default();
    while let Some(w) = out.work.take() {
        out = t.work_done(w.run(), Instant::now());
        all.actions.append(&mut out.actions);
        if out.end.is_some() {
            all.end = out.end.take();
        }
    }
    all
}

/// TR-2 (a): a reception that ends before any data leaves no empty partial file.
#[test]
fn didadit_empty_partial_file_is_removed() {
    let dir = TempDir::new("did2a");
    let c = ctx(dir.path(), "DL1ABC");
    let md5 = md5_of(b"whatever");
    let mut t = didadit_receiver(&c);
    let out = t.receive(&didadit_info("x.bin", 2_000_000, &md5), Instant::now());
    assert_eq!(blocks_of(&out)[0].id, didadit_proto::BLOCK_START);
    assert_eq!(file_names(&c.incomplete_dir).len(), 1);
    let out = t.disconnected();
    assert_eq!(out.end.unwrap().reason, EndReason::Disconnected);
    assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new());

    // with data the partial file and its index stay
    let mut t = didadit_receiver(&c);
    t.receive(&didadit_info("x.bin", 2_000_000, &md5), Instant::now());
    t.receive(&didadit_data(&md5, 0, b"abc"), Instant::now());
    t.disconnected();
    assert_eq!(file_names(&c.incomplete_dir).len(), 2);
}

/// TR-2 (b): DATA is taken up to 64 blocks beyond the highest byte received; a block further
/// out ends the reception with error 104, and the partial file stays small.
#[test]
fn didadit_offsets_beyond_the_window_are_refused() {
    use didadit_proto::{BLOCK_ERR, BLOCK_START};
    let dir = TempDir::new("did2b");
    let c = ctx(dir.path(), "DL1ABC");
    let md5 = md5_of(b"whatever");
    let now = Instant::now();
    let window = 64 * 1750;
    let mut t = didadit_receiver(&c);
    let out = t.receive(&didadit_info("x.bin", 2_000_000, &md5), now);
    assert_eq!(blocks_of(&out)[0].id, BLOCK_START);
    let out = t.receive(&didadit_data(&md5, 0, &[1; 100]), now);
    assert!(blocks_of(&out).is_empty() && out.end.is_none());
    // a block ending just at the edge of the window: taken
    let out = t.receive(&didadit_data(&md5, 100 + window - 100, &[2; 100]), now);
    assert!(blocks_of(&out).is_empty() && out.end.is_none());
    // the window moves with it; one byte beyond it is too far
    let high = 100 + window;
    let out = t.receive(&didadit_data(&md5, high + window - 99, &[3; 100]), now);
    let b = blocks_of(&out);
    assert_eq!(b[0].id, BLOCK_ERR);
    assert!(b[0].data.starts_with(b"104 "), "{:?}", String::from_utf8_lossy(&b[0].data));
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    let mut files = Vec::new();
    for f in file_names(&c.incomplete_dir) {
        files.push(portable::fs::metadata(c.incomplete_dir.join(&f)).unwrap().len());
    }
    assert!(files.iter().sum::<u64>() <= high as u64 + 256, "{files:?}");

    // gaps below the highest byte (a REQ asks for them) are taken at any place
    let mut t = didadit_receiver(&ctx(dir.path(), "DL2ABC"));
    t.receive(&didadit_info("x.bin", 2_000_000, &md5), now);
    for i in 0..100 {
        let out = t.receive(&didadit_data(&md5, i * 1750, &[4; 1750]), now);
        assert!(out.end.is_none());
    }
    let out = t.receive(&didadit_data(&md5, 3 * 1750, &[5; 1750]), now);
    assert!(blocks_of(&out).is_empty() && out.end.is_none());
}

/// TR-2 (c): partial files older than 30 days go, newer ones and other files stay.
#[test]
fn old_partial_files_are_removed() {
    use portable::time::SystemTime;
    let dir = TempDir::new("did2c");
    let d = dir.path();
    let day = Duration::from_secs(86_400);
    let now = SystemTime::now();
    let file = |name: &str, len: usize, age: Duration| {
        let p = d.join(name);
        portable::fs::write(&p, vec![0u8; len]).unwrap();
        let f = portable::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(now - age).unwrap();
    };
    file("OLD_DL1ABC.pxf", 1000, 31 * day);
    file("OLD_DL1ABC.pxi", 10, 31 * day);
    file("NEW_DL1ABC.pxf", 500, 29 * day);
    file("NEW_DL1ABC.pxi", 10, 29 * day);
    // an index whose file has gone is of no use
    file("GONE_DL1ABC.pxi", 10, day);
    // not Paxon's: left alone
    file("notes.txt", 7, 400 * day);
    let left = tidy_incomplete(d, now);
    assert_eq!(file_names(d), ["NEW_DL1ABC.pxf", "NEW_DL1ABC.pxi", "notes.txt"]);
    assert_eq!(left, 517);
    // a folder that is not there holds nothing
    assert_eq!(tidy_incomplete(&d.join("none"), now), 0);
}

/// TR-2 (c): a BinSplit part waiting for the others keeps the time it was received, not the
/// old date the sender gave it, so the tidying of the folder does not take it; a file that
/// goes to the reception folder gets the sender's date.
#[test]
fn a_waiting_binsplit_part_survives_an_old_sender_date() {
    use portable::time::SystemTime;
    let dir = TempDir::new("did2b");
    let src = dir.path().join("archive.zip");
    portable::fs::write(&src, test_data(3_500, 5)).unwrap();
    let mut pre = Preprocessor::new(&src, Protocol::AutoBin);
    pre.size_per_part = 1;
    pre.temp_dir = dir.path().join("tmp");
    let jobs = pre.prepare().unwrap();
    let Source::File(first) = &jobs[0].source else { unreachable!() };
    let part = portable::fs::read(first).unwrap();

    let c = ctx(dir.path(), "DL1ABC");
    let mut storage = DiskStorage::new(&c);
    let old = SystemTime::now() - 400 * Duration::from_secs(86_400);
    let commit = |storage: &mut DiskStorage, data: &[u8], name: &[u8]| {
        let mut p = storage.create().unwrap();
        p.append(data).unwrap();
        let WorkDone::Combined(actions) = storage.commit(p, name, Some(old)).run() else {
            unreachable!()
        };
        actions
    };
    let actions = commit(&mut storage, &part, b"archive.b01");
    assert!(!actions.iter().any(|a| matches!(a, Action::Saved(_))), "{actions:?}");
    assert_eq!(file_names(&c.incomplete_dir).len(), 1, "the part waits");
    tidy_incomplete(&c.incomplete_dir, SystemTime::now());
    assert_eq!(file_names(&c.incomplete_dir).len(), 1, "and stays");

    // any other file: in the reception folder with the sender's date
    let actions = commit(&mut storage, b"hello", b"hello.txt");
    let saved = actions.iter().find_map(|a| if let Action::Saved(p) = a { Some(p) } else { None });
    let modified = portable::fs::metadata(saved.expect("saved")).unwrap().modified().unwrap();
    let off = modified.duration_since(old).unwrap_or_else(|e| e.duration());
    assert!(off < Duration::from_secs(2), "{modified:?}");
}

/// The last two parts of a set at the same time on two connections: the set is combined once,
/// by the one stored last, and a part whose transfer has not ended is not taken from it.
#[test]
fn the_last_parts_of_a_set_at_once_are_combined_once() {
    let dir = TempDir::new("bs2");
    let src = dir.path().join("archive.zip");
    let data = test_data(3_500, 5);
    portable::fs::write(&src, &data).unwrap();
    let mut pre = Preprocessor::new(&src, Protocol::AutoBin);
    pre.size_per_part = 2;
    pre.temp_dir = dir.path().join("tmp");
    let parts: Vec<Vec<u8>> = pre
        .prepare()
        .unwrap()
        .iter()
        .map(|j| match &j.source {
            Source::File(p) => portable::fs::read(p).unwrap(),
            Source::Memory(_) => unreachable!(),
        })
        .collect();
    assert_eq!(parts.len(), 2);
    let check = |c: &Context, actions: Vec<Action>| {
        let saved = actions.iter().filter(|a| matches!(a, Action::Saved(_))).count();
        assert_eq!(saved, 1, "{actions:?}");
        assert!(!format!("{actions:?}").contains("Error"), "{actions:?}");
        assert!(!format!("{actions:?}").contains("Cannot"), "{actions:?}");
        assert_eq!(portable::fs::read(only_file(&c.reception_dir)).unwrap(), data);
        assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new());
    };
    let written = |c: &Context| {
        let mut storage = DiskStorage::new(c);
        [&parts[0], &parts[1]].map(|part| {
            let mut p = storage.create().unwrap();
            p.append(part).unwrap();
            storage.commit(p, b"archive.b0x", None)
        })
    };
    let run = |w: Work| match w.run() {
        WorkDone::Combined(actions) => actions,
        WorkDone::Md5(_) => unreachable!(),
    };
    // both complete, stored one after the other
    let c = ctx(&dir.path().join("one"), "DL1ABC");
    let [first, last] = written(&c);
    let first = run(first);
    assert!(!first.iter().any(|a| matches!(a, Action::Saved(_))), "{first:?}");
    check(&c, run(last));
    // both at once
    for i in 0..20 {
        let c = ctx(&dir.path().join(format!("{i}")), "DL1ABC");
        let threads = written(&c).map(|w| std::thread::spawn(move || run(w)));
        check(&c, threads.into_iter().flat_map(|t| t.join().unwrap()).collect());
    }
}

/// TR-2 (c): the folder for incomplete files holds at most min(8 GiB, half the free space).
#[test]
fn incomplete_files_quota() {
    const GIB: u64 = 1 << 30;
    assert_eq!(incomplete_quota(Some(100 * GIB)), 8 * GIB);
    assert_eq!(incomplete_quota(Some(10 * GIB)), 5 * GIB);
    assert_eq!(incomplete_quota(None), 8 * GIB);

    // A new reception that would take the folder beyond it is refused (error 300); what is
    // there stays. (A limit of 10 kB here instead of 8 GiB.)
    let dir = TempDir::new("did2q");
    let c = ctx(dir.path(), "DL1ABC");
    portable::fs::create_dir_all(&c.incomplete_dir).unwrap();
    portable::fs::write(c.incomplete_dir.join("A_DL1ABC.pxf"), [0u8; 4000]).unwrap();
    let start = |c: &Context, size: i64, md5: &[u8; 16]| {
        let det =
            Detected { kind: Kind::Didadit, header: b"#DIDADIT#\r".to_vec(), rest: Vec::new() };
        let storage = DiskStorage::new(c).with_incomplete_max(10_000);
        let now = Instant::now();
        let (mut t, _) = start_receive_in(det, c.clone(), Limits::default(), storage, now);
        let out = t.receive(&didadit_info("x.bin", size, md5), now);
        (t, out)
    };
    let (_, out) = start(&c, 6001, &md5_of(b"big"));
    let b = blocks_of(&out);
    assert!(b[0].data.starts_with(b"300 "), "{:?}", String::from_utf8_lossy(&b[0].data));
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    assert_eq!(file_names(&c.incomplete_dir), ["A_DL1ABC.pxf"]);
    // what fits is taken
    let (mut t, out) = start(&c, 6000, &md5_of(b"fits"));
    assert_eq!(blocks_of(&out)[0].id, didadit_proto::BLOCK_START);
    t.disconnected();
}

/// TR-9: a second transfer of the same file from the same station is refused and leaves the
/// partial file of the running one alone.
#[test]
fn didadit_second_transfer_keeps_the_running_partial_file() {
    let dir = TempDir::new("did9");
    let c = ctx(dir.path(), "DL1ABC");
    let data = test_data(3000, 21);
    let md5 = md5_of(&data);
    let now = Instant::now();
    let mut first = didadit_receiver(&c);
    first.receive(&didadit_info("x.bin", data.len() as i64, &md5), now);
    first.receive(&didadit_data(&md5, 0, &data[..1500]), now);

    let mut second = didadit_receiver(&c);
    let out = second.receive(&didadit_info("x.bin", data.len() as i64, &md5), now);
    let b = blocks_of(&out);
    assert_eq!(b[0].id, didadit_proto::BLOCK_ERR);
    assert!(b[0].data.starts_with(b"300 "), "{:?}", String::from_utf8_lossy(&b[0].data));
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);

    // the first one goes on and stores the complete file
    first.receive(&didadit_data(&md5, 1500, &data[1500..]), now);
    let out = first.receive(&didadit_encode_block(didadit_proto::BLOCK_FIN, &md5, b""), now);
    let out = finish_check(first.as_mut(), out);
    assert_eq!(out.end.as_ref().unwrap().reason, EndReason::Finished);
    assert_eq!(portable::fs::read(only_file(&c.reception_dir)).unwrap(), data);
    assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new());
}

/// A file received completely, but ended before its FIN, is resumed at its end and stored on
/// the next transfer, not received anew.
#[test]
fn didadit_complete_file_without_fin_is_resumed_at_its_end() {
    let dir = TempDir::new("didfin");
    let c = ctx(dir.path(), "DL1ABC");
    let data = test_data(3000, 23);
    let md5 = md5_of(&data);
    let now = Instant::now();
    let mut first = didadit_receiver(&c);
    first.receive(&didadit_info("x.bin", data.len() as i64, &md5), now);
    first.receive(&didadit_data(&md5, 0, &data), now);
    first.disconnected();

    let mut again = didadit_receiver(&c);
    let out = again.receive(&didadit_info("x.bin", data.len() as i64, &md5), now);
    let b = blocks_of(&out);
    assert_eq!(b[0].id, didadit_proto::BLOCK_START);
    assert!(b[0].data.starts_with(b"OFFSET=3000\r"), "{:?}", String::from_utf8_lossy(&b[0].data));
    let out = again.receive(&didadit_encode_block(didadit_proto::BLOCK_FIN, &md5, b""), now);
    let out = finish_check(again.as_mut(), out);
    assert_eq!(out.end.as_ref().unwrap().reason, EndReason::Finished);
    assert_eq!(portable::fs::read(only_file(&c.reception_dir)).unwrap(), data);
}

/// The MD5 a DATA block names is not looked at (some senders name that of the part they send);
/// the MD5 of the whole file decides, and a file it does not fit leaves no partial file.
#[test]
fn didadit_data_may_name_another_md5() {
    let dir = TempDir::new("didmd5");
    let c = ctx(dir.path(), "DL1ABC");
    let data = test_data(3000, 24);
    let md5 = md5_of(&data);
    let now = Instant::now();
    let fin = didadit_encode_block(didadit_proto::BLOCK_FIN, &md5, b"");
    let mut first = didadit_receiver(&c);
    first.receive(&didadit_info("x.bin", 3000, &md5), now);
    first.receive(&didadit_data(&md5, 0, &data[..1000]), now);
    first.disconnected();
    let mut again = didadit_receiver(&c);
    again.receive(&didadit_info("x.bin", 3000, &md5), now);
    let rest = md5_of(&data[1000..]);
    again.receive(&didadit_data(&rest, 1000, &data[1000..]), now);
    let out = again.receive(&fin, now);
    let out = finish_check(again.as_mut(), out);
    assert_eq!(out.end.unwrap().reason, EndReason::Finished);
    assert_eq!(portable::fs::read(only_file(&c.reception_dir)).unwrap(), data);

    let mut wrong = didadit_receiver(&c);
    wrong.receive(&didadit_info("y.bin", 3000, &md5), now);
    wrong.receive(&didadit_data(&md5, 0, &[7; 3000]), now);
    let out = wrong.receive(&fin, now);
    let out = finish_check(wrong.as_mut(), out);
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new());
}

/// A sender that answers no REQ with data is not asked for ever.
#[test]
fn didadit_gives_up_when_reqs_bring_nothing() {
    use didadit_proto::{BLOCK_ABORT, BLOCK_FIN, BLOCK_REQ};
    let dir = TempDir::new("didreq");
    let c = ctx(dir.path(), "DL1ABC");
    let md5 = md5_of(b"whatever");
    let now = Instant::now();
    let fin = didadit_encode_block(BLOCK_FIN, &md5, b"");
    let mut t = didadit_receiver(&c);
    t.receive(&didadit_info("x.bin", 3000, &md5), now);
    let round = |t: &mut Box<dyn Transfer>| {
        let out = t.receive(&fin, now);
        (blocks_of(&out)[0].id, out.end.map(|e| e.reason))
    };
    for i in 0..4 {
        assert_eq!(round(&mut t), (BLOCK_REQ, None), "{i}");
    }
    // something new: the count starts again
    t.receive(&didadit_data(&md5, 0, &[1; 100]), now);
    for i in 0..5 {
        assert_eq!(round(&mut t), (BLOCK_REQ, None), "{i}");
    }
    assert_eq!(round(&mut t), (BLOCK_ABORT, Some(EndReason::Aborted)));
}

/// The line `#DIDADIT#` alone may stand in a text: nothing is answered before a block comes.
#[test]
fn didadit_answers_the_info_block_not_the_header() {
    let dir = TempDir::new("didok");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let det = Detected { kind: Kind::Didadit, header: b"#DIDADIT#\r".to_vec(), rest: Vec::new() };
    let (mut t, out) = start_receive(det, c.clone(), now);
    assert_eq!(out.actions, vec![]);
    let out = t.receive(b"starts a transfer.\r", now);
    assert!(!out.actions.iter().any(|a| matches!(a, Action::Send(_) | Action::Sound(_))));
    assert_eq!(out.end.unwrap().leftover, b"starts a transfer.\r");
    let mut t = didadit_receiver(&c);
    let out = t.receive(&didadit_info("x.bin", 3, &md5_of(b"abc")), now);
    assert_eq!(out.packets()[0], b"#OK#\r");
}

/// The file received has the date of the one sent (TIME of INFO), if it is a sensible one.
#[test]
fn didadit_keeps_the_date_of_the_file() {
    use portable::time::SystemTime;
    let dir = TempDir::new("didtime");
    let md5 = md5_of(b"abc");
    let now = Instant::now();
    let receive = |name: &str, time: &str, remote_paxon| {
        let c = Context { remote_paxon, ..ctx(&dir.path().join(name), "DL1ABC") };
        let mut t = didadit_receiver(&c);
        let s = format!(
            "FILENAME=x.bin\rSIZE=3\rMD5={}\rTIME={time}\r",
            didadit_proto::md5_to_string(&md5)
        );
        t.receive(&didadit_encode_block(didadit_proto::BLOCK_INFO, &md5, s.as_bytes()), now);
        t.receive(&didadit_data(&md5, 0, b"abc"), now);
        let out = t.receive(&didadit_encode_block(didadit_proto::BLOCK_FIN, &md5, b""), now);
        assert!(finish_check(t.as_mut(), out).end.is_some());
        portable::fs::metadata(only_file(&c.reception_dir)).unwrap().modified().unwrap()
    };
    let at = |s| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
    assert_eq!(receive("a", "1000000000", false), at(1_000_000_000));
    let local = crate::send::system_time_of_local(1_000_000_000).unwrap();
    assert_eq!(receive("b", "1000000000", true), local);
    for (dir, time) in [("c", "0"), ("d", "-5"), ("e", "99999999999"), ("f", "gestern")] {
        assert!(receive(dir, time, false).elapsed().unwrap() < Duration::from_secs(60), "{time}");
    }
}

/// `#BIN#` without a length is text, not a header to be refused.
#[test]
fn bin_without_a_length_is_text() {
    assert_eq!(detect_line(b"#BIN#\r"), None);
    assert_eq!(detect_line(b"#BIN# starts an AutoBIN transfer\r"), None);
    assert_eq!(detect_line(b"#BIN#0\r"), Some(Kind::AutoBin));
    assert_eq!(detect_line(b"#BIN#12#|5#a.txt\r"), Some(Kind::AutoBin));
}

/// TR-10: a DATA block that arrives while the MD5 of the complete file is checked does not
/// change the file or the result.
#[test]
fn didadit_data_during_the_md5_check_is_ignored() {
    let dir = TempDir::new("did10");
    let c = ctx(dir.path(), "DL1ABC");
    let data = test_data(200_000, 22);
    let md5 = md5_of(&data);
    let now = Instant::now();
    let mut t = didadit_receiver(&c);
    t.receive(&didadit_info("x.bin", data.len() as i64, &md5), now);
    for (i, chunk) in data.chunks(10_000).enumerate() {
        t.receive(&didadit_data(&md5, (i * 10_000) as i32, chunk), now);
    }
    let mut p = didadit_encode_block(didadit_proto::BLOCK_FIN, &md5, b"");
    p.extend_from_slice(&didadit_data(&md5, 190_000, &[0x55; 10_000]));
    let out = t.receive(&p, now);
    assert!(out.end.is_none());
    let out = finish_check(t.as_mut(), out);
    assert_eq!(blocks_of(&out)[0].id, didadit_proto::BLOCK_FINACK);
    assert_eq!(portable::fs::read(only_file(&c.reception_dir)).unwrap(), data);
}

/// TR-15: what follows the last block belongs to the text stream.
#[test]
fn didadit_rest_after_the_end_is_handed_back() {
    let dir = TempDir::new("did15");
    let src = dir.path().join("f.bin");
    portable::fs::write(&src, b"hello").unwrap();
    let (mut t, _) =
        start_send(SendJob::new(&src, Protocol::Didadit), ctx(dir.path(), "X")).unwrap();
    let md5 = md5_of(b"hello");
    let now = Instant::now();
    t.receive(b"#OK#\r", now);
    t.receive(&didadit_encode_block(didadit_proto::BLOCK_START, &md5, b"OFFSET=0\r"), now);
    let mut p = didadit_encode_block(didadit_proto::BLOCK_FINACK, &md5, b"");
    p.extend_from_slice(b"next line\r");
    let out = t.receive(&p, now);
    assert!(!out.actions.contains(&Action::ShowReceived(b"next line\r".to_vec())));
    let end = out.end.unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Finished, &b"next line\r"[..]));

    // the receiver: text before the first block, then the remote station aborts
    let mut r = didadit_receiver(&ctx(dir.path(), "Y"));
    let mut p = didadit_encode_block(didadit_proto::BLOCK_ABORT, &md5, b"");
    p.extend_from_slice(b"text\r");
    let end = r.receive(&p, now).end.unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Aborted, &b"text\r"[..]));
}

/// TR-17: the sender does not take a block size below 256 and serves no REQ before START.
#[test]
fn didadit_sender_block_size_and_early_req() {
    use didadit_proto::{BLOCK_DATA, BLOCK_ERR, BLOCK_REQ, BLOCK_START};
    let dir = TempDir::new("did17");
    let src = dir.path().join("f.bin");
    let data = test_data(2000, 23);
    portable::fs::write(&src, &data).unwrap();
    let md5 = md5_of(&data);
    let now = Instant::now();
    let start = || start_send(SendJob::new(&src, Protocol::Didadit), ctx(dir.path(), "X")).unwrap();

    let (mut t, _) = start();
    t.receive(b"#OK#\r", now);
    t.receive(&didadit_encode_block(BLOCK_START, &md5, b"OFFSET=0\rBLOCKSIZE=1\r"), now);
    let b = blocks_of(&t.send_ready(now));
    assert_eq!(b[0].id, BLOCK_DATA);
    assert_eq!(b[0].data.len(), 6 + 256);

    let (mut t, _) = start();
    t.receive(b"#OK#\r", now);
    let mut req = 0i32.to_le_bytes().to_vec();
    req.extend_from_slice(&100i32.to_le_bytes());
    let out = t.receive(&didadit_encode_block(BLOCK_REQ, &md5, &req), now);
    let b = blocks_of(&out);
    assert_eq!(b[0].id, BLOCK_ERR);
    assert!(b[0].data.starts_with(b"100 "));
    assert!(!t.wants_send_ready());
}

/// An empty file is a valid transfer (SIZE=0), as in Paxon.
#[test]
fn didadit_empty_file() {
    let dir = TempDir::new("did0");
    let src = dir.path().join("empty.txt");
    portable::fs::write(&src, b"").unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a, &mut b, |_, _| false, 1000);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(portable::fs::read(&b.saved[0]).unwrap(), b"");
    assert_eq!(file_names(&b.ctx.incomplete_dir), Vec::<String>::new());
}

/// TR-16: a 7Plus header with garbage in the part columns gives a sane extension.
#[test]
fn seven_plus_garbage_header_extension() {
    let dir = TempDir::new("7pg");
    let c = ctx(dir.path(), "DL1ABC");
    let det = Detected {
        kind: Kind::SevenPlus,
        header: b" go_7+. xxx of yyy A.ZIP        0000100 0040 (7PLUS v2.2)\r".to_vec(),
        rest: Vec::new(),
    };
    let (_t, _) = start_receive(det, c.clone(), Instant::now());
    assert_eq!(only_file(&c.reception_dir).file_name().unwrap(), "A.7pl");
}

/// A line that looks like one of a 7Plus part.
fn code_line(i: usize) -> Vec<u8> {
    let mut l = format!("{i:03}").into_bytes();
    l.resize(69, 0xE5);
    l
}

/// A 7Plus part whose sender breaks it off ends with the next lines, which are text; what has
/// come stays (a correction may complete it). One damaged line is a part of it.
#[test]
fn seven_plus_ends_with_the_lines_behind_a_broken_off_part() {
    let dir = TempDir::new("7pcut");
    let c = ctx(dir.path(), "DL1ABC");
    let header = b" go_7+. 001 of 002 TEST.ZIP     0012345 1000 (7PLUS v2.2)\r";
    let det = Detected { kind: Kind::SevenPlus, header: header.to_vec(), rest: Vec::new() };
    let (mut t, _) = start_receive(det, c.clone(), Instant::now());
    let line = |i| [code_line(i), b"\r".to_vec()].concat();
    let part = [line(0), b"dam aged\r".to_vec(), line(1)].concat();
    assert!(t.receive(&part, Instant::now()).end.is_none());
    let text = b"Ausgabe abgebrochen.\r(1) DB0ABC de DL1ABC>\r//time\rrest";
    let out = t.receive(text, Instant::now());
    let end = out.end.unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Finished, &text[..]));
    assert!(out.actions.contains(&Action::Sound(Sound::Error)));
    let stored = portable::fs::read(only_file(&c.reception_dir)).unwrap();
    let lines: Vec<_> = stored.split(|&b| b == b'\n').collect();
    assert_eq!(lines.len(), 5, "header, 3 lines, nothing");
    portable::fs::remove_file(only_file(&c.reception_dir)).unwrap();

    // the next part begins without the end of this one
    let det = Detected { kind: Kind::SevenPlus, header: header.to_vec(), rest: line(0) };
    let (mut t, _) = start_receive(det, c.clone(), Instant::now());
    let out = t.receive(header, Instant::now());
    assert_eq!(out.end.unwrap().leftover, header);
}

/// TR-4: 7Plus ends as aborted when far more lines arrive than the header announced, or a
/// line without end.
#[test]
fn seven_plus_limits() {
    let dir = TempDir::new("7pl");
    let c = ctx(dir.path(), "DL1ABC");
    let header = b" go_7+. 001 of 002 TEST.ZIP     0012345 0080 (7PLUS v2.2)\r";
    let start = || {
        let det = Detected { kind: Kind::SevenPlus, header: header.to_vec(), rest: Vec::new() };
        start_receive(det, c.clone(), Instant::now()).0
    };
    // 0x80 / 64 = 2 lines announced
    let mut t = start();
    let mut end = None;
    for i in 0..100 {
        let out = t.receive(&[&code_line(i)[..], b"\rtail"].concat(), Instant::now());
        if let Some(e) = out.end {
            end = Some((i, e));
            break;
        }
    }
    let (i, e) = end.expect("ended");
    assert_eq!((i, e.reason, e.leftover.as_slice()), (18, EndReason::Aborted, &b"tail"[..]));
    assert_eq!(file_names(&c.reception_dir), Vec::<String>::new());

    let mut t = start();
    let mut reason = None;
    for _ in 0..100 {
        if let Some(e) = t.receive(&[b'x'; 200], Instant::now()).end {
            reason = Some(e.reason);
            break;
        }
    }
    assert_eq!(reason, Some(EndReason::Aborted));
    assert_eq!(file_names(&c.reception_dir), Vec::<String>::new());
}

/// TR-4: GoText keeps a line without end out of memory (it is written as it comes) and
/// stops at 16 MiB.
#[test]
fn gotext_limits() {
    let dir = TempDir::new("gtl");
    let c = ctx(dir.path(), "DL1ABC");
    let start = || {
        let det = Detected {
            kind: Kind::GoText,
            header: b" go_text. big.txt\r".to_vec(),
            rest: Vec::new(),
        };
        start_receive(det, c.clone(), Instant::now()).0
    };
    let now = Instant::now();
    let mut t = start();
    for _ in 0..100 {
        assert!(t.receive(&[b'x'; 200], now).end.is_none());
    }
    // a stop line inside the long line is none
    assert!(t.receive(b" stop_text.\rlast\r", now).end.is_none());
    let end = t.receive(b" stop_text.\rrest", now).end.unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Finished, &b"rest"[..]));
    let mut expected = vec![b'x'; 20_000];
    expected
        .extend_from_slice(" stop_text.\nlast\n".replace('\n', crate::common::LINE_END).as_bytes());
    assert_eq!(portable::fs::read(only_file(&c.reception_dir)).unwrap(), expected);
    portable::fs::remove_file(only_file(&c.reception_dir)).unwrap();

    let mut t = start();
    let block = [b"0123456789abcdef".repeat(4095), b"\r".to_vec()].concat();
    let mut reason = None;
    for _ in 0..400 {
        if let Some(e) = t.receive(&block, now).end {
            reason = Some(e.reason);
            break;
        }
    }
    assert_eq!(reason, Some(EndReason::Aborted));
    assert_eq!(file_names(&c.reception_dir), Vec::<String>::new());
}

/// TR-3 (a): a line `#DIDADIT#` in a text is no transfer. What follows it without being a
/// block ends the reception and goes back to the text stream.
#[test]
fn didadit_receiver_gives_up_on_text() {
    let dir = TempDir::new("did3a");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let mut t = didadit_receiver(&c);
    let out = t.receive(b"and this is the next line of the mail\r", now);
    let end = out.end.expect("no block after #OK#: over");
    assert_eq!(end.reason, EndReason::Aborted);
    assert_eq!(end.leftover, b"and this is the next line of the mail\r");
    assert!(t.is_done());
    assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new());

    // the rest of the packet that held the header line
    let det =
        Detected { kind: Kind::Didadit, header: b"#DIDADIT#\r".to_vec(), rest: b"x".to_vec() };
    let (_, out) = start_receive(det, c.clone(), now);
    assert_eq!(out.end.unwrap().leftover, b"x");
}

/// TR-3 (a): blocks that are no valid INFO block are tolerated for 512 bytes, and all of them
/// come back; an INFO block within that is a transfer.
#[test]
fn didadit_receiver_gives_up_without_info_block() {
    let dir = TempDir::new("did3b");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let md5 = md5_of(b"abc");

    let mut t = didadit_receiver(&c);
    let mut fed = Vec::new();
    let mut end = None;
    for _ in 0..10 {
        // framed like a block, but with a wrong CRC
        let junk = [&[0xC0u8][..], &[b'j'; 99], &[0xC0]].concat();
        fed.extend_from_slice(&junk);
        end = t.receive(&junk, now).end;
        if end.is_some() {
            break;
        }
    }
    let end = end.expect("more than 512 bytes without INFO");
    assert_eq!(end.reason, EndReason::Aborted);
    assert_eq!(fed.len(), 606);
    assert_eq!(end.leftover, fed);

    // an echo request and some junk first, then INFO: the transfer runs, and later junk of any
    // length does not end it
    let mut t = didadit_receiver(&c);
    let echo = didadit_encode_block(didadit_proto::BLOCK_ECHOREQ, &md5, b"hello");
    assert!(t.receive(&echo, now).end.is_none());
    assert!(t.receive(&[&[0xC0u8][..], &[b'j'; 200], &[0xC0]].concat(), now).end.is_none());
    let out = t.receive(&didadit_info("a.txt", 3, &md5), now);
    assert!(out.end.is_none());
    assert_eq!(blocks_of(&out)[0].id, didadit_proto::BLOCK_START);
    for _ in 0..20 {
        assert!(t.receive(&[b'j'; 200], now).end.is_none());
    }
    assert!(t.poll(now + Duration::from_secs(3600)).end.is_none());
    let _ = t.disconnected();
}

/// TR-3 (a): the INFO block has 60 seconds.
#[test]
fn didadit_receiver_waits_a_minute_for_the_info_block() {
    let dir = TempDir::new("did3c");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let md5 = md5_of(b"abc");
    let info = didadit_info("a.txt", 3, &md5);

    let det = Detected { kind: Kind::Didadit, header: b"#DIDADIT#\r".to_vec(), rest: Vec::new() };
    let (mut t, _) = start_receive(det.clone(), c.clone(), now);
    // the start of a block arrived
    assert!(t.receive(&info[..10], now + Duration::from_secs(1)).end.is_none());
    assert!(t.poll(now + Duration::from_secs(59)).end.is_none());
    let out = t.poll(now + Duration::from_secs(60));
    let end = out.end.expect("60 s without INFO");
    assert_eq!(end.reason, EndReason::Aborted);
    assert_eq!(end.leftover, &info[..10]);
    assert!(out.actions.contains(&Action::Sound(Sound::Error)));
    assert!(t.is_done());

    // other limits
    let limits = Limits { info_wait: Duration::from_secs(5), ..Limits::default() };
    let (mut t, _) = start_receive_with(det.clone(), c.clone(), limits, now);
    assert!(t.poll(now + Duration::from_secs(4)).end.is_none());
    assert!(t.poll(now + Duration::from_secs(5)).end.is_some());

    // with the INFO block in time the transfer waits as long as it takes
    let (mut t, _) = start_receive(det, c.clone(), now);
    assert!(t.receive(&info, now + Duration::from_secs(59)).end.is_none());
    assert!(t.poll(now + Duration::from_secs(4000)).end.is_none());
    let _ = t.disconnected();
}

/// TR-3 (b): an AutoBIN reception without data for ten minutes gives up and tells the sender.
#[test]
fn autobin_receiver_gives_up_after_ten_minutes_without_data() {
    let dir = TempDir::new("ab3b");
    let c = ctx(dir.path(), "DL1ABC");
    let now = Instant::now();
    let min = Duration::from_secs(60);
    let det = Detected {
        kind: Kind::AutoBin,
        header: b"#BIN#99999999#|1#$00000000#big.bin\r".to_vec(),
        rest: Vec::new(),
    };
    let (mut t, out) = start_receive(det.clone(), c.clone(), now);
    assert!(out.end.is_none());
    assert!(t.poll(now + 9 * min).end.is_none());
    // data counts from its arrival
    assert!(t.receive(b"some text of the bulletin\r", now + 9 * min).end.is_none());
    assert!(t.poll(now + 18 * min).end.is_none());
    let out = t.poll(now + 19 * min);
    let end = out.end.clone().expect("ten minutes without data");
    assert_eq!(end.reason, EndReason::Aborted);
    assert!(out.packets().contains(&b"#ABORT#\r".to_vec()), "{:?}", out.actions);
    assert!(t.is_done());
    assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new());
    assert!(t.poll(now + 40 * min).end.is_none());

    let limits = Limits { idle: Duration::from_secs(30), ..Limits::default() };
    let (mut t, _) = start_receive_with(det, c.clone(), limits, now);
    assert!(t.poll(now + Duration::from_secs(29)).end.is_none());
    assert!(t.poll(now + Duration::from_secs(30)).end.is_some());
}

/// A part of the set of `real` (a part file) with other data: header and both CRC lines are
/// valid, the accumulated CRC continues the one over `before`, the data of the parts in front.
fn forged_part(real: &[u8], before: &[u8], seed: u32) -> Vec<u8> {
    let data_start = real.iter().position(|&b| b == 0).unwrap() + 6;
    let len = real.len() - data_start - 18;
    let data = test_data(len, seed);
    let acc = crc32_update(&data, crc32_update(before, 0xFFFF_FFFF));
    let acc_line = format!("{:08X}\n", !acc);
    let crc = crc32_update(acc_line.as_bytes(), crc32_update(&data, 0xFFFF_FFFF));
    [&real[..data_start], &data, acc_line.as_bytes(), format!("{:08X}\n", !crc).as_bytes()].concat()
}

/// TR-6: a forged part of a set (anybody can make one, the header is on the air) does not keep
/// the set from being combined: the parts whose accumulated CRCs fit each other are taken.
#[test]
fn binsplit_forged_part_does_not_block_the_set() {
    let dir = TempDir::new("bs6");
    let src = dir.path().join("archive.zip");
    let data = test_data(3_500, 9);
    portable::fs::write(&src, &data).unwrap();
    let mut pre = Preprocessor::new(&src, Protocol::AutoBin);
    pre.size_per_part = 1;
    pre.temp_dir = dir.path().join("tmp");
    let jobs = pre.prepare().unwrap();
    assert_eq!(jobs.len(), 4);
    let parts: Vec<Vec<u8>> = jobs
        .iter()
        .map(|j| match &j.source {
            Source::File(p) => portable::fs::read(p).unwrap(),
            Source::Memory(_) => unreachable!(),
        })
        .collect();
    // forged parts 2 and 3; the forged part 3 continues the forged part 2
    let forged2 = forged_part(&parts[1], &data[..1024], 77);
    let forged_data2 = &forged2[forged2.len() - 18 - 1024..forged2.len() - 18];
    let forged3 = forged_part(&parts[2], &[&data[..1024], forged_data2].concat(), 78);

    // `last` arrives when the other files are there
    let run = |tag: &str, there: &[(&str, &[u8])], last: &[u8]| {
        let c = ctx(&dir.path().join(tag), "DL1ABC");
        portable::fs::create_dir_all(&c.incomplete_dir).unwrap();
        for (name, bytes) in there {
            portable::fs::write(c.incomplete_dir.join(name), bytes).unwrap();
        }
        let path = c.incomplete_dir.join("last.pxf");
        portable::fs::write(&path, last).unwrap();
        let mut out = Output::default();
        crate::postprocess::execute(&path, b"archive.b0x", &c, None, &mut out);
        let saved: Vec<&PathBuf> = out
            .actions
            .iter()
            .filter_map(|a| if let Action::Saved(p) = a { Some(p) } else { None })
            .collect();
        assert_eq!(saved.len(), 1, "{tag}: {:?}", out.actions);
        assert_eq!(portable::fs::read(saved[0]).unwrap(), data, "{tag}");
        assert_eq!(saved[0].file_name().unwrap(), "archive.zip", "{tag}");
        // the parts are gone, and the forged ones of the combined set with them
        assert_eq!(file_names(&c.incomplete_dir), Vec::<String>::new(), "{tag}");
    };
    // the forged part was there first (and comes first in the folder)
    run(
        "first",
        &[("0.pxf", &forged2), ("a.pxf", &parts[0]), ("b.pxf", &parts[1]), ("c.pxf", &parts[2])],
        &parts[3],
    );
    // the forged part arrives last, when the set is complete
    run(
        "last",
        &[("a.pxf", &parts[0]), ("b.pxf", &parts[1]), ("c.pxf", &parts[2]), ("d.pxf", &parts[3])],
        &forged2,
    );
    // two forged parts that fit each other, but not the last part
    run(
        "chain",
        &[
            ("0.pxf", &forged2),
            ("1.pxf", &forged3),
            ("a.pxf", &parts[0]),
            ("b.pxf", &parts[1]),
            ("c.pxf", &parts[2]),
        ],
        &parts[3],
    );

    // without the real part 2 the set stays as it is
    let c = ctx(&dir.path().join("open"), "DL1ABC");
    portable::fs::create_dir_all(&c.incomplete_dir).unwrap();
    for (name, bytes) in [("0.pxf", &forged2), ("a.pxf", &parts[0]), ("c.pxf", &parts[2])] {
        portable::fs::write(c.incomplete_dir.join(name), bytes).unwrap();
    }
    let path = c.incomplete_dir.join("last.pxf");
    portable::fs::write(&path, &parts[3]).unwrap();
    let mut out = Output::default();
    crate::postprocess::execute(&path, b"archive.b04", &c, None, &mut out);
    assert!(!out.actions.iter().any(|a| matches!(a, Action::Saved(_))), "{:?}", out.actions);
    assert_eq!(file_names(&c.incomplete_dir).len(), 4);
    assert_eq!(file_names(&c.reception_dir), Vec::<String>::new());
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Fuzz: whatever the remote station sends, the receiving machines keep their promises

/// Random and half-valid input into every receiving machine, with fixed seeds (std only).
/// Held throughout: nothing panics; a transfer that reports its end is done; a packet for
/// the link has at most `PACK_LEN` bytes; files appear only in the incomplete and the
/// reception folder; what is on the disk stays within what was fed; a Didadit reception
/// without an INFO block lives neither longer than `Limits::info_wait` nor beyond
/// `Limits::info_bytes`, an AutoBIN reception without data not longer than `Limits::idle`.
mod fuzz {
    use super::*;

    /// xorshift64*.
    struct Rng(u64);

    impl Rng {
        fn new(seed: u64) -> Rng {
            Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }

        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n.max(1) as u64) as usize
        }

        fn chance(&mut self, percent: usize) -> bool {
            self.below(100) < percent
        }

        fn pick<T: Copy>(&mut self, items: &[T]) -> T {
            items[self.below(items.len())]
        }

        fn bytes(&mut self, max: usize) -> Vec<u8> {
            let n = self.below(max + 1);
            (0..n).map(|_| self.next() as u8).collect()
        }

        /// Text with line ends and the characters the protocols react to.
        fn text(&mut self, max: usize) -> Vec<u8> {
            let n = self.below(max + 1);
            (0..n).map(|_| self.pick(b"\r\n #$|+._-\\/:abcXYZ019\x00\xC0\xDB\xE4")).collect()
        }
    }

    /// File names a remote station may announce.
    fn evil_name(rng: &mut Rng) -> Vec<u8> {
        let long = [vec![b'a'; 300], b".bin".to_vec()].concat();
        let umlauts = vec![0xE4; 300];
        let names: [&[u8]; 20] = [
            b"file.bin",
            b"TEST.ZIP",
            b"..\\..\\x",
            b"../../x",
            b"..\\..\\..\\..\\x.txt",
            b"C:\\x.bin",
            b"\\\\server\\share\\x",
            b"/etc/x",
            b"CON",
            b"con.txt",
            b"COM1",
            b"nul .txt",
            b"a\0b.txt",
            b"\0",
            b"",
            b".",
            b"..",
            b"x. ",
            &long,
            &umlauts,
        ];
        let mut name = rng.pick(&names).to_vec();
        if rng.chance(10) {
            name = rng.bytes(40);
            name.retain(|&b| b != b'\r');
        }
        name
    }

    /// A header line of the kind, with its CR.
    fn header(kind: Kind, rng: &mut Rng) -> Vec<u8> {
        let name = evil_name(rng);
        let mut h: Vec<u8> = match kind {
            Kind::Didadit => b"#DIDADIT#".to_vec(),
            Kind::Yapp => return YAPP_START.to_vec(),
            Kind::AutoBin => {
                let len = rng.pick(&[
                    "0",
                    "1",
                    "100",
                    "5000",
                    "5000",
                    "70000",
                    "-1",
                    "x",
                    "2147483647",
                    "",
                ]);
                let mut h = format!("#BIN#{len}").into_bytes();
                if rng.chance(70) {
                    h.extend_from_slice(format!("#|{}", rng.below(70000)).as_bytes());
                }
                if rng.chance(70) {
                    h.extend_from_slice(format!("#${:08X}", rng.next() as u32).as_bytes());
                }
                h.push(b'#');
                h.extend_from_slice(&name);
                h
            }
            Kind::SevenPlus => {
                let part = rng.pick(&["001", "002", "255", "256", "xxx", "-01"]);
                let parts = rng.pick(&["001", "002", "999", "yyy"]);
                let chars = rng.pick(&["0080", "0000", "FFFF", "FFFF", "zzzz", "0400", "4000"]);
                let mut h = format!(" go_7+. {part} of {parts} ").into_bytes();
                h.extend_from_slice(&name);
                h.extend_from_slice(format!(" 0012345 {chars} (7PLUS v2.2)").as_bytes());
                h
            }
            Kind::GoText => {
                let mut h = rng.pick(&[&b" go_text. "[..], b" go_info. "]).to_vec();
                h.extend_from_slice(&name);
                h
            }
        };
        if rng.chance(10) {
            // the prefix alone, or with anything behind it
            h.truncate(rng.pick(&[5usize, 8, 9, 10]).min(h.len()));
            h.extend(rng.bytes(60));
        }
        h.retain(|&b| b != b'\r');
        h.push(b'\r');
        h
    }

    /// What the fuzz knows of the Didadit file it announced.
    #[derive(Default)]
    struct Announced {
        md5: [u8; 16],
        size: i64,
        content: Vec<u8>,
        /// The INFO block, once sent.
        info: Vec<u8>,
        /// Where the DATA blocks in order have got to.
        next: usize,
    }

    /// Offsets a DATA block may carry; those far inside a forged SIZE are refused (TR-2 (b),
    /// see `didadit_forged_size_and_offset_stay_bounded`).
    fn offsets(size: i64) -> Vec<i32> {
        [0, 1, 256, size - 1, size - 100, size, i64::from(i32::MAX), -1]
            .into_iter()
            .filter_map(|o| i32::try_from(o).ok())
            .collect()
    }

    /// Block types other than INFO, DATA and FIN, and some that do not exist.
    const OTHER_IDS: [u16; 12] = {
        use didadit_proto::*;
        [
            BLOCK_START,
            BLOCK_ERR,
            BLOCK_REQ,
            BLOCK_FINACK,
            BLOCK_ECHOREQ,
            BLOCK_ECHOREP,
            BLOCK_ABORT,
            BLOCK_CHAT,
            0,
            8,
            13,
            0xFFFF,
        ]
    };

    /// A Didadit block that fits what was announced, or nearly.
    fn didadit_block(rng: &mut Rng, known: &mut Announced) -> Vec<u8> {
        use didadit_proto::*;
        let md5 = if rng.chance(90) {
            known.md5
        } else {
            rng.next().to_le_bytes().repeat(2).try_into().unwrap()
        };
        // mostly what a sender does next (an unexpected block ends the transfer): INFO,
        // then DATA in order, FIN at the end
        let roll = rng.below(100);
        let id = if known.info.is_empty() {
            if roll < 80 { BLOCK_INFO } else { rng.pick(&OTHER_IDS) }
        } else if roll < 3 {
            return known.info.clone();
        } else if roll < 5 {
            BLOCK_INFO
        } else if known.next >= known.content.len() && roll < 50 {
            BLOCK_FIN
        } else if roll < 83 {
            BLOCK_DATA
        } else if roll < 94 {
            BLOCK_FIN
        } else {
            rng.pick(&OTHER_IDS)
        };
        match id {
            BLOCK_INFO => {
                let size =
                    rng.pick(&[0i64, 1, 100, 3000, 70_000, 2_147_483_647, -1, 4_294_967_296]);
                known.size = size;
                known.content = if (0..=70_000).contains(&size) {
                    test_data(size as usize, 9)
                } else {
                    Vec::new()
                };
                known.md5 = if rng.chance(80) { md5_of(&known.content) } else { md5 };
                let mut s = Vec::new();
                if rng.chance(95) {
                    s.extend_from_slice(b"FILENAME=");
                    s.extend_from_slice(&evil_name(rng));
                    s.push(b'\r');
                }
                if rng.chance(95) {
                    s.extend_from_slice(format!("SIZE={size}\r").as_bytes());
                }
                if rng.chance(95) {
                    let text = md5_to_string(&known.md5);
                    let text = if rng.chance(5) { &text[..20] } else { &text[..] };
                    s.extend_from_slice(format!("MD5={text}\r").as_bytes());
                }
                if rng.chance(90) {
                    let n = rng.pick(&["1750", "0", "256", "16384", "99999", "-1", "x"]);
                    s.extend_from_slice(format!("BLOCKSIZE={n}\r").as_bytes());
                }
                s.extend_from_slice(b"VERSION=0.9.1\r");
                if rng.chance(20) {
                    s.extend(rng.text(40));
                }
                known.next = 0;
                known.info = didadit_encode_block(BLOCK_INFO, &known.md5, &s);
                known.info.clone()
            }
            BLOCK_DATA => {
                let in_order = rng.chance(75) && known.next < known.content.len();
                let offset =
                    if in_order { known.next as i32 } else { rng.pick(&offsets(known.size)) };
                let len = rng.pick(&[0usize, 1, 100, 256, 1750, 1750, 1750]);
                if in_order {
                    known.next += len;
                }
                let from = (offset.max(0) as usize).min(known.content.len());
                let to = (from + len).min(known.content.len());
                let mut bytes = known.content[from..to].to_vec();
                if rng.chance(30) {
                    bytes = rng.bytes(len);
                }
                let claimed = if rng.chance(10) { rng.next() as u16 } else { bytes.len() as u16 };
                let mut d = offset.to_le_bytes().to_vec();
                d.extend_from_slice(&claimed.to_le_bytes());
                d.extend_from_slice(&bytes);
                didadit_encode_block(BLOCK_DATA, &md5, &d)
            }
            id => {
                let data = match rng.below(3) {
                    0 => Vec::new(),
                    1 => rng.text(60),
                    _ => rng.bytes(60),
                };
                didadit_encode_block(id, &md5, &data)
            }
        }
    }

    /// A YAPP packet as a sender sends it next, or nearly.
    fn yapp_packet(rng: &mut Rng, known: &mut Announced) -> Vec<u8> {
        let packet = |control: u8, content: &[u8]| {
            let mut p = vec![control, content.len() as u8];
            p.extend_from_slice(content);
            p
        };
        let checksum = known.md5[0] == 1;
        match rng.below(100) {
            0..90 if known.info.is_empty() => {
                known.size = rng.pick(&[0, 1, 700, 700, 700, 3000, i64::from(i32::MAX), -1]);
                let mut name = evil_name(rng);
                name.truncate(200);
                let mut h = [&name[..], format!("\0{}\0", known.size).as_bytes()].concat();
                known.md5[0] = u8::from(rng.chance(50));
                if known.md5[0] == 1 {
                    h.extend_from_slice(b"5A3B1C2D\0");
                }
                known.content = test_data(known.size.clamp(0, 5000) as usize, 11);
                known.next = 0;
                known.info = vec![1];
                packet(1, &h)
            }
            0..80 if known.next < known.content.len() => {
                let n = rng.pick(&[1usize, 100, 250]).min(known.content.len() - known.next);
                let data = known.content[known.next..known.next + n].to_vec();
                known.next += n;
                let mut p = packet(2, &data);
                if checksum {
                    p.push(data.iter().fold(0, |s: u8, &b| s.wrapping_add(b)));
                }
                p
            }
            0..80 => {
                known.info.clear();
                vec![3, 1]
            }
            80..88 => vec![4, 1],
            88..91 => vec![5, 1],
            91..94 => vec![6, rng.below(8) as u8],
            94..96 => packet(0x10, &rng.text(60)),
            96..98 => packet(0x15, b"no"),
            _ => packet(0x18, b"stop"),
        }
    }

    /// Input the machine of `kind` understands, or nearly.
    fn structured(kind: Kind, rng: &mut Rng, known: &mut Announced) -> Vec<u8> {
        let lines: &[&[u8]] = match kind {
            Kind::Didadit => {
                let mut block = didadit_block(rng, known);
                match rng.below(20) {
                    // two blocks sharing a FEND, a block cut off, a block with a wrong CRC
                    0 => block.extend(didadit_block(rng, known).split_off(1)),
                    1 => block.truncate(rng.below(block.len())),
                    2 => {
                        let i = rng.below(block.len());
                        block[i] ^= 1 << rng.below(8);
                    }
                    _ => {}
                }
                return block;
            }
            Kind::Yapp => return yapp_packet(rng, known),
            Kind::AutoBin => &[b"#ABORT#\r", b"#OK#\r", b"#NO#\r", b"#BIN#5#\r", b"SP\\-hello\r"],
            Kind::SevenPlus => &[
                b" stop_7+. (TEST.ZIP/01) [0123456789AB]\r",
                b" stop_7+.\r",
                b" stop_7+. ",
                b"0123456789012345678901234567890123456789012345678901234567890123456789\r",
                b"#ABORT#\r",
            ],
            Kind::GoText => &[
                b" stop_text.\r",
                b" stop_info.\r",
                b" stop_text. ",
                b"a line of text\r",
                b"a line with \x1B[2J and \x07\r",
                b"#ABORT#\r",
            ],
        };
        let mut out = rng.pick(lines).to_vec();
        if rng.chance(20) {
            out.extend(rng.text(30));
        }
        out
    }

    /// The files below `dir` with their sizes, paths relative to `dir` with `/`.
    fn files_below(dir: &Path, prefix: &str, out: &mut Vec<(String, u64)>) {
        let Ok(entries) = portable::fs::read_dir(dir) else { return };
        for e in entries {
            let e = e.unwrap();
            let name = format!("{prefix}{}", e.file_name().to_string_lossy());
            let meta = e.metadata().unwrap();
            if meta.is_dir() {
                files_below(&e.path(), &format!("{name}/"), out);
            } else {
                out.push((name, meta.len()));
            }
        }
    }

    /// One run: the machines of `kind` one after the other, `steps` steps in all.
    struct Run {
        kind: Kind,
        seed: u64,
        dir: TempDir,
        ctx: Context,
        /// The files in memory; `None`: on disk.
        mem: Option<MemStorage>,
        now: Instant,
        /// Bytes handed to the machines.
        fed: u64,
        step: usize,
        /// Transfers ended, and files reported as saved.
        ends: std::cell::Cell<usize>,
        saved: std::cell::Cell<usize>,
        /// Transfers the timer ended.
        timeouts: usize,
        /// The running transfer: when it started, when it last got data, the bytes it got,
        /// and whether it answered an INFO block with START (Didadit).
        started: Instant,
        last_data: Instant,
        fed_here: usize,
        accepted: std::cell::Cell<bool>,
    }

    impl Run {
        fn new(kind: Kind, seed: u64, in_memory: bool) -> Run {
            let dir = TempDir::new("fuzz");
            // three folders down: a name with `..\..\` stays inside the temporary folder and
            // is seen there
            let root = dir.path().join("a").join("b").join("c");
            let ctx = ctx(&root, "DL1ABC");
            let mem = in_memory.then(|| MemStorage::new(&ctx));
            let (ends, saved, accepted) = Default::default();
            let now = Instant::now();
            Run {
                kind,
                seed,
                dir,
                ctx,
                mem,
                now,
                fed: 0,
                step: 0,
                ends,
                saved,
                timeouts: 0,
                started: now,
                last_data: now,
                fed_here: 0,
                accepted,
            }
        }

        fn at(&self) -> String {
            format!("{:?}, seed {}, step {}", self.kind, self.seed, self.step)
        }

        /// The promises of one step; whether the transfer ended.
        fn check(&self, out: &Output, t: &dyn Transfer) -> bool {
            for a in &out.actions {
                match a {
                    Action::Send(p) => {
                        assert!(p.len() <= PACK_LEN, "{}: packet of {} bytes", self.at(), p.len())
                    }
                    Action::Saved(p) => {
                        assert_eq!(
                            p.parent(),
                            Some(self.ctx.reception_dir.as_path()),
                            "{}: saved {p:?}",
                            self.at()
                        );
                        let there = match &self.mem {
                            Some(m) => m.is_file(p),
                            None => p.is_file(),
                        };
                        assert!(there, "{}: saved {p:?}, no such file", self.at());
                        self.saved.set(self.saved.get() + 1);
                    }
                    _ => {}
                }
            }
            if blocks_of(out).iter().any(|b| b.id == didadit_proto::BLOCK_START) {
                self.accepted.set(true);
            }
            if out.end.is_some() {
                assert!(t.is_done(), "{}: ended, but not done", self.at());
                self.ends.set(self.ends.get() + 1);
            }
            out.end.is_some()
        }

        /// The promises of a transfer that goes on: it does not wait without end for a file
        /// that a line in a text announced.
        fn check_waiting(&self) {
            let limits = Limits::default();
            let at = self.at();
            match self.kind {
                Kind::Didadit if !self.accepted.get() => {
                    let waited = self.now - self.started;
                    assert!(waited < limits.info_wait, "{at}: {waited:?} without INFO block");
                    let n = self.fed_here;
                    assert!(n <= limits.info_bytes, "{at}: {n} bytes without INFO block");
                }
                Kind::AutoBin | Kind::Yapp => {
                    let idle = self.now - self.last_data;
                    assert!(idle < limits.idle, "{at}: {idle:?} without data");
                }
                _ => {}
            }
        }

        /// Files only in the two folders of the context, and no more than was fed.
        fn check_files(&self) {
            let mut files = Vec::new();
            match &self.mem {
                Some(m) => {
                    for (p, len) in m.files() {
                        let rel = p.strip_prefix(self.dir.path()).expect("below the folder");
                        let parts: Vec<_> =
                            rel.components().map(|c| c.as_os_str().to_string_lossy()).collect();
                        files.push((parts.join("/"), len));
                    }
                }
                None => files_below(self.dir.path(), "", &mut files),
            }
            let mut total = 0;
            for (name, len) in &files {
                let inside = ["a/b/c/incomplete/", "a/b/c/reception/"]
                    .iter()
                    .any(|d| name.strip_prefix(d).is_some_and(|rest| !rest.contains('/')));
                assert!(inside, "{}: file {name} outside the folders", self.at());
                total += len;
            }
            // (line ends become CR LF, index files and header lines come on top)
            let bound = 2 * self.fed + (2 << 20);
            assert!(total <= bound, "{}: {total} bytes on disk, {} fed", self.at(), self.fed);
            // what was received is checked: away with it, the folder stays small (partial
            // files stay, a later transfer may take them up)
            for (name, _) in files.iter().filter(|f| f.0.starts_with("a/b/c/reception/")) {
                let p = self.dir.path().join(name);
                match &self.mem {
                    Some(m) => m.remove(&p),
                    None => {
                        let _ = portable::fs::remove_file(p);
                    }
                }
            }
        }

        fn run(&mut self, steps: usize) {
            let mut rng = Rng::new(self.seed ^ ((self.kind as u64 + 1) << 32));
            let mut known = Announced::default();
            let mut transfer: Option<Box<dyn Transfer>> = None;
            // work a transfer asked for, done at a later step
            let mut work: Option<Work> = None;
            while self.step < steps {
                self.step += 1;
                let Some(t) = transfer.as_mut() else {
                    let header = header(self.kind, &mut rng);
                    let rest = if rng.chance(30) { rng.text(40) } else { Vec::new() };
                    self.fed += (header.len() + rest.len()) as u64;
                    (self.started, self.last_data) = (self.now, self.now);
                    self.fed_here = rest.len();
                    self.accepted.set(false);
                    // (the kind the header says, as the connection starts it)
                    let kind = detect_line(&header).unwrap_or(self.kind);
                    let det = Detected { kind, header, rest };
                    let (c, limits) = (self.ctx.clone(), Limits::default());
                    let (t, mut out) = match &self.mem {
                        Some(m) => start_receive_in(det, c, limits, m.clone(), self.now),
                        None => start_receive(det, c, self.now),
                    };
                    known = Announced::default();
                    work = out.work.take();
                    if !self.check(&out, t.as_ref()) {
                        self.check_waiting();
                        transfer = Some(t);
                    } else {
                        self.check_files();
                    }
                    continue;
                };
                // the work asked for (the MD5 of a Didadit file, storing a file) is done
                // sometimes at once, sometimes after other events
                let working = work.is_some() && rng.chance(50);
                let mut polled = false;
                let mut out = match rng.below(100) {
                    _ if working => t.work_done(work.take().expect("work").run(), self.now),
                    0..35 => {
                        let data = if rng.chance(50) { rng.bytes(300) } else { rng.text(300) };
                        self.fed += data.len() as u64;
                        self.fed_here += data.len();
                        self.last_data = self.now;
                        t.receive(&data, self.now)
                    }
                    35..78 => {
                        // as the link delivers it: in packets
                        let data = structured(self.kind, &mut rng, &mut known);
                        self.fed += data.len() as u64;
                        self.fed_here += data.len();
                        self.last_data = self.now;
                        let mut out = Output::default();
                        for packet in data.chunks(PACK_LEN) {
                            out = t.receive(packet, self.now);
                            if let Some(w) = out.work.take() {
                                assert!(work.is_none(), "{}: work asked for twice", self.at());
                                work = Some(w);
                            }
                            if self.check(&out, t.as_ref()) {
                                break;
                            }
                        }
                        out
                    }
                    78..86 if t.wants_send_ready() => t.send_ready(self.now),
                    78..92 => {
                        // mostly the timer of the connection, sometimes a long silence
                        let secs = rng.pick(&[1, 1, 1, 1, 1, 1, 20, 45, 200, 400]);
                        self.now += Duration::from_secs(secs);
                        polled = true;
                        t.poll(self.now)
                    }
                    92..98 => t.user_text(&rng.text(80)).unwrap_or_default(),
                    98 => t.cancel(),
                    _ => t.disconnected(),
                };
                let _ = (t.progress(), t.file_name(), t.shows_progress());
                if let Some(w) = out.work.take() {
                    assert!(work.is_none(), "{}: work asked for twice", self.at());
                    work = Some(w);
                }
                if self.check(&out, t.as_ref()) {
                    transfer = None;
                    work = None;
                    self.timeouts += usize::from(polled);
                    self.check_files();
                } else {
                    self.check_waiting();
                }
            }
            // the connection goes away with a transfer running
            if let Some(mut t) = transfer {
                let out = t.disconnected();
                self.check(&out, t.as_ref());
            }
            self.check_files();
        }
    }

    /// 2000 steps per seed, the files in memory, and once on disk; the fuzz has to reach the
    /// end of transfers, the good one too.
    fn fuzz_receiver(kind: Kind) {
        let started = Instant::now();
        let (mut ends, mut saved, mut timeouts) = (0, 0, 0);
        for seed in 1..=4 {
            let mut run = Run::new(kind, seed, seed != 4);
            run.run(2000);
            ends += run.ends.get();
            saved += run.saved.get();
            timeouts += run.timeouts;
        }
        let took = started.elapsed();
        eprintln!("{kind:?}: {ends} transfers, {saved} saved, {timeouts} timeouts, {took:?}");
        assert!(ends >= 30 && saved >= 1, "{kind:?}: {ends} transfers, {saved} saved");
        // the machines with a timeout run into it
        let has_timeout = matches!(kind, Kind::AutoBin | Kind::Didadit | Kind::Yapp);
        assert_eq!(timeouts > 0, has_timeout, "{kind:?}: {timeouts} timeouts");
    }

    #[test]
    fn autobin_receiver_keeps_its_promises_on_any_input() {
        fuzz_receiver(Kind::AutoBin);
    }

    #[test]
    fn didadit_receiver_keeps_its_promises_on_any_input() {
        fuzz_receiver(Kind::Didadit);
    }

    #[test]
    fn yapp_receiver_keeps_its_promises_on_any_input() {
        fuzz_receiver(Kind::Yapp);
    }

    #[test]
    fn seven_plus_receiver_keeps_its_promises_on_any_input() {
        fuzz_receiver(Kind::SevenPlus);
    }

    #[test]
    fn gotext_receiver_keeps_its_promises_on_any_input() {
        fuzz_receiver(Kind::GoText);
    }

    /// TR-2 (b): an INFO block with a forged SIZE and one DATA block near its end. The
    /// partial file must stay within what was received plus a bound.
    #[test]
    fn didadit_forged_size_and_offset_stay_bounded() {
        let dir = TempDir::new("fuzz-tr2");
        let c = ctx(dir.path(), "DL1ABC");
        let now = Instant::now();
        let md5 = [7u8; 16];
        let mut t = didadit_receiver(&c);
        let mut fed = 0;
        for block in [
            didadit_info("big.bin", 2_147_483_647, &md5),
            didadit_data(&md5, 2_147_483_000, &[b'x'; 100]),
        ] {
            fed += block.len() as u64;
            let _ = t.receive(&block, now);
        }
        let _ = t.disconnected();
        let mut files = Vec::new();
        files_below(dir.path(), "", &mut files);
        let total: u64 = files.iter().map(|f| f.1).sum();
        assert!(total <= fed + 64 * 1750, "{total} bytes on disk after {fed} bytes: {files:?}");
    }

    /// Takes a packet on its way: mostly the oldest, sometimes a later one.
    fn take(queue: &mut VecDeque<Vec<u8>>, rng: &mut Rng, reorder: usize) -> Option<Vec<u8>> {
        let i = if rng.chance(reorder) { rng.below(queue.len().min(4)) } else { 0 };
        queue.remove(i)
    }

    /// Didadit from A to B over a link that loses packets and delivers them out of order
    /// (no AX.25 link does, a broken node may): the file arrives as it was sent or is not
    /// reported as saved.
    #[test]
    fn didadit_pair_with_loss_and_reordering() {
        let mut finished = 0;
        for seed in 1..=24u64 {
            let mut rng = Rng::new(seed);
            let (loss, reorder) = (rng.pick(&[0usize, 1, 3, 10]), rng.pick(&[0usize, 5, 20]));
            let dir = TempDir::new("fuzz-pair");
            let src = dir.path().join("source.bin");
            let data = test_data(rng.pick(&[0usize, 1, 1750, 6000, 20_000]), seed as u32);
            portable::fs::write(&src, &data).unwrap();
            let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
            let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
            start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
            let mut now = Instant::now();
            let mut idle = 0;
            for _ in 0..4000 {
                now += Duration::from_millis(10);
                if let Some(p) = take(&mut b.inbound, &mut rng, reorder) {
                    if !rng.chance(loss) {
                        let out = b.deliver(p, now);
                        a.inbound.extend(out);
                    }
                } else if let Some(p) = take(&mut a.inbound, &mut rng, reorder) {
                    if !rng.chance(loss) {
                        let out = a.deliver(p, now);
                        b.inbound.extend(out);
                    }
                } else if let Some(packets) = try_send(&mut a, now) {
                    idle = if packets.is_empty() { idle + 1 } else { 0 };
                    b.inbound.extend(packets);
                } else if let Some(packets) = try_send(&mut b, now) {
                    idle = if packets.is_empty() { idle + 1 } else { 0 };
                    a.inbound.extend(packets);
                } else {
                    break;
                }
                // (a side that wants to send and has nothing: both wait for a lost packet)
                if idle > 50 {
                    break;
                }
            }
            let at = format!("seed {seed}, loss {loss} %, reordering {reorder} %");
            assert!(b.saved.len() <= 1, "{at}: saved {:?}", b.saved);
            for saved in &b.saved {
                assert_eq!(portable::fs::read(saved).unwrap(), data, "{at}: another file saved");
                finished += 1;
            }
            if loss == 0 && reorder == 0 {
                assert_eq!(b.saved.len(), 1, "{at}: nothing lost, nothing saved");
            }
        }
        assert!(finished >= 6, "only {finished} of 24 transfers arrived");
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// The order of the actions

/// The actions of every protocol, in order, for each way a transfer ends, compared with
/// `tests/action_sequences.txt` (`PAXON_BLESS=1` rewrites it). The order is what the user sees
/// and, for what goes out, what the remote station gets.
mod sequences {
    use super::*;
    use crate::didadit_proto::*;

    /// Bytes as text: printable ASCII as it is, the rest escaped; long data only by its length.
    pub fn esc(b: &[u8]) -> String {
        if b.len() > 64 {
            return format!("<{} bytes>", b.len());
        }
        let mut s = String::from("\"");
        for &c in b {
            match c {
                b'\r' => s.push_str("\\r"),
                b'\n' => s.push_str("\\n"),
                b'"' | b'\\' => {
                    s.push('\\');
                    s.push(c as char);
                }
                0x20..=0x7E => s.push(c as char),
                _ => s.push_str(&format!("\\x{c:02X}")),
            }
        }
        s.push('"');
        s
    }

    /// A Didadit block in one packet: its type and what of it does not depend on the time.
    fn block(p: &[u8]) -> Option<String> {
        if p.len() < 2 || p[0] != 0xC0 || p[p.len() - 1] != 0xC0 {
            return None;
        }
        let b = didadit_decode_block(&p[1..p.len() - 1])?;
        let name = match b.id {
            BLOCK_INFO => return Some("block INFO".into()),
            BLOCK_DATA if b.data.len() >= 6 => {
                let off = i32::from_le_bytes([b.data[0], b.data[1], b.data[2], b.data[3]]);
                return Some(format!("block DATA {off} +{}", b.data.len() - 6));
            }
            BLOCK_START => "START",
            BLOCK_ERR => "ERR",
            BLOCK_FIN => "FIN",
            BLOCK_REQ => "REQ",
            BLOCK_FINACK => "FINACK",
            BLOCK_ABORT => "ABORT",
            BLOCK_CHAT => "CHAT",
            BLOCK_ECHOREQ => "ECHOREQ",
            BLOCK_ECHOREP => "ECHOREP",
            _ => "?",
        };
        Some(format!("block {name} {}", esc(&b.data)))
    }

    /// Bytes sent: an AutoBin header without its date (local time), a Didadit block by type.
    fn sent(p: &[u8]) -> String {
        if let Some(b) = block(p) {
            return b;
        }
        // (the header of YAPP without its date, in local time)
        if p.starts_with(&[1]) && p.len() > 11 {
            return format!("YAPP header {}", esc(&p[2..p.len() - 9]));
        }
        if p.starts_with(b"#BIN#") {
            let h = parse_autobin_header(p);
            // (the CRC of a BinSplit part covers its date, in local time)
            let crc = if h.crc.is_some() { "crc" } else { "no crc" };
            return format!("#BIN# {} {crc} {}", h.length, esc(&h.file_name));
        }
        esc(p)
    }

    /// A notice with the paths below `root` as `<root>/...`.
    fn notice(n: &Notice, root: &Path) -> String {
        let s = format!("{n:?}");
        let r = format!("{root:?}");
        let r = &r[1..r.len() - 1];
        s.replace(r, "<root>").replace("\\\\", "/")
    }

    pub fn describe(a: &Action, root: &Path) -> String {
        match a {
            Action::Send(p) => format!("Send {}", sent(p)),
            Action::SendText { text, echo } => format!("SendText {} echo {echo}", sent(text)),
            Action::SendNotice { notice: n, new_line } => {
                format!("SendNotice {} new_line {new_line}", notice(n, root))
            }
            Action::ShowSent(b) => format!("ShowSent {}", sent(b)),
            Action::ShowReceived(b) => format!("ShowReceived {}", esc(b)),
            Action::Prompt(n) => format!("Prompt {}", notice(n, root)),
            Action::Progress { done, total } => format!("Progress {done}/{total}"),
            Action::Baudrate(b) => format!("Baudrate {b}"),
            Action::Sound(s) => format!("Sound {s:?}"),
            Action::Saved(p) => {
                format!("Saved {}", p.file_name().unwrap_or_default().to_string_lossy())
            }
        }
    }

    /// One scenario: a sender A and a receiver B, both terminals or not.
    struct Scene {
        dir: TempDir,
        a: Side,
        b: Side,
    }

    impl Scene {
        fn new(terminal: bool) -> Scene {
            let dir = TempDir::new("seq");
            let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
            let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
            a.ctx.remote_terminal = terminal;
            b.ctx.remote_terminal = terminal;
            Scene { dir, a, b }
        }

        /// A file of `n` bytes to send.
        fn file(&self, name: &str, n: usize) -> PathBuf {
            let p = self.dir.path().join(name);
            portable::fs::write(&p, test_data(n, 21)).unwrap();
            p
        }

        fn send(&mut self, job: SendJob) {
            start_sender(&mut self.a, &mut self.b, job);
        }

        fn pump(&mut self, steps: usize) {
            pump(&mut self.a, &mut self.b, |_, _| false, steps);
        }

        /// Hands B a packet as received; its answers go to A.
        fn give_b(&mut self, packet: &[u8]) {
            let out = self.b.deliver(packet.to_vec(), Instant::now());
            self.a.inbound.extend(out);
        }

        fn give_a(&mut self, packet: &[u8]) {
            let out = self.a.deliver(packet.to_vec(), Instant::now());
            self.b.inbound.extend(out);
        }

        fn cancel_a(&mut self) {
            let o = self.a.transfer.as_mut().expect("A runs").cancel();
            let p = self.a.apply(o);
            self.b.inbound.extend(p);
        }

        fn cancel_b(&mut self) {
            let o = self.b.transfer.as_mut().expect("B runs").cancel();
            let p = self.b.apply(o);
            self.a.inbound.extend(p);
        }

        fn disconnect(&mut self) {
            for s in [&mut self.a, &mut self.b] {
                if let Some(t) = s.transfer.as_mut() {
                    let o = t.disconnected();
                    s.apply(o);
                }
            }
        }

        fn write(self, title: &str, out: &mut String) {
            for (side, s) in [("A", &self.a), ("B", &self.b)] {
                if s.log.is_empty() {
                    continue;
                }
                out.push_str(&format!("== {title}: {side}\n"));
                for l in &s.log {
                    out.push_str(l);
                    out.push('\n');
                }
            }
            out.push('\n');
        }
    }

    /// The scenarios with the remote station a terminal or not.
    fn scenarios(terminal: bool, out: &mut String) {
        let t = if terminal { "terminal" } else { "console" };

        // AutoBin
        let mut s = Scene::new(terminal);
        let mut job = SendJob::new(s.file("pic.jpg", 600), Protocol::AutoBin);
        job.text_before = text_before(b"before");
        job.text_after = text_after(b"after");
        s.send(job);
        s.pump(10_000);
        s.write(&format!("autobin finished, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(b"#BIN#5#|1#x.txt\r");
        s.give_b(b"hello");
        s.write(&format!("autobin crc error, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(b"#BIN#5#x.txt\rhello");
        s.write(&format!("autobin without crc, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("pic.jpg", 2000), Protocol::AutoBin));
        s.pump(4);
        s.cancel_a();
        s.pump(10_000);
        s.write(&format!("autobin cancelled by the sender, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("pic.jpg", 2000), Protocol::AutoBin));
        s.pump(4);
        s.cancel_b();
        s.pump(10_000);
        s.write(&format!("autobin cancelled by the receiver, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("pic.jpg", 2000), Protocol::AutoBin));
        s.b.inbound.clear();
        s.give_a(b"#NO#\r");
        s.write(&format!("autobin refused, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("pic.jpg", 2000), Protocol::AutoBin));
        s.pump(4);
        s.disconnect();
        s.write(&format!("autobin disconnected, {t}"), out);

        // Didadit
        let mut s = Scene::new(terminal);
        let mut job = SendJob::new(s.file("data.bin", 3000), Protocol::Didadit);
        job.text_after = text_after(b"after");
        s.send(job);
        s.pump(10_000);
        s.write(&format!("didadit finished, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 6000), Protocol::Didadit));
        s.pump(6);
        s.cancel_a();
        s.pump(10_000);
        s.write(&format!("didadit cancelled by the sender, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 6000), Protocol::Didadit));
        s.pump(6);
        s.cancel_b();
        s.pump(10_000);
        s.write(&format!("didadit cancelled by the receiver, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 6000), Protocol::Didadit));
        s.pump(6);
        s.disconnect();
        s.write(&format!("didadit disconnected, {t}"), out);

        // an INFO block without MD5: error 202 ends both
        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 100), Protocol::Didadit));
        s.b.inbound.clear();
        s.give_b(b"#DIDADIT#\r");
        let info = didadit_encode_block(BLOCK_INFO, &[0; 16], b"FILENAME=x\rSIZE=1\r");
        s.give_b(&info);
        s.pump(10_000);
        s.write(&format!("didadit error, {t}"), out);

        // a file that does not match its MD5
        let mut s = Scene::new(terminal);
        s.give_b(b"#DIDADIT#\r");
        s.give_b(&didadit_info("x.bin", 3, &[1; 16]));
        s.give_b(&didadit_data(&[1; 16], 0, b"abc"));
        s.give_b(&didadit_encode_block(BLOCK_FIN, &[1; 16], b""));
        s.b.run_work(Instant::now());
        s.write(&format!("didadit md5 error, {t}"), out);

        // YAPP
        let mut s = Scene::new(terminal);
        let mut job = SendJob::new(s.file("data.bin", 600), Protocol::Yapp);
        job.text_before = text_before(b"yput data.bin");
        job.text_after = text_after(b"after");
        s.send(job);
        s.pump(10_000);
        s.write(&format!("yapp finished, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 6000), Protocol::Yapp));
        s.pump(8);
        s.cancel_a();
        s.pump(10_000);
        s.write(&format!("yapp cancelled by the sender, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 6000), Protocol::Yapp));
        s.pump(8);
        s.cancel_b();
        s.pump(10_000);
        s.write(&format!("yapp cancelled by the receiver, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("data.bin", 6000), Protocol::Yapp));
        s.b.inbound.clear();
        s.give_a(b"\x06\x01");
        s.give_a(b"\x15\x04Full");
        s.write(&format!("yapp refused, {t}"), out);

        // Text
        let mut s = Scene::new(terminal);
        let mut job = SendJob::new(s.file("msg.txt", 700), Protocol::Text);
        job.text_after = text_after(b"/EX");
        s.send(job);
        s.pump(10_000);
        s.write(&format!("text finished, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("msg.txt", 700), Protocol::Text));
        s.pump(2);
        s.cancel_a();
        s.write(&format!("text cancelled, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("msg.txt", 700), Protocol::Text));
        s.pump(2);
        s.give_a(b"#ABORT#\r");
        s.write(&format!("text aborted, {t}"), out);

        let mut s = Scene::new(terminal);
        s.send(SendJob::new(s.file("msg.txt", 700), Protocol::Text));
        s.pump(2);
        s.disconnect();
        s.write(&format!("text disconnected, {t}"), out);

        // 7Plus and GoText
        let header = b" go_7+. 001 of 002 TEST.ZIP     0012345 0080 (7PLUS v2.2)\r";
        let mut s = Scene::new(terminal);
        s.give_b(header);
        let line = [code_line(1), b"\r".to_vec()].concat();
        s.give_b(&[&line[..], &line, b" stop_7+. (TEST.P01/02)\rtext\r"].concat());
        s.write(&format!("7plus finished, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(header);
        s.give_b(&line);
        s.cancel_b();
        s.write(&format!("7plus cancelled, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(header);
        s.give_b(&line.repeat(20));
        s.write(&format!("7plus aborted, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(header);
        s.give_b(&[&line[..], b"broken off\rprompt>\rtext\r"].concat());
        s.write(&format!("7plus broken off, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(header);
        s.give_b(&line);
        s.disconnect();
        s.write(&format!("7plus disconnected, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(b" go_text. notes.txt\r");
        s.give_b(b"first\rsecond\r stop_text.\rrest");
        s.write(&format!("gotext finished, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(b" go_text. notes.txt\r");
        s.give_b(b"first\r");
        s.cancel_b();
        s.write(&format!("gotext cancelled, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(b" go_text. notes.txt\r");
        let limits = Limits { text_file: 10, ..Limits::default() };
        s.b.transfer.as_mut().unwrap().set_limits(limits);
        s.give_b(b"first\rsecond\r");
        s.write(&format!("gotext aborted, {t}"), out);

        let mut s = Scene::new(terminal);
        s.give_b(b" go_text. notes.txt\r");
        s.give_b(b"first\r");
        s.disconnect();
        s.write(&format!("gotext disconnected, {t}"), out);

        // BinSplit parts over AutoBin: the report of each part
        let mut s = Scene::new(terminal);
        let mut pre = Preprocessor::new(s.file("archive.zip", 1500), Protocol::AutoBin);
        pre.size_per_part = 1;
        pre.temp_dir = s.dir.path().join("tmp");
        for job in pre.prepare().unwrap() {
            s.send(job);
            s.pump(10_000);
        }
        s.write(&format!("binsplit, {t}"), out);
    }

    #[test]
    fn action_sequences_per_end_and_protocol() {
        let mut got = String::new();
        scenarios(false, &mut got);
        scenarios(true, &mut got);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/action_sequences.txt");
        if std::env::var_os("PAXON_BLESS").is_some() {
            portable::fs::create_dir_all(path.parent().unwrap()).unwrap();
            portable::fs::write(&path, &got).unwrap();
            return;
        }
        let want = portable::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        if want != got {
            let (w, g): (Vec<_>, Vec<_>) = (want.lines().collect(), got.lines().collect());
            let i = w.iter().zip(&g).position(|(a, b)| a != b).unwrap_or(w.len().min(g.len()));
            let from = i.saturating_sub(8);
            panic!(
                "action sequences differ at line {}:\nwant:\n{}\ngot:\n{}",
                i + 1,
                w[from..(i + 3).min(w.len())].join("\n"),
                g[from..(i + 3).min(g.len())].join("\n")
            );
        }
    }
}
