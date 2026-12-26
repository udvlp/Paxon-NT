use super::*;
use ax25::Digi;

const A: &str = "DG1FAZ";
const B: &str = "DB0ABC";

fn call(c: &str) -> Callsign {
    Callsign::parse(c).unwrap()
}

fn i(ns: u8, nr: u8) -> Control {
    Control::I { ns, nr }
}

fn rr(nr: u8) -> Control {
    Control::S { kind: Supervisory::Rr, nr }
}

fn u(u: Unnumbered) -> Control {
    Control::U(u)
}

/// A radio channel with a follower of A and B; each frame comes a second after the last.
struct Air {
    follower: Follower,
    transcript: Transcript,
    at: i64,
    ext: bool,
}

impl Air {
    fn new() -> Air {
        i18n::set_language(i18n::Language::German);
        let pair = Pair { port: PortId(0), radio: 0, from: call(A), to: call(B) };
        let (follower, transcript) = (Follower::new(pair.clone()), Transcript::new(pair));
        Air { follower, transcript, at: 0, ext: false }
    }

    fn encode(&self, from: &str, to: &str, control: Control, info: &str) -> Frame {
        Frame {
            src: call(from),
            dest: call(to),
            control,
            ext: self.ext,
            cmd: true,
            v2: true,
            pid: PID_TEXT,
            info: info.as_bytes().to_vec(),
            ..Frame::default()
        }
    }

    fn raw(&mut self, frame: &Frame) -> String {
        self.at += 1000;
        let data = frame.encode();
        let r = RecordedFrame { port: PortId(0), radio: 0, sent: false, at: self.at, data };
        let entries = self.follower.frame(&r);
        self.words(&entries)
    }

    /// What a frame of A or B brings, as the console shows it without the times.
    fn hear(&mut self, from: &str, control: Control, info: &str) -> String {
        let to = if from == A { B } else { A };
        let f = self.encode(from, to, control, info);
        self.raw(&f)
    }

    fn words(&mut self, entries: &[Entry]) -> String {
        let write = |e| self.transcript.write(e, |_| "T".into());
        entries.iter().flat_map(write).map(|(_, s)| s).collect()
    }

    fn wait(&mut self, ms: i64) -> String {
        self.at += ms;
        let mut entries = Vec::new();
        self.follower.passed(self.at, &mut entries);
        self.words(&entries)
    }
}

#[test]
fn a_connection_from_its_call_to_its_end() {
    let mut air = Air::new();
    assert_eq!(air.hear(A, u(Unnumbered::Sabm), ""), "[T DG1FAZ ruft DB0ABC]\n");
    // called again
    assert_eq!(air.hear(A, u(Unnumbered::Sabm), ""), "");
    assert_eq!(air.hear(B, u(Unnumbered::Ua), ""), "[T DB0ABC nimmt die Verbindung an]\n");
    assert_eq!(air.hear(B, i(0, 0), "Hallo\rBox>"), "[T DB0ABC]\nHallo\nBox>");
    assert_eq!(air.hear(A, rr(1), ""), "");
    assert_eq!(air.hear(A, i(0, 1), "l 5\r"), "\n[T DG1FAZ]\nl 5\n");
    assert_eq!(air.hear(B, i(1, 1), "eins\r"), "[T DB0ABC]\neins\n");
    assert_eq!(air.hear(B, i(2, 1), "zwei\r"), "zwei\n");
    // sent again
    assert_eq!(air.hear(B, i(1, 1), "eins\r"), "");
    assert_eq!(air.hear(B, i(2, 1), "zwei\r"), "");
    assert_eq!(air.hear(A, rr(3), ""), "");
    assert_eq!(air.hear(A, u(Unnumbered::Disc), ""), "[T DG1FAZ trennt die Verbindung]\n");
    assert_eq!(air.hear(A, u(Unnumbered::Disc), ""), "");
    assert_eq!(air.hear(B, u(Unnumbered::Ua), ""), "");
    // refused
    air.hear(B, u(Unnumbered::Sabm), "");
    assert_eq!(air.hear(A, u(Unnumbered::Dm), ""), "[T DG1FAZ lehnt ab]\n");
}

/// The frame after a missing one waits; sent again in time the text is whole.
#[test]
fn a_frame_sent_again_takes_its_place() {
    let mut air = Air::new();
    air.hear(A, u(Unnumbered::Sabm), "");
    air.hear(B, u(Unnumbered::Ua), "");
    air.hear(B, i(0, 0), "0 ");
    assert_eq!(air.hear(B, i(2, 0), "2 "), "");
    assert_eq!(air.hear(B, i(3, 0), "3 "), "");
    assert_eq!(air.hear(A, Control::S { kind: Supervisory::Rej, nr: 1 }, ""), "");
    assert_eq!(air.hear(B, i(1, 0), "1 "), "1 2 3 ");
    assert_eq!(air.hear(B, i(2, 0), "2 "), "");
    assert_eq!(air.hear(B, i(4, 0), "4 "), "4 ");
}

#[test]
fn missing_frames_are_marked() {
    const GAP: &str = "\n[T DB0ABC: hier fehlen Frames]\n[T DB0ABC]\n";
    let begin = || {
        let mut air = Air::new();
        air.hear(A, u(Unnumbered::Sabm), "");
        air.hear(B, i(0, 0), "0 ");
        air.hear(A, rr(1), "");
        air
    };
    // the other station has it
    let mut air = begin();
    assert_eq!(air.hear(B, i(2, 0), "2 "), "");
    assert_eq!(air.hear(A, rr(3), ""), format!("{GAP}2 "));
    // sent again all the same
    assert_eq!(air.hear(B, i(1, 0), "1 "), "");
    assert_eq!(air.hear(B, i(3, 0), "3 "), "3 ");
    // nothing heard after the missing one
    assert_eq!(air.hear(A, rr(5), ""), "\n[T DB0ABC: hier fehlen Frames]\n");
    assert_eq!(air.hear(B, i(5, 0), "5 "), "[T DB0ABC]\n5 ");
    // the other station is not heard: after a while
    let mut air = begin();
    assert_eq!(air.hear(B, i(2, 0), "2 "), "");
    assert_eq!(air.wait(20_000), "");
    assert_eq!(air.wait(20_000), format!("{GAP}2 "));
    // ... or once the sender goes on so far that it was acknowledged
    let mut air = begin();
    for n in 2..8 {
        assert_eq!(air.hear(B, i(n, 0), &format!("{n} ")), "");
    }
    assert_eq!(air.hear(B, i(0, 0), "8 "), format!("{GAP}2 3 4 5 6 7 8 "));
    // at the end of the connection
    let mut air = begin();
    air.hear(B, i(2, 0), "2 ");
    let end = air.hear(B, u(Unnumbered::Disc), "");
    assert_eq!(end, format!("{GAP}2 \n[T DB0ABC trennt die Verbindung]\n"));
}

/// Begun in the middle: acknowledgements of frames before the first one heard are no gap, and
/// such a frame sent again does not show late.
#[test]
fn begun_in_the_middle() {
    let mut air = Air::new();
    assert_eq!(air.hear(B, i(5, 2), "5 "), "[T DB0ABC]\n5 ");
    assert_eq!(air.hear(A, rr(4), ""), "");
    assert_eq!(air.hear(B, i(4, 2), "4 "), "");
    assert_eq!(air.hear(B, i(5, 2), "5 "), "");
    assert_eq!(air.hear(A, rr(6), ""), "");
    assert_eq!(air.hear(B, i(6, 2), "6 "), "6 ");
    // what B has acknowledged of A before A was heard
    assert_eq!(air.hear(A, i(2, 7), "x\r"), "\n[T DG1FAZ]\nx\n");
}

/// Only one station heard, over many rounds of the numbers.
#[test]
fn one_station_only() {
    let mut air = Air::new();
    let mut all = String::new();
    for n in 0..100u8 {
        all += &air.hear(B, i(n % 8, 0), &format!("{n} "));
        if n % 3 == 0 {
            all += &air.hear(B, i(n % 8, 0), &format!("{n} "));
        }
    }
    let wanted: String = (0..100).map(|n| format!("{n} ")).collect();
    assert_eq!(all, format!("[T DB0ABC]\n{wanted}"));
}

/// Of any way frames get lost and are sent again the text has no frame twice and none out of
/// order, and a missing one is marked. (Modulo 8 only with the acknowledgements heard: without
/// them the number of a missing frame may be that of the eighth after it.)
#[test]
fn whatever_is_lost_the_text_is_in_order() {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut random = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) % n
    };
    for ext in [false, true] {
        let m = if ext { 128u32 } else { 8 };
        for round in 0..200 {
            let mut air = Air::new();
            let sabm = if ext { Unnumbered::Sabme } else { Unnumbered::Sabm };
            let mut text = air.hear(A, u(sabm), "");
            air.ext = ext;
            // B sends in windows of up to 4; what A does not get it sends again
            let (mut acked, mut unheard) = (0u32, Vec::new());
            while acked < 60 {
                let window = 1 + random(4) as u32;
                let mut got = acked;
                for n in acked..acked + window {
                    if random(10) < 9 && got == n {
                        got += 1;
                    }
                    if random(10) < 8 {
                        text += &air.hear(B, i((n % m) as u8, 0), &format!("{n} "));
                    } else {
                        unheard.push(n);
                    }
                }
                acked = got;
                if !ext || random(10) < 8 {
                    text += &air.hear(A, rr((acked % m) as u8), "");
                }
            }
            text += &air.wait(100_000);
            let numbers: Vec<u32> =
                text.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            assert!(numbers.windows(2).all(|w| w[0] < w[1]), "{round} {ext}: {text}");
            let gaps = text.matches("fehlen").count();
            if numbers.windows(2).any(|w| w[0] + 1 != w[1]) {
                assert!(gaps > 0, "{round} {ext}: {text}");
            }
            assert!(gaps <= unheard.len(), "{round} {ext}: {text}");
        }
    }
}

/// A frame heard directly and from digipeaters counts once; so do the acknowledgements: an old
/// one from a digipeater is no new one.
#[test]
fn copies_of_digipeaters() {
    let mut air = Air::new();
    air.hear(A, u(Unnumbered::Sabm), "");
    air.hear(B, u(Unnumbered::Ua), "");
    let via = |repeated: usize| {
        let digi = |(n, c): (usize, &str)| Digi { call: call(c), repeated: n < repeated };
        ["DB0XY", "DB0ZZ"].into_iter().enumerate().map(digi).collect()
    };
    let mut first = air.encode(B, A, i(0, 0), "0 ");
    let mut second = air.encode(B, A, i(1, 0), "1 ");
    let mut ack = air.encode(A, B, rr(0), "");
    (first.via, second.via, ack.via) = (via(0), via(0), via(0));
    air.raw(&ack);
    assert_eq!(air.raw(&first), "[T DB0ABC]\n0 ");
    first.via = via(1);
    assert_eq!(air.raw(&first), "");
    assert_eq!(air.raw(&second), "1 ");
    air.hear(A, rr(2), "");
    // the first acknowledgement, late
    ack.via = via(2);
    assert_eq!(air.raw(&ack), "");
    first.via = via(2);
    assert_eq!(air.raw(&first), "");
    assert_eq!(air.hear(B, i(2, 0), "2 "), "2 ");
}

#[test]
fn modulo_128() {
    let mut air = Air::new();
    air.hear(A, u(Unnumbered::Sabme), "");
    air.hear(B, u(Unnumbered::Ua), "");
    air.ext = true;
    let mut text = String::new();
    for n in 0..130u8 {
        text += &air.hear(B, i(n % 128, 0), if n % 50 == 0 { "+" } else { "." });
        air.hear(A, rr((n + 1) % 128), "");
    }
    assert_eq!(text.matches('.').count() + text.matches('+').count(), 130);
    assert!(!text.contains("fehlen"));
    // begun in the middle: the frames tell
    let mut air = Air::new();
    air.ext = true;
    assert_eq!(air.hear(B, i(90, 3), "a"), "[T DB0ABC]\na");
    assert_eq!(air.hear(A, rr(91), ""), "");
    assert_eq!(air.hear(B, i(91, 3), "b"), "b");
}

#[test]
fn other_frames_do_not_count() {
    let mut air = Air::new();
    let other = air.encode(A, "DB0XY", i(0, 0), "x");
    assert_eq!(air.raw(&other), "");
    let bake = air.encode(A, B, u(Unnumbered::Ui), "x");
    assert_eq!(air.raw(&bake), "");
    let mut r = RecordedFrame {
        port: PortId(1),
        radio: 0,
        sent: false,
        at: 0,
        data: air.encode(A, B, i(0, 0), "x").encode(),
    };
    assert!(air.follower.frame(&r).is_empty());
    r.data.truncate(9);
    r.port = PortId(0);
    assert!(air.follower.frame(&r).is_empty());
}

/// Text cut within a character, binary data and frames of nodes.
#[test]
fn what_frames_carry() {
    let mut air = Air::new();
    let send = |air: &mut Air, ns, pid, info: &[u8]| {
        let mut f = air.encode(B, A, i(ns, 0), "");
        (f.pid, f.info) = (pid, info.to_vec());
        air.raw(&f)
    };
    let text = "Grüße aus Köln\r".as_bytes();
    assert_eq!(send(&mut air, 0, PID_TEXT, &text[..3]), "[T DB0ABC]\nGr");
    assert_eq!(send(&mut air, 1, PID_TEXT, &text[3..]), "üße aus Köln\n");
    assert_eq!(send(&mut air, 2, PID_TEXT, b"Gr\xFC\xDFe\x07"), "Grüße");
    assert_eq!(send(&mut air, 3, PID_TEXT, &[0, 1, 2]), "\n[Binärdaten]\n");
    assert_eq!(send(&mut air, 4, PID_TEXT, &[0, 1, 3]), "");
    assert_eq!(send(&mut air, 5, PID_TEXT, b"Ende\r"), "Ende\n");
    assert_eq!(send(&mut air, 6, 0xCE, b"3+\r"), "FLEXNET: TOKEN REQUEST\n");
    assert_eq!(send(&mut air, 7, 0xCC, b"E123"), "[IP]\n");
}

#[test]
fn the_connections_heard() {
    let air = Air::new();
    let mut pairs = Vec::new();
    let mut note = |from, to, control, port| {
        let data = air.encode(from, to, control, "").encode();
        let r = RecordedFrame { port: PortId(port), radio: 0, sent: false, at: 0, data };
        let changed = note_pair(&mut pairs, &r);
        let all: Vec<String> =
            pairs.iter().map(|p| format!("{}>{}/{}", p.from, p.to, p.port.0)).collect();
        (changed, all.join(" "))
    };
    assert_eq!(note(B, A, u(Unnumbered::Ui), 0), (false, String::new()));
    assert_eq!(note(B, A, i(0, 0), 0), (true, "DB0ABC>DG1FAZ/0".into()));
    assert_eq!(note(A, B, rr(1), 0), (false, "DB0ABC>DG1FAZ/0".into()));
    // who calls comes first
    assert_eq!(note(A, B, u(Unnumbered::Sabm), 0), (true, "DG1FAZ>DB0ABC/0".into()));
    assert_eq!(note(B, A, u(Unnumbered::Ua), 1), (true, "DG1FAZ>DB0ABC/0 DG1FAZ>DB0ABC/1".into()));
}

/// Frames in any order, with any numbers and of both kinds of links, end nothing.
#[test]
fn any_frames_are_taken() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut random = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) % n
    };
    for _ in 0..50 {
        let mut air = Air::new();
        for _ in 0..500 {
            air.ext = random(2) == 1;
            let m = if air.ext { 128 } else { 8 };
            let (ns, nr) = (random(m) as u8, random(m) as u8);
            let control = match random(40) {
                0 => u(Unnumbered::Sabm),
                1 => u(Unnumbered::Sabme),
                2 => u(Unnumbered::Disc),
                3 => u(Unnumbered::Ua),
                4 => u(Unnumbered::Dm),
                5..15 => rr(nr),
                _ => i(ns, nr),
            };
            let from = if random(2) == 0 { A } else { B };
            air.hear(from, control, &random(50).to_string());
            if random(20) == 0 {
                air.wait(random(60_000) as i64);
            }
        }
    }
}
