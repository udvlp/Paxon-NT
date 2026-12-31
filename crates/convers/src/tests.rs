use super::*;

/// Several servers with links between them, and users.
struct Net {
    ms: u64,
    servers: Vec<Convers>,
    /// The two ends of each link between servers: server and link number.
    links: Vec<[(usize, LinkId); 2]>,
    /// What each user has read since the last look.
    read: BTreeMap<(usize, LinkId), String>,
    ended: Vec<(usize, LinkId, End)>,
    /// The lines between servers.
    lines: Vec<(usize, String)>,
    next: LinkId,
}

impl Net {
    fn new(names: &[&str]) -> Net {
        let mut n = Net {
            ms: 1000,
            servers: Vec::new(),
            links: Vec::new(),
            read: BTreeMap::new(),
            ended: Vec::new(),
            lines: Vec::new(),
            next: 0,
        };
        for name in names {
            let mut c = Convers::new();
            c.set_name(n.now(), name, "PaxNet99");
            n.servers.push(c);
        }
        n
    }

    fn now(&self) -> Clock {
        // 24 December 2026, 14:05 local time
        Clock { ms: self.ms, unix: 1_798_117_500 + (self.ms / 1000) as i64, offset: 3600 }
    }

    fn link(&mut self, a: usize, b: usize) -> [(usize, LinkId); 2] {
        let l = self.dial(a, b);
        self.run();
        l
    }

    /// `a` calls `b`; nothing is delivered yet.
    fn dial(&mut self, a: usize, b: usize) -> [(usize, LinkId); 2] {
        self.next += 2;
        let l = [(a, self.next), (b, self.next + 1)];
        self.links.push(l);
        let now = self.now();
        self.servers[a].connect_server(now, l[0].1, true, b'\r');
        self.servers[b].connect_server(now, l[1].1, false, b'\r');
        l
    }

    fn cut(&mut self, l: [(usize, LinkId); 2]) {
        self.links.retain(|x| *x != l);
        let now = self.now();
        for (s, link) in l {
            self.servers[s].gone(now, link);
        }
        self.run();
    }

    fn login(&mut self, server: usize, name: &str, channel: i32) -> (usize, LinkId) {
        self.next += 2;
        let now = self.now();
        self.servers[server].login(now, self.next, name, channel);
        self.run();
        (server, self.next)
    }

    fn run(&mut self) {
        loop {
            let mut any = false;
            for s in 0..self.servers.len() {
                let now = self.now();
                self.servers[s].poll(now);
                for a in self.servers[s].take_actions() {
                    any = true;
                    self.act(s, a);
                }
            }
            if !any {
                return;
            }
        }
    }

    fn act(&mut self, s: usize, a: Action) {
        let now = self.now();
        match a {
            Action::Send { link, data } => {
                let far = self.links.iter().find_map(|l| match l {
                    [a, b] if *a == (s, link) => Some(*b),
                    [a, b] if *b == (s, link) => Some(*a),
                    _ => None,
                });
                match far {
                    Some((t, far)) => {
                        assert_eq!(data.last(), Some(&b'\r'));
                        let line = &data[..data.len() - 1];
                        self.lines.push((s, text::from_bytes(line).replace("/ÿ\u{80}", "")));
                        self.servers[t].line(now, far, line);
                    }
                    None => *self.read.entry((s, link)).or_default() += &text::from_bytes(&data),
                }
            }
            Action::End { link, why } => {
                self.ended.push((s, link, why));
                if let Some(i) = self.links.iter().position(|l| l.contains(&(s, link))) {
                    for (t, far) in self.links.remove(i) {
                        self.servers[t].gone(now, far);
                    }
                }
            }
        }
    }

    fn types(&mut self, user: (usize, LinkId), line: &str) {
        let now = self.now();
        self.servers[user.0].line(now, user.1, &to_bytes(line));
        self.run();
    }

    fn reads(&mut self, user: (usize, LinkId)) -> String {
        self.read.remove(&user).unwrap_or_default()
    }

    fn after(&mut self, ms: u64) {
        self.ms += ms;
        self.run();
    }

    fn took(&mut self) -> Vec<(usize, String)> {
        std::mem::take(&mut self.lines)
    }
}

#[test]
fn a_talk_over_three_servers() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    n.link(0, 1);
    let tom = n.login(0, "DL1AAA", 5);
    assert_eq!(
        n.reads(tom),
        "*** starting convers at db0aaa, PaxNet99\r* Type /help for help, /quit to leave.\r\
         *** (14:05) You are on channel 5, alone.\r\
         * Please tell the others your name and town: /personal Tom, Ulm\r"
    );
    n.types(tom, "/personal Tom, Ulm");
    n.types(tom, "/topic 73 & 55");
    // what comes later gets to know everything
    n.link(2, 1);
    let eva = n.login(2, "dl2bbb", 5);
    let text = n.reads(eva);
    assert!(text.contains("*** (14:05) You are on channel 5 with 1 user.\r"), "{text}");
    assert!(text.contains("*** Topic, set by dl1aaa:\r    73 & 55\r"), "{text}");
    n.reads(tom);
    n.types(eva, "/pers Eva");
    assert_eq!(n.reads(tom), "*** (14:05) dl2bbb@db0ccc set the personal text:\r    Eva\r");
    n.types(eva, "Hallo Grüße");
    assert_eq!(n.reads(tom), "<dl2bbb>: Hallo Grüße\r");
    n.reads(eva);
    n.types(tom, "/m dl2bbb nur für dich");
    assert_eq!(n.reads(eva), "<*dl1aaa*>: nur für dich\r");
    n.types(tom, "/away essen");
    assert_eq!(n.reads(eva), "*** (14:05) dl1aaa@db0aaa has gone away:\r    essen\r");
    n.types(eva, "/msg DL1AAA mahlzeit");
    assert_eq!(n.reads(eva), "*** DL1AAA is away (14:05): essen\r");
    n.reads(tom);
    n.types(tom, "/me winkt");
    assert_eq!(n.reads(eva), "*** dl1aaa@db0aaa winkt\r");
    n.types(eva, "/quit bis morgen");
    assert_eq!(n.reads(tom), "*** (14:05) dl2bbb@db0ccc left channel 5 (\"bis morgen\").\r");
    assert_eq!(n.ended, [(2, eva.1, End::Quit)]);
    n.types(eva, "nobody");
    assert_eq!(n.reads(tom), "");
}

#[test]
fn what_nobody_reads_stays() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    n.link(0, 1);
    let a = n.login(0, "dl1aaa", 5);
    let b = n.login(1, "dl2bbb", 7);
    n.took();
    n.reads(b);
    n.types(a, "is anybody here?");
    assert_eq!(n.took(), []);
    // on two channels
    n.types(b, "/join 5");
    n.types(b, "/channel 7");
    n.reads(b);
    n.types(a, "and now?");
    assert_eq!(n.took().last(), Some(&(0, "CMSG dl1aaa 5 and now?".into())));
    assert_eq!(n.reads(b), "<5:dl1aaa>: and now?\r");
    n.types(b, "/leave 5");
    n.took();
    n.types(a, "gone?");
    assert_eq!(n.took(), []);
    // a local channel
    n.types(b, "/join 5");
    n.types(a, "/mode +l");
    n.reads(b);
    n.types(a, "for us");
    assert_eq!(n.reads(b), "");
}

#[test]
fn a_link_that_breaks() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    let ab = n.link(0, 1);
    n.link(1, 2);
    let a = n.login(0, "dl1aaa", 5);
    n.login(1, "dl2bbb", 5);
    let c = n.login(2, "dl3ccc", 5);
    n.reads(a);
    n.reads(c);
    n.cut(ab);
    assert_eq!(n.reads(a), "*** (14:05) db0aaa<>db0bbb, gone from channel 5:\r    dl2bbb dl3ccc\r");
    assert_eq!(n.reads(c), "*** (14:05) dl1aaa@db0aaa left channel 5 (db0bbb<>db0aaa).\r");
    assert_eq!(n.servers[2].hosts.len(), 1);
    assert_eq!(n.servers[0].users.len(), 1);
    n.link(0, 1);
    assert_eq!(n.servers[2].hosts.len(), 2);
    assert!(n.reads(a).contains("dl3ccc@db0ccc joined channel 5"));
}

#[test]
fn loops_are_cut() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    n.link(0, 1);
    n.link(1, 2);
    let l = n.link(2, 0);
    assert_eq!(n.ended, [(0, l[1].1, End::Closed)]);
    assert_eq!(n.links.len(), 2);
    // it takes over once the other way has gone
    let bc = n.links[1];
    n.cut(bc);
    n.link(2, 0);
    assert_eq!((n.links.len(), n.ended.len()), (2, 1));
    // a server that finds itself
    let mut n = Net::new(&["db0aaa", "DB0AAA"]);
    n.link(0, 1);
    assert_eq!(n.ended.first().map(|e| e.2), Some(End::Loop));
    assert!(n.links.is_empty());
}

#[test]
fn a_loop_a_neighbour_tells_of() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    n.link(0, 1);
    let l = n.link(0, 2);
    n.took();
    let now = n.now();
    n.servers[0].line(now, l[0].1, b"/\xFF\x80DEST db0bbb 7 x");
    n.run();
    assert_eq!(n.took()[0], (0, "LOOP db0bbb".into()));
    assert!(n.ended.contains(&(0, l[0].1, End::Loop)));
    assert_eq!(n.links.len(), 1);
}

#[test]
fn both_call_each_other() {
    for swap in [false, true] {
        let mut n = Net::new(&["db0aaa", "db0bbb"]);
        let (a, b) = if swap { (1, 0) } else { (0, 1) };
        n.dial(a, b);
        n.dial(b, a);
        n.run();
        // the call of the first name counts
        assert_eq!(n.links.len(), 1, "{swap}");
        assert_eq!(n.links[0][0].0, 0, "{swap}");
        assert_eq!(n.servers[0].servers().len(), 1);
        assert_eq!(n.servers[1].servers().len(), 1);
    }
    // much later the link from before is dead
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    n.link(0, 1);
    n.after(CROSSED_LATER);
    n.link(1, 0);
    assert_eq!(n.links.len(), 1);
    assert_eq!(n.links[0][0].0, 1);
}
const CROSSED_LATER: u64 = 600_000;

#[test]
fn the_time_of_the_links() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    let l = n.link(0, 1);
    n.link(1, 2);
    let s = &n.servers[0].servers()[0];
    assert_eq!((s.host.as_str(), s.time, s.hosts), ("db0bbb", Some(1), 2));
    // a slow answer
    n.links.retain(|x| *x != l);
    n.after(130_000);
    n.ms += 9_000;
    let now = n.now();
    n.took();
    n.servers[1].line(now, l[1].1, b"/\xFF\x80PONG 9");
    n.run();
    let s = n.servers[1].servers().into_iter().find(|s| s.host == "db0aaa").unwrap();
    assert_eq!(s.time, Some(6));
    // the others get to know that
    assert!(n.took().contains(&(1, "DEST db0aaa 6 PaxNet99".into())));
    // no answer at all
    n.after(PING_LOST_LATER);
    n.after(PING_LOST_LATER);
    assert!(n.servers[1].servers().iter().all(|s| s.host != "db0aaa"));
}
const PING_LOST_LATER: u64 = 7_301_000;

#[test]
fn channels_with_modes() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    n.link(0, 1);
    let a = n.login(0, "dl1aaa", 5);
    let b = n.login(1, "dl2bbb", 0);
    n.types(a, "/mode +ps");
    n.reads(b);
    n.types(b, "/join 5");
    assert_eq!(n.reads(b), "*** Channel 5 is private: only by invitation.\r");
    assert!(n.reads(a).contains("dl2bbb@db0bbb wants to join this channel."));
    n.types(b, "/list");
    assert!(!n.reads(b).contains(" 5 "));
    n.types(a, "/invite dl2bbb");
    assert_eq!(n.reads(b), "\x07*** (14:05) dl1aaa invites you to channel 5: /channel 5\r");
    assert_eq!(n.reads(a), "*** (14:05) dl2bbb has got your invitation.\r");
    n.types(b, "/join 5");
    assert!(n.reads(b).contains("You are on channel 5 with 1 user."));
    n.types(b, "/mode +m");
    assert_eq!(n.reads(b), "*** You are no operator of this channel.\r");
    n.types(a, "/mode 5 +mt-s");
    assert_eq!(n.reads(b), "*** (14:05) db0aaa set the modes of channel 5: +ptm\r");
    n.types(b, "hello");
    assert_eq!(n.reads(b), "*** Only operators may write on this channel.\r");
    n.types(b, "/topic mine");
    assert_eq!(n.reads(b), "*** Only operators set the topic of this channel.\r");
    n.types(a, "/mode +o dl2bbb");
    n.reads(b);
    n.types(b, "/topic mine");
    assert_eq!(n.reads(b), "*** (14:05) dl2bbb@db0bbb set the topic of channel 5:\r    mine\r");
    // the channel goes with its last user
    n.types(a, "/quit");
    n.types(b, "/quit");
    assert!(n.servers.iter().all(|s| s.channels.is_empty() && s.users.is_empty()));
}

#[test]
fn questions_to_other_servers() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    n.link(0, 1);
    n.link(1, 2);
    let a = n.login(0, "dl1aaa", 0);
    n.reads(a);
    n.types(a, "/hosts db0ccc");
    assert_eq!(
        n.reads(a),
        "*** route: db0aaa -> db0bbb -> db0ccc\r*** route: db0bbb -> db0ccc\r\
         *** route: db0ccc\r"
    );
    n.types(a, "/sysinfo db0ccc");
    assert_eq!(n.reads(a), "*** db0ccc: PaxNet99, up 0 h\r");
    n.types(a, "/links db0bbb");
    let text = n.reads(a);
    assert!(text.contains("db0aaa      up            1 PaxNet99 0m\r"), "{text}");
    n.types(a, "/links nobody");
    assert_eq!(n.reads(a), "*** No such server: nobody\r");
    n.types(a, "/hosts");
    assert_eq!(
        n.reads(a),
        "Host        Time Users Software Over\rdb0aaa         -     1 PaxNet99\r\
         db0bbb         1     0 PaxNet99\rdb0ccc         2     0 PaxNet99 db0bbb\r"
    );
}

/// Commands this server does not know get through it, and an old server gets its AWAY.
#[test]
fn other_programs() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    n.link(0, 1);
    let a = n.login(0, "dl1aaa", 5);
    let now = n.now();
    n.servers[0].connect_server(now, 900, false, b'\n');
    n.servers[0].line(now, 900, b"convers");
    n.servers[0].line(now, 900, b"=>/\xFF\x80host db0old PP-3.05 adm");
    n.run();
    let got = n.reads((0, 900)).replace("/ÿ\u{80}", "");
    assert_eq!(
        got,
        "HOST db0aaa PaxNet99 Admpu\nDEST db0bbb 1 PaxNet99\n\
         USER dl1aaa db0aaa 1798117501 -1 5 @\nOPER conversd 5 dl1aaa\n"
    );
    n.took();
    n.servers[0].line(now, 900, b"/\xFF\x80XYZZ a  b");
    n.run();
    assert_eq!(n.took(), [(0, "XYZZ a  b".into())]);
    n.types(a, "/away x");
    let got = n.reads((0, 900));
    assert!(got.contains("AWAY dl1aaa db0aaa 69 1798117501 x\n"), "{got}");
    // a user with a nickname, a personal text in the same command
    n.reads(a);
    for l in [
        &b"/\xFF\x80USER dl9old db0old 1798117500 -1 5 ~Olaf"[..],
        b"/\xFF\x80CMSG dl9old:olaf 5 hi",
        b"/\xFF\x80USER dl9old db0old 1798117500 5 5 Olaf, Kiel",
        b"/\xFF\x80AWAY dl9old db0old 5 1798117500 out",
        b"/\xFF\x80USER dl9old db0old 1798117500 5 6 @",
        b"/\xFF\x80USER dl9old db0old 1798117500 6 -1 /leave",
        b"/\xFF\x80USER no db0old 1798117500 -1 5 short",
    ] {
        n.servers[0].line(now, 900, l);
    }
    n.run();
    assert_eq!(
        n.reads(a),
        "*** (14:05) dl9old@db0old joined channel 5:\r    Olaf\r<dl9old>: hi\r\
         *** (14:05) dl9old@db0old set the personal text:\r    Olaf, Kiel\r\
         *** (14:05) dl9old@db0old has gone away:\r    out\r\
         *** (14:05) dl9old@db0old left channel 5 (to channel 6).\r"
    );
    assert_eq!(n.servers[1].users.len(), 1);
}

/// A station with several logins stands in the lists once, with the oldest of them.
#[test]
fn logins_of_one_station() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    n.link(0, 1);
    let a = n.login(0, "dl1aaa", 0);
    let now = n.now();
    n.servers[0].connect_server(now, 900, false, b'\n');
    n.servers[0].line(now, 900, b"/\xFF\x80HOST db0old PP-3.12x Admpu");
    let old = |n: &mut Net, hours: i64, way: &str| {
        let line = format!("/ÿ\u{80}USER dl9old db0old {} {way}", now.unix - hours * 3600);
        n.servers[0].line(now, 900, &to_bytes(&line));
        n.run();
    };
    for (hours, way) in [(5, "-1 0 Olaf"), (71, "-1 0 Olaf"), (2, "-1 7 Olaf"), (1, "-1 0 Olaf")] {
        old(&mut n, hours, way);
    }
    let line = |n: &mut Net, command: &str| {
        n.reads(a);
        n.types(a, command);
        let text = n.reads(a);
        text.split('\r').find(|l| l.contains("dl9old")).unwrap_or_default().to_string()
    };
    assert_eq!(line(&mut n, "/w *"), "dl9old    db0old         0,7  2d23h Olaf");
    assert_eq!(line(&mut n, "/w l"), "dl9old    db0old         0,7  2d23h Olaf");
    assert_eq!(line(&mut n, "/w dl9old"), "*** dl9old@db0old, on channel 0, 7, for 2d23h");
    assert_eq!(line(&mut n, "/list"), "        dl1aaa dl9old");
    // another server gets every login with its own time
    n.servers[0].connect_server(now, 902, false, b'\n');
    n.servers[0].line(now, 902, b"/\xFF\x80HOST db0new PP-3.12x Admpu");
    n.run();
    let told = n.reads((0, 902));
    for (hours, channel) in [(5, 0), (71, 0), (2, 7), (1, 0)] {
        let time = now.unix - hours * 3600;
        assert!(told.contains(&format!("USER dl9old db0old {time} -1 {channel} Olaf\n")), "{told}");
    }
    // without a time that fits the last login leaves, with one that
    old(&mut n, 0, "0 -1 /quit");
    assert_eq!(line(&mut n, "/w *"), "dl9old    db0old         0,7  2d23h Olaf");
    old(&mut n, 71, "0 -1 /quit");
    assert_eq!(line(&mut n, "/w *"), "dl9old    db0old         0,7  5h00m Olaf");
    old(&mut n, 0, "0 -1 /quit");
    assert_eq!(line(&mut n, "/w l"), "dl9old    db0old           7  2h00m Olaf");
    // two logins at this server
    n.login(0, "dl1aaa", 0);
    n.login(0, "dl1aaa", 5);
    n.reads(a);
    n.types(a, "/w *");
    let text = n.reads(a);
    assert_eq!(text.matches("dl1aaa").count(), 1, "{text}");
    assert!(text.contains("dl1aaa    db0aaa         0,5     0m\r"), "{text}");
}

/// The other logins of a station are told what everybody on the channel is told of it, only the
/// login itself is not.
#[test]
fn logins_hear_of_each_other() {
    let mut n = Net::new(&["db0aaa"]);
    let a = n.login(0, "dl1aaa", 5);
    let other = n.login(0, "dl2bbb", 5);
    n.reads(a);
    n.reads(other);
    let b = n.login(0, "dl1aaa", 5);
    assert!(!n.reads(b).contains("joined"));
    let told = |n: &mut Net, text: &str| {
        assert_eq!(n.reads(a), text);
        assert_eq!(n.reads(other), text);
    };
    told(&mut n, "*** (14:05) dl1aaa@db0aaa joined channel 5.\r");
    n.types(b, "/personal Tom, Ulm");
    told(&mut n, "*** (14:05) dl1aaa@db0aaa set the personal text:\r    Tom, Ulm\r");
    n.types(b, "/away tea");
    told(&mut n, "*** (14:05) dl1aaa@db0aaa has gone away:\r    tea\r");
    assert!(!n.reads(b).contains("dl1aaa"));
    n.types(b, "/quit");
    told(&mut n, "*** (14:05) dl1aaa@db0aaa left channel 5.\r");
    assert!(!n.reads(b).contains("left"));
}

#[test]
fn nonsense_does_no_harm() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    let l = n.link(0, 1)[1];
    let a = n.login(0, "dl1aaa", 5);
    let words = [
        "HOST", "DEST", "USER", "OBSV", "UDAT", "AWAY", "CMSG", "UMSG", "INVI", "TOPI", "MODE",
        "OPER", "PING", "PONG", "ROUT", "SYSI", "LINK", "", "NJ",
    ];
    let rests = [
        "",
        " ",
        "-1",
        "a b c d e f g",
        "dl1aaa db0bbb 99999999999999999999 -1 5 x",
        "dl1aaa 5 -1 -1 -1",
        "dl3xyz db0bbb -5 40000 -7 x",
        "99999 +zzz",
        "5 +sptiml",
        "conversd -1 dl1aaa",
        "conversd dl1aaa x",
        "dl1aaa db0bbb 0 5",
        "db0zzz 4294967295 x",
    ];
    let now = n.now();
    for w in words {
        for r in rests {
            let mut line = b"/\xFF\x80".to_vec();
            line.extend(format!("{w} {r}").bytes());
            n.servers[0].line(now, 2, &line);
        }
    }
    n.run();
    assert_eq!(l.0, 1);
    for w in WORDS_TYPED {
        n.types(a, &format!("/{w}"));
        n.types(a, &format!("/{w} 5 x"));
        n.types(a, &format!("/{w} dl1aaa -9 +"));
    }
    n.types(a, "/quit");
}
const WORDS_TYPED: [&str; 34] = [
    "?", "away", "me", "all", "beep", "join", "charset", "cstat", "hosts", "filter", "help",
    "invite", "leave", "list", "msg", "mode", "notify", "online", "personal", "query", "real",
    "sysinfo", "topic", "time", "uptime", "verbose", "version", "who", "whois", "width", "w",
    "write", "users", "nonsense",
];

#[test]
fn times_as_users_read_them() {
    let now = Net::new(&[]).now();
    assert_eq!(now.show(now.unix), "14:05");
    assert_eq!(now.show(now.unix - 86_400), "23.12.");
    assert_eq!(now.show(now.unix - 86_400 * 299), "28.02.");
    assert_eq!(now.show(0), "01.01.");
    for offset in [-18_000, 3600] {
        for unix in [i64::MIN, i64::MAX] {
            assert_eq!(Clock { offset, ..now }.show(unix).len(), 6);
        }
    }
}

/// What a server tells of times and numbers is within bounds, west of Greenwich too.
#[test]
fn times_nobody_can_mean() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    let l = n.link(0, 1)[0].1;
    let a = n.login(0, "dl1aaa", 5);
    n.reads(a);
    n.took();
    let now = Clock { offset: -18_000, ..n.now() };
    for time in [i64::MIN, -1, 0, i64::MAX] {
        for line in [
            format!("USER dl2bbb db0bbb {time} -1 5 Eva"),
            format!("AWAY dl2bbb db0bbb {time} gone {time}"),
            format!("TOPI dl2bbb db0bbb {time} 5 about {time}"),
            format!("USER dl2bbb db0bbb {time} 5 -1"),
            "PING".into(),
            format!("PONG {time}"),
            format!("DEST db0ccc {time}"),
            format!("DEST db0ccc {}", u32::MAX),
            format!("ROUT db0bbb dl1aaa {}", u32::MAX),
        ] {
            let line = to_bytes(&format!("/ÿ\u{80}{line}"));
            n.servers[0].line(now, l, &line);
        }
        // a time that cannot be is now
        let topic = &n.servers[0].channels[&5].topic;
        assert_eq!(*topic, Some((format!("about {time}"), "dl2bbb".into(), now.unix)));
    }
    n.servers[0].line(now, a.1, b"/who");
    n.servers[0].line(now, a.1, b"/whois dl2bbb");
    n.run();
    let text = n.reads(a);
    assert!(text.contains("*** (08:05) dl2bbb@db0bbb set the topic of channel 5:"), "{text}");
}

/// A server that tells without end fills no memory, and the others hear nothing of what is too
/// much.
#[test]
fn a_server_that_tells_too_much() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    let l = n.link(0, 1)[0].1;
    let now = n.now();
    let tell = |n: &mut Net, line: String| {
        n.servers[0].line(now, l, &to_bytes(&format!("/ÿ\u{80}{line}")));
        n.servers[0].take_actions();
    };
    for i in 0..2 * MAX_LOGINS {
        tell(&mut n, format!("USER dl1aaa db0bbb {} -1 5", i + 1));
    }
    let logins = |n: &Net| n.servers[0].users.values().next().map(|u| u.on.len());
    assert_eq!(logins(&n), Some(MAX_LOGINS));
    for i in 0..MAX_USERS + 100 {
        tell(&mut n, format!("USER u{i:05} db0bbb 0 -1 5"));
    }
    assert_eq!(n.servers[0].users.len(), MAX_USERS);
    for i in 0..MAX_HOSTS + 100 {
        tell(&mut n, format!("DEST h{i} 5 x"));
        tell(&mut n, format!("USER dl1aaa g{i} 0 -1 5"));
    }
    assert_eq!(n.servers[0].hosts.len(), MAX_HOSTS);
    assert_eq!(n.servers[0].users.len(), MAX_USERS);
    // a neighbour is one all the same, what is known changes, and room is used again
    n.link(0, 2);
    assert_eq!(n.servers[0].servers().iter().filter(|s| s.host == "db0ccc").count(), 1);
    tell(&mut n, "DEST h0 0".into());
    tell(&mut n, "DEST h1 9 x".into());
    assert_eq!(n.servers[0].hosts["h1"].beyond, 9);
    tell(&mut n, "USER u00000 db0bbb 0 5 -1".into());
    n.took();
    for name in ["dl9zzz", "dl8zzz"] {
        let line = to_bytes(&format!("/ÿ\u{80}USER {name} db0bbb 0 -1 5"));
        n.servers[0].line(now, l, &line);
    }
    n.run();
    let told = n.took().into_iter().filter(|(s, _)| *s == 0).map(|l| l.1).collect::<Vec<_>>();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("USER dl9zzz db0bbb "), "{told:?}");
}

#[test]
fn what_a_user_has_set_is_kept() {
    let mut n = Net::new(&["db0aaa"]);
    let a = n.login(0, "dl1aaa", 0);
    n.types(a, "/pers Tom");
    n.types(a, "/width 40");
    n.types(a, "/verb");
    n.types(a, "/quit");
    let a = n.login(0, "dl1aaa", 0);
    let text = n.reads(a);
    assert!(!text.contains("Please tell"), "{text}");
    n.login(0, "dl2bbb", 0);
    n.types(a, "/width");
    assert_eq!(n.reads(a), "*** Width: 40 columns.\r");
}

/// ... also across the end of the program, whether the user has left by then or not.
#[test]
fn what_users_have_set_is_handed_out() {
    let mut n = Net::new(&["db0aaa"]);
    assert_eq!(n.servers[0].take_profiles(), None);
    let a = n.login(0, "dl1aaa", 0);
    assert_eq!(n.servers[0].take_profiles(), None);
    n.types(a, "/pers Tom, Ulm");
    n.types(a, "/charset ibm");
    let kept = n.servers[0].take_profiles().unwrap();
    let unix = n.now().unix;
    let tom = |personal: &str, charset: &str| Profile {
        call: "dl1aaa".into(),
        personal: personal.into(),
        width: 80,
        charset: charset.into(),
        verbose: true,
        seen: unix,
    };
    assert_eq!(kept, [tom("Tom, Ulm", "ibm")]);
    // looking changes nothing, and neither does a second login that leaves
    n.types(a, "/pers");
    let b = n.login(0, "dl1aaa", 0);
    n.types(a, "/charset iso");
    n.types(b, "/quit");
    assert_eq!(n.servers[0].take_profiles(), Some(vec![tom("Tom, Ulm", "iso")]));

    // the next program
    let mut m = Net::new(&["db0aaa"]);
    let now = m.now();
    m.servers[0].restore_profiles(now, kept);
    assert_eq!(m.servers[0].take_profiles(), None);
    let a = m.login(0, "dl1aaa", 0);
    let text = m.reads(a);
    assert!(!text.contains("Please tell"), "{text}");
    // back to what everybody has: forgotten
    m.types(a, "/pers @");
    m.types(a, "/charset iso");
    assert_eq!(m.servers[0].take_profiles(), Some(Vec::new()));

    // what is there is newer than the file, what a file has wrong does no harm
    let now = n.now();
    let odd = Profile { call: "DL9ODD".into(), width: 9999, ..tom("a\u{7}b\u{2026}", "?") };
    n.servers[0].restore_profiles(now, vec![tom("old", "iso"), odd]);
    let all = n.servers[0].take_profiles().unwrap();
    assert_eq!(all[0].personal, "Tom, Ulm");
    let odd = &all[1];
    assert_eq!((odd.personal.as_str(), odd.width, odd.charset.as_str()), ("ab", 255, "iso"));
}

/// With too many the station that has been away longest is forgotten.
#[test]
fn the_oldest_is_forgotten() {
    let mut n = Net::new(&["db0aaa"]);
    for i in 0..=MAX_KEPT {
        n.ms += 1000;
        let u = n.login(0, &format!("dl{i}"), 0);
        n.types(u, "/pers me");
        n.types(u, "/quit");
    }
    let kept = n.servers[0].take_profiles().unwrap();
    assert_eq!(kept.len(), MAX_KEPT);
    assert!(kept.iter().all(|p| p.call != "dl0") && kept.iter().any(|p| p.call == "dl500"));
}

/// Another version of the program: the links to other servers end, to be set up again; the
/// users stay.
#[test]
fn another_version() {
    let mut n = Net::new(&["db0aaa", "db0bbb", "db0ccc"]);
    n.link(0, 1);
    n.link(0, 2);
    let a = n.login(0, "dl1aaa", 5);
    let now = n.now();
    n.servers[0].set_name(now, "db0aaa", "PaxNet99");
    n.run();
    assert!(n.ended.is_empty());
    n.servers[0].set_name(now, "db0aaa", "PaxNet98");
    n.run();
    assert_eq!(n.ended.iter().map(|e| e.2).collect::<Vec<_>>(), [End::Renewed; 2]);
    assert!(n.servers[0].servers().is_empty() && n.servers[0].channel_of(a.1) == Some(5));
    n.link(0, 1);
    assert_eq!(n.servers[1].servers()[0].software, "PaxNet98");
}

#[test]
fn hidden_and_watched_stations() {
    let mut n = Net::new(&["db0aaa", "db0bbb"]);
    n.link(0, 1);
    let a = n.login(0, "dl1aaa", 0);
    n.types(a, "/notify dl2bbb");
    n.reads(a);
    let b = n.login(1, "dl2bbb", 9);
    assert_eq!(n.reads(a), "*** (14:05) dl2bbb@db0bbb signed on.\r");
    n.types(b, "/join 0");
    n.types(a, "/filter dl2bbb");
    n.reads(a);
    n.types(b, "spam");
    n.types(b, "/msg dl1aaa spam");
    assert_eq!(n.reads(a), "");
    n.types(a, "/filter -dl2bbb");
    assert_eq!(n.reads(a), "*** Hidden: nobody\r");
    n.types(b, "ham");
    assert_eq!(n.reads(a), "<dl2bbb>: ham\r");
}

/// The text of a message begins in the same column in every line and after a short call.
#[test]
fn messages_have_one_column() {
    let mut n = Net::new(&["db0aaa"]);
    let tom = n.login(0, "DL1AAA", 5);
    let eva = n.login(0, "DL2BBB", 5);
    let short = n.login(0, "G1A", 5);
    n.reads(eva);
    let full = "x".repeat(67);
    n.types(tom, &format!("{full} ab"));
    n.types(short, "hi");
    n.types(short, "/m dl2bbb hi");
    let ten = " ".repeat(10);
    let expect = format!("<dl1aaa>: {full}\r{ten}ab\r<g1a>:    hi\r<*g1a*>:  hi\r");
    assert_eq!(n.reads(eva), expect);
}
