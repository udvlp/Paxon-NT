//! Messages, single links as scenarios, a partner as strict as PC/FlexNet, and whole nets.

use std::collections::VecDeque;

use super::wire::{Item, Query, Record};
use super::*;

const PORT: Port = Port(1);

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

fn at(s: &str) -> Neighbour {
    Neighbour { port: PORT, call: call(s) }
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// xorshift: the same numbers in every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn settings(own: &str, high: u8) -> Settings {
    let call = call(own);
    Settings { call, low: call.ssid(), high, horizon: 3000, compression: false }
}

fn node(option: LinkOption) -> PeerConfig {
    PeerConfig { kind: PeerKind::FlexNet, high: 0, option }
}

fn local(cost: u32, high: u8, option: LinkOption) -> PeerConfig {
    PeerConfig { kind: PeerKind::Local { cost }, high, option }
}

mod messages {
    use super::*;

    /// Reads the information field, writes it again and compares.
    fn both(info: &[u8]) -> Message {
        let m = Message::read(info).unwrap();
        assert_eq!(m.write(), info, "{m:?}");
        m
    }

    /// The information field of a captured frame: behind the addresses, control byte and PID,
    /// before the FCS.
    fn info(frame: &str) -> Vec<u8> {
        let f = hex(frame);
        f[16..f.len() - 2].to_vec()
    }

    fn records(m: &Message) -> Vec<(String, u8, u8, u32)> {
        let Message::Routes(items) = m else { panic!("{m:?}") };
        let record = |i: &Item| match i {
            Item::Record(r) => Some((r.call.call().to_string(), r.call.ssid(), r.high, r.cost)),
            _ => None,
        };
        items.iter().filter_map(record).collect()
    }

    fn query(info: &str) -> Query {
        let Message::Query(q) = both(&hex(info)) else { panic!() };
        q
    }

    #[test]
    fn link_times() {
        for (frame, time) in [
            ("92ae649e90b0f892ae649e90b07da8ce31300d325a", 0),
            ("92ae649e90b0fc92ae649e90b0796cce31310d9523", 1),
            ("92a464aa8cace092ae649e90b079e8f0313239330defb5", 293),
            ("92a464aa8cace092ae649e90b079e8f0313237330df4a5", 273),
            ("92ae649e90b0f892a464aa8cac617ace31350df8fa", 5),
        ] {
            assert_eq!(both(&info(frame)), Message::Time(time));
        }
        assert_eq!(both(b"1600\r"), Message::Time(600));
        assert_eq!(both(b"12\r"), Message::Time(2));
    }

    #[test]
    fn polls_with_and_without_a_cr() {
        let fill = |n: usize, end: &[u8]| {
            let mut p = vec![b' '; n];
            p[0] = b'2';
            p.extend_from_slice(end);
            p
        };
        assert_eq!(both(&fill(200, b"\r")), Message::Poll);
        assert_eq!(Message::read(&fill(241, b"")), Some(Message::Poll));
        assert_eq!(Message::read(&fill(194, b"\r")), Some(Message::Poll));
    }

    #[test]
    fn inits() {
        let init = |high, compression| Some(Message::Init { high, compression });
        assert_eq!(both(b"08  !\r"), init(8, true).unwrap());
        assert_eq!(both(b"0>   \r"), init(14, false).unwrap());
        // (X)NET and LinBPQ
        assert_eq!(Message::read(&hex("303e25210d")), init(14, false));
        assert_eq!(Message::read(&hex("303825210d")), init(8, false));
        assert_eq!(Message::read(b"00"), init(0, false));
        assert_eq!(Message::read(b"0"), None);
        assert_eq!(Message::read(b"0A  !\r"), None);
    }

    #[test]
    fn the_right_to_send() {
        for (frame, item) in [
            ("92ae649e90b0fc92ae649e90b07980ce332b0d1aa2", Item::Ask),
            ("92ae649e90b0f892ae649e90b07d2ece332d0dae7b", Item::Give),
            ("92ae649e90b0f892ae649e90b07d42ce332b0dfdf9", Item::Ask),
            ("92ae649e90b0fc92ae649e90b07944ce332d0dad90", Item::Give),
        ] {
            assert_eq!(both(&info(frame)), Message::Routes(vec![item]));
        }
        assert_eq!(both(b"3;:\r"), Message::Routes(vec![Item::Choke(true), Item::Choke(false)]));
    }

    #[test]
    fn captured_records() {
        let one = "92ae649e90b0f892ae649e90b07d06ce33495233554855323232200d6925";
        assert_eq!(records(&both(&info(one))), [("IR3UHU".into(), 2, 2, 2)]);
        let two =
            "92ae649e90b0f892ae649e90b07daece334957364e4458303e363420574232434d4631343734200d9a04";
        let expected = [("IW6NDX".into(), 0, 14, 64), ("WB2CMF".into(), 1, 4, 74)];
        assert_eq!(records(&both(&info(two))), expected);
        let nine = "92ae649e90b0f892ae649e90b07daece334e394c594120313e3637205645334d43483a3a31303020564533544f4b303031303020564533544f4b313131303020564533544f4b3a3a31303020564533544f4b3b3b31303020564533544f4b3c3c31303020573145444820303e313836204957324f48583d3d32200da005";
        let nine = records(&both(&info(nine)));
        assert_eq!(nine.len(), 9);
        assert_eq!(nine[4], ("VE3TOK".into(), 10, 10, 100));
        assert_eq!(nine[7], ("W1EDH".into(), 0, 14, 186));
        for (hex_text, count, end) in [
            ("334b31594d4920303f343434204b31594d4920303f32333238202d0d", 2, true),
            ("334951324c4220303f3535202d0d", 1, true),
            ("334442304c4852303f32323220444d305a4f47303f373035202d0d", 2, true),
            (
                "334842394f4e203a3a34204842394f4e203e3e34204842394f4e203f3f332049304f4a4a2033333420494b314e484c32333320494b314e484c343f3520495133424c58303034204951354b47203737322049523355474d3030342049523355484630303320495235532020303f33204957364e4458303e32204957385047543f3f3220495a334c53563e3e32204f4537584752303f34205049315a544d34343420535631445a493a3a34205645334d4348383834204442304c4852303f34303320444b30575545303d34202d0d",
                20,
                true,
            ),
            ("334442304c4852303f31353520444d305a4f47303f30200d", 2, false),
            ("334b31594d4920303f30200d", 1, false),
            (
                "334442304d45483838343820444230544f44303d302044423055484630303020444d305a4f47303f3020484239414d20303f3020444230465247303f30204442304c4852303f30200d",
                7,
                false,
            ),
        ] {
            let m = both(&hex(hex_text));
            assert_eq!(records(&m).len(), count);
            let Message::Routes(items) = &m else { panic!() };
            assert_eq!(items.last() == Some(&Item::Give), end);
            let len = |i: &Item| if let Item::Record(r) = i { r.len() } else { 1 };
            assert_eq!(items.iter().map(len).sum::<usize>() + 2, hex_text.len() / 2);
        }
    }

    #[test]
    fn captured_queries() {
        let loop_ = "92ae649e90b0fc92ae649e90b07924ce36242020202038495232554656204957324f48582d3134204951324c42204957324f48582d3132204957324f48582d31342056413342414c2d31308491";
        let Message::Query(q) = both(&info(loop_)) else { panic!() };
        assert_eq!((q.answer, q.hop, q.number, q.costs), (false, 0x24, 8, false));
        assert_eq!(q.chain.join(" "), "IR2UFV IW2OHX-14 IQ2LB IW2OHX-12 IW2OHX-14 VA3BAL-10");
        for (info, answer, hop, number, len) in [
            (
                "362220202034354957324f48582d3133204957324f48582d3134204952335548552d32204f4535584252",
                false,
                0x22,
                45,
                4,
            ),
            (
                "372b20202034354957324f48582d3133204957324f48582d3134204952335548552d3220495a334c53562d313420495233554846204f4537584752204f4532585a52204f4535584252",
                true,
                0x2b,
                45,
                8,
            ),
            (
                "37272020203638495232554656204957324f48582d3134204952335548552d32204951354b472d372049523553204951354b472d38",
                true,
                0x27,
                68,
                6,
            ),
            (
                "37232020203730495232554656204957324f48582d3134204952335548552d32204952315541572d3130",
                true,
                0x23,
                70,
                4,
            ),
            (
                "37332020203933495232554656204957324f48582d3134204952335548552d32204957385047542d3135204842394f4e2d3135205645334d43482d38204e324d482d33204e324b47432d3120574232434d462d312057344d4c422d322057344f542d322057344f542d31",
                true,
                0x33,
                93,
                12,
            ),
            (
                "362320203230364957324f48582d3133204957324f48582d34204957324f48582d3132204957324f48582d313420444230544f44",
                false,
                0x23,
                206,
                5,
            ),
            (
                "362420203230364957324f48582d3133204957324f48582d34204957324f48582d3132204957324f48582d3134204952335548552d3220444230544f44",
                false,
                0x24,
                206,
                6,
            ),
            (
                "36222020323334495232554656204957324f48582d3132204957324f48582d313420484239414a2d30",
                false,
                0x22,
                234,
                4,
            ),
            (
                "36232020323334495232554656204957324f48582d3132204957324f48582d3134204952335548552d3220484239414a",
                false,
                0x23,
                234,
                5,
            ),
        ] {
            let q = query(info);
            assert_eq!((q.answer, q.hop, q.number), (answer, hop, number));
            assert_eq!(q.chain.len(), len);
        }
        let m = both(
            b"6!   `1IR2UFV N0FAKE-7 N0FAKE-7".map(|b| if b == b'`' { b' ' } else { b }).as_ref(),
        );
        assert!(matches!(m, Message::Query(Query { hop: 0x21, number: 1, .. })));
        // costs wanted
        let m = both(b"6!`  12DB0AAA (3) DB0BBB DB0CCC");
        assert!(matches!(m, Message::Query(Query { costs: true, number: 12, .. })));
        // one answer ends with a CR
        assert!(Message::read(b"7#   70IR2UFV IW2OHX-14\r").is_some());
    }

    #[test]
    fn limits() {
        assert_eq!(both(b"41500 \r"), Message::Limit { cost: 1500, lost: false });
        assert_eq!(both(b"4200!\r"), Message::Limit { cost: 200, lost: true });
        assert_eq!(Message::read(b"45000\r"), Some(Message::Limit { cost: 5000, lost: false }));
    }

    #[test]
    fn broken_messages_are_none_or_cut_short() {
        let none: [&[u8]; 14] = [
            b"",
            b"0",
            b"1",
            b"1x\r",
            b"15x",
            b"4",
            b"4!\r",
            b"5\r",
            b"6",
            b"6!  ",
            b"6!   1A",
            b"6!  x1A B",
            b"8",
            b"*** hello",
        ];
        for m in none {
            assert_eq!(Message::read(m), None, "{m:?}");
        }
        assert_eq!(Message::read(b"7!   1A \xff\r"), None);
        let read = |s: &[u8]| records(&Message::read(s).unwrap());
        let good = ("DB0AAA".to_string(), 0, 3, 5);
        // too short, no cost, no CR
        assert!(read(b"3DB0AAA0\r").is_empty());
        assert!(read(b"3DB0AAA0?\r").is_empty());
        assert_eq!(read(b"3DB0AAA035"), std::slice::from_ref(&good));
        // SSIDs the wrong way round, out of range, no callsign: the others count
        for bad in ["DB0BBB535 ", "DB0BBB0@5 ", "DB0 BB005 ", "A-B   005 ", "      005 "] {
            assert_eq!(
                read(format!("3{bad}DB0AAA035 \r").as_bytes()),
                std::slice::from_ref(&good),
                "{bad}"
            );
        }
        // costs beyond everything
        assert_eq!(read(b"3DB0AAA0360000 \r")[0].3, 60000);
        assert_eq!(read(b"3DB0AAA0399999999999999999999 \r")[0].3, u32::MAX);
        assert_eq!(Message::read(b"199999999999\r"), Some(Message::Time(u32::MAX)));
    }
}

mod scenarios {
    use super::*;

    mod rules;

    /// One node, its neighbours played by the test. The frames it sends are acknowledged at
    /// once.
    struct Bed {
        flex: FlexNet,
        now: u64,
        /// Do not tell of the acknowledgement.
        stuck: bool,
    }

    /// What a call has led to, readable.
    fn show(out: &[Out]) -> Vec<String> {
        let show = |o: &Out| match o {
            Out::Send { to, data } => {
                let text = String::from_utf8_lossy(data).replace('\r', "");
                let poll = data.first() == Some(&b'2');
                format!("{}:{}", to.call, if poll { "2" } else { &text })
            }
            Out::Open { to } => format!("open {}", to.call),
            Out::Close { to } => format!("close {}", to.call),
            Out::Announce { port } => format!("announce {}", port.0),
            Out::Route { number, chain } => {
                format!("route {number} {}", chain.as_deref().unwrap_or("-"))
            }
        };
        out.iter().map(show).collect()
    }

    impl Bed {
        fn new(own: &str, high: u8, peers: &[(&str, PeerConfig)]) -> Bed {
            let mut b = Bed { flex: FlexNet::default(), now: 1000, stuck: false };
            b.configure(settings(own, high), peers);
            b
        }

        fn configure(&mut self, s: Settings, peers: &[(&str, PeerConfig)]) -> Vec<String> {
            let peers = peers.iter().map(|(c, p)| (at(c), *p)).collect();
            self.flex.configure(self.now, s, peers, &[]);
            self.taken()
        }

        fn taken(&mut self) -> Vec<String> {
            let mut all = Vec::new();
            loop {
                let out = self.flex.take();
                if out.is_empty() {
                    return show(&all);
                }
                for o in &out {
                    if let Out::Send { to, .. } = o
                        && !self.stuck
                    {
                        self.flex.waiting(self.now, *to, 0);
                    }
                }
                all.extend(out);
            }
        }

        fn gets(&mut self, from: &str, text: &str) -> Vec<String> {
            self.flex.received(self.now, at(from), false, text.as_bytes());
            self.taken()
        }

        fn wait(&mut self, ms: u64) -> Vec<String> {
            let end = self.now + ms;
            let mut all = Vec::new();
            loop {
                let next = self.flex.poll(self.now);
                all.extend(self.taken());
                let next = next.unwrap_or(end).min(self.flex.poll(self.now).unwrap_or(end));
                assert!(next > self.now);
                if next > end {
                    self.now = end;
                    return all;
                }
                self.now = next;
                if next == end {
                    self.flex.poll(self.now);
                    all.extend(self.taken());
                    return all;
                }
            }
        }

        /// Sets up the link to a neighbour with a measured cost of `cost`.
        fn link(&mut self, n: &str, cost: u64) {
            self.flex.up(self.now, at(n));
            self.taken();
            let out = self.gets(n, "0?%!\r");
            assert!(out.contains(&format!("{n}:2")), "{out:?}");
            self.now += cost * 100;
            self.gets(n, &format!("1{cost}\r"));
        }

        fn cost(&self, to: &str) -> Option<u32> {
            self.flex.route(call(to)).map(|(_, c)| c)
        }

        fn via(&self, to: &str) -> Option<String> {
            self.flex.route(call(to)).map(|(n, _)| n.call.to_string())
        }

        fn state(&self, n: &str) -> PeerState {
            self.info(n).state
        }

        fn info(&self, n: &str) -> PeerInfo {
            self.flex.peers().find(|p| p.neighbour == at(n)).unwrap()
        }
    }

    const NORMAL: PeerConfig =
        PeerConfig { kind: PeerKind::FlexNet, high: 0, option: LinkOption::Normal };

    /// The higher call of the two: the neighbour begins.
    const LOW: &str = "DB0AAA";
    const OWN: &str = "DB0NOD";
    /// The lower: this node begins.
    const HIGH: &str = "DB0XXX";

    #[test]
    fn a_link_comes_up() {
        let mut b = Bed { flex: FlexNet::default(), now: 1000, stuck: false };
        assert_eq!(b.configure(settings(OWN, 7), &[(HIGH, NORMAL)]), ["open DB0XXX"]);
        assert_eq!(b.state(HIGH), PeerState::Connecting);
        b.flex.up(b.now, at(HIGH));
        assert_eq!(b.taken(), ["DB0XXX:07   "]);
        assert_eq!(b.state(HIGH), PeerState::Waiting);
        // (X)NET tells its time first: nothing counts before the init
        assert!(b.gets(HIGH, "1600\r").is_empty());
        assert!(b.gets(HIGH, "3DB0QQQ005 \r").is_empty());
        assert_eq!(b.gets(HIGH, "0>%!\r"), ["DB0XXX:2"]);
        assert_eq!(b.state(HIGH), PeerState::Up);
        // not measured yet: the poll has followed the own init
        b.now += 400;
        assert_eq!(b.gets(HIGH, "2   \r"), ["DB0XXX:14"]);
        assert_eq!(b.cost(HIGH), None);
        b.gets(HIGH, "12\r");
        let i = b.info(HIGH);
        assert_eq!((i.own, i.other, i.cost, i.high), (Some(4), Some(2), Some(3), 14));
        // the neighbour with all its SSIDs
        assert_eq!(b.cost("DB0XXX-14"), Some(3));
        assert_eq!(b.cost("DB0XXX-15"), None);
        // every poll one answer, a time none
        assert_eq!(b.gets(HIGH, "2"), ["DB0XXX:14"]);
        assert!(b.gets(HIGH, "12\r").is_empty());
        assert_eq!(b.info(HIGH).own, Some(4));
        // the next poll
        let polls = b.wait(200_000);
        assert_eq!(polls.iter().filter(|s| *s == "DB0XXX:2").count(), 1, "{polls:?}");
    }

    #[test]
    fn the_time_is_the_mean_of_sixteen() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 10);
        for _ in 0..16 {
            b.wait(180_000);
            b.now += 2600;
            b.gets(HIGH, "126\r");
        }
        // the polls went out some time before the end of each wait
        let own = b.info(HIGH).own.unwrap();
        assert!(own >= 26, "{own}");
    }

    #[test]
    fn a_poll_passed_over_measures_nothing() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 1);
        let own = b.info(HIGH).own;
        // (the own poll goes out)
        b.wait(181_000);
        // it may have crossed the first one, not the second one
        for wait in [0, 29_000, 29_000] {
            b.wait(wait);
            assert_eq!(b.gets(HIGH, "2    \r").len(), 1);
        }
        b.gets(HIGH, "15\r");
        assert_eq!(b.info(HIGH).own, own);
        // one that is answered after a single poll of the neighbour counts
        b.wait(180_000);
        b.gets(HIGH, "2    \r");
        b.now += 60_000;
        b.gets(HIGH, "15\r");
        assert!(b.info(HIGH).own > own);
    }

    #[test]
    fn a_time_of_600_is_none() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.flex.up(b.now, at(HIGH));
        b.gets(HIGH, "0>%!\r");
        b.now += 500;
        b.gets(HIGH, "1600\r");
        assert_eq!((b.info(HIGH).other, b.cost(HIGH)), (None, Some(5)));
        // it is asked again once it has measured itself ((X)NET does within 21 s), and only once
        assert!(!b.wait(20_000).contains(&"DB0XXX:2".into()));
        assert_eq!(b.gets(HIGH, "2    \r").len(), 1);
        assert!(b.wait(6000).contains(&"DB0XXX:2".into()));
        b.gets(HIGH, "10\r");
        assert_eq!(b.info(HIGH).other, Some(1));
        b.gets(HIGH, "2    \r");
        assert!(!b.wait(60_000).contains(&"DB0XXX:2".into()));
    }

    #[test]
    fn inits_are_answered_once_in_a_minute() {
        let mut b = Bed::new(OWN, 7, &[(HIGH, NORMAL)]);
        b.link(HIGH, 1);
        b.gets(HIGH, "3DB0QQQ005 \r");
        assert_eq!(b.cost("DB0QQQ"), Some(5));
        // the exchange starts again
        assert_eq!(b.gets(HIGH, "0>%!\r")[..2], ["DB0XXX:07   ", "DB0XXX:2"]);
        assert_eq!(b.cost("DB0QQQ"), None);
        assert_eq!(b.cost(HIGH), Some(1));
        b.gets(HIGH, "11\r");
        assert_eq!(b.gets(HIGH, "0>%!\r"), ["DB0XXX:2"]);
        b.now += AGAIN;
        assert!(b.gets(HIGH, "0>%!\r").contains(&"DB0XXX:07   ".to_string()));
    }

    #[test]
    fn two_nodes_do_not_answer_each_others_inits_for_ever() {
        let mut a = Bed::new("DB0AAA", 0, &[("DB0BBB", NORMAL)]);
        let mut b = Bed::new("DB0BBB", 0, &[("DB0AAA", NORMAL)]);
        a.link("DB0BBB", 1);
        b.link("DB0AAA", 1);
        // one of them starts again, the link stays up for the other
        a.flex.restarted(a.now, at("DB0BBB"));
        let mut to_b: VecDeque<String> = a.taken().into();
        let mut inits = 0;
        for _ in 0..20 {
            let mut to_a = Vec::new();
            for m in to_b.drain(..) {
                inits += usize::from(m[7..].starts_with('0'));
                to_a.extend(b.gets("DB0AAA", &m[7..]));
            }
            for m in to_a {
                inits += usize::from(m[7..].starts_with('0'));
                to_b.extend(a.gets("DB0BBB", &m[7..]));
            }
        }
        assert_eq!(inits, 2);
        assert_eq!(a.state("DB0BBB"), PeerState::Up);
    }

    #[test]
    fn records_as_between_xnet_and_pc_flexnet() {
        // the node is told by one neighbour and passes on to the other, who begins
        let mut b = Bed::new(OWN, 0, &[(LOW, NORMAL), (HIGH, NORMAL)]);
        b.link(HIGH, 1);
        b.link(LOW, 1);
        // the way to the other neighbour is told, but the right to send is the neighbour's
        // it has been asked for already
        assert!(b.gets(LOW, "3+\r").iter().any(|s| s.starts_with("DB0AAA:3") && s.ends_with('-')));
        let out = b.gets(LOW, "3-\r");
        assert!(out.is_empty(), "{out:?}");
        // now the right is here: records go out freely
        assert_eq!(b.gets(HIGH, "3DB0QQQ0?57 \r"), ["DB0AAA:3DB0QQQ0?65 "]);
        assert_eq!(
            b.gets(HIGH, "3DB0RRR00175 IQ2LB 55222 \r"),
            ["DB0AAA:3DB0RRR00197 IQ2LB 55250 "]
        );
        assert_eq!(b.gets(LOW, "3+\r"), ["DB0AAA:3-"]);
        // now it is not: asked for first
        assert_eq!(b.gets(HIGH, "3DB0QQQ0?155 \r"), ["DB0AAA:3+"]);
        assert!(b.gets(HIGH, "3DB0RRR000 \r").is_empty());
        // the neighbour tells the rest and hands it over; what is gone goes first
        let out = b.gets(LOW, "3DB0LLL0?55 -\r");
        assert_eq!(out, ["DB0AAA:3DB0RRR000 DB0QQQ0?175 ", "DB0XXX:3+"]);
    }

    #[test]
    fn the_right_to_send_is_fetched_back() {
        let mut b = Bed::new(OWN, 0, &[(LOW, NORMAL)]);
        b.link(LOW, 1);
        // the neighbour has it at first, and is asked soon
        let out = b.wait(9000);
        assert!(out.is_empty(), "{out:?}");
        assert_eq!(b.wait(2000), ["DB0AAA:3+"]);
        b.gets(LOW, "3-\r");
        // it holds back what it has to tell: fetched after 30 s times two, nothing came last
        assert_eq!(b.gets(LOW, "3+\r"), ["DB0AAA:3-"]);
        assert!(b.wait(59_000).is_empty());
        assert_eq!(b.wait(2000), ["DB0AAA:3+"]);
        b.gets(LOW, "3DB0QQQ005 -\r");
        // now it is known to do so
        assert_eq!(b.gets(LOW, "3+\r"), ["DB0AAA:3-"]);
        assert!(b.wait(4900).is_empty());
        assert_eq!(b.wait(200), ["DB0AAA:3+"]);
        // never asked twice; the link ends when nothing comes
        let out = b.wait(290_000);
        assert!(!out.contains(&"DB0AAA:3+".to_string()), "{out:?}");
        assert!(b.wait(20_000).contains(&"close DB0AAA".to_string()));
        assert_eq!(b.cost("DB0QQQ"), None);
    }

    #[test]
    fn an_offence_of_the_neighbour_is_taken() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 1);
        // records although the right to send is here, an answer without a question
        b.gets(HIGH, "3DB0QQQ005 \r");
        b.gets(HIGH, "3-\r");
        b.gets(HIGH, "3-\r");
        assert_eq!(b.cost("DB0QQQ"), Some(5));
        assert_eq!(b.gets(HIGH, "3+\r"), ["DB0XXX:3-"]);
        // asked although it has the right
        assert_eq!(b.gets(HIGH, "3+\r"), ["DB0XXX:3-"]);
        assert_eq!(b.state(HIGH), PeerState::Up);
    }

    #[test]
    fn records_that_cross_do_not_leave_both_counting_on_the_other() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        assert_eq!(b.gets("DB0YYY", "3DB0QQQ0050 \r"), ["DB0XXX:3DB0QQQ0057 "]);
        // told, and told by it at the same time: taken back
        let out = b.gets(HIGH, "3DB0QQQ0040 \r");
        assert_eq!(b.via("DB0QQQ").unwrap(), HIGH);
        assert!(out.contains(&"DB0XXX:3+".to_string()), "{out:?}");
        assert_eq!(b.gets(HIGH, "3-\r"), ["DB0XXX:3DB0QQQ000 "]);
        // once: the neighbour tells it again
        assert!(b.gets(HIGH, "3DB0QQQ0040 \r").iter().all(|s| !s.contains("QQQ000")));
    }

    #[test]
    fn withdrawals_and_the_horizon() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 1);
        for gone in ["0", "3000", "4900", "60000", "99999999999"] {
            b.gets(HIGH, "3DB0QQQ0?2999 DB0RRR005 \r");
            assert_eq!(b.cost("DB0QQQ-3"), Some(2999));
            b.gets(HIGH, &format!("3DB0QQQ0?{gone} \r"));
            assert_eq!(b.cost("DB0QQQ-3"), None, "{gone}");
            assert_eq!(b.cost("DB0RRR"), Some(5));
        }
        // the last one of a frame counts, unchanged ones stay for ever
        b.gets(HIGH, "3K1YMI 0?444 K1YMI 0?2328 \r");
        assert_eq!(b.cost("K1YMI"), Some(2328));
        b.gets(HIGH, "3-\r");
        // the way to the neighbour itself is measured, the own call is known
        b.gets(HIGH, "3DB0XXX00900 DB0NOD007 DB0NOD331 \r");
        assert_eq!(b.cost(HIGH), Some(1));
        assert_eq!(b.cost(OWN), None);
        assert_eq!(b.cost("DB0NOD-3"), Some(1));
        // other settings
        b.configure(Settings { horizon: 1000, ..settings(OWN, 0) }, &[(HIGH, NORMAL)]);
        assert_eq!((b.cost("K1YMI"), b.cost("DB0RRR")), (None, Some(5)));
    }

    #[test]
    fn an_own_horizon_is_told() {
        let s = Settings { horizon: 1500, ..settings(OWN, 0) };
        let mut b = Bed::new(OWN, 0, &[]);
        b.configure(s, &[(HIGH, NORMAL)]);
        b.flex.up(b.now, at(HIGH));
        b.taken();
        assert_eq!(b.gets(HIGH, "0>%!\r"), ["DB0XXX:41500 ", "DB0XXX:2"]);
        let out = b.configure(settings(OWN, 0), &[(HIGH, NORMAL)]);
        assert_eq!(out, ["DB0XXX:43000 "]);
    }

    #[test]
    fn the_neighbours_horizon_holds() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        assert_eq!(b.gets("DB0YYY", "3DB0QQQ00800 \r"), ["DB0XXX:3DB0QQQ00901 "]);
        assert_eq!(b.gets(HIGH, "4500 \r"), ["DB0XXX:3DB0QQQ000 "]);
        assert_eq!(b.gets(HIGH, "42000 \r"), ["DB0XXX:3DB0QQQ00901 "]);
        // it has lost some: all of it again, but not at once each time
        let all = ["DB0XXX:3DB0YYY0?2 DB0QQQ00901 "];
        assert_eq!(b.gets(HIGH, "42000!\r"), all);
        assert!(b.gets(HIGH, "42000!\r").is_empty());
        b.now += AGAIN;
        assert!(b.gets(HIGH, "42000!\r").contains(&all[0].to_string()));
        // no new ones for now
        b.gets(HIGH, "3;\r");
        assert!(b.gets("DB0YYY", "3DB0RRR005 \r").is_empty());
        assert_eq!(b.gets("DB0YYY", "3DB0QQQ000 \r"), ["DB0XXX:3DB0QQQ000 "]);
        assert_eq!(b.gets(HIGH, "3:\r"), ["DB0XXX:3DB0RRR006 "]);
    }

    #[test]
    fn worse_once_the_eighth_is_used_up_better_from_a_fifth() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        let tell = |b: &mut Bed, cost: u32| b.gets("DB0YYY", &format!("3DB0QQQ00{cost} \r"));
        assert_eq!(tell(&mut b, 80), ["DB0XXX:3DB0QQQ0091 "]);
        assert!(tell(&mut b, 70).is_empty());
        assert_eq!(tell(&mut b, 60), ["DB0XXX:3DB0QQQ0068 "]);
        assert!(tell(&mut b, 61).is_empty());
        assert!(tell(&mut b, 67).is_empty());
        assert_eq!(tell(&mut b, 68), ["DB0XXX:3DB0QQQ0077 "]);
        assert_eq!(tell(&mut b, 8), ["DB0XXX:3DB0QQQ0010 "]);
        b.wait(1000);
        // gone at once, and back at once from a neighbour that is as near as before
        assert_eq!(tell(&mut b, 0), ["DB0XXX:3DB0QQQ000 "]);
        assert_eq!(tell(&mut b, 8), ["DB0XXX:3DB0QQQ0010 "]);
        // other SSIDs are told, too
        assert_eq!(b.gets("DB0YYY", "3DB0QQQ0?8 \r"), ["DB0XXX:3DB0QQQ0?10 "]);
    }

    /// The nodes DB0XXX and DB0YYY have told ways to DB0QQQ, DB0ZZZ is to hear of the best.
    fn two_ways(x: u32, y: u32) -> Bed {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL), ("DB0ZZZ", NORMAL)]);
        for n in [HIGH, "DB0YYY", "DB0ZZZ"] {
            b.link(n, 1);
        }
        b.gets(HIGH, &format!("3DB0QQQ00{x} \r"));
        b.gets("DB0YYY", &format!("3DB0QQQ00{y} \r"));
        assert_eq!(b.via("DB0QQQ").unwrap(), HIGH);
        b
    }

    #[test]
    fn a_way_that_cannot_lead_back_is_taken_at_once() {
        // DB0YYY is (113 - 1) * 8 / 9 = 99.6 away itself, nearer than this node was
        let mut b = two_ways(100, 113);
        let out = b.gets(HIGH, "3DB0QQQ000 \r");
        assert_eq!(b.via("DB0QQQ").unwrap(), "DB0YYY");
        assert!(!out.contains(&"DB0ZZZ:3DB0QQQ000 ".to_string()), "{out:?}");
        // the same when the link ends or its way has become worse only
        let mut b = two_ways(100, 113);
        b.flex.down(b.now, at(HIGH));
        assert_eq!(b.via("DB0QQQ").unwrap(), "DB0YYY");
        let mut b = two_ways(100, 113);
        b.gets(HIGH, "3DB0QQQ00200 \r");
        assert_eq!(b.cost("DB0QQQ"), Some(113));
    }

    #[test]
    fn a_way_that_may_lead_back_is_taken_after_a_wait() {
        // 100 away: that may be over this node
        let mut b = two_ways(100, 114);
        let out = b.gets(HIGH, "3DB0QQQ000 \r");
        assert!(out.contains(&"DB0ZZZ:3DB0QQQ000 ".to_string()), "{out:?}");
        assert_eq!(b.cost("DB0QQQ"), None);
        // 30 s and two round trips
        b.wait(30_100);
        assert_eq!(b.cost("DB0QQQ"), None);
        let out = b.wait(200);
        assert_eq!(b.cost("DB0QQQ"), Some(114));
        assert!(out.contains(&"DB0ZZZ:3DB0QQQ00129 ".to_string()), "{out:?}");
        // one that is near enough ends the wait
        let mut b = two_ways(100, 114);
        b.gets(HIGH, "3DB0QQQ000 \r");
        b.gets("DB0ZZZ", "3DB0QQQ0090 \r");
        assert_eq!(b.via("DB0QQQ").unwrap(), "DB0ZZZ");
        // the neighbour used so far may still have a way, if a worse one
        let mut b = two_ways(100, 114);
        b.gets(HIGH, "3DB0QQQ00200 \r");
        assert_eq!((b.via("DB0QQQ").unwrap(), b.cost("DB0QQQ")), (HIGH.into(), Some(200)));
        b.wait(30_300);
        assert_eq!(b.cost("DB0QQQ"), Some(114));
    }

    #[test]
    fn the_wait_goes_on_while_the_ways_get_worse() {
        let mut b = two_ways(100, 114);
        b.gets(HIGH, "3DB0QQQ000 \r");
        for cost in [130, 150, 170] {
            b.wait(25_000);
            b.gets("DB0YYY", &format!("3DB0QQQ00{cost} \r"));
            assert_eq!(b.cost("DB0QQQ"), None);
        }
        b.wait(30_300);
        assert_eq!(b.cost("DB0QQQ"), Some(170));
        // not for ever, though
        let mut b = two_ways(100, 114);
        b.gets(HIGH, "3DB0QQQ000 \r");
        for i in 1..table::WAIT_MOST / 25_000 {
            b.now += 25_000;
            b.gets("DB0YYY", "3-\r");
            assert_eq!(b.cost("DB0QQQ"), None);
            b.gets("DB0YYY", &format!("3DB0QQQ00{} \r", 200 + i));
        }
        b.now += 25_000;
        b.gets("DB0YYY", "3-\r");
        assert_eq!(b.cost("DB0QQQ"), Some(211));
    }

    #[test]
    fn a_cost_that_rises_and_rises_is_that_of_a_circle() {
        let tell = |b: &mut Bed, cost: u32| b.gets("DB0YYY", &format!("3DB0QQQ00{cost} \r"));
        let new = || {
            let mut b = Bed::new(OWN, 0, &[("DB0YYY", NORMAL)]);
            b.link("DB0YYY", 1);
            tell(&mut b, 100);
            b
        };
        let mut b = new();
        tell(&mut b, 150);
        assert_eq!(b.cost("DB0QQQ"), Some(150));
        b.wait(40_000);
        tell(&mut b, 200);
        assert_eq!(b.cost("DB0QQQ"), None);
        b.wait(119_000);
        assert_eq!(b.cost("DB0QQQ"), None);
        b.wait(2000);
        assert_eq!(b.cost("DB0QQQ"), Some(200));
        // and then it stays
        tell(&mut b, 201);
        assert_eq!(b.cost("DB0QQQ"), Some(201));
        // a little more now and then is none, nor is it one that has risen long ago
        let mut b = new();
        for cost in [102, 105, 108, 111] {
            tell(&mut b, cost);
            assert_eq!(b.cost("DB0QQQ"), Some(cost));
        }
        let mut b = new();
        tell(&mut b, 150);
        b.wait(121_000);
        tell(&mut b, 200);
        assert_eq!(b.cost("DB0QQQ"), Some(200));
    }

    #[test]
    fn nobody_is_told_its_own_ways() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        let out = b.gets(HIGH, "3DB0QQQ0010 DB0YYY8890 \r");
        assert_eq!(out, ["DB0YYY:3DB0QQQ0012 "]);
        // the other one has a way of its own that is not much worse: neither is told
        assert!(b.gets("DB0YYY", "3DB0QQQ0013 \r").iter().all(|s| !s.contains("DB0XXX")));
        assert_eq!(b.flex.costs(call("DB0QQQ")).len(), 2);
        // the way over the first is gone: the second one's is told to the first after a while
        b.gets(HIGH, "3DB0QQQ000 \r");
        assert_eq!(b.via("DB0QQQ"), None);
        let out = b.wait(31_000);
        assert_eq!(b.via("DB0QQQ").unwrap(), "DB0YYY");
        assert!(out.contains(&"DB0XXX:3+".to_string()), "{out:?}");
        assert_eq!(b.gets(HIGH, "3-\r"), ["DB0XXX:3DB0QQQ0015 "]);
    }

    #[test]
    fn a_link_that_ends_takes_its_ways_with_it() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        b.gets("DB0YYY", "3DB0QQQ0010 DB0RRR0010 \r");
        b.flex.down(b.now, at("DB0YYY"));
        assert_eq!(b.taken(), ["DB0XXX:3DB0YYY0?0 DB0QQQ000 DB0RRR000 "]);
        assert_eq!(b.flex.destinations().count(), 1);
        // tried again after 60 s, then after 180 s
        assert!(b.wait(59_900).is_empty());
        assert_eq!(b.wait(200), ["open DB0YYY"]);
        b.flex.down(b.now, at("DB0YYY"));
        assert!(!b.wait(179_000).contains(&"open DB0YYY".to_string()));
        assert!(b.wait(2000).contains(&"open DB0YYY".to_string()));
        // one that was up for long comes back soon
        b.link("DB0YYY", 1);
        b.now += STABLE;
        b.flex.down(b.now, at("DB0YYY"));
        assert!(b.wait(5100).contains(&"open DB0YYY".to_string()));
    }

    #[test]
    fn a_link_that_fails_often_costs_more() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        let fail = |b: &mut Bed| {
            b.link(HIGH, 1);
            let cost = b.cost(HIGH).unwrap();
            b.flex.down(b.now, at(HIGH));
            b.taken();
            b.now += 60_000;
            cost
        };
        assert_eq!([0; 5].map(|_| fail(&mut b)), [1, 1, 1, 1, 21]);
        b.link(HIGH, 1);
        b.gets(HIGH, "3DB0QQQ0010 \r");
        assert_eq!((b.cost(HIGH), b.cost("DB0QQQ")), (Some(41), Some(50)));
        // what is told is that, but the link itself is as fast as it is
        assert_eq!(b.info(HIGH).cost, Some(1));
        // each counts for an hour
        b.now += OUTAGES_TIME - 200_000;
        b.gets(HIGH, "11\r");
        assert_eq!((b.cost(HIGH), b.cost("DB0QQQ")), (Some(1), Some(10)));
    }

    #[test]
    fn the_last_round_trips_outlast_an_outage() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 20);
        b.flex.down(b.now, at(HIGH));
        b.taken();
        assert_eq!(b.cost(HIGH), None);
        b.flex.up(b.now, at(HIGH));
        b.gets(HIGH, "0?%!\r");
        // the neighbour hears of them before the first measurement
        assert_eq!(b.gets(HIGH, "2\r"), ["DB0XXX:120"]);
        b.now += 4000;
        b.gets(HIGH, "120\r");
        assert_eq!(b.info(HIGH).own, Some(30));
    }

    #[test]
    fn a_neighbour_without_an_init_is_left() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.flex.up(b.now, at(HIGH));
        b.taken();
        b.flex.received(b.now, at(HIGH), true, b"Welcome to the mailbox\r");
        b.flex.received(b.now, at(HIGH), true, b"01.01.2026 no messages\r");
        assert_eq!(b.state(HIGH), PeerState::Waiting);
        assert_eq!(b.wait(181_000), ["close DB0XXX"]);
        // PC/FlexNet uses the PID of text with some
        b.flex.down(b.now, at(HIGH));
        b.flex.up(b.now, at(HIGH));
        b.flex.received(b.now, at(HIGH), true, b"08  !\r");
        b.flex.received(b.now, at(HIGH), true, b"3DB0QQQ005 \r");
        assert_eq!(b.cost("DB0QQQ"), Some(5));
    }

    #[test]
    fn options_of_the_links() {
        use LinkOption::*;
        // what the third node hears of the neighbour itself and of what it reaches
        for (option, own, subnet) in [
            (Normal, Some(3), Some(13)),
            (OwnHidden, None, Some(13)),
            (SubnetHidden, Some(3), None),
            (Hidden, None, None),
            (Secret, None, None),
            (Unseen, Some(3), Some(13)),
            (Dearer, Some(2253), Some(2263)),
            (Silent, Some(3), None),
            (ListenOnly, Some(3), Some(13)),
        ] {
            let mut b = Bed::new(OWN, 0, &[(HIGH, node(option)), ("DB0YYY", NORMAL)]);
            b.link(HIGH, 1);
            b.link("DB0YYY", 2);
            let out = b.gets(HIGH, "3DB0QQQ0010 \r");
            let told = |c: &str| {
                let e = b.flex.table[&call(c)].slots.get(&at("DB0YYY"));
                e.and_then(|s| if let Slot::Told { cost, .. } = s { Some(*cost) } else { None })
            };
            assert_eq!((told(HIGH), told("DB0QQQ")), (own, subnet), "{option:?} {out:?}");
            // the node itself uses them
            assert!(b.cost("DB0QQQ").is_some());
            assert_eq!(
                b.flex.destinations().filter(|d| d.hidden).count(),
                if option.is_hidden() { 2 } else { 0 }
            );
            // the neighbour hears of the third one
            let deaf = matches!(option, Silent | ListenOnly);
            let e = b.flex.table[&call("DB0YYY")].slots.contains_key(&at(HIGH));
            assert_eq!(e, !deaf, "{option:?}");
        }
    }

    #[test]
    fn an_option_changes_while_the_link_is_up() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        b.gets("DB0YYY", "3DB0QQQ0010 \r");
        let hidden = [(HIGH, NORMAL), ("DB0YYY", node(LinkOption::SubnetHidden))];
        assert_eq!(b.configure(settings(OWN, 0), &hidden), ["DB0XXX:3DB0QQQ000 "]);
        let deaf = [(HIGH, node(LinkOption::ListenOnly)), ("DB0YYY", NORMAL)];
        assert_eq!(b.configure(settings(OWN, 0), &deaf), ["DB0XXX:3DB0YYY0?0 "]);
        // a way that may be passed on is used first
        b.configure(settings(OWN, 0), &hidden);
        b.gets(HIGH, "3DB0QQQ0090 \r");
        assert_eq!(b.via("DB0QQQ").unwrap(), HIGH);
    }

    #[test]
    fn other_own_calls_need_new_links_others_go() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        let out = b.configure(settings(OWN, 5), &[(HIGH, NORMAL)]);
        assert_eq!(out, ["close DB0XXX", "close DB0YYY"]);
        assert!(!b.flex.knows(at("DB0YYY")) && b.flex.knows(at(HIGH)));
        b.flex.down(b.now, at("DB0YYY"));
        b.flex.down(b.now, at(HIGH));
        assert_eq!(b.taken(), ["open DB0XXX"]);
        b.flex.up(b.now, at(HIGH));
        assert_eq!(b.taken(), ["DB0XXX:05   "]);
        // switched off
        b.flex.configure(b.now, Settings::default(), BTreeMap::new(), &[]);
        assert_eq!(b.taken(), ["close DB0XXX"]);
        assert_eq!(b.flex.poll(b.now), None);
    }

    #[test]
    fn local_neighbours() {
        let mailbox = ("DB0NOD-8", local(1, 9, LinkOption::Normal));
        let quiet = ("DL1BOX", local(5, 0, LinkOption::OwnHidden));
        let mut b = Bed::new(OWN, 7, &[mailbox, quiet, (HIGH, NORMAL)]);
        assert!(!b.flex.knows(at("DB0NOD-8")));
        assert_eq!(b.flex.route(call("DB0NOD-9")), Some((at("DB0NOD-8"), 1)));
        assert_eq!(b.state("DB0NOD-8"), PeerState::Up);
        b.link(HIGH, 1);
        let slot = |c: &str| b.flex.table[&call(c)].slots.get(&at(HIGH)).copied();
        assert_eq!(slot("DB0NOD-8"), Some(Slot::Told { cost: 2, high: 9, again: false }));
        assert_eq!(slot("DL1BOX"), None);
        b.flex.ask(b.now, 7, call("DL1BOX"), false);
        assert_eq!(b.taken(), ["route 7 DB0NOD DL1BOX"]);
        // another cost, then none
        let peers = [("DB0NOD-8", local(9, 9, LinkOption::Normal)), (HIGH, NORMAL)];
        assert_eq!(b.configure(settings(OWN, 7), &peers), ["DB0XXX:3DB0NOD8911 "]);
        assert_eq!(b.configure(settings(OWN, 7), &[(HIGH, NORMAL)]), ["DB0XXX:3DB0NOD890 "]);
        assert_eq!(b.cost("DL1BOX"), None);
    }

    #[test]
    fn ranges_of_ssids() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        b.gets(HIGH, "3DB0QQQ0710 DB0QQQ8820 DB0QQQ9;30 \r");
        for (to, cost) in [("DB0QQQ", 10), ("DB0QQQ-7", 10), ("DB0QQQ-8", 20), ("DB0QQQ-11", 30)] {
            assert_eq!(b.cost(to), Some(cost), "{to}");
        }
        assert_eq!(b.cost("DB0QQQ-12"), None);
        // the range of the way that is used
        b.gets("DB0YYY", "3DB0QQQ0?5 \r");
        assert_eq!((b.cost("DB0QQQ-12"), b.via("DB0QQQ-12").unwrap()), (Some(5), "DB0YYY".into()));
        // (one of its own goes first)
        assert_eq!((b.cost("DB0QQQ-8"), b.via("DB0QQQ-8").unwrap()), (Some(20), HIGH.into()));
        let d = b.flex.destinations().find(|d| d.call == call("DB0QQQ")).unwrap();
        assert_eq!((d.high, d.cost, d.via), (15, 5, at("DB0YYY")));
    }

    #[test]
    fn compression_is_agreed_by_both() {
        let mut b = Bed::new(OWN, 0, &[]);
        let s = Settings { compression: true, ..settings(OWN, 0) };
        b.configure(s, &[(HIGH, NORMAL), ("DB0YYY", NORMAL), ("DB0ZZZ", NORMAL)]);
        for (n, init) in [(HIGH, "0?  !\r"), ("DB0YYY", "0?   \r"), ("DB0ZZZ", "0?%!\r")] {
            b.flex.up(b.now, at(n));
            assert_eq!(b.taken(), [format!("{n}:00  !")]);
            b.gets(n, init);
        }
        assert_eq!(b.flex.compressed().collect::<Vec<_>>(), [at(HIGH)]);
    }

    #[test]
    fn neighbours_find_each_other() {
        let mut b = Bed { flex: FlexNet::default(), now: 0, stuck: false };
        b.flex.configure(0, settings(OWN, 0), BTreeMap::new(), &[PORT]);
        assert!(b.wait(9000).is_empty());
        assert_eq!(b.wait(2000), ["announce 1"]);
        assert_eq!(b.wait(300_000), ["announce 1"]);
        // on this port only, and not the node itself
        b.flex.announced(b.now, Neighbour { port: Port(2), call: call(HIGH) });
        b.flex.announced(b.now, at(OWN));
        assert_eq!(b.flex.peers().count(), 0);
        // the lower call sets the link up, three times; first the other has to know it
        b.flex.announced(b.now, at(HIGH));
        assert_eq!(b.taken(), ["announce 1"]);
        assert!(b.flex.knows(at(HIGH)) && b.info(HIGH).found);
        b.flex.announced(b.now, at(HIGH));
        assert!(b.wait(FIRST_CALL - 1000).is_empty());
        assert_eq!(b.wait(1000), ["open DB0XXX"]);
        b.flex.down(b.now, at(HIGH));
        assert!(b.wait(61_000).contains(&"open DB0XXX".to_string()));
        b.flex.down(b.now, at(HIGH));
        assert!(b.wait(181_000).contains(&"open DB0XXX".to_string()));
        b.flex.down(b.now, at(HIGH));
        assert!(!b.flex.knows(at(HIGH)));
        // the higher waits to be called
        b.flex.announced(b.now, at(LOW));
        assert_eq!(b.taken(), ["announce 1"]);
        assert!(b.wait(60_000).is_empty());
        assert!(b.flex.knows(at(LOW)));
        b.wait(FOUND_KEPT + 1000);
        assert!(!b.flex.knows(at(LOW)));
        // not without end
        for i in 0..100 {
            b.flex.announced(b.now, at(&format!("DB{i}X")));
        }
        assert_eq!(b.flex.peers().count(), MAX_FOUND);
    }

    #[test]
    fn asking_for_the_way() {
        let mut b = Bed::new(OWN, 3, &[(HIGH, NORMAL)]);
        b.link(HIGH, 1);
        b.gets(HIGH, "3DB0QQQ0?10 \r");
        assert!(!b.flex.ask(b.now, 1, call("DB0ZZZ"), false));
        assert!(!b.flex.ask(b.now, 1, call("DB0NOD-2"), false));
        // a neighbour is known to be next
        assert!(b.flex.ask(b.now, 1, call(HIGH), false));
        assert_eq!(b.taken(), ["route 1 DB0NOD DB0XXX"]);
        assert!(b.flex.ask(b.now, 1, call("DB0XXX-3"), true));
        assert_eq!(b.taken(), ["route 1 DB0NOD (1) DB0XXX DB0XXX-3"]);
        // others are asked for
        assert!(b.flex.ask(b.now, 77_000, call("DB0QQQ-4"), false));
        assert_eq!(b.taken(), ["DB0XXX:6!    1DB0NOD DB0XXX DB0QQQ-4"]);
        // another number than any that is open
        assert!(b.gets(HIGH, "7#    9DB0NOD DB0XXX DB0QQQ-4").is_empty());
        let out = b.gets(HIGH, "7%    1DB0NOD DB0XXX DB0RRR DB0QQQ-4\r");
        assert_eq!(out, ["route 77000 DB0NOD DB0XXX DB0RRR DB0QQQ-4"]);
        assert!(b.gets(HIGH, "7%    1DB0NOD DB0XXX DB0RRR DB0QQQ-4").is_empty());
        // no answer
        assert!(b.flex.ask(b.now, 5, call("DB0QQQ"), false));
        b.taken();
        assert!(b.wait(31_000).contains(&"route 5 -".to_string()));
        // with costs each node may answer: the longest one after a while
        assert!(b.flex.ask(b.now, 6, call("DB0QQQ"), true));
        assert_eq!(b.taken(), ["DB0XXX:6!`   3DB0NOD (1) DB0XXX DB0QQQ"]);
        assert!(b.gets(HIGH, "7#`   3DB0NOD (1) DB0XXX (4) DB0RRR").is_empty());
        assert!(b.gets(HIGH, "7%`   3DB0NOD (1) DB0XXX (4) DB0RRR (2) DB0QQQ").is_empty());
        let out = b.wait(3100);
        assert!(out.contains(&"route 6 DB0NOD (1) DB0XXX (4) DB0RRR (2) DB0QQQ".to_string()));
        // the number of open ones has an end
        for i in 0..200 {
            assert!(b.flex.ask(b.now, i, call("DB0QQQ"), false));
        }
        assert_eq!(b.flex.asks.len(), 100);
    }

    #[test]
    fn queries_on_their_way() {
        let peers = [("IW2OHX-12", NORMAL), ("IR3UHU-2", NORMAL)];
        let mut b = Bed::new("IW2OHX-14", 14, &peers);
        b.link("IW2OHX-12", 1);
        b.link("IR3UHU-2", 1);
        b.gets("IR3UHU-2", "3DB0TOD0?10 HB9AJ 0?10 \r");
        // as captured before and behind this node
        let q = |b: &mut Bed, from: &str, text: &str| {
            let out = b.gets(from, text);
            out.into_iter().filter(|s| s.contains(":6") || s.contains(":7")).collect::<Vec<_>>()
        };
        assert_eq!(
            q(&mut b, "IW2OHX-12", "6#  206IW2OHX-13 IW2OHX-4 IW2OHX-12 IW2OHX-14 DB0TOD"),
            ["IR3UHU-2:6$  206IW2OHX-13 IW2OHX-4 IW2OHX-12 IW2OHX-14 IR3UHU-2 DB0TOD"]
        );
        assert_eq!(
            q(&mut b, "IW2OHX-12", "6\"  234IR2UFV IW2OHX-12 IW2OHX-14 HB9AJ-0"),
            ["IR3UHU-2:6#  234IR2UFV IW2OHX-12 IW2OHX-14 IR3UHU-2 HB9AJ"]
        );
        // this node is not named: it does so itself
        assert_eq!(
            q(&mut b, "IW2OHX-12", "6\"  234IR2UFV IW2OHX-12 HB9AJ"),
            ["IR3UHU-2:6#  234IR2UFV IW2OHX-12 IW2OHX-14 IR3UHU-2 HB9AJ"]
        );
        // the last node before the station, and the station itself
        for to in ["IR3UHU-2", "IW2OHX-14"] {
            let chain = if to == "IW2OHX-14" { "" } else { "IW2OHX-14 " };
            let text = format!("6\"    4IR2UFV IW2OHX-12 {chain}{to}");
            let answer = format!("IW2OHX-12:7#    4IR2UFV IW2OHX-12 {chain}{to}");
            assert_eq!(q(&mut b, "IW2OHX-12", &text), [answer]);
        }
        assert_eq!(
            q(&mut b, "IW2OHX-12", "6!`   4IW2OHX-12 (1) IW2OHX-14 IR3UHU-7"),
            ["IW2OHX-12:7\"`   4IW2OHX-12 (1) IW2OHX-14 (1) IR3UHU-2 IR3UHU-7"]
        );
        // no way, and none but back
        assert_eq!(
            q(&mut b, "IW2OHX-12", "6!    4IW2OHX-12 IW2OHX-14 DB0ZZZ"),
            ["IW2OHX-12:7\"    4IW2OHX-12 IW2OHX-14 ???"]
        );
        // round in circles: captured, too many hops
        let text = "6$    8IR2UFV IW2OHX-14 IQ2LB IW2OHX-12 IW2OHX-14 DB0TOD";
        assert!(q(&mut b, "IW2OHX-12", text).is_empty());
        let text = "6Q    8IW2OHX-12 IW2OHX-14 DB0TOD";
        assert!(q(&mut b, "IW2OHX-12", text).is_empty());
        assert!(!q(&mut b, "IW2OHX-12", &text.replace('Q', "P")).is_empty());
        // back along the chain
        let chain = "IR2UFV IW2OHX-12 IW2OHX-14 IR3UHU-2 IR1UAW-10";
        assert_eq!(
            q(&mut b, "IR3UHU-2", &format!("7&   70{chain}")),
            [format!("IW2OHX-12:7'   70{chain}")]
        );
        // the node before is no neighbour: towards the asking one
        b.gets("IW2OHX-12", "3IR2UFV085 \r");
        assert_eq!(
            q(&mut b, "IR3UHU-2", "7&   70IR2UFV IW2OHX-4 IW2OHX-14 IR3UHU-2 DB0TOD").len(),
            1
        );
    }

    #[test]
    fn a_neighbour_that_takes_nothing_gets_no_more() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), ("DB0YYY", NORMAL)]);
        b.link(HIGH, 1);
        b.link("DB0YYY", 1);
        b.stuck = true;
        let many: String = (0..2000).map(|i| format!("Q{:<5}005 ", i)).collect();
        let mut sent = 0;
        for _ in 0..100 {
            b.gets("DB0YYY", &format!("3{many}\r"));
            sent += b.gets(HIGH, "2").len() + b.gets(HIGH, "3+\r").len();
            b.now += 1000;
        }
        assert!(sent <= 40, "{sent}");
        // all of it once it does
        b.stuck = false;
        b.flex.waiting(b.now, at(HIGH), 0);
        let mut records = 0;
        for _ in 0..100 {
            let out = b.wait(1000);
            records += out.iter().map(|s| s.matches("006 ").count()).sum::<usize>();
            assert!(out.iter().all(|s| s.len() <= 200 + 7));
            if out.contains(&"DB0XXX:3+".to_string()) {
                b.gets(HIGH, "3-\r");
            }
        }
        assert!(records >= 1800, "{records}");
    }

    #[test]
    fn a_full_table_asks_again_once_there_is_room() {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 1);
        let all = |cost: u32, n: usize| -> String {
            (0..n).map(|i| format!("Q{i:<5}00{cost} ")).collect()
        };
        b.gets(HIGH, &format!("3{}\r", all(5, 6000)));
        assert_eq!(b.flex.table.len(), table::MAX_DESTINATIONS);
        b.gets(HIGH, &format!("3{}\r", all(0, 3000)));
        let out = b.wait(181_000);
        assert_eq!(out.iter().filter(|s| *s == "DB0XXX:43000!").count(), 1, "{out:?}");
    }

    #[test]
    fn anything_may_come() {
        let mut r = Random(4711);
        let peers = [
            (LOW, NORMAL),
            (HIGH, node(LinkOption::Dearer)),
            ("DB0YYY", node(LinkOption::Silent)),
            ("DL1BOX", local(u32::MAX, 200, LinkOption::Normal)),
        ];
        let mut b = Bed::new(OWN, 200, &peers);
        let words = [
            "0?  !",
            "1",
            "2",
            "3",
            "3+",
            "3-",
            "+",
            "-",
            ":",
            ";",
            "41!",
            "49999",
            "6",
            "7",
            " ",
            "\r",
            "DB0AAA",
            "DB0NOD",
            "DB0QQQ0?",
            "DB0XXX00",
            "5 ",
            "0 ",
            "60000 ",
            "~",
            "`",
            "(9)",
            "6!    1DB0AAA DB0NOD DB0QQQ",
            "7!    1DB0NOD DB0QQQ",
            "99999999999999999999",
            "-15",
        ];
        for round in 0..12_000 {
            let from = at([LOW, HIGH, "DB0YYY", "DL1BOX", "DB0ZZZ"][r.below(5)]);
            let mut data = Vec::new();
            match r.below(3) {
                0 => data.extend((0..r.below(300)).map(|_| r.next() as u8)),
                1 => (0..r.below(12)).for_each(|_| {
                    data.extend_from_slice(words[r.below(words.len())].as_bytes());
                }),
                _ => {
                    let call: String =
                        (0..3).map(|_| char::from(b'A' + r.below(26) as u8)).collect();
                    let cost = r.below(4000);
                    data = format!("3{call:<6}0?{cost} \r").into_bytes();
                }
            }
            match r.below(300) {
                0 => b.flex.up(b.now, from),
                1 => b.flex.down(b.now, from),
                2 => b.flex.restarted(b.now, from),
                3 => b.flex.announced(b.now, from),
                4 => _ = b.flex.ask(b.now, 1, call("DB0QQQ"), round % 2 == 0),
                5..20 => b.flex.received(b.now, from, false, b"08%!\r"),
                20..40 => b.flex.received(b.now, from, false, b"15\r"),
                _ => b.flex.received(b.now, from, r.below(4) == 0, &data),
            }
            b.taken();
            if r.below(4) == 0 {
                b.now += r.below(20_000) as u64;
                b.flex.poll(b.now);
                b.taken();
            }
            assert!(b.flex.table.len() <= table::MAX_DESTINATIONS + peers.len());
            assert!(b.flex.held.len() <= b.flex.table.len());
            assert!(b.flex.asks.len() <= 100);
        }
        assert!(b.flex.destinations().count() > 0);
        b.flex.peers().for_each(drop);
        // nothing at all is known without settings
        let mut none = FlexNet::default();
        none.up(0, at(LOW));
        none.received(0, at(LOW), false, b"0?  !\r");
        none.announced(0, at(LOW));
        assert_eq!((none.poll(0), none.take()), (None, Vec::new()));
    }
}

/// Partners at the other end of a link that loses nothing and keeps the order.
mod partners {
    use super::*;

    /// A node that ends the link at every offence, and keeps back what it has to tell until a
    /// frame is full or it is asked.
    struct Strict {
        /// Its own destinations, and the cost it has told.
        own: BTreeMap<Callsign, (u32, u32)>,
        learned: BTreeMap<Callsign, u32>,
        /// 0: may send, 1: the other one, 2: has asked, 3: is handing over.
        token: u8,
        due: VecDeque<Callsign>,
        buffer: Vec<Item>,
        asked: u64,
        out: Vec<Vec<u8>>,
        offences: Vec<String>,
    }

    impl Strict {
        fn new(first: bool) -> Strict {
            Strict {
                own: BTreeMap::new(),
                learned: BTreeMap::new(),
                token: u8::from(!first),
                due: VecDeque::new(),
                buffer: Vec::new(),
                asked: 0,
                out: vec![b"0?  !\r".to_vec()],
                offences: Vec::new(),
            }
        }

        fn change(&mut self, call: Callsign, cost: u32) {
            let old = self.own.entry(call).or_insert((0, 0));
            if old.0 != cost {
                old.0 = cost;
                self.due.push_back(call);
            }
        }

        fn flush(&mut self, end: bool) {
            let mut items = std::mem::take(&mut self.buffer);
            items.extend(end.then_some(Item::Give));
            self.out.push(Message::Routes(items).write());
        }

        fn received(&mut self, now: u64, data: &[u8]) {
            match Message::read(data).unwrap() {
                Message::Init { .. } => self.out.push(Message::Poll.write()),
                Message::Poll => self.out.push(b"11\r".to_vec()),
                Message::Routes(items) => {
                    assert!(data.len() <= 204);
                    for i in items {
                        match (i, self.token) {
                            (Item::Ask, 0) => self.token = 3,
                            (Item::Give, 2) => self.token = 0,
                            (Item::Give, 1) => self.token = 3,
                            (Item::Record(r), 1..) if r.cost == 0 => {
                                self.learned.remove(&r.call);
                            }
                            (Item::Record(r), 1..) => _ = self.learned.insert(r.call, r.cost),
                            (i, t) => self.offences.push(format!("{i:?} in {t} at {now}")),
                        }
                    }
                }
                _ => {}
            }
        }

        fn run(&mut self, now: u64) {
            if self.token == 1 && !self.due.is_empty() {
                (self.token, self.asked) = (2, now);
                self.out.push(b"3+\r".to_vec());
            }
            if self.token == 2 && now > self.asked + 300_000 {
                self.offences.push(format!("no answer at {now}"));
            }
            if self.token == 0 || self.token == 3 {
                while let Some(call) = self.due.pop_front() {
                    let (cost, told) = self.own.get_mut(&call).unwrap();
                    if cost != told {
                        *told = *cost;
                        let high = call.ssid();
                        self.buffer.push(Item::Record(Record { call, high, cost: *cost }));
                    }
                    let len = |i: &Item| if let Item::Record(r) = i { r.len() } else { 1 };
                    if self.buffer.iter().map(len).sum::<usize>() > 180 {
                        self.flush(false);
                    }
                }
            }
            if self.token == 3 {
                self.flush(true);
                self.token = 1;
            }
        }
    }

    fn against_a_strict_partner(partner: &str, seed: u64) {
        let mut r = Random(seed);
        let (partner, source) = (at(partner), at("DB0SRC"));
        let mut f = FlexNet::default();
        let peers = [partner, source].map(|n| (n, node(LinkOption::Normal))).into();
        let own = settings("DB0NOD", 0);
        let mut now = 0;
        f.configure(now, own.clone(), peers, &[]);
        f.take();
        let mut s = Strict::new(partner.call < own.call);
        for n in [partner, source] {
            f.up(now, n);
        }
        f.received(now, source, false, b"0?%!\r");
        f.received(now, source, false, b"11\r");
        let name = |c: char, i: usize| call(&format!("{c}{i}A"));
        for i in 0..1500 {
            s.change(name('S', i), 1 + r.below(500) as u32);
        }
        let mut to_strict: VecDeque<Vec<u8>> = VecDeque::new();
        let mut to_us: VecDeque<Vec<u8>> = VecDeque::new();
        let mut truth = BTreeMap::new();
        let mut frames = 0;
        for step in 0..200_000 {
            // until nothing is under way
            let ways = to_strict.is_empty() && to_us.is_empty();
            let ways = ways && s.due.is_empty() && s.buffer.is_empty();
            if step > 60_000 && ways && f.peers[&partner].link.due.is_empty() {
                break;
            }
            // changes on both sides, at last none
            if step < 30_000 {
                if step < 1500 || r.below(20) == 0 {
                    let i = if step < 1500 { step } else { r.below(1500) };
                    let cost = if r.below(4) == 0 { 0 } else { 1 + r.below(600) as u32 };
                    let c = name('R', i);
                    truth.insert(c, cost);
                    let text =
                        Message::Routes(vec![Item::Record(Record { call: c, high: 0, cost })]);
                    f.received(now, source, false, &text.write());
                }
                if r.below(20) == 0 {
                    s.change(name('S', r.below(1500)), r.below(500) as u32);
                }
            }
            match r.below(4) {
                0 => {
                    if let Some(d) = to_strict.pop_front() {
                        s.received(now, &d);
                        f.waiting(now, partner, to_strict.len());
                    }
                }
                1 => {
                    if let Some(d) = to_us.pop_front() {
                        f.received(now, partner, false, &d);
                    }
                }
                2 => s.run(now),
                _ => {
                    now += r.below(if step < 30_000 { 200 } else { 2000 }) as u64;
                    f.poll(now);
                }
            }
            for o in f.take() {
                match o {
                    Out::Send { to, data } if to == partner => {
                        frames += 1;
                        to_strict.push_back(data);
                    }
                    Out::Send { to, data } => {
                        // the source takes everything and gives the right to send at once
                        f.waiting(now, to, 0);
                        if data == b"3+\r" {
                            f.received(now, to, false, b"3-\r");
                        }
                        if data.first() == Some(&b'2') {
                            f.received(now, to, false, b"11\r");
                        }
                    }
                    o => panic!("{o:?} at {now}"),
                }
            }
            to_us.extend(s.out.drain(..));
            assert!(s.offences.is_empty(), "seed {seed}: {:?}", s.offences);
        }
        // everything has arrived on both sides
        for (c, (cost, _)) in &s.own {
            let known = f.table.get(c).and_then(|e| e.slots.get(&partner));
            let known = known.map(|s| if let Slot::Learned { cost, .. } = s { *cost } else { 0 });
            assert_eq!(known.unwrap_or(0), *cost, "{c}");
        }
        let link = f.peers[&partner].link.cost().unwrap();
        for (c, cost) in &truth {
            let told = s.learned.get(c).copied().unwrap_or(0);
            let (least, now) =
                if *cost == 0 { (0, 0) } else { (cost + link, cost + cost / 8 + link) };
            assert!(told >= least && told * 4 <= now * 5, "{c}: {told}, {now}");
        }
        assert!(frames < 12_000, "{frames}");
    }

    #[test]
    fn a_strict_partner_finds_nothing_to_object_to() {
        for seed in 1..4 {
            against_a_strict_partner("DB0AAA", seed);
            against_a_strict_partner("DB0ZZZ", seed + 100);
        }
    }
}

mod nets {
    use super::*;

    mod failures;
    mod others;

    use others::{Kind, Other};

    /// A node of the net: this one, or one of another program.
    enum Router {
        Pax(Box<FlexNet>),
        Other(Other),
    }

    impl Router {
        fn pax(&self) -> &FlexNet {
            match self {
                Router::Pax(f) => f,
                Router::Other(_) => panic!(),
            }
        }

        fn pax_mut(&mut self) -> &mut FlexNet {
            match self {
                Router::Pax(f) => f,
                Router::Other(_) => panic!(),
            }
        }

        fn route(&self, to: Callsign) -> Option<(Neighbour, u32)> {
            match self {
                Router::Pax(f) => f.route(to),
                Router::Other(o) => o.route(to),
            }
        }

        fn up(&mut self, now: u64, n: Neighbour) {
            match self {
                Router::Pax(f) => f.up(now, n),
                Router::Other(o) => o.up(now, n),
            }
        }

        fn down(&mut self, now: u64, n: Neighbour) {
            match self {
                Router::Pax(f) => f.down(now, n),
                Router::Other(o) => o.down(now, n),
            }
        }

        fn received(&mut self, now: u64, n: Neighbour, data: &[u8]) {
            match self {
                Router::Pax(f) => f.received(now, n, false, data),
                Router::Other(o) => o.received(now, n, data),
            }
        }

        fn waiting(&mut self, now: u64, n: Neighbour, frames: usize) {
            match self {
                Router::Pax(f) => f.waiting(now, n, frames),
                Router::Other(o) => o.waiting(now, n, frames),
            }
        }

        fn poll(&mut self, now: u64) -> Option<u64> {
            match self {
                Router::Pax(f) => f.poll(now),
                Router::Other(o) => o.poll(now),
            }
        }

        fn take(&mut self) -> Vec<Out> {
            match self {
                Router::Pax(f) => f.take(),
                Router::Other(o) => o.take(),
            }
        }
    }

    /// A link between two of the routers: up when `on` and set up, with the frames under way.
    struct Wire {
        ends: [usize; 2],
        delay: u64,
        on: bool,
        up: bool,
        way: [VecDeque<(u64, Vec<u8>)>; 2],
    }

    struct Net {
        now: u64,
        routers: Vec<Router>,
        next: Vec<u64>,
        wires: Vec<Wire>,
        answers: Vec<Out>,
        records: usize,
        turns: usize,
        frames: usize,
    }

    fn name(i: usize) -> Callsign {
        call(&format!("DB{i}NET"))
    }

    impl Net {
        fn new(routers: usize, locals: usize, links: &[(usize, usize, u64)]) -> Net {
            Net::with(routers, locals, links, |_| None)
        }

        /// `other`: the nodes that are of another program.
        fn with(
            routers: usize,
            locals: usize,
            links: &[(usize, usize, u64)],
            other: impl Fn(usize) -> Option<Kind>,
        ) -> Net {
            let mut net = Net {
                now: 0,
                routers: Vec::new(),
                next: vec![0; routers],
                wires: Vec::new(),
                answers: Vec::new(),
                records: 0,
                turns: 0,
                frames: 0,
            };
            for &(a, b, delay) in links {
                let way = Default::default();
                net.wires.push(Wire { ends: [a, b], delay, on: true, up: false, way });
            }
            for i in 0..routers {
                let mut peers = BTreeMap::new();
                for (w, wire) in net.wires.iter().enumerate() {
                    if let Some(side) = wire.ends.iter().position(|e| *e == i) {
                        let n = Neighbour { port: Port(w as u32), call: name(wire.ends[1 - side]) };
                        peers.insert(n, node(LinkOption::Normal));
                    }
                }
                for l in 0..locals {
                    let n = Neighbour { port: Port(99), call: call(&format!("DL{i}L{l}")) };
                    peers.insert(n, local(1, 0, LinkOption::Normal));
                }
                net.routers.push(match other(i) {
                    Some(kind) => Router::Other(Other::new(kind, name(i), 9, &peers)),
                    None => {
                        let mut f = FlexNet::default();
                        f.configure(0, settings(&format!("{}-0", name(i)), 9), peers, &[]);
                        Router::Pax(Box::new(f))
                    }
                });
            }
            net
        }

        fn neighbour(&self, w: usize, side: usize) -> Neighbour {
            Neighbour { port: Port(w as u32), call: name(self.wires[w].ends[1 - side]) }
        }

        fn switch(&mut self, w: usize, on: bool) {
            self.wires[w].on = on;
            if !on {
                self.end(w);
            }
        }

        fn end(&mut self, w: usize) {
            self.wires[w].up = false;
            for side in 0..2 {
                self.wires[w].way[side].clear();
                let (n, i) = (self.neighbour(w, side), self.wires[w].ends[side]);
                self.routers[i].down(self.now, n);
                self.next[i] = self.now;
            }
        }

        fn take(&mut self, i: usize) {
            for o in self.routers[i].take() {
                let (Out::Send { to, .. } | Out::Open { to } | Out::Close { to }) = &o else {
                    self.answers.push(o);
                    continue;
                };
                let w = to.port.0 as usize;
                let side = self.wires[w].ends.iter().position(|e| *e == i).unwrap();
                let to = *to;
                match o {
                    Out::Send { data, .. } => {
                        self.frames += 1;
                        if let Some(Message::Routes(items)) = Message::read(&data) {
                            let count =
                                |f: fn(&Item) -> bool| items.iter().filter(|i| f(i)).count();
                            self.records += count(|i| matches!(i, Item::Record(_)));
                            self.turns += count(|i| matches!(i, Item::Ask));
                        }
                        let wire = &mut self.wires[w];
                        if wire.up {
                            // one after the other
                            let free = wire.way[side].back().map_or(0, |(t, _)| *t);
                            wire.way[side].push_back((free.max(self.now) + wire.delay, data));
                            let len = wire.way[side].len();
                            self.routers[i].waiting(self.now, to, len);
                            self.next[i] = self.now;
                        }
                    }
                    Out::Open { .. } if self.wires[w].on => {
                        if !self.wires[w].up {
                            self.wires[w].up = true;
                            for s in 0..2 {
                                let (n, e) = (self.neighbour(w, s), self.wires[w].ends[s]);
                                self.routers[e].up(self.now, n);
                                self.next[e] = self.now;
                            }
                        }
                    }
                    Out::Open { .. } => {
                        self.routers[i].down(self.now, to);
                        self.next[i] = self.now;
                    }
                    _ => panic!("{} closes the link to {}", name(i), to.call),
                }
            }
        }

        fn run(&mut self, ms: u64) {
            let end = self.now + ms;
            loop {
                let ways = self.wires.iter().flat_map(|w| &w.way);
                let frame = ways.filter_map(|q| q.front()).map(|(t, _)| *t).min();
                let next = self.next.iter().copied().chain(frame).min().unwrap_or(end);
                if next > end {
                    self.now = end;
                    return;
                }
                self.now = self.now.max(next);
                for w in 0..self.wires.len() {
                    for side in 0..2 {
                        let q = &mut self.wires[w].way[side];
                        let Some((_, data)) = q.pop_front_if(|(t, _)| *t <= self.now) else {
                            continue;
                        };
                        let left = q.len();
                        let [a, b] = [self.wires[w].ends[side], self.wires[w].ends[1 - side]];
                        let (to, from) = (self.neighbour(w, side), self.neighbour(w, 1 - side));
                        self.routers[b].received(self.now, from, &data);
                        self.routers[a].waiting(self.now, to, left);
                        self.next[a] = self.now;
                        self.next[b] = self.now;
                    }
                }
                for i in 0..self.routers.len() {
                    if self.next[i] <= self.now {
                        self.next[i] = self.routers[i].poll(self.now).unwrap_or(u64::MAX);
                    }
                    self.take(i);
                }
            }
        }

        /// The routers that `from` can reach over the links that are up.
        fn reached(&self, from: usize) -> BTreeSet<usize> {
            let mut all = BTreeSet::from([from]);
            loop {
                let len = all.len();
                for w in self.wires.iter().filter(|w| w.up) {
                    if w.ends.iter().any(|e| all.contains(e)) {
                        all.extend(w.ends);
                    }
                }
                if all.len() == len {
                    return all;
                }
            }
        }

        /// Follows the ways to every destination; false: one goes round in circles or ends.
        fn ways_lead_there(&self, locals: usize) -> Result<(), String> {
            for from in 0..self.routers.len() {
                let reached = self.reached(from);
                for to in 0..self.routers.len() {
                    let mut calls: Vec<Callsign> =
                        (0..locals).map(|l| call(&format!("DL{to}L{l}"))).collect();
                    if to != from {
                        calls.push(call(&format!("{}-9", name(to))));
                    }
                    for c in calls {
                        let route = self.routers[from].route(c);
                        if route.is_some() != reached.contains(&to) {
                            return Err(format!("{from} to {c}: {route:?}"));
                        }
                        let (mut here, mut hops) = (from, 0);
                        while here != to && route.is_some() {
                            let Some((n, _)) = self.routers[here].route(c) else {
                                return Err(format!("{from} to {c} ends at {here}"));
                            };
                            let ends = self.wires[n.port.0 as usize].ends;
                            here = if ends[0] == here { ends[1] } else { ends[0] };
                            hops += 1;
                            if hops > self.routers.len() {
                                return Err(format!("{from} to {c} goes round at {here}"));
                            }
                        }
                    }
                }
            }
            Ok(())
        }

        /// What each router has told is what its neighbour knows, and is still about true.
        fn costs_agree(&self) {
            for (w, wire) in self.wires.iter().enumerate().filter(|(_, w)| w.up) {
                for side in 0..2 {
                    let (a, b) = (
                        self.routers[wire.ends[side]].pax(),
                        self.routers[wire.ends[1 - side]].pax(),
                    );
                    let (to, from) = (self.neighbour(w, side), self.neighbour(w, 1 - side));
                    let link = a.peers[&to].link.cost().unwrap();
                    assert!(a.peers[&to].link.due.is_empty());
                    for (c, e) in &a.table {
                        let there = b.table.get(c).and_then(|e| e.slots.get(&from));
                        match (e.slots.get(&to), there) {
                            (
                                Some(Slot::Told { cost, .. }),
                                Some(Slot::Learned { cost: k, .. }),
                            ) => {
                                assert_eq!(cost, k, "{c}");
                                let best = e.best.unwrap().cost;
                                let new = best + best / 8 + link;
                                let ok = best + link <= *cost && *cost * 4 <= new * 5;
                                assert!(ok, "{c} {cost} {new}");
                            }
                            (Some(Slot::Told { .. }), there) => panic!("{c}: {there:?}"),
                            (here, Some(Slot::Learned { .. })) => panic!("{c}: {here:?}"),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    /// A ring of ten with links across and one arm.
    const LINKS: [(usize, usize, u64); 14] = [
        (0, 1, 50),
        (1, 2, 200),
        (2, 3, 100),
        (3, 4, 700),
        (4, 5, 50),
        (5, 6, 300),
        (6, 7, 100),
        (7, 8, 1500),
        (8, 0, 250),
        (1, 6, 900),
        (2, 7, 150),
        (3, 8, 50),
        (0, 4, 2000),
        (5, 9, 400),
    ];

    #[test]
    fn a_net_whose_links_fail_and_return() {
        let locals = 6;
        let destinations = 10 * (locals + 1);
        for seed in [3, 77, 1234] {
            let mut r = Random(seed);
            let mut net = Net::new(10, locals, &LINKS);
            net.run(600_000);
            net.ways_lead_there(locals).unwrap();
            net.costs_agree();
            // each destination over each link once or a few times
            let limit = LINKS.len() * destinations * 4;
            assert!(net.records < limit, "{}", net.records);
            for _ in 0..12 {
                let w = r.below(LINKS.len());
                let on = !net.wires[w].on;
                net.records = 0;
                net.switch(w, on);
                let wait = 1000 + r.next() % 400_000;
                net.run(wait);
                assert!(net.records < limit, "{}", net.records);
            }
            net.run(1_800_000);
            net.ways_lead_there(locals).unwrap();
            net.costs_agree();
            // quiet: nothing is told any more
            net.records = 0;
            net.run(3_600_000);
            assert_eq!(net.records, 0);
            // everything back, then a part cut off
            for w in 0..LINKS.len() {
                net.switch(w, true);
            }
            net.run(1_800_000);
            net.ways_lead_there(locals).unwrap();
            net.records = 0;
            net.switch(13, false);
            net.run(120_000);
            net.ways_lead_there(locals).unwrap();
            // the ways left lead back to where it was: they are given up one after the other
            assert!(net.records < LINKS.len() * (locals + 1) * 24, "{}", net.records);
            net.costs_agree();
        }
    }

    #[test]
    fn two_nodes_with_nothing_to_say_are_quiet() {
        let mut net = Net::new(2, 0, &[(0, 1, 100)]);
        net.run(3_600_000);
        (net.turns, net.frames) = (0, 0);
        net.run(3_600_000);
        // one each in ten minutes; polls and their answers
        assert!(net.turns <= 13, "{}", net.turns);
        assert!(net.frames <= 13 * 2 + 21 * 4, "{}", net.frames);
        assert_eq!(net.records, 0);
    }

    #[test]
    fn the_way_through_a_net() {
        let mut net = Net::new(4, 1, &[(0, 1, 50), (1, 2, 50), (2, 3, 50)]);
        net.run(300_000);
        for (n, to, costs, chain) in [
            (1, "DL3L0", false, "DB0NET DB1NET DB2NET DB3NET DL3L0"),
            (2, "DB3NET-5", false, "DB0NET DB1NET DB2NET DB3NET DB3NET-5"),
            (3, "DL3L0", true, "DB0NET (1) DB1NET (1) DB2NET (1) DB3NET (1) DL3L0"),
        ] {
            assert!(net.routers[0].pax_mut().ask(net.now, n, call(to), costs));
            net.next[0] = net.now;
            net.run(5000);
            let expected = Out::Route { number: n, chain: Some(chain.into()) };
            assert_eq!(net.answers.pop(), Some(expected));
        }
    }
}
