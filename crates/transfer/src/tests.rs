//! Round trips sender to receiver over a simulated link, with temporary folders.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ctx(root: &Path, call: &str) -> Context {
    Context {
        call: call.into(),
        remote_terminal: false,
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
    detector: Detector,
    inbound: VecDeque<Vec<u8>>,
    text: Vec<u8>,
    prompts: Vec<String>,
    saved: Vec<PathBuf>,
    ends: Vec<End>,
    sounds: Vec<Sound>,
    sent: Vec<Vec<u8>>,
}

impl Side {
    fn new(ctx: Context) -> Self {
        Self {
            ctx,
            transfer: None,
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
    fn apply(&mut self, out: Output) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        for a in out.actions {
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
            self.transfer = None;
            self.detector.reset();
            let left = end.leftover.clone();
            self.ends.push(end);
            if !left.is_empty() {
                self.inbound.push_front(left);
            }
        }
        self.sent.extend(packets.iter().cloned());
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
    let packets = x.apply(out);
    if packets.is_empty() {
        // work in a thread (the MD5 of a received file)
        std::thread::sleep(Duration::from_millis(1));
    }
    Some(packets)
}

fn start_sender(a: &mut Side, b: &mut Side, job: SendJob) {
    let (t, out) = start_send(job, a.ctx.clone()).unwrap();
    a.transfer = Some(t);
    let p = a.apply(out);
    b.inbound.extend(p);
}

fn only_file(dir: &Path) -> PathBuf {
    let v: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(v.len(), 1, "{v:?}");
    v[0].clone()
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Didadit

#[test]
fn didadit_round_trip() {
    let dir = TempDir::new("did");
    let src = dir.path().join("source.bin");
    let data = test_data(10_000, 1);
    std::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends.len(), 1);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(b.saved.len(), 1);
    assert_eq!(b.saved[0].file_name().unwrap(), "source.bin");
    assert_eq!(std::fs::read(&b.saved[0]).unwrap(), data);
    // Nothing left in the incomplete folder, no index file.
    assert_eq!(std::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);
    assert!(a.sounds.contains(&Sound::Success) && b.sounds.contains(&Sound::Success));
}

#[test]
fn didadit_wire_format() {
    let dir = TempDir::new("didw");
    let src = dir.path().join("a b.txt");
    std::fs::write(&src, b"hello").unwrap();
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
    std::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    // Lose some packets of the first pass of DATA blocks.
    pump(&mut a, &mut b, |n, _| matches!(n, 5 | 17 | 18 | 40), 20_000);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(std::fs::read(&b.saved[0]).unwrap(), data);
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
    std::fs::write(&src, &data).unwrap();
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
    let index: Vec<_> = std::fs::read_dir(&b.ctx.incomplete_dir)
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
    assert_eq!(std::fs::read(b.saved.last().unwrap()).unwrap(), data);
    assert_eq!(std::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);
}

#[test]
fn didadit_resume_needs_same_call() {
    let dir = TempDir::new("didc");
    let src = dir.path().join("f.bin");
    let data = test_data(8_000, 4);
    std::fs::write(&src, &data).unwrap();
    let b_root = dir.path().join("b");
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&b_root, "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a, &mut b, |_, _| false, 8);
    let o = b.transfer.as_mut().unwrap().disconnected();
    b.apply(o);
    // Another station sends the same file: its own partial file, from 0.
    let mut a2 = Side::new(ctx(&dir.path().join("a2"), "DB0XY"));
    let mut b2 = Side::new(ctx(&b_root, "DL9ZZZ"));
    start_sender(&mut a2, &mut b2, SendJob::new(&src, Protocol::Didadit));
    pump(&mut a2, &mut b2, |_, _| false, 10_000);
    assert_eq!(b2.ends[0].reason, EndReason::Finished);
    assert_eq!(std::fs::read(&b2.saved[0]).unwrap(), data);
    // The partial file of the first station is still there.
    let names: Vec<_> = std::fs::read_dir(&b.ctx.incomplete_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(names.iter().any(|n| n.ends_with("_DL1ABC.pxf")), "{names:?}");
}

#[test]
fn didadit_cancel_by_receiver() {
    let dir = TempDir::new("didx");
    let src = dir.path().join("c.bin");
    std::fs::write(&src, test_data(20_000, 5)).unwrap();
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
    assert!(a.prompts.iter().any(|p| p.contains("Didadit-Senden abgebrochen")));
}

#[test]
fn didadit_chat_and_echo() {
    let dir = TempDir::new("didch");
    let src = dir.path().join("c.bin");
    std::fs::write(&src, test_data(5_000, 6)).unwrap();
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
    std::fs::write(&src, test_data(3_000, 8)).unwrap();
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
    std::fs::write(&src, test_data(2_000, 11)).unwrap();
    let t = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    std::fs::OpenOptions::new().write(true).open(&src).unwrap().set_modified(t).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    start_sender(&mut a, &mut b, SendJob::new(&src, Protocol::AutoBin));
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    let got = std::fs::metadata(&b.saved[0]).unwrap().modified().unwrap();
    let diff = t.duration_since(got).unwrap_or_else(|e| e.duration());
    assert!(diff <= Duration::from_secs(2), "{got:?}");
}

#[test]
fn part_files_are_deleted_with_their_jobs() {
    let dir = TempDir::new("bstmp");
    let src = dir.path().join("x.bin");
    std::fs::write(&src, test_data(3_000, 12)).unwrap();
    let mut pre = Preprocessor::new(&src, Protocol::Didadit);
    pre.size_per_part = 1;
    pre.temp_dir = dir.path().join("tmp");
    let count = || std::fs::read_dir(dir.path().join("tmp")).unwrap().count();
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
    std::fs::write(&src, &data).unwrap();
    let mut a = Side::new(ctx(&dir.path().join("a"), "DB0RX"));
    let mut b = Side::new(ctx(&dir.path().join("b"), "DL1ABC"));
    let mut job = SendJob::new(&src, Protocol::AutoBin);
    job.text_after = text_after(b"/EX");
    start_sender(&mut a, &mut b, job);
    pump(&mut a, &mut b, |_, _| false, 10_000);
    assert_eq!(a.ends[0].reason, EndReason::Finished);
    assert_eq!(b.ends[0].reason, EndReason::Finished);
    assert_eq!(std::fs::read(&b.saved[0]).unwrap(), data);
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
    assert!(out.actions.iter().any(|a| matches!(a, Action::Prompt(p) if p.contains("CRC-Fehler"))));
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
    let (t, out) = start_receive(det, ctx(dir.path(), "DL1ABC"), now);
    assert!(t.is_done());
    let end = out.end.as_ref().unwrap();
    assert_eq!((end.reason, end.leftover.as_slice()), (EndReason::Finished, b"x".as_slice()));
    let saved: Vec<_> = out
        .actions
        .iter()
        .filter_map(|a| if let Action::Saved(p) = a { Some(p) } else { None })
        .collect();
    assert_eq!(std::fs::read(saved[0]).unwrap(), b"");

    let det = Detected { kind: Kind::AutoBin, header: b"#BIN#abc\r".to_vec(), rest: Vec::new() };
    let (_, out) = start_receive(det, ctx(dir.path(), "DL1ABC"), now);
    assert!(out.packets().contains(&b"#NO#\r".to_vec()));
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
}

#[test]
fn autobin_abort_by_receiver_and_refusal() {
    let dir = TempDir::new("abx");
    let src = dir.path().join("f.bin");
    std::fs::write(&src, test_data(5_000, 8)).unwrap();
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
    assert_eq!(std::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);

    // #NO# before the start.
    let (mut t, _) =
        start_send(SendJob::new(&src, Protocol::AutoBin), ctx(dir.path(), "X")).unwrap();
    let out = t.receive(b"#NO#\r", Instant::now());
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    // No #ABORT# for a refused transfer.
    assert!(!out.actions.iter().any(|a| matches!(a, Action::Send(p) if p == b"#ABORT#\r")));
}

#[test]
fn autobin_sender_text_is_marked() {
    let dir = TempDir::new("abt");
    let src = dir.path().join("f.bin");
    std::fs::write(&src, b"abc").unwrap();
    let mut c = ctx(dir.path(), "X");
    c.remote_terminal = true;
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
        std::fs::write(&src, &data).unwrap();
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
                    b.prompts.last().unwrap().contains("Folgende Teile fehlen noch"),
                    "{:?}",
                    b.prompts
                );
            }
        }
        assert!(b.prompts.last().unwrap().contains("Alle Teile verfügbar"), "{:?}", b.prompts);
        let f = only_file(&b.ctx.reception_dir);
        assert_eq!(f.file_name().unwrap(), "archive.zip");
        assert_eq!(std::fs::read(&f).unwrap(), data);
        // Parts deleted, temporary part files of the sender deleted.
        assert_eq!(std::fs::read_dir(&b.ctx.incomplete_dir).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(dir.path().join("tmp")).unwrap().count(), 0);
    }
}

#[test]
fn binsplit_selected_parts() {
    let dir = TempDir::new("bss");
    let src = dir.path().join("x.bin");
    std::fs::write(&src, test_data(5_000, 10)).unwrap();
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
    let all = std::fs::read(&src).unwrap();
    let mut acc = crc32_update(&all[..4096], 0xFFFF_FFFF);
    assert!(p.check_accumulated_crc(&mut acc));
    let mut q = SendFileQueue::default();
    for j in jobs {
        q.enqueue(j);
    }
    q.release();
    assert_eq!(std::fs::read_dir(dir.path().join("tmp")).unwrap().count(), 0);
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
    std::fs::write(&src, &body).unwrap();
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

#[test]
fn text_send_abort_by_remote() {
    let dir = TempDir::new("txa");
    let src = dir.path().join("msg.txt");
    std::fs::write(&src, b"x\n".repeat(1000)).unwrap();
    let (mut t, _) = start_send(SendJob::new(&src, Protocol::Text), ctx(dir.path(), "X")).unwrap();
    let now = Instant::now();
    t.send_ready(now);
    let out = t.receive(b"//abort\r", now);
    assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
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
    let content = String::from_utf8(std::fs::read(&f).unwrap()).unwrap();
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
    assert_eq!(std::fs::read_dir(&c.reception_dir).unwrap().count(), 0);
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
        std::fs::read(&f).unwrap(),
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
